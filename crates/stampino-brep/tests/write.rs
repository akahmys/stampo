//! A thickened ruled surface written as a B-rep and as STEP (ARCHITECTURE.md §6).

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

use stampino::Unit;
use stampino::curve::Search;
use stampino::surface::Ruled as RuledSurface;
use stampino_brep::truck_modeling::{ParametricSurface, Shell, Solid};
use stampino_brep::{Brep, BrepError, brep};
use stampino_param::{
    Curve, Cylinder, Graph, Law, MeridionalMap, Node, NodeId, OnMap, Ruled, Thickening,
};
use truck_meshalgo::prelude::{MeshableShape, MeshedShape, OptimizingFilter, PolygonMesh};

/// m′ from ρ = 1.5 to 6 on a disc: ln 4.
const LENGTH: f64 = 1.386_294_361_119_890_6;

/// How far a face may lie from the zero set: the spike measured 5.5 × 10⁻⁵ at the fit's
/// 17 × 33 points (spikes/q2-truck-write/REPORT.md), halving about fourfold per doubling.
const FIT_TOLERANCE: f64 = 1e-4;

/// How far the plate's volume may be from the exact one: at most the largest distance of a
/// face from the zero set times the plate's area, 1e-4 × 54.
const VOLUME_TOLERANCE: f64 = 6e-3;

/// The triangulation's tolerance, for the closure check alone.
const MESH_TOLERANCE: f64 = 0.01;

/// The surface between θ = k·m′ on the discs z = 0 and 3, ρ from 1.5 to 6, thickened by
/// `law`: the root, and the surface's node.
fn blade(k: f64, law: Law) -> (Graph, NodeId, NodeId) {
    let mut graph = Graph::new();
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, k * LENGTH]])));
    let line = line.expect("a valid line");
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]]))).unwrap();
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc))).unwrap();
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line))).unwrap());
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1]))).unwrap();
    let law = graph.add(Node::Law(law)).unwrap();
    let root = graph.add(Node::Thickening(Thickening::new(surface, law, 1.0))).unwrap();
    (graph, root, surface)
}

/// The plate, k = 0, 1 thick: the rectangle 4.5 × 3 in the xz plane from (1.5, 0, 0) to
/// (6, 0, 3), checked at its corners (TESTING.md T9).
fn plate() -> (Graph, NodeId, NodeId) {
    let (graph, root, surface) = blade(0.0, Law::constant(1.0));
    let ruled = RuledSurface::of(&graph, surface).unwrap();
    for ((s, t), corner) in [
        ((0.0, 0.0), [1.5, 0.0, 0.0]),
        ((0.0, 1.0), [6.0, 0.0, 0.0]),
        ((1.0, 0.0), [1.5, 0.0, 3.0]),
        ((1.0, 1.0), [6.0, 0.0, 3.0]),
    ] {
        let p = ruled.point(s, t).unwrap();
        let off: f64 = p.iter().zip(corner).map(|(a, b)| (a - b).abs()).sum();
        assert!(off < 1e-9, "the plate's corner at ({s}, {t}) is {p:?}");
    }
    (graph, root, surface)
}

/// The plate's exact volume: the rectangle swept by a ball of radius r = 1/2, 2r·A for the
/// slab, πr²/2 · P for the half-cylinders along its perimeter, 4πr³/3 for the corners.
fn plate_volume() -> f64 {
    let (r, area, perimeter) = (0.5, 4.5 * 3.0, 2.0 * (4.5 + 3.0));
    2.0 * r * area + PI * r * r / 2.0 * perimeter + 4.0 / 3.0 * PI * r * r * r
}

/// The solid's one shell.
fn shell(solid: &Solid) -> &Shell {
    let shells = solid.boundaries();
    assert_eq!(shells.len(), 1);
    &shells[0]
}

/// Gauss–Legendre's four points on [−1, 1] and their weights.
const GAUSS: [(f64, f64); 4] = [
    (-0.861_136_311_594_052_6, 0.347_854_845_137_453_9),
    (-0.339_981_043_584_856_3, 0.652_145_154_862_546_1),
    (0.339_981_043_584_856_3, 0.652_145_154_862_546_1),
    (0.861_136_311_594_052_6, 0.347_854_845_137_453_9),
];

/// The volume a shell encloses, by the divergence theorem, ⅓ ∮ x · n dA, over each face's
/// oriented surface on [0, 1]², cut into 32 × 32 cells of four by four Gauss points: a
/// construction of its own, not truck's triangulation.
fn volume(shell: &Shell) -> f64 {
    let cells = 32;
    let mut sum = 0.0;
    for face in shell.face_iter() {
        let surface = face.oriented_surface();
        for (i, j) in (0..cells).flat_map(|i| (0..cells).map(move |j| (i, j))) {
            for ((a, wa), (b, wb)) in GAUSS.iter().flat_map(|a| GAUSS.iter().map(move |b| (*a, *b)))
            {
                let h = 1.0 / f64::from(cells);
                let (u, v) =
                    (h * (f64::from(i) + 0.5 * (a + 1.0)), h * (f64::from(j) + 0.5 * (b + 1.0)));
                let (p, n) = (surface.subs(u, v), surface.uder(u, v).cross(surface.vder(u, v)));
                sum += wa * wb * h * h / 4.0 * (p.x * n.x + p.y * n.y + p.z * n.z);
            }
        }
    }
    sum / 3.0
}

/// truck's triangulation of a shell, its equal points put together.
fn mesh(shell: &Shell) -> PolygonMesh {
    let mut mesh = shell.triangulation(MESH_TOLERANCE).to_polygon();
    mesh.put_together_same_attrs(stampino_brep::truck_modeling::TOLERANCE);
    mesh
}

/// Directed edges of a triangulation without their reverse, and directed edges more than
/// once: closed and oriented when both are none.
fn holes(mesh: &PolygonMesh) -> (usize, usize) {
    let mut count: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for face in mesh.face_iter() {
        for k in 0..face.len() {
            *count.entry((face[k].pos, face[(k + 1) % face.len()].pos)).or_default() += 1;
        }
    }
    let unmatched = count.keys().filter(|(a, b)| !count.contains_key(&(*b, *a))).count();
    (unmatched, count.values().filter(|n| **n > 1).count())
}

/// The plate is a closed solid of 42 faces, and encloses the rectangle's volume swept by a
/// ball. A face turned over or left out changes the volume by about its x · n dA, and opens
/// the triangulation.
#[test]
fn a_plate_is_a_closed_solid_of_its_volume() {
    let (graph, root, _) = plate();
    let brep = brep(&graph, root, Unit::Millimetre).unwrap();
    assert_eq!(brep.solids().len(), 1);
    let shell = shell(&brep.solids()[0]);
    assert_eq!(shell.len(), 42);
    assert_eq!(holes(&mesh(shell)), (0, 0), "the triangulation is open or turned over");
    let (found, exact) = (volume(shell), plate_volume());
    assert!((found - exact).abs() < VOLUME_TOLERANCE, "volume {found}, exactly {exact}");
}

/// The blade's faces lie on its zero set between the points they were fitted through: φ,
/// the distance to the surface less half the law at its nearest point, is evaluated by
/// stampino's own nearest-point search, not by the frames the faces were built from.
#[test]
fn a_blade_s_faces_lie_on_its_zero_set() {
    let law = Law::linear(0.4, 1.2);
    let (graph, root, surface) = blade(0.7, law.clone());
    let brep = brep(&graph, root, Unit::Millimetre).unwrap();
    let shell = shell(&brep.solids()[0]);
    assert_eq!(holes(&mesh(shell)), (0, 0), "the triangulation is open or turned over");
    let ruled = RuledSurface::of(&graph, surface).unwrap();
    let mut worst: f64 = 0.0;
    // Parameters off the fit's points, i/16 and j/32 on the largest faces: (k + 1/3)/9.
    let samples: Vec<f64> = (0..9).map(|k| (f64::from(k) + 1.0 / 3.0) / 9.0).collect();
    for face in shell.face_iter() {
        let surface = face.oriented_surface();
        for (u, v) in samples.iter().flat_map(|u| samples.iter().map(move |v| (*u, *v))) {
            let p = surface.subs(u, v);
            let near = ruled.nearest([p.x, p.y, p.z], &Search::DEFAULT).unwrap();
            let phi = near.distance - 0.5 * stampino::law::value::<f64>(&law, near.t).unwrap();
            worst = worst.max(phi.abs());
        }
    }
    assert!(worst < FIT_TOLERANCE, "a face lies {worst} from the zero set");
}

/// The vertices of a B-rep's solid, in its shell's order.
fn vertices(brep: &Brep) -> Vec<[f64; 3]> {
    shell(&brep.solids()[0]).vertex_iter().map(|v| v.point()).map(|p| [p.x, p.y, p.z]).collect()
}

/// A graph in inches is written in millimetres: each vertex 25.4 times the millimetre
/// graph's.
#[test]
fn the_unit_scales_the_solid() {
    let (graph, root, _) = plate();
    let mm = vertices(&brep(&graph, root, Unit::Millimetre).unwrap());
    let inch = vertices(&brep(&graph, root, Unit::Inch).unwrap());
    assert_eq!(mm.len(), inch.len());
    for (a, b) in mm.iter().zip(&inch) {
        for (x, y) in a.iter().zip(b) {
            assert!((x * 25.4 - y).abs() < 1e-9 * (1.0 + y.abs()), "{a:?} in inches is {b:?}");
        }
    }
}

/// The same graph, built and written twice, gives the same bytes: the header's time stamp
/// is fixed and its file name is the graph hash.
#[test]
fn the_same_graph_gives_the_same_bytes() {
    let (graph, root, _) = plate();
    let first = brep(&graph, root, Unit::Millimetre).unwrap();
    let second = brep(&graph, root, Unit::Millimetre).unwrap();
    let text = first.step().unwrap();
    assert_eq!(text, second.step().unwrap());
    let hash: String = stampino_param::graph_hash(&graph, root)
        .unwrap()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let line = format!(
        "FILE_NAME('{hash}', '1970-01-01T00:00:00', (''), (''), 'stampino {}', 'truck', '');",
        env!("CARGO_PKG_VERSION")
    );
    assert!(text.lines().any(|l| l == line), "no line {line}");
}

/// Each face is named `n<node>/f<k>`, in the order truck writes them, and none is left
/// empty.
#[test]
fn faces_are_named_in_order() {
    let (graph, root, _) = plate();
    let text = brep(&graph, root, Unit::Millimetre).unwrap().step().unwrap();
    let names: Vec<&str> =
        text.split("FACE_SURFACE('").skip(1).map(|rest| rest.split('\'').next().unwrap()).collect();
    let number = root.to_string().trim_start_matches('#').to_owned();
    let expected: Vec<String> = (0..42).map(|k| format!("n{number}/f{k}")).collect();
    assert_eq!(names, expected);
}

/// A node not built as a B-rep yet is refused, named.
#[test]
fn other_nodes_are_refused_by_name() {
    let mut graph = Graph::new();
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0))).unwrap();
    let refused = brep(&graph, cylinder, Unit::Millimetre).unwrap_err();
    assert_eq!(refused, BrepError::Unsupported { node: cylinder });
}

/// The STEP text read by the format alone: ISO 10303-21, third edition, its working draft
/// ISO TC 184/SC4/WG11 N304 of 2015-07-30 (steptools.com, read 2026-10-27). It opens with
/// `ISO-10303-21;` and closes with `END-ISO-10303-21;` (5.5, 6.2); its header holds
/// FILE_DESCRIPTION, FILE_NAME and FILE_SCHEMA in that order (8.1); a data section runs from
/// `DATA;` to `ENDSEC;` (11); an instance is `#n = KEYWORD(...);`, n digits not all zero
/// (5.5, 6.4.4.3), or `#n = (A(...) B(...));` for a complex one (5.5), defined once (11.2),
/// and each one referred to is defined (12.2.4); a record ends at `;` outside a string,
/// whose apostrophe is doubled (6.4.3.1).
#[test]
fn the_step_text_is_an_exchange_structure() {
    let (graph, root, _) = plate();
    let text = brep(&graph, root, Unit::Millimetre).unwrap().step().unwrap();
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    assert_eq!(lines.first(), Some(&"ISO-10303-21;"));
    assert_eq!(lines.last(), Some(&"END-ISO-10303-21;"));
    let header: Vec<&str> = lines
        .iter()
        .skip_while(|l| **l != "HEADER;")
        .take_while(|l| **l != "ENDSEC;")
        .filter_map(|l| l.split('(').next())
        .filter(|k| k.starts_with("FILE_"))
        .collect();
    assert_eq!(header, ["FILE_DESCRIPTION", "FILE_NAME", "FILE_SCHEMA"]);
    let section: Vec<&str> = lines
        .iter()
        .skip_while(|l| **l != "DATA;")
        .skip(1)
        .take_while(|l| **l != "ENDSEC;")
        .copied()
        .collect();
    let data = records(&section.join(" "));
    let mut defined = BTreeSet::new();
    for (line, _) in &data {
        let (name, record) = line.split_once(" = ").expect("an instance");
        let number: u64 = name.strip_prefix('#').unwrap().parse().unwrap();
        assert!(number > 0, "{line}");
        assert!(defined.insert(number), "#{number} defined twice");
        let keyword = record.chars().next().is_some_and(|c| c.is_ascii_uppercase() || c == '(');
        assert!(keyword && record.ends_with(')') && record.contains('('), "{line}");
    }
    for (line, outside) in &data {
        let (_, record) = outside.split_once(" = ").unwrap();
        assert!(line.starts_with('#'));
        for part in record.split('#').skip(1) {
            let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
            let number: u64 = digits.parse().unwrap();
            assert!(defined.contains(&number), "{line} refers to #{number}, not defined");
        }
    }
}

/// The records of a data section, each cut at `;` outside a string, trimmed: the record,
/// and the record with its strings emptied, so that a `#` in a name is not read as a
/// reference.
fn records(section: &str) -> Vec<(String, String)> {
    let (mut out, mut record, mut outside, mut quoted) =
        (Vec::new(), String::new(), String::new(), false);
    for c in section.chars() {
        if c == '\'' {
            // A doubled apostrophe closes and reopens the string: the same as staying in it.
            quoted = !quoted;
        } else if c == ';' && !quoted {
            out.push((record.trim().to_owned(), outside.trim().to_owned()));
            (record, outside) = (String::new(), String::new());
            continue;
        } else if !quoted {
            outside.push(c);
        }
        record.push(c);
    }
    assert!(!quoted && record.trim().is_empty(), "the section ends inside a record");
    out
}
