//! A thickened ruled surface, a cylinder and an extrusion, a revolution and a scroll of a
//! polygon or a closed curve written as a B-rep and as STEP, alone, as a pattern's copies, as a union's operands and inside a
//! template's composite (ARCHITECTURE.md §6).

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{PI, TAU};

use stampino::curve::Search;
use stampino::surface::Ruled as RuledSurface;
use stampino::{EvalError, Unit};
use stampino_brep::arris::check::{Level, check};
use stampino_brep::arris::geom::Surface;
use stampino_brep::arris::math::{Control, Point3};
use stampino_brep::arris::topo::Orientation;
use stampino_brep::error::ProfileProblem;
use stampino_brep::{Brep, BrepError};

mod common;
use common::brep;
use stampino_param::primitives::{cone, cuboid, sphere, torus};
use stampino_param::{
    CircularPattern, Curve, Curve3d, Cylinder, Difference, Extrusion, Graph, GraphError,
    Intersection, Law, LinearPattern, Loft, MeridionalMap, Node, NodeId, OnMap, Profile,
    Revolution, Ruled, Scroll, Section, Sweep, Template, Thickening, Transform, Union, Value,
    canonical, instantiate, read,
};

/// m′ from ρ = 1.5 to 6 on a disc: ln 4.
const LENGTH: f64 = 1.386_294_361_119_890_6;

/// How far a face may lie from the zero set: the fit's points lie on it, and between them a
/// blade's faces are off by the fourth power of their spacing, its corners' quadrilaterals
/// most where the ruling leans on S_t; at 29 × 33 points, 6.06 × 10⁻⁶ on `blade` and
/// 4.84 × 10⁻⁵ at a skew of 0.906 (spikes/quarter-points/REPORT.md).
const FIT_TOLERANCE: f64 = 1e-4;

/// How far the plate's volume may be from the exact one: at most the largest distance of a
/// face from the zero set times the plate's area, 1e-4 × 54.
const VOLUME_TOLERANCE: f64 = 6e-3;

/// The triangulation's chord, arris's.
const MESH_TOLERANCE: f64 = 0.01;

/// The triangulation's chord for M1's scrolls: at 0.01 arris makes 768 164 triangles of the
/// outer one in 1.1 s in the dev profile (measured 2026-10-31).
const SCROLL_MESH_TOLERANCE: f64 = 0.1;

/// The surface between θ = k·m′ on the discs z = 0 and 3, ρ from 1.5 to 6, thickened by
/// `law`: the root, and the surface's node.
fn blade(k: f64, law: Law) -> (Graph, NodeId, NodeId) {
    let mut graph = Graph::new(Unit::Millimetre);
    let (root, surface) = add_blade(&mut graph, k, law);
    (graph, root, surface)
}

/// The blade of [`blade`], added to `graph`: its root, and its surface's node.
fn add_blade(graph: &mut Graph, k: f64, law: Law) -> (NodeId, NodeId) {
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
    (root, surface)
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

/// A B-rep's solid: its model and its body there.
#[derive(Clone, Copy)]
struct Solid<'a> {
    brep: &'a Brep,
    k: usize,
}

/// Solid `k` of `brep`.
fn solid(brep: &Brep, k: usize) -> Solid<'_> {
    assert!(k < brep.bodies().len());
    Solid { brep, k }
}

/// Every solid of `brep`, in order.
fn solids(brep: &Brep) -> Vec<Solid<'_>> {
    (0..brep.bodies().len()).map(|k| solid(brep, k)).collect()
}

impl Solid<'_> {
    /// Its faces, in its order: each one's surface and orientation.
    fn faces(self) -> Vec<(Surface, Orientation)> {
        let m = self.brep.model();
        let faces = m.faces(self.brep.bodies()[self.k]).unwrap();
        faces
            .iter()
            .map(|h| (m.surface(m.face(h.id).unwrap().surface()).unwrap().clone(), h.orientation))
            .collect()
    }

    /// How many faces it has.
    fn len(self) -> usize {
        self.faces().len()
    }
}

/// Gauss–Legendre's four points on [−1, 1] and their weights.
const GAUSS: [(f64, f64); 4] = [
    (-0.861_136_311_594_052_6, 0.347_854_845_137_453_9),
    (-0.339_981_043_584_856_3, 0.652_145_154_862_546_1),
    (0.339_981_043_584_856_3, 0.652_145_154_862_546_1),
    (0.861_136_311_594_052_6, 0.347_854_845_137_453_9),
];

/// The volume a solid of untrimmed faces encloses, by the divergence theorem, ⅓ ∮ x · n dA,
/// over each face's surface on its domain, its normal turned with the face, cut into
/// 32 × 32 cells of four by four Gauss points: a construction of its own, not arris's.
fn volume(solid: Solid<'_>) -> f64 {
    let cells = 32;
    let mut sum = 0.0;
    for (surface, orientation) in solid.faces() {
        let [us, vs] = surface.domain();
        let sign = if orientation == Orientation::Forward { 1.0 } else { -1.0 };
        let (wu, wv) = (us.hi() - us.lo(), vs.hi() - vs.lo());
        for (i, j) in (0..cells).flat_map(|i| (0..cells).map(move |j| (i, j))) {
            for ((a, wa), (b, wb)) in GAUSS.iter().flat_map(|a| GAUSS.iter().map(move |b| (*a, *b)))
            {
                let h = 1.0 / f64::from(cells);
                let (s, t) =
                    (h * (f64::from(i) + 0.5 * (a + 1.0)), h * (f64::from(j) + 0.5 * (b + 1.0)));
                let e = surface.eval(us.lo() + s * wu, vs.lo() + t * wv);
                let (p, n) = (e.point, e.du.cross(&e.dv) * (sign * wu * wv));
                sum += wa * wb * h * h / 4.0 * (p.x * n.x + p.y * n.y + p.z * n.z);
            }
        }
    }
    sum / 3.0
}

/// A triangulation: its points, equal points put together by their bits, and its triangles.
struct Mesh {
    positions: Vec<Point3>,
    triangles: Vec<[usize; 3]>,
}

impl Mesh {
    fn positions(&self) -> &[Point3] {
        &self.positions
    }
}

/// arris's triangulation of a solid.
fn mesh(solid: Solid<'_>) -> Mesh {
    mesh_at(solid, MESH_TOLERANCE)
}

/// arris's triangulation of a solid at the chord `tolerance`, its equal points put
/// together.
fn mesh_at(solid: Solid<'_>, tolerance: f64) -> Mesh {
    let (m, body) = (solid.brep.model(), solid.brep.bodies()[solid.k]);
    let made = stampino_brep::arris::mesh::tessellate(m, body, tolerance, &Control::NONE).unwrap();
    let mut index: BTreeMap<[u64; 3], usize> = BTreeMap::new();
    let mut positions = Vec::new();
    let mut at: Vec<usize> = Vec::new();
    for p in made.positions() {
        let next = positions.len();
        let k = *index.entry(p.map(f64::to_bits)).or_insert(next);
        if k == next {
            positions.push(Point3::new(p[0], p[1], p[2]));
        }
        at.push(k);
    }
    let triangles =
        made.triangles().iter().map(|t| t.map(|i| at[usize::try_from(i).unwrap()])).collect();
    Mesh { positions, triangles }
}

/// Directed edges of a triangulation without their reverse, and directed edges more than
/// once: closed and oriented when both are none.
fn holes(mesh: &Mesh) -> (usize, usize) {
    let mut count: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for t in &mesh.triangles {
        for k in 0..3 {
            *count.entry((t[k], t[(k + 1) % 3])).or_default() += 1;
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
    let brep = brep(&graph, root).unwrap();
    assert_eq!(brep.bodies().len(), 1);
    let shell = solid(&brep, 0);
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
    let brep = brep(&graph, root).unwrap();
    let shell = solid(&brep, 0);
    assert_eq!(holes(&mesh(shell)), (0, 0), "the triangulation is open or turned over");
    let worst = farthest(shell, &RuledSurface::of(&graph, surface).unwrap(), &law);
    assert!(worst < FIT_TOLERANCE, "a face lies {worst} from the zero set");
}

/// How far the faces of `shell` lie from the zero set of `ruled` thickened by `law` at most:
/// φ, the distance to the surface less half the law at its nearest point, by stampino's own
/// nearest-point search, at parameters off the fit's points, i/16 and j/32 on the largest
/// faces: (k + 1/3)/9.
fn farthest(shell: Solid<'_>, ruled: &RuledSurface<'_>, law: &Law) -> f64 {
    let samples: Vec<f64> = (0..9).map(|k| (f64::from(k) + 1.0 / 3.0) / 9.0).collect();
    let mut worst: f64 = 0.0;
    for (surface, _) in shell.faces() {
        for (u, v) in samples.iter().flat_map(|u| samples.iter().map(move |v| (*u, *v))) {
            let p = surface.eval(u, v).point;
            let near = ruled.nearest([p.x, p.y, p.z], &Search::DEFAULT).unwrap();
            let phi = near.distance - 0.5 * stampino::law::value::<f64>(law, near.t).unwrap();
            worst = worst.max(phi.abs());
        }
    }
    worst
}

/// A skewed blade: the surface from θ = k·m′ on the disc z = 0, ρ from 1.5 to 6, to
/// θ = `phase` + k·m′ on the disc z = 3, ρ from `inner` to 4·`inner`, so that both paths
/// span m′ from 0 to ln 4, thickened from 0.4 to 1.2: the root, and the surface's node.
fn skewed_blade(k: f64, inner: f64, phase: f64) -> (Graph, NodeId, NodeId) {
    let mut graph = Graph::new(Unit::Millimetre);
    let mut paths = Vec::new();
    for (z, rho, theta) in [(0.0, 1.5, 0.0), (3.0, inner, phase)] {
        let line = vec![[0.0, theta], [LENGTH, theta + k * LENGTH]];
        let line = graph.add(Node::Curve(Curve::polyline(line))).unwrap();
        let disc = Curve::polyline(vec![[rho, z], [4.0 * rho, z]]);
        let map = graph.add(Node::Curve(disc)).unwrap();
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(map))).unwrap();
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line))).unwrap());
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1]))).unwrap();
    let law = graph.add(Node::Law(Law::linear(0.4, 1.2))).unwrap();
    let root = graph.add(Node::Thickening(Thickening::new(surface, law, 1.0))).unwrap();
    (graph, root, surface)
}

/// The largest |cos| of the angle between the ruling and S_t at the surface's corners.
fn skew(ruled: &RuledSurface<'_>) -> f64 {
    let point = |s: f64, t: f64| ruled.point(s, t).unwrap();
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let mut most: f64 = 0.0;
    for (s, t) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        let e = sub(point(1.0, t), point(0.0, t));
        let w = sub(point(s, (t + 1e-6_f64).min(1.0)), point(s, (t - 1e-6_f64).max(0.0)));
        most = most.max((dot(e, w) / (dot(e, e) * dot(w, w)).sqrt()).abs());
    }
    most
}

/// A blade whose ruling is not normal to S_t at its ends has its half-tubes, its ends'
/// half-cylinders and its corners on its zero set, each turning in the plane normal to its
/// edge, not about S_t or the ruling (the review's defect #3): on two blades, each checked to
/// be skewed, since a blade that is not would pass with either.
#[test]
fn a_skewed_blade_s_faces_lie_on_its_zero_set() {
    for (k, inner, phase) in [(0.7, 1.5, 0.3), (0.7, 3.0, 0.5)] {
        let (graph, root, surface) = skewed_blade(k, inner, phase);
        let ruled = RuledSurface::of(&graph, surface).unwrap();
        assert!(skew(&ruled) > 0.3, "the blade {k}, {inner}, {phase} is not skewed");
        let brep = brep(&graph, root).unwrap();
        let shell = solid(&brep, 0);
        assert_eq!(holes(&mesh(shell)), (0, 0), "the triangulation is open or turned over");
        let worst = farthest(shell, &ruled, &Law::linear(0.4, 1.2));
        assert!(worst < FIT_TOLERANCE, "a skewed blade's face lies {worst} from it");
    }
}

/// The vertices of a B-rep's solid, in its shell's order.
fn vertices(brep: &Brep) -> Vec<[f64; 3]> {
    points(solid(brep, 0))
}

/// A graph in inches is written in millimetres: each vertex 25.4 times the millimetre
/// graph's.
#[test]
fn the_unit_scales_the_solid() {
    let (graph, root, _) = plate();
    let mm = vertices(&brep(&graph, root).unwrap());
    // The same graph in inches: its canonical form with its unit written as inches.
    let text = String::from_utf8(canonical(&graph, root).unwrap()).unwrap();
    assert_eq!(text.matches(r#""unit":"mm""#).count(), 1, "the unit written once");
    let (inches, root) = read(text.replace(r#""unit":"mm""#, r#""unit":"in""#).as_bytes()).unwrap();
    assert_eq!(inches.unit(), Unit::Inch);
    let inch = vertices(&brep(&inches, root).unwrap());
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
    let first = brep(&graph, root).unwrap();
    let second = brep(&graph, root).unwrap();
    let text = first.step().unwrap();
    assert_eq!(text, second.step().unwrap());
    let hash: String = stampino_param::graph_hash(&graph, root)
        .unwrap()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let line = format!(
        "FILE_NAME('{hash}', '1970-01-01T00:00:00', (''), (''), 'stampino {}', 'arris', '');",
        env!("CARGO_PKG_VERSION")
    );
    assert!(text.lines().any(|l| l == line), "no line {line}");
}

/// Each face is named as the SDF names the face it is built from (ADR-0038), in the order
/// arris writes them, none left empty, the minus sign of `side −` written as an `\X4\` run.
#[test]
fn faces_are_named_in_order() {
    let (graph, root, _) = plate();
    let text = brep(&graph, root).unwrap().step().unwrap();
    let names: Vec<&str> = text
        .split("ADVANCED_FACE('")
        .skip(1)
        .map(|rest| rest.split('\'').next().unwrap())
        .collect();
    let expected: Vec<String> = thickening_faces("", root)
        .iter()
        .map(|name| name.replace('\u{2212}', "\\X4\\00002212\\X0\\"))
        .collect();
    assert_eq!(names, expected);
}

/// A thickening's 42 faces' names as the SDF names them, each after `path` (ADR-0038): the
/// sheets its sides + and −; the tubes about s = 1 and s = 0 its edges s1 and s0; and at each
/// end the half-cylinder's quarters from +n to the surface its side +, the others its
/// side −, then the corners at s = 1 and at s = 0 its edges s1 and s0.
fn thickening_faces(path: &str, node: NodeId) -> Vec<String> {
    let names = ["side +", "side \u{2212}", "edge s0", "edge s1"];
    let end = [0, 0, 1, 1, 3, 3, 3, 3, 3, 3, 2, 2, 2, 2, 2, 2];
    let numbers = [0, 1, 3, 3, 3, 3, 2, 2, 2, 2].into_iter().chain(end).chain(end);
    numbers.map(|k| format!("{path}thickening{node}:{}", names[k])).collect()
}

/// A difference no B-rep is built from, a cylinder less a union of two narrower ones, a
/// difference's operands being a shape or a difference each, added to `graph`.
fn add_difference(graph: &mut Graph) -> NodeId {
    let outer = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0))).unwrap();
    let inner = graph.add(Node::Cylinder(Cylinder::new(0.5, 0.0, 2.0))).unwrap();
    let other = graph.add(Node::Cylinder(Cylinder::new(0.4, 0.0, 2.0))).unwrap();
    let inner = graph.add(Node::Union(Union::new(vec![inner, other]))).unwrap();
    graph.add(Node::Difference(Difference::new(outer, inner))).unwrap()
}

/// A node not built as a B-rep yet is refused, named.
#[test]
fn other_nodes_are_refused_by_name() {
    let mut graph = Graph::new(Unit::Millimetre);
    let difference = add_difference(&mut graph);
    let refused = brep(&graph, difference).unwrap_err();
    assert_eq!(refused, BrepError::Unsupported { node: difference });
}

/// A transform within a difference's or an intersection's operands is refused, naming the
/// difference or the intersection, though a transform of the same cylinder alone is built.
#[test]
fn a_transform_cut_from_or_kept_in_is_refused() {
    let mut graph = Graph::new(Unit::Millimetre);
    let outer = graph.add(Node::Cylinder(Cylinder::new(2.0, 0.0, 2.0))).unwrap();
    let inner = graph.add(Node::Cylinder(Cylinder::new(1.0, -1.0, 3.0))).unwrap();
    let moved = Transform::new(inner).moved([0.5, 0.0, 0.0]);
    let moved = graph.add(Node::Transform(moved)).unwrap();
    brep(&graph, moved).unwrap_or_else(|e| panic!("refused: {e}"));
    let difference = graph.add(Node::Difference(Difference::new(outer, moved))).unwrap();
    let refused = brep(&graph, difference).unwrap_err();
    assert_eq!(refused, BrepError::Unsupported { node: difference }, "the difference");
    let common = graph.add(Node::Intersection(Intersection::new(moved, outer))).unwrap();
    let refused = brep(&graph, common).unwrap_err();
    assert_eq!(refused, BrepError::Unsupported { node: common }, "the intersection");
}

/// The signed volume a triangulation encloses, ⅙ Σ a · (b × c) over its triangles: positive
/// when its faces point out.
fn signed_volume(mesh: &Mesh) -> f64 {
    let p = mesh.positions();
    let mut sum = 0.0;
    for t in &mesh.triangles {
        let (a, b, c) = (p[t[0]], p[t[1]], p[t[2]]);
        sum += a.x * (b.y * c.z - b.z * c.y) - a.y * (b.x * c.z - b.z * c.x)
            + a.z * (b.x * c.y - b.y * c.x);
    }
    sum / 6.0
}

/// A cylinder in centimetres, radius 0.16 from z = −0.1 to 0.4, is a closed solid of three
/// faces in millimetres, the bottom, the side and the top: radius 1.6 from −1 to 4. Its triangulation's points lie on it,
/// so within its radius and its ends, both ends reached; the polygons inscribed in its
/// circles leave its volume a little under πr²h (0.29 % at the mesh's tolerance, measured
/// 2026-10-28), and above zero only if its faces point out, which the closure alone does
/// not show: a solid turned inside out is closed too.
#[test]
fn a_cylinder_is_its_radius_and_height() {
    let mut graph = Graph::new(Unit::Centimetre);
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(0.16, -0.1, 0.4))).unwrap();
    let brep = brep(&graph, cylinder).unwrap();
    assert_eq!(brep.bodies().len(), 1);
    let names = ["bottom", "side", "top"].map(|f| format!("cylinder{cylinder}:{f}"));
    assert_eq!(brep.face_names(), names);
    let mesh = mesh(solid(&brep, 0));
    assert_eq!(holes(&mesh), (0, 0), "the triangulation is open or turned over");
    let (radius, z_min, z_max) = (1.6, -1.0, 4.0);
    let points = mesh.positions();
    for p in points {
        assert!(p.x.hypot(p.y) <= radius + 1e-12, "{p:?} lies outside the radius {radius}");
        assert!(z_min - 1e-12 <= p.z && p.z <= z_max + 1e-12, "{p:?} lies past the ends");
    }
    for end in [z_min, z_max] {
        assert!(points.iter().any(|p| (p.z - end).abs() < 1e-12), "no point at z = {end}");
    }
    let (found, exact) = (signed_volume(&mesh), PI * radius * radius * (z_max - z_min));
    assert!(found > 0.0, "volume {found}: the solid is turned inside out");
    assert!((found - exact).abs() < 0.01 * exact, "volume {found}, exactly {exact}");
}

/// The solid `root` of `graph`, in its unit, is one closed solid of `count` faces, named by the
/// SDF's faces `faces` of the shape, each at least once (ADR-0038): its triangulation,
/// closed and not turned over, checked first, before the count.
fn one_solid(graph: &Graph, root: NodeId, (count, faces): (usize, &[String])) -> Mesh {
    one_solid_at(graph, root, (count, faces), MESH_TOLERANCE)
}

/// [`one_solid`], its triangulation at `tolerance`.
fn one_solid_at(
    graph: &Graph,
    root: NodeId,
    (count, faces): (usize, &[String]),
    tolerance: f64,
) -> Mesh {
    let brep = brep(graph, root).unwrap_or_else(|e| panic!("refused: {e}"));
    assert_eq!(brep.bodies().len(), 1);
    let mesh = mesh_at(solid(&brep, 0), tolerance);
    assert_eq!(holes(&mesh), (0, 0), "the triangulation is open or turned over");
    assert_eq!(brep.face_names().len(), count, "the faces");
    // Each name the root's kind, its node and its face, no path before it.
    let after = format!("{root}:");
    let face = |name: &String| {
        let (kind, face) = name.split_once(&after).unwrap_or_default();
        assert!(!kind.is_empty() && kind.chars().all(char::is_alphabetic), "{name}");
        face.to_owned()
    };
    let found: BTreeSet<String> = brep.face_names().iter().map(face).collect();
    assert_eq!(found, faces.iter().cloned().collect(), "the faces' names");
    mesh
}

/// An extrusion's or a scroll's faces as the SDF names them: `side 0` to `side <n − 1>`,
/// then `ends`.
fn sided(n: usize, ends: &[&str]) -> Vec<String> {
    (0..n).map(|k| format!("side {k}")).chain(ends.iter().map(|e| (*e).to_owned())).collect()
}

/// A revolution's faces as the SDF names them: `edge <k>` for each k of `edges`.
fn edges(edges: std::ops::Range<usize>) -> Vec<String> {
    edges.map(|k| format!("edge {k}")).collect()
}

/// An extrusion's ends.
const BOTTOM_TOP: &[&str] = &["bottom", "top"];

/// A scroll's ends.
const START_END: &[&str] = &["start", "end"];

/// An L in millimetres, anticlockwise: the square [0, 2]² less its corner square [1, 2]²,
/// of area 3.
const ELL: [[f64; 2]; 6] = [[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0], [1.0, 2.0], [0.0, 2.0]];

/// The L extruded in centimetres from z = 0.1 to 0.4, each way round, is a closed solid of
/// eight faces in millimetres: the L from z = 1 to 4. Its triangulation's points lie in the
/// L's box and not in its notch, each corner reached at both ends, and its faces are
/// planes, so that its
/// signed volume is the L's area times its height, 9, to rounding, and positive only if its
/// faces point out.
#[test]
fn an_extrusion_is_its_polygon_and_height() {
    for clockwise in [false, true] {
        let mut ell: Vec<[f64; 2]> = ELL.iter().map(|p| p.map(|c| c / 10.0)).collect();
        if clockwise {
            ell.reverse();
        }
        let mut graph = Graph::new(Unit::Centimetre);
        let root = graph.add(Node::Extrusion(Extrusion::new(ell, 0.1, 0.4))).unwrap();
        let mesh = one_solid(&graph, root, (8, &sided(6, BOTTOM_TOP)));
        let points = mesh.positions();
        let near = |a: f64, b: f64| (a - b).abs() < 1e-12;
        for p in points {
            let inside = [p.x, p.y].iter().all(|c| -1e-12 <= *c && *c <= 2.0 + 1e-12)
                && 1.0 - 1e-12 <= p.z
                && p.z <= 4.0 + 1e-12;
            assert!(inside, "{p:?} lies outside the L's box");
            assert!(p.x <= 1.0 + 1e-12 || p.y <= 1.0 + 1e-12, "{p:?} lies in the L's notch");
        }
        for ([x, y], z) in ELL.iter().flat_map(|corner| [(*corner, 1.0), (*corner, 4.0)]) {
            let reached = points.iter().any(|p| near(p.x, x) && near(p.y, y) && near(p.z, z));
            assert!(reached, "no point at ({x}, {y}, {z})");
        }
        let found = signed_volume(&mesh);
        assert!(found > 0.0, "volume {found}: the solid is turned inside out");
        assert!((found - 9.0).abs() < 1e-9, "volume {found}, exactly 9");
    }
}

/// Each face's name after its node, in the B-rep's order of faces.
fn face_kinds(brep: &Brep) -> Vec<String> {
    brep.face_names().iter().map(|n| n.split_once(':').unwrap().1.to_owned()).collect()
}

/// Three points of a face's surface, at (0, 0), (1, 0) and (0, 1).
fn three_points(surface: &Surface) -> [[f64; 3]; 3] {
    [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)].map(|(u, v)| {
        let p = surface.eval(u, v).point;
        [p.x, p.y, p.z]
    })
}

/// The distance of `q` from the plane through `p`.
fn off_plane([a, b, c]: [[f64; 3]; 3], q: [f64; 3]) -> f64 {
    let (u, v, w) = (
        [0, 1, 2].map(|k| b[k] - a[k]),
        [0, 1, 2].map(|k| c[k] - a[k]),
        [0, 1, 2].map(|k| q[k] - a[k]),
    );
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    (n[0] * w[0] + n[1] * w[1] + n[2] * w[2]).abs() / length
}

/// An extrusion's faces come in the order bottom, the sides in the outline's order, top
/// (ARCHITECTURE.md §6), each named as it lies: the L from z = 1 to 4, its bottom the plane
/// z = 1, its top z = 4, and its side k the plane through its edge k's ends.
#[test]
fn an_extrusion_s_faces_are_bottom_sides_top_in_order() {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Extrusion(Extrusion::new(ELL.to_vec(), 1.0, 4.0))).unwrap();
    let brep = brep(&graph, root).unwrap();
    let wanted: Vec<String> = std::iter::once("bottom".to_owned())
        .chain((0..6).map(|k| format!("side {k}")))
        .chain(["top".to_owned()])
        .collect();
    assert_eq!(face_kinds(&brep), wanted, "the faces' names in order");
    for ((surface, _), name) in solid(&brep, 0).faces().iter().zip(&wanted) {
        let plane = three_points(surface);
        let on: Vec<[f64; 3]> = match name.as_str() {
            "bottom" => ELL.iter().map(|[x, y]| [*x, *y, 1.0]).collect(),
            "top" => ELL.iter().map(|[x, y]| [*x, *y, 4.0]).collect(),
            side => {
                let k: usize = side.trim_start_matches("side ").parse().unwrap();
                let ([x0, y0], [x1, y1]) = (ELL[k], ELL[(k + 1) % 6]);
                vec![[x0, y0, 1.0], [x1, y1, 1.0], [x0, y0, 4.0], [x1, y1, 4.0]]
            }
        };
        for q in on {
            let off = off_plane(plane, q);
            assert!(off < 1e-12, "face {name} lies {off} from {q:?}");
        }
    }
}

/// A ring, the square [2, 3] × [0, 1] in (ρ, z) turned about z, each way round, is a closed
/// solid of four faces, one for each edge. Its triangulation's points lie on it, so
/// within its radii and its ends, and its volume, π(3² − 2²), a little under it for the
/// polygons inscribed in its circles, is positive only if its faces point out.
#[test]
fn a_revolution_clear_of_the_axis_is_a_ring() {
    for clockwise in [false, true] {
        let mut square = vec![[2.0, 0.0], [3.0, 0.0], [3.0, 1.0], [2.0, 1.0]];
        if clockwise {
            square.reverse();
        }
        let mut graph = Graph::new(Unit::Millimetre);
        let root = graph.add(Node::Revolution(Revolution::new(square))).unwrap();
        let mesh = one_solid(&graph, root, (4, &edges(0..4)));
        for p in mesh.positions() {
            let rho = p.x.hypot(p.y);
            assert!((2.0 - 1e-9..=3.0 + 1e-9).contains(&rho), "{p:?} lies outside its radii");
            assert!((-1e-12..=1.0 + 1e-12).contains(&p.z), "{p:?} lies past the ends");
        }
        let (found, exact) = (signed_volume(&mesh), PI * 5.0);
        assert!(found > 0.0, "volume {found}: the solid is turned inside out");
        assert!((found - exact).abs() < 0.01 * exact, "volume {found}, exactly {exact}");
    }
}

/// M1's hub (tests/acceptance.rs), its profile along the axis from z = −3 to 6, each way
/// round, is a closed solid of five faces: a face for each edge off the axis turned, the
/// discs of the two edges from the axis among them. Its volume, π(40² · 3 + 10² · 6), a
/// little under it for the inscribed polygons, is positive only if its faces point out.
#[test]
fn a_revolution_along_the_axis_is_capped() {
    let hub = [[0.0, -3.0], [40.0, -3.0], [40.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
    for clockwise in [false, true] {
        let mut profile = hub.to_vec();
        if clockwise {
            profile.reverse();
        }
        let mut graph = Graph::new(Unit::Millimetre);
        let root = graph.add(Node::Revolution(Revolution::new(profile))).unwrap();
        let mesh = one_solid(&graph, root, (5, &edges(0..5)));
        for p in mesh.positions() {
            assert!(p.x.hypot(p.y) <= 40.0 + 1e-9, "{p:?} lies outside its radius");
            assert!((-3.0 - 1e-12..=6.0 + 1e-12).contains(&p.z), "{p:?} lies past the ends");
        }
        let (found, exact) = (signed_volume(&mesh), PI * (1600.0 * 3.0 + 100.0 * 6.0));
        assert!(found > 0.0, "volume {found}: the solid is turned inside out");
        assert!((found - exact).abs() < 0.01 * exact, "volume {found}, exactly {exact}");
    }
}

/// A cone, (0, 0), (10, 0), (0, 10) in (ρ, z), and a double cone, (0, −10), (10, 0),
/// (0, 10), each way round, leave the axis slanted at an apex, which arris writes with a
/// degenerate edge there (ADR-0030): each is a closed solid of two faces, a disc and a cone
/// or two cones, passing arris's full check, its volume, 1000π/3 and 2000π/3, a little under
/// it for the inscribed polygons, positive only if its faces point out. At radius 1 the
/// triangulation's polygons fall 1.2 % short. A pattern's three copies of the cone, each
/// turned, degenerate edge and all, from the cone's solid, pass the full check too.
#[test]
fn a_revolution_leaving_the_axis_at_an_apex_is_a_cone() {
    let cones = [
        (vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]], 1000.0 * PI / 3.0),
        (vec![[0.0, -10.0], [10.0, 0.0], [0.0, 10.0]], 2000.0 * PI / 3.0),
    ];
    for (cone, exact) in cones {
        for clockwise in [false, true] {
            let mut profile = cone.clone();
            if clockwise {
                profile.reverse();
            }
            let mut graph = Graph::new(Unit::Millimetre);
            let root = graph.add(Node::Revolution(Revolution::new(profile))).unwrap();
            let built = brep(&graph, root).unwrap();
            let report = check(built.model(), built.bodies()[0], Level::Full);
            assert!(report.is_ok(), "the full check finds {report}");
            let mesh = one_solid(&graph, root, (2, &edges(0..2)));
            let found = signed_volume(&mesh);
            assert!(found > 0.0, "volume {found}: the solid is turned inside out");
            assert!((found - exact).abs() < 0.01 * exact, "volume {found}, exactly {exact}");
        }
    }
    let mut graph = Graph::new(Unit::Millimetre);
    let cone = Revolution::new(vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]]);
    let cone = graph.add(Node::Revolution(cone)).unwrap();
    let pattern = graph.add(Node::CircularPattern(CircularPattern::new(cone, 3))).unwrap();
    let built = brep(&graph, pattern).unwrap();
    assert_eq!(built.bodies().len(), 3, "a solid for each copy");
    for &body in built.bodies() {
        let report = check(built.model(), body, Level::Full);
        assert!(report.is_ok(), "a copy: the full check finds {report}");
    }
}

/// A profile no B-rep is built from is refused, named, with what it does: a revolution's
/// meeting the axis at a lone vertex, or along two runs of edges, and a curve crossing itself, a cubic figure of eight,
/// refused where its turn is taken and naming the curve; a polygon crossing itself is
/// refused when its node is added (`stampino-param`'s tests).
/// The refusal is compared whole, so that one built instead fails at the comparison too.
#[test]
fn a_profile_with_no_b_rep_is_refused_by_name() {
    let mut graph = Graph::new(Unit::Millimetre);
    let mut refused = |node: Node| {
        let root = graph.add(node).unwrap();
        (root, brep(&graph, root).err())
    };
    let profile = |node, problem| Some(BrepError::Profile { node, problem });
    let pinched = vec![[0.0, 0.0], [1.0, -1.0], [1.0, 1.0]];
    let (node, error) = refused(Node::Revolution(Revolution::new(pinched)));
    assert_eq!(error, profile(node, ProfileProblem::Touch));
    // Along the axis from z = 0 to 1 and from 2 to 3, a notch between them.
    let notched = vec![
        [0.0, 0.0],
        [2.0, 0.0],
        [2.0, 3.0],
        [0.0, 3.0],
        [0.0, 2.0],
        [1.0, 2.0],
        [1.0, 1.0],
        [0.0, 1.0],
    ];
    let (node, error) = refused(Node::Revolution(Revolution::new(notched)));
    assert_eq!(error, profile(node, ProfileProblem::Touch), "two runs along the axis");
    let (curve, _) = refused(Node::Curve(figure_of_eight()));
    let (_, error) = refused(Node::Extrusion(Extrusion::of(Profile::Curve(curve), 0.0, 1.0)));
    assert_eq!(error, Some(BrepError::Eval(EvalError::Crossing { node: curve })));
}

/// A cubic figure of eight through the origin, its two loops either side of x = 0.
fn figure_of_eight() -> Curve {
    let points = [[0.0, 0.0], [2.0, 2.0], [2.0, -2.0], [-2.0, 2.0], [-2.0, -2.0], [0.0, 0.0]];
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0, 3.0, 3.0];
    Curve::new(3, knots, points.to_vec(), vec![1.0; 6])
}

/// The circle of `radius` about `centre` as a curve node, anticlockwise or, its points and
/// weights reversed on its knots, which read the same backwards, clockwise.
fn add_circle(graph: &mut Graph, centre: [f64; 2], radius: f64, clockwise: bool) -> NodeId {
    let circle = Curve::circle(centre, radius);
    let circle = if clockwise {
        let points = circle.points().iter().rev().copied().collect();
        let weights = circle.weights().iter().rev().copied().collect();
        Curve::new(2, circle.knots().to_vec(), points, weights)
    } else {
        circle
    };
    graph.add(Node::Curve(circle)).unwrap()
}

/// A circle of radius 0.16 extruded in centimetres from z = 0.1 to 0.4, each way round, is a
/// closed solid of six faces in millimetres, the circle's four quarters the sides: radius 1.6
/// from z = 1 to 4. Its triangulation's points lie within the radius and the ends, some on
/// the radius, and its volume, a little under πr²h for the inscribed polygons, is positive
/// only if its faces point out.
#[test]
fn a_curve_s_extrusion_is_its_curve_and_height() {
    for clockwise in [false, true] {
        let mut graph = Graph::new(Unit::Centimetre);
        let circle = add_circle(&mut graph, [0.0, 0.0], 0.16, clockwise);
        let extrusion = Extrusion::of(Profile::Curve(circle), 0.1, 0.4);
        let root = graph.add(Node::Extrusion(extrusion)).unwrap();
        let mesh = one_solid(&graph, root, (6, &sided(4, BOTTOM_TOP)));
        let points = mesh.positions();
        for p in points {
            assert!(p.x.hypot(p.y) <= 1.6 + 1e-9, "{p:?} lies outside the radius");
            assert!((1.0 - 1e-12..=4.0 + 1e-12).contains(&p.z), "{p:?} lies past the ends");
        }
        let on = points.iter().any(|p| (p.x.hypot(p.y) - 1.6).abs() < 1e-9);
        assert!(on, "no point on the radius 1.6");
        let (found, exact) = (signed_volume(&mesh), PI * 1.6 * 1.6 * 3.0);
        assert!(found > 0.0, "volume {found}: the solid is turned inside out");
        assert!((found - exact).abs() < 0.01 * exact, "volume {found}, exactly {exact}");
    }
}

/// A circle of radius 1 about (ρ, z) = (3, 0) turned about z, each way round, is a torus,
/// a closed solid of four faces, one for each quarter. Its points lie within 1 of the
/// circle ρ = 3 in z = 0, and its volume, 2π² · 3 · 1², a little under it for the inscribed
/// polygons, is positive only if its faces point out.
#[test]
fn a_curve_s_revolution_is_a_torus() {
    for clockwise in [false, true] {
        let mut graph = Graph::new(Unit::Millimetre);
        let circle = add_circle(&mut graph, [3.0, 0.0], 1.0, clockwise);
        let root = graph.add(Node::Revolution(Revolution::of(Profile::Curve(circle)))).unwrap();
        let mesh = one_solid(&graph, root, (4, &edges(0..4)));
        for p in mesh.positions() {
            let tube = (p.x.hypot(p.y) - 3.0).hypot(p.z);
            assert!(tube <= 1.0 + 1e-9, "{p:?} lies outside the tube");
        }
        let (found, exact) = (signed_volume(&mesh), 2.0 * PI * PI * 3.0);
        assert!(found > 0.0, "volume {found}: the solid is turned inside out");
        assert!((found - exact).abs() < 0.01 * exact, "volume {found}, exactly {exact}");
    }
}

/// A sphere of radius 5, `primitives::sphere`, its half circle meeting the axis at two poles
/// and closed down it (ADR-0012, amended 2026-11-09), is a closed solid of two faces, one a
/// quarter turned, the span on the axis making none, each pole a degenerate edge; and a
/// cubic from (0, 0) through (4, 0) and (4, 6) to (0, 6), closed down the axis, one face, its
/// two poles degenerate edges. Each one's volume, by the divergence theorem over its faces
/// (`volume`), is its closed form's within 10⁻⁸, measured at 2 × 10⁻¹⁵ and 6 × 10⁻¹⁵
/// (2026-11-09): the sphere's 4π·5³/3 and the cubic's π∫ρ²z′ dt, ρ = 12t(1 − t) and
/// z′ = 36t(1 − t), 1296π/35. A face lost is a quarter of the sphere off, far past. A pole made an edge of zero length is refused by arris's builder, and a span on
/// the axis turned by arris's surface of revolution, which refuses a curve on the axis.
#[test]
fn a_curve_meeting_the_axis_has_its_poles() {
    let mut graph = Graph::new(Unit::Millimetre);
    let ball = sphere(&mut graph, 5.0).unwrap();
    let points =
        vec![[0.0, 0.0], [4.0, 0.0], [4.0, 6.0], [0.0, 6.0], [0.0, 4.0], [0.0, 2.0], [0.0, 0.0]];
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0];
    let cubic = graph.add(Node::Curve(Curve::new(3, knots, points, vec![1.0; 7]))).unwrap();
    let bulb = graph.add(Node::Revolution(Revolution::of(Profile::Curve(cubic)))).unwrap();
    for (root, faces, exact) in [(ball, 2, 4.0 * PI * 125.0 / 3.0), (bulb, 1, 1296.0 * PI / 35.0)] {
        one_solid(&graph, root, (faces, &edges(0..faces)));
        let b = brep(&graph, root).unwrap();
        let found = volume(solid(&b, 0));
        assert!((found - exact).abs() < 1e-8 * exact, "volume {found}, exactly {exact}");
    }
}

/// A closed curve of one knot span, a cubic loop, is one closed edge: extruded, a closed
/// solid of three faces, of volume its area times its height, 1.35 (by Green's theorem,
/// ½∮(x y′ − y x′), measured 2026-10-28), a little under it, triangulated at a chord of
/// 10⁻⁴: at 0.01 arris's triangulation of its side was 1.5 % under (2026-10-31).
#[test]
fn a_curve_of_one_span_is_one_closed_edge() {
    let mut graph = Graph::new(Unit::Millimetre);
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let points = vec![[0.0, 0.0], [3.0, 0.0], [0.0, 3.0], [0.0, 0.0]];
    let curve = graph.add(Node::Curve(Curve::new(3, knots, points, vec![1.0; 4]))).unwrap();
    let extrusion = Extrusion::of(Profile::Curve(curve), 0.0, 1.0);
    let root = graph.add(Node::Extrusion(extrusion)).unwrap();
    let mesh = one_solid_at(&graph, root, (3, &sided(1, BOTTOM_TOP)), 1e-4);
    let found = signed_volume(&mesh);
    assert!(found > 0.0 && (found - 1.35).abs() < 0.01 * 1.35, "volume {found}, exactly 1.35");
}

/// A hub and a pattern of three blades joined are four solids apart, the blades first, by
/// their node, then the hub, the cylinder written as it is alone.
#[test]
fn a_hub_and_blades_are_written_apart() {
    let (mut graph, root, pattern) = pattern();
    let hub = graph.add(Node::Cylinder(Cylinder::new(1.6, -1.0, 4.0))).unwrap();
    let union = graph.add(Node::Union(Union::new(vec![hub, pattern]))).unwrap();
    let joined = brep(&graph, union).unwrap();
    assert_eq!(joined.bodies().len(), 4);
    let mut names: Vec<String> =
        (0..3).flat_map(|j| thickening_faces(&format!("copy {j} of {pattern}/"), root)).collect();
    names.extend(["bottom", "side", "top"].map(|f| format!("cylinder{hub}:{f}")));
    assert_eq!(joined.face_names(), names);
    let alone = brep(&graph, hub).unwrap();
    let bits = |s: Solid<'_>| points(s).iter().map(|p| p.map(f64::to_bits)).collect::<Vec<_>>();
    assert_eq!(bits(solid(&alone, 0)), bits(solid(&joined, 3)), "the hub, unturned");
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
    let text = brep(&graph, root).unwrap().step().unwrap();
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

/// The points of a solid's vertices, in its order.
fn points(solid: Solid<'_>) -> Vec<[f64; 3]> {
    let m = solid.brep.model();
    let vertices = m.vertices(solid.brep.bodies()[solid.k]).unwrap();
    vertices.iter().map(|v| m.vertex(v.id).unwrap().point()).map(|p| [p.x, p.y, p.z]).collect()
}

/// Whether `turned` are `points` turned about z by `angle`, anticlockwise seen from +z,
/// each coordinate within 1e-12: the worst difference.
fn turn_error(points: &[[f64; 3]], turned: &[[f64; 3]], angle: f64) -> f64 {
    assert_eq!(points.len(), turned.len());
    let (sin, cos) = angle.sin_cos();
    let mut worst: f64 = 0.0;
    for ([x, y, z], [u, v, w]) in points.iter().zip(turned) {
        let expected = [cos * x - sin * y, sin * x + cos * y, *z];
        for (a, b) in expected.iter().zip([u, v, w]) {
            worst = worst.max((a - b).abs());
        }
    }
    worst
}

/// A blade off every plane through z, k = 0.7, alone and as a pattern's three copies: the
/// graph, the blade, the pattern.
fn pattern() -> (Graph, NodeId, NodeId) {
    let (mut graph, root, _) = blade(0.7, Law::linear(0.4, 1.2));
    let pattern = graph.add(Node::CircularPattern(CircularPattern::new(root, 3))).unwrap();
    (graph, root, pattern)
}

/// Copy j of three is the blade turned by 2πj/3, anticlockwise seen from +z, at the
/// blade's vertices, closed and of its volume, its faces named `copy <j> of <pattern>/`. Turned the other way, copy 1 would lie
/// where copy 2 does: the copies are compared in order, and the blade, curved, is not
/// symmetric about any plane through z. Each vertex is the blade's mapped by the sine and
/// cosine of evaluation's angle for the copy, bit for bit.
#[test]
fn a_pattern_turns_its_copies() {
    let (graph, root, pattern) = pattern();
    let alone = brep(&graph, root).unwrap();
    let copies = brep(&graph, pattern).unwrap();
    assert_eq!(copies.bodies().len(), 3);
    let names: Vec<String> =
        (0..3).flat_map(|j| thickening_faces(&format!("copy {j} of {pattern}/"), root)).collect();
    assert_eq!(copies.face_names(), names, "the copies' names");
    let (base, size) = (points(solid(&alone, 0)), volume(solid(&alone, 0)));
    for (j, each) in solids(&copies).into_iter().enumerate() {
        let angle = TAU * f64::from(u32::try_from(j).unwrap()) / 3.0;
        let off = turn_error(&base, &points(each), angle);
        assert!(off < 1e-12, "copy {j} is {off} from the blade turned by {angle}");
        let exact = stampino::copy_angle(0.0, u32::try_from(j).unwrap(), 3);
        let bits = turn_error(&base, &points(each), exact);
        assert!(bits == 0.0, "copy {j} is {bits} from the blade turned by evaluation's angle");
        assert_eq!(holes(&mesh(each)), (0, 0), "copy {j} is open or turned over");
        let found = volume(each);
        assert!((found - size).abs() < 1e-9 * size, "copy {j}: volume {found}, not {size}");
    }
}

/// A pattern of two copies of a pattern of three gives six solids, at the inner angles
/// plus the outer, ordered by angle: 0, 2π/3, π, 4π/3, 5π/3, 7π/3, the outer turn added to
/// each inner copy's.
#[test]
fn nested_patterns_add_their_angles() {
    let (mut graph, root, inner) = pattern();
    let outer = graph.add(Node::CircularPattern(CircularPattern::new(inner, 2))).unwrap();
    let alone = brep(&graph, root).unwrap();
    let base = points(solid(&alone, 0));
    let copies = brep(&graph, outer).unwrap();
    let mut angles: Vec<f64> = (0..2)
        .flat_map(|m| {
            (0..3).map(move |k| stampino::copy_angle(stampino::copy_angle(0.0, m, 2), k, 3))
        })
        .collect();
    angles.sort_by(f64::total_cmp);
    assert_eq!(copies.bodies().len(), angles.len());
    for (each, angle) in solids(&copies).into_iter().zip(&angles) {
        let off = turn_error(&base, &points(each), *angle);
        assert!(off < 1e-12, "the copy at {angle} is {off} from the blade turned so");
    }
}

/// A union's operands are solids apart, in the order of their nodes, an operand repeated
/// written once, each solid's faces named by its node.
#[test]
fn a_union_writes_its_operands_apart() {
    let (mut graph, first, _) = blade(0.7, Law::linear(0.4, 1.2));
    let (second, _) = add_blade(&mut graph, -0.3, Law::constant(1.0));
    let union = graph.add(Node::Union(Union::new(vec![second, first, second]))).unwrap();
    let both = brep(&graph, union).unwrap();
    assert_eq!(both.bodies().len(), 2);
    for (each, node) in solids(&both).into_iter().zip([first, second]) {
        let alone = brep(&graph, node).unwrap();
        let bits = |s: Solid<'_>| points(s).iter().map(|p| p.map(f64::to_bits)).collect::<Vec<_>>();
        assert_eq!(bits(solid(&alone, 0)), bits(each), "node {node}'s solid, unturned");
    }
    let expected: Vec<String> =
        [first, second].iter().flat_map(|node| thickening_faces("", *node)).collect();
    assert_eq!(both.face_names(), expected);
}

/// The instances of a STEP text's data section, by number.
fn instances(text: &str) -> BTreeMap<u64, String> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let section: Vec<&str> = lines
        .iter()
        .skip_while(|l| **l != "DATA;")
        .skip(1)
        .take_while(|l| **l != "ENDSEC;")
        .copied()
        .collect();
    records(&section.join(" "))
        .into_iter()
        .map(|(line, _)| {
            let (name, record) = line.split_once(" = ").expect("an instance");
            (name.trim_start_matches('#').parse().unwrap(), record.to_owned())
        })
        .collect()
}

/// The numbers a record refers to, in order.
fn references(record: &str) -> Vec<u64> {
    let digits = |part: &str| part.chars().take_while(char::is_ascii_digit).collect::<String>();
    record.split('#').skip(1).map(|part| digits(part).parse().unwrap()).collect()
}

/// Each face's name in the STEP text is the name of the face it is written on: the k-th
/// ADVANCED_FACE carries the k-th name and its surface begins at the first control point of
/// the k-th face. The copies are turned apart, so that faces named in another solid's order
/// begin elsewhere, and their names differ by their paths.
#[test]
fn each_name_is_its_face_s() {
    let (graph, _, pattern) = pattern();
    let copies = brep(&graph, pattern).unwrap();
    let data = instances(&copies.step().unwrap());
    let mut named = 0;
    for record in data.values() {
        let Some(rest) = record.strip_prefix("ADVANCED_FACE('") else { continue };
        let name = rest.split('\'').next().unwrap();
        let written = copies.face_names()[named].replace('\u{2212}', "\\X4\\00002212\\X0\\");
        assert_eq!(name, written, "face {named}");
        let (face, _) = solids(&copies).into_iter().flat_map(Solid::faces).nth(named).unwrap();
        let Surface::Nurbs(surface) = face else { panic!("{name}: no NURBS") };
        let want = surface.control_point(0, 0).unwrap();
        let surface = &data[references(rest).last().unwrap()];
        let point = &data[&references(surface)[0]];
        let numbers: Vec<f64> = point
            .rsplit_once('(')
            .unwrap()
            .1
            .trim_end_matches(')')
            .split(',')
            .map(|x| x.trim().parse().unwrap())
            .collect();
        let off = numbers.iter().zip([want.x, want.y, want.z]).map(|(a, b)| (a - b).abs());
        let off = off.fold(0.0, f64::max);
        assert!(off < 1e-9, "{name} begins at {numbers:?}, its face at {want:?}");
        named += 1;
    }
    assert_eq!(named, 126);
}

/// A pattern of one copy more than a B-rep's solids is refused, naming it.
#[test]
fn a_pattern_of_too_many_copies_is_refused() {
    let (mut graph, root, _) = blade(0.7, Law::constant(1.0));
    let pattern = graph.add(Node::CircularPattern(CircularPattern::new(root, 1025))).unwrap();
    let refused = brep(&graph, pattern).unwrap_err();
    assert_eq!(refused, BrepError::TooMany { node: pattern, limit: 1024 });
}

/// Patterns whose copies together pass the limit, 2 × 513, are refused, each within it,
/// naming the inner one, whose copies passed it.
/// A cylinder of radius 1 less one of radius 0.5 through it is a tube: one closed solid of
/// volume π · 0.75 · 2, a little under it for the triangulation's inscribed polygons, its
/// faces the outer's bottom, side and top, each cut, and the inner's side, by their names.
#[test]
fn a_cylinder_less_a_narrower_one_is_a_tube() {
    let mut graph = Graph::new(Unit::Millimetre);
    let outer = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0))).unwrap();
    let inner = graph.add(Node::Cylinder(Cylinder::new(0.5, -1.0, 3.0))).unwrap();
    let tube = graph.add(Node::Difference(Difference::new(outer, inner))).unwrap();
    let brep = brep(&graph, tube).unwrap();
    assert_eq!(brep.bodies().len(), 1);
    let mesh = mesh_at(solid(&brep, 0), MESH_TOLERANCE);
    assert_eq!(holes(&mesh), (0, 0), "the triangulation is open or turned over");
    let (found, exact) = (signed_volume(&mesh), PI * 0.75 * 2.0);
    assert!(found > 0.0 && (found - exact).abs() < 0.01 * exact, "volume {found}, {exact}");
    let mut names = brep.face_names().to_vec();
    names.sort();
    let mut expected: Vec<String> =
        ["bottom", "side", "top"].map(|f| format!("cylinder{outer}:{f}")).to_vec();
    expected.push(format!("cylinder{inner}:side"));
    expected.sort();
    assert_eq!(names, expected);
}

/// The tube of [`a_cylinder_less_a_narrower_one_is_a_tube`] less a slot through its wall, in
/// three copies, is three closed solids, each named for its copy, of the shapes all three,
/// the slot's faces among them, and of a volume under the tube's by less than the slot's.
#[test]
fn a_difference_nests_and_is_copied() {
    let mut graph = Graph::new(Unit::Millimetre);
    let outer = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0))).unwrap();
    let inner = graph.add(Node::Cylinder(Cylinder::new(0.5, -1.0, 3.0))).unwrap();
    let tube = graph.add(Node::Difference(Difference::new(outer, inner))).unwrap();
    let square = vec![[0.7, -0.1], [1.2, -0.1], [1.2, 0.1], [0.7, 0.1]];
    let slot = graph.add(Node::Extrusion(Extrusion::new(square, 0.5, 1.5))).unwrap();
    let cut = graph.add(Node::Difference(Difference::new(tube, slot))).unwrap();
    let copies = graph.add(Node::CircularPattern(CircularPattern::new(cut, 3))).unwrap();
    let brep = brep(&graph, copies).unwrap();
    assert_eq!(brep.bodies().len(), 3);
    let (tube_volume, slot_volume) = (PI * 0.75 * 2.0, 0.5 * 0.2 * 1.0);
    let mut start = 0;
    for k in 0..3 {
        let mesh = mesh_at(solid(&brep, k), MESH_TOLERANCE);
        assert_eq!(holes(&mesh), (0, 0), "copy {k} is open or turned over");
        let found = signed_volume(&mesh);
        assert!(found < tube_volume && found > tube_volume - slot_volume, "copy {k}: {found}");
        let count = brep.model().faces(brep.bodies()[k]).unwrap().len();
        let names = &brep.face_names()[start..start + count];
        start += count;
        let copy = format!("copy {k} of {copies}/");
        assert!(names.iter().all(|name| name.starts_with(&copy)), "{names:?}");
        for shape in [outer, inner, slot] {
            let named = |name: &&String| name.contains(&format!("{shape}:"));
            assert!(names.iter().any(|name| named(&name)), "{shape}: {names:?}");
        }
    }
    assert_eq!(start, brep.face_names().len());
}

/// A B-rep of one solid is given as it is, fused, its STEP and names unchanged
/// (ARCHITECTURE.md §6); arris refuses to fuse one body alone.
#[test]
fn one_solid_fused_is_kept_as_it_is() {
    let mut graph = Graph::new(Unit::Millimetre);
    let low = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0))).unwrap();
    let one = brep(&graph, low).unwrap();
    let kept = one.fused().unwrap_or_else(|e| panic!("one solid refused: {e}"));
    assert_eq!(kept.face_names(), one.face_names(), "one solid's names");
    assert!(kept.step().unwrap() == one.step().unwrap(), "one solid's STEP differs");
}

/// A cylinder of radius 2 from z = 0 to 1 and one of radius 1 from 0.5 to 2, two solids
/// apart, fused are one closed solid of volume 4π + π = 5π, a little under it for the
/// triangulation's inscribed polygons, its faces the wider's bottom, side and top, the top
/// cut by the narrower, and the narrower's side, cut, and top, by their names: the
/// narrower's bottom lies inside the wider.
#[test]
fn two_cylinders_fused_are_one_solid() {
    let mut graph = Graph::new(Unit::Millimetre);
    let wider = graph.add(Node::Cylinder(Cylinder::new(2.0, 0.0, 1.0))).unwrap();
    let narrower = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.5, 2.0))).unwrap();
    let union = graph.add(Node::Union(Union::new(vec![wider, narrower]))).unwrap();
    let apart = brep(&graph, union).unwrap();
    assert_eq!(apart.bodies().len(), 2);
    let fused = apart.fused().unwrap();
    assert_eq!(fused.bodies().len(), 1, "fused bodies");
    let mesh = mesh_at(solid(&fused, 0), MESH_TOLERANCE);
    assert_eq!(holes(&mesh), (0, 0), "the triangulation is open or turned over");
    let (found, exact) = (signed_volume(&mesh), 5.0 * PI);
    assert!(found > 0.0 && (found - exact).abs() < 0.01 * exact, "volume {found}, {exact}");
    let mut names = fused.face_names().to_vec();
    names.sort();
    let mut expected: Vec<String> =
        ["bottom", "side", "top"].map(|f| format!("cylinder{wider}:{f}")).to_vec();
    expected.extend(["side", "top"].map(|f| format!("cylinder{narrower}:{f}")));
    expected.sort();
    assert_eq!(names, expected, "fused names");
}

/// A cylinder of radius 2 from z = 0 to 1 and four bars through its side, a pattern's
/// copies of 2 × 0.5 from ρ = 1 to 3, z = 0.2 to 0.8, fused are one closed solid: the
/// cylinder's volume 4π and each bar's outside it, 0.6 ∫ (3 − √(4 − y²)) dy over
/// |y| < 0.25, which is 0.6 (1.5 − 2 (√(4 − 1/16) / 8 + 2 asin(1/8))), a little under it
/// for the triangulation; its faces named for the cylinder's and each copy's.
#[test]
fn a_hub_and_a_pattern_fused_are_one_solid() {
    let mut graph = Graph::new(Unit::Millimetre);
    let hub = graph.add(Node::Cylinder(Cylinder::new(2.0, 0.0, 1.0))).unwrap();
    let bar = vec![[1.0, -0.25], [3.0, -0.25], [3.0, 0.25], [1.0, 0.25]];
    let bar = graph.add(Node::Extrusion(Extrusion::new(bar, 0.2, 0.8))).unwrap();
    let bars = graph.add(Node::CircularPattern(CircularPattern::new(bar, 4))).unwrap();
    let union = graph.add(Node::Union(Union::new(vec![hub, bars]))).unwrap();
    let fused = brep(&graph, union).unwrap().fused().unwrap();
    assert_eq!(fused.bodies().len(), 1, "fused bodies");
    let mesh = mesh_at(solid(&fused, 0), MESH_TOLERANCE);
    assert_eq!(holes(&mesh), (0, 0), "the triangulation is open or turned over");
    let outside = 1.5 - 2.0 * ((4.0_f64 - 1.0 / 16.0).sqrt() / 8.0 + 2.0 * (0.125_f64).asin());
    let (found, exact) = (signed_volume(&mesh), 4.0 * PI + 4.0 * 0.6 * outside);
    assert!(found > 0.0 && (found - exact).abs() < 0.01 * exact, "fused volume {found}, {exact}");
    let names = fused.face_names();
    let ours = |name: &String| {
        name.starts_with(&format!("cylinder{hub}:"))
            || (name.starts_with("copy ") && name.contains(&format!("/extrusion{bar}:")))
    };
    assert!(names.iter().all(ours), "{names:?}");
    for j in 0..4 {
        let copy = format!("copy {j} of {bars}/extrusion{bar}:");
        assert!(names.iter().any(|name| name.starts_with(&copy)), "copy {j}: {names:?}");
    }
}

/// 51 prisms apart, 6 faces each, 306 in all, are refused before they are fused, by the
/// root, past 300.
#[test]
fn a_b_rep_past_its_faces_to_fuse_is_refused() {
    let mut graph = Graph::new(Unit::Millimetre);
    let cell = vec![[10.0, -0.1], [10.5, -0.1], [10.5, 0.1], [10.0, 0.1]];
    let cell = graph.add(Node::Extrusion(Extrusion::new(cell, 0.0, 1.0))).unwrap();
    let cells = graph.add(Node::CircularPattern(CircularPattern::new(cell, 51))).unwrap();
    let apart = brep(&graph, cells).unwrap();
    assert_eq!(apart.face_names().len(), 306);
    let refused = apart.fused().err();
    let limit = BrepError::TooManyToFuse { node: cells, limit: 300 };
    assert_eq!(refused, Some(limit), "fused past the limit");
}

/// A difference of two scrolls of a 100-gon, 102 faces each, is refused before either is
/// built, named, its shapes' faces past 200.
#[test]
fn a_difference_past_its_faces_is_refused() {
    let mut graph = Graph::new(Unit::Millimetre);
    let laws = || [Law::linear(46.0, 54.0), Law::linear(7.0, 12.0)];
    let outer = add_scroll(&mut graph, Profile::Polygon(gon(100, false)), laws(), PI);
    let inner = add_scroll(&mut graph, Profile::Polygon(gon(100, false)), laws(), PI);
    let cut = graph.add(Node::Difference(Difference::new(outer, inner))).unwrap();
    let refused = brep(&graph, cut).err();
    assert_eq!(refused, Some(BrepError::TooManyToCut { node: cut, limit: 200 }));
}

/// Three differences of two scrolls of a 33-gon, 70 faces each, are each within the limit
/// and past it together: refused before any is cut, by the third, the last counted.
#[test]
fn differences_past_the_faces_together_are_refused() {
    let mut graph = Graph::new(Unit::Millimetre);
    let laws = || [Law::linear(46.0, 54.0), Law::linear(7.0, 12.0)];
    let mut cuts = Vec::new();
    for _ in 0..3 {
        let outer = add_scroll(&mut graph, Profile::Polygon(gon(33, false)), laws(), PI);
        let inner = add_scroll(&mut graph, Profile::Polygon(gon(33, false)), laws(), PI);
        cuts.push(graph.add(Node::Difference(Difference::new(outer, inner))).unwrap());
    }
    let union = graph.add(Node::Union(Union::new(cuts.clone()))).unwrap();
    let refused = brep(&graph, union).err();
    assert_eq!(refused, Some(BrepError::TooManyToCut { node: cuts[2], limit: 200 }));
}

/// A cube of side 10 about the origin and a cylinder of radius 3 through it along z,
/// intersected, are one closed solid of volume π · 9 · 10, a little under it for the
/// triangulation's inscribed polygons, its faces the cylinder's side, cut, and the cube's
/// bottom and top, each cut, by their names: the cylinder lies within the cube's sides.
/// The volume's tolerance is the cylinder's of [`a_cylinder_is_its_radius_and_height`]; the
/// cube less the cylinder, 1000 − 90π, lies 154 % above.
#[test]
fn a_cube_and_a_cylinder_through_it_have_a_cylinder_in_common() {
    let mut graph = Graph::new(Unit::Millimetre);
    let square = vec![[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]];
    let cube = graph.add(Node::Extrusion(Extrusion::new(square, -5.0, 5.0))).unwrap();
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, -10.0, 10.0))).unwrap();
    let common = graph.add(Node::Intersection(Intersection::new(cube, cylinder))).unwrap();
    let brep = brep(&graph, common).unwrap();
    assert_eq!(brep.bodies().len(), 1);
    let mesh = mesh_at(solid(&brep, 0), MESH_TOLERANCE);
    assert_eq!(holes(&mesh), (0, 0), "the triangulation is open or turned over");
    let (found, exact) = (signed_volume(&mesh), PI * 9.0 * 10.0);
    assert!(found > 0.0 && (found - exact).abs() < 0.01 * exact, "volume {found}, {exact}");
    let mut names = brep.face_names().to_vec();
    names.sort();
    let mut expected = ["bottom", "top"].map(|f| format!("extrusion{cube}:{f}")).to_vec();
    expected.push(format!("cylinder{cylinder}:side"));
    expected.sort();
    assert_eq!(names, expected);
}

/// An intersection of two cylinders, 6 faces, and a difference of a prism of a 48-gon less
/// a cylinder, 53, are counted apart, each within its own limit, 52 and 200: together past
/// 52, they are made, two solids.
#[test]
fn intersections_and_differences_are_counted_apart() {
    let mut graph = Graph::new(Unit::Millimetre);
    let prism = graph.add(Node::Extrusion(Extrusion::new(gon(48, false), 0.0, 1.0))).unwrap();
    let hole = graph.add(Node::Cylinder(Cylinder::new(0.5, -1.0, 2.0))).unwrap();
    let cut = graph.add(Node::Difference(Difference::new(prism, hole))).unwrap();
    let low = graph.add(Node::Cylinder(Cylinder::new(0.5, 3.0, 5.0))).unwrap();
    let high = graph.add(Node::Cylinder(Cylinder::new(0.25, 4.0, 6.0))).unwrap();
    let common = graph.add(Node::Intersection(Intersection::new(low, high))).unwrap();
    let union = graph.add(Node::Union(Union::new(vec![cut, common]))).unwrap();
    let made = brep(&graph, union).unwrap_or_else(|e| panic!("refused: {e}"));
    assert_eq!(made.bodies().len(), 2);
}

/// Two cylinders one above the other have nothing in common: arris refuses them, and the
/// refusal names the intersection (ADR-0030).
#[test]
fn solids_apart_have_no_b_rep_in_common() {
    let mut graph = Graph::new(Unit::Millimetre);
    let low = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0))).unwrap();
    let high = graph.add(Node::Cylinder(Cylinder::new(1.0, 2.0, 3.0))).unwrap();
    let common = graph.add(Node::Intersection(Intersection::new(low, high))).unwrap();
    let refused = brep(&graph, common).err();
    assert!(
        matches!(refused, Some(BrepError::Kernel { node, .. }) if node == common),
        "{refused:?}"
    );
}

/// An intersection of two prisms of a 25-gon, 27 faces each, is refused before either is
/// built, named, its shapes' faces past 52; and so is a difference of a prism less such an
/// intersection, though within the 200 a difference alone may cut.
#[test]
fn an_intersection_past_its_faces_is_refused() {
    let mut graph = Graph::new(Unit::Millimetre);
    let prism = |graph: &mut Graph, z: f64| {
        graph.add(Node::Extrusion(Extrusion::new(gon(25, false), z, z + 1.0))).unwrap()
    };
    let (a, b) = (prism(&mut graph, 0.0), prism(&mut graph, 0.5));
    let common = graph.add(Node::Intersection(Intersection::new(a, b))).unwrap();
    let refused = brep(&graph, common).err();
    assert_eq!(refused, Some(BrepError::TooManyToCut { node: common, limit: 52 }));
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(0.5, 0.0, 1.5))).unwrap();
    let narrow = graph.add(Node::Intersection(Intersection::new(a, cylinder))).unwrap();
    let cut = graph.add(Node::Difference(Difference::new(b, narrow))).unwrap();
    let refused = brep(&graph, cut).err();
    assert_eq!(refused, Some(BrepError::TooManyToCut { node: cut, limit: 52 }));
}

/// Two intersections of a prism of a 15-gon, 17 faces, and a cylinder, 20 faces each, are
/// each within the limit and past it together: refused before any is made, by the third,
/// the last counted.
#[test]
fn intersections_past_the_faces_together_are_refused() {
    let mut graph = Graph::new(Unit::Millimetre);
    let mut commons = Vec::new();
    for k in 0..3 {
        let z = f64::from(k) * 3.0;
        let prism = Extrusion::new(gon(15, false), z, z + 1.0);
        let prism = graph.add(Node::Extrusion(prism)).unwrap();
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(0.5, z - 1.0, z + 2.0))).unwrap();
        commons.push(graph.add(Node::Intersection(Intersection::new(prism, cylinder))).unwrap());
    }
    let union = graph.add(Node::Union(Union::new(commons.clone()))).unwrap();
    let refused = brep(&graph, union).err();
    assert_eq!(refused, Some(BrepError::TooManyToCut { node: commons[2], limit: 52 }));
}

/// A cylinder of radius 1 from z = 0 to 2 turned a quarter about x and moved 5 along x is
/// one closed solid, its faces the cylinder's by their names; its vertices lie on the
/// circles (x − 5)² + z² = 1 at y = 0 and y = −2, its axis turned onto −y; and its
/// triangulation's volume is the unplaced cylinder's, 1.24 % under 2π at this radius
/// (2026-11-08), to rounding.
#[test]
fn a_transform_turns_and_moves_a_solid() {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0))).unwrap();
    let t = Transform::new(c).turned([1.0, 0.0, 0.0], PI / 2.0).moved([5.0, 0.0, 0.0]);
    let root = graph.add(Node::Transform(t)).unwrap();
    let made = brep(&graph, root).unwrap();
    assert_eq!(made.bodies().len(), 1);
    let names = ["bottom", "side", "top"].map(|f| format!("moved by {root}/cylinder{c}:{f}"));
    assert_eq!(made.face_names(), names);
    for [x, y, z] in vertices(&made) {
        assert!(((x - 5.0).hypot(z) - 1.0).abs() < 1e-12, "({x}, {y}, {z}) off the circles");
        assert!(y.abs() < 1e-12 || (y + 2.0).abs() < 1e-12, "({x}, {y}, {z}) off the ends");
    }
    let mesh = mesh_at(solid(&made, 0), MESH_TOLERANCE);
    assert_eq!(holes(&mesh), (0, 0), "the triangulation is open or turned over");
    let alone = brep(&graph, c).unwrap();
    let (found, unplaced) =
        (signed_volume(&mesh), signed_volume(&mesh_at(solid(&alone, 0), MESH_TOLERANCE)));
    assert!(found > 0.0 && (found - unplaced).abs() < 1e-9, "volume {found}, unplaced {unplaced}");
}

/// The same cylinder scaled by 2 is built at twice its lengths: radius 2 from z = 0 to 4,
/// of volume 16π, its faces named as the cylinder's.
#[test]
fn a_scale_builds_the_solid_larger() {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0))).unwrap();
    let root = graph.add(Node::Transform(Transform::new(c).scaled(2.0))).unwrap();
    let made = brep(&graph, root).unwrap();
    for [x, y, z] in vertices(&made) {
        assert!((x.hypot(y) - 2.0).abs() < 1e-12, "({x}, {y}, {z}) off radius 2");
        assert!(z.abs() < 1e-12 || (z - 4.0).abs() < 1e-12, "({x}, {y}, {z}) off the ends");
    }
    let mesh = mesh_at(solid(&made, 0), MESH_TOLERANCE);
    assert_eq!(holes(&mesh), (0, 0), "the triangulation is open or turned over");
    let (found, exact) = (signed_volume(&mesh), 16.0 * PI);
    assert!(found > 0.0 && (found - exact).abs() < 0.01 * exact, "volume {found}, {exact}");
}

/// The L from z = 0 to 1 mirrored in the plane x = 0 is one closed solid of volume 3, its
/// faces pointing out, every vertex the L's with x negated, each such reached.
#[test]
fn a_mirror_reflects_a_solid() {
    let mut graph = Graph::new(Unit::Millimetre);
    let e = graph.add(Node::Extrusion(Extrusion::new(ELL.to_vec(), 0.0, 1.0))).unwrap();
    let root = graph.add(Node::Transform(Transform::new(e).mirrored([1.0, 0.0, 0.0]))).unwrap();
    let made = brep(&graph, root).unwrap();
    let found = vertices(&made);
    for [x, y] in ELL {
        for z in [0.0, 1.0] {
            let want = [-x, y, z];
            let near = |p: &[f64; 3]| p.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-12);
            assert!(found.iter().any(near), "{want:?} not in {found:?}");
        }
    }
    let mesh = mesh_at(solid(&made, 0), MESH_TOLERANCE);
    assert_eq!(holes(&mesh), (0, 0), "the triangulation is open or turned over");
    let volume = signed_volume(&mesh);
    assert!((volume - 3.0).abs() < 1e-9, "volume {volume}");
}

/// A row of three cylinders of radius 1, 10 apart along x, is three solids, numbered c0 to
/// c2 in their order, each one's vertices on its own circles about x = 0, 10 and 20.
#[test]
fn a_row_is_its_copies_moved_apart() {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0))).unwrap();
    let row = LinearPattern::new(c, [10.0, 0.0, 0.0], 3.0);
    let root = graph.add(Node::LinearPattern(row)).unwrap();
    let made = brep(&graph, root).unwrap();
    assert_eq!(made.bodies().len(), 3);
    for k in 0..3_u32 {
        let names =
            ["bottom", "side", "top"].map(|f| format!("copy {k} of {root}/cylinder{c}:{f}"));
        let at = usize::try_from(3 * k).unwrap();
        assert_eq!(made.face_names()[at..at + 3], names[..], "copy {k}");
        let a = 10.0 * f64::from(k);
        for [x, y, z] in points(solid(&made, usize::try_from(k).unwrap())) {
            assert!(((x - a).hypot(y) - 1.0).abs() < 1e-12, "copy {k}: ({x}, {y}, {z})");
        }
    }
}

/// The primitives (`stampino_param::primitives`) as solids, each closed and of its volume:
/// a box of 8 × 6 × 4, 192, its six faces planes, so to rounding; a torus of radii 6 and 2,
/// 2π² · 6 · 4, and a frustum of radii 4 and 2 and height 6, 2π · 28, and a cone of radius 4
/// to its apex at 6, 32π, each within 1 %, its triangulation's inscribed polygons a little
/// under, a tube 1 % wider or a radius 1 % longer being 2 % over.
#[test]
fn primitives_are_solids_of_their_volumes() {
    let mut graph = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut graph, [8.0, 6.0, 4.0]).unwrap();
    let mesh = one_solid(&graph, b, (6, &sided(4, BOTTOM_TOP)));
    assert!((signed_volume(&mesh) - 192.0).abs() < 1e-9, "box {}", signed_volume(&mesh));
    let curved = [
        (torus(&mut graph, 6.0, 2.0).unwrap(), 4, 2.0 * PI * PI * 6.0 * 4.0),
        (cone(&mut graph, 4.0, 2.0, 6.0).unwrap(), 3, 2.0 * PI * 28.0),
        (cone(&mut graph, 4.0, 0.0, 6.0).unwrap(), 2, 32.0 * PI),
    ];
    for (root, faces, exact) in curved {
        let found = signed_volume(&one_solid(&graph, root, (faces, &edges(0..faces))));
        assert!(found > 0.0 && (found - exact).abs() < 0.01 * exact, "{root}: {found}, {exact}");
    }
}

/// One cylinder placed by two transforms is two solids, each named by its transform.
#[test]
fn two_transforms_of_one_shape_are_two_copies() {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0))).unwrap();
    let up = graph.add(Node::Transform(Transform::new(c).moved([0.0, 0.0, 5.0]))).unwrap();
    let down = graph.add(Node::Transform(Transform::new(c).moved([0.0, 0.0, -5.0]))).unwrap();
    let root = graph.add(Node::Union(Union::new(vec![up, down]))).unwrap();
    let made = brep(&graph, root).unwrap();
    assert_eq!(made.bodies().len(), 2);
    let names: BTreeSet<String> = made.face_names().iter().cloned().collect();
    let expected: BTreeSet<String> = [up, down]
        .iter()
        .flat_map(|t| ["bottom", "side", "top"].map(|f| format!("moved by {t}/cylinder{c}:{f}")))
        .collect();
    assert_eq!(names, expected);
}

#[test]
fn patterns_passing_the_limit_together_are_refused() {
    let (mut graph, root, _) = blade(0.7, Law::constant(1.0));
    let inner = graph.add(Node::CircularPattern(CircularPattern::new(root, 513))).unwrap();
    let outer = graph.add(Node::CircularPattern(CircularPattern::new(inner, 2))).unwrap();
    let refused = brep(&graph, outer).unwrap_err();
    assert_eq!(refused, BrepError::TooMany { node: inner, limit: 1024 });
}

/// A pattern's copies are taken one at a time, so that what the walk holds is bounded by
/// the graph, not by the copies: a pattern of 10⁸ copies, and 99 998 patterns of 1024
/// nested, within the 100 000 nodes a graph read holds, are refused within the gate's
/// 2 GB, each naming the pattern whose copy is the 1025th solid, the innermost. Listed at
/// once, the copies held 2.40 GB and 2.48 GB (2026-11-04).
#[test]
fn many_copies_are_refused_holding_little() {
    let mut graph = Graph::new(Unit::Millimetre);
    let triangle = vec![[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]];
    let prism = graph.add(Node::Extrusion(Extrusion::new(triangle, 0.0, 1.0))).unwrap();
    let wide = graph.add(Node::CircularPattern(CircularPattern::new(prism, 100_000_000))).unwrap();
    let refused = brep(&graph, wide).unwrap_err();
    assert_eq!(refused, BrepError::TooMany { node: wide, limit: 1024 });
    let innermost = graph.add(Node::CircularPattern(CircularPattern::new(prism, 1024))).unwrap();
    let mut deep = innermost;
    for _ in 1..99_998 {
        deep = graph.add(Node::CircularPattern(CircularPattern::new(deep, 1024))).unwrap();
    }
    let refused = brep(&graph, deep).unwrap_err();
    assert_eq!(refused, BrepError::TooMany { node: innermost, limit: 1024 });
}

/// A union's operand not built as a B-rep yet is refused by its own name, not the union's.
#[test]
fn an_unsupported_operand_is_refused_by_name() {
    let (mut graph, root, _) = blade(0.7, Law::constant(1.0));
    let difference = add_difference(&mut graph);
    let union = graph.add(Node::Union(Union::new(vec![root, difference]))).unwrap();
    let refused = brep(&graph, union).unwrap_err();
    assert_eq!(refused, BrepError::Unsupported { node: difference });
}

/// A row of blades as a template: the blade of [`pattern`] in `n` copies, 3 by default,
/// with a difference joined to them if `hub`, which is not built as a B-rep.
struct BladeRow {
    hub: bool,
}

impl Template for BladeRow {
    fn name(&self) -> &str {
        "blade_row"
    }

    fn parameters(&self) -> Vec<(String, f64)> {
        vec![("n".to_owned(), 3.0)]
    }

    fn unit(&self) -> Unit {
        Unit::Millimetre
    }

    fn build(&self, graph: &mut Graph, parameters: &[NodeId]) -> Result<NodeId, GraphError> {
        let &[n] = parameters else { return Err(GraphError::NoNodes) };
        let (blade, _) = add_blade(graph, 0.7, Law::linear(0.4, 1.2));
        let row = graph.add(Node::CircularPattern(CircularPattern::of(blade, Value::Scalar(n))))?;
        if !self.hub {
            return Ok(row);
        }
        let outer = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0)))?;
        let inner = graph.add(Node::Cylinder(Cylinder::new(0.5, 0.0, 2.0)))?;
        let other = graph.add(Node::Cylinder(Cylinder::new(0.4, 0.0, 2.0)))?;
        let inner = graph.add(Node::Union(Union::new(vec![inner, other])))?;
        let hub = graph.add(Node::Difference(Difference::new(outer, inner)))?;
        graph.add(Node::Union(Union::new(vec![hub, row])))
    }
}

/// A composite's subgraph root, and the first operand of the node it is, a pattern's or a
/// union's.
fn inside(graph: &Graph, composite: NodeId) -> (NodeId, NodeId) {
    let Node::Composite(c) = graph.get(composite).unwrap() else { panic!("not a composite") };
    let root = c.root().unwrap();
    let node = graph.get(root).unwrap();
    if let Node::CircularPattern(p) = node {
        return (root, p.operand());
    }
    let Node::Union(u) = node else { panic!("{node:?}") };
    (root, u.operands()[0])
}

/// The bits of a B-rep's vertices, solid by solid.
fn bits(brep: &Brep) -> Vec<Vec<[u64; 3]>> {
    solids(brep)
        .into_iter()
        .map(|s| points(s).iter().map(|p| p.map(f64::to_bits)).collect())
        .collect()
}

/// A composite is written as its subgraph's root: the same solids, bit for bit, and the
/// same faces' names after the composite's template and node, as the SDF's path has them,
/// its file named by its own graph hash.
#[test]
fn a_composite_is_its_root() {
    let mut graph = Graph::new(Unit::Millimetre);
    let composite = instantiate(&mut graph, &BladeRow { hub: false }, &[]).unwrap();
    let (root, _) = inside(&graph, composite);
    let whole = brep(&graph, composite).unwrap();
    let alone = brep(&graph, root).unwrap();
    assert_eq!(whole.bodies().len(), 3);
    assert_eq!(bits(&whole), bits(&alone), "the composite's solids are its root's");
    let Node::Composite(c) = graph.get(composite).unwrap() else { panic!("no composite") };
    let path = format!("{}{composite}/", c.template());
    let after: Vec<String> = alone.face_names().iter().map(|n| format!("{path}{n}")).collect();
    assert_eq!(whole.face_names(), after);
    let hash = stampino_param::graph_hash(&graph, composite).unwrap();
    let hash: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(whole.name(), hash);
}

/// A parameter given to a composite reaches its solids: five copies for n = 5.
#[test]
fn a_composite_s_parameters_reach_its_solids() {
    let mut graph = Graph::new(Unit::Millimetre);
    let composite = instantiate(&mut graph, &BladeRow { hub: false }, &[("n", 5.0)]).unwrap();
    let solids = brep(&graph, composite).unwrap().bodies().len();
    assert_eq!(solids, 5, "n = 5 gives {solids} solids");
}

/// A composite in a pattern of two is turned with it: six solids, the blade at 0, 2π/3, π,
/// 4π/3, 5π/3 and 7π/3. Its root alone, at angle 0, could not tell a composite turned from
/// one left unturned.
#[test]
fn a_composite_turns_with_its_pattern() {
    let mut graph = Graph::new(Unit::Millimetre);
    let composite = instantiate(&mut graph, &BladeRow { hub: false }, &[]).unwrap();
    let (_, blade) = inside(&graph, composite);
    let pair = graph.add(Node::CircularPattern(CircularPattern::new(composite, 2))).unwrap();
    let alone = brep(&graph, blade).unwrap();
    let base = points(solid(&alone, 0));
    let copies = brep(&graph, pair).unwrap();
    let mut angles: Vec<f64> = (0..2)
        .flat_map(|m| {
            (0..3).map(move |k| stampino::copy_angle(stampino::copy_angle(0.0, m, 2), k, 3))
        })
        .collect();
    angles.sort_by(f64::total_cmp);
    assert_eq!(copies.bodies().len(), angles.len());
    for (each, angle) in solids(&copies).into_iter().zip(&angles) {
        let off = turn_error(&base, &points(each), *angle);
        assert!(off < 1e-12, "the copy at {angle} is {off} from the blade turned so");
    }
}

/// A node inside a composite not built as a B-rep yet is refused by its own name, not the
/// composite's.
#[test]
fn a_composite_s_unsupported_node_is_refused_by_name() {
    let mut graph = Graph::new(Unit::Millimetre);
    let composite = instantiate(&mut graph, &BladeRow { hub: true }, &[]).unwrap();
    let (_, hub) = inside(&graph, composite);
    let refused = brep(&graph, composite).unwrap_err();
    assert_eq!(refused, BrepError::Unsupported { node: hub });
}

/// A regular `count`-gon of radius 1 about the origin, anticlockwise, or clockwise.
fn gon(count: u32, clockwise: bool) -> Vec<[f64; 2]> {
    let mut points: Vec<[f64; 2]> = (0..count)
        .map(|k| TAU * f64::from(k) / f64::from(count))
        .map(|a| [a.cos(), a.sin()])
        .collect();
    if clockwise {
        points.reverse();
    }
    points
}

/// The scroll of `profile` at z = 4, its centre's ρ by the law `centre` and its scale by
/// `scale`, turned from 0 to `to`, added to `graph`.
fn add_scroll(graph: &mut Graph, profile: Profile, [centre, scale]: [Law; 2], to: f64) -> NodeId {
    let laws = [centre, scale].map(|law| graph.add(Node::Law(law)).unwrap());
    let angles = [Value::Number(0.0), Value::Number(to)];
    graph.add(Node::Scroll(Scroll::new(profile, laws, 4.0, angles, 1.5))).unwrap()
}

/// One of M1's volute's scrolls (tests/acceptance.rs), added to `graph`: a 24-gon of radius
/// 1, its centre at ρ 46 to 54, scaled from `scale[0]` to `scale[1]`, at z = 4, turned from
/// 0 to 1.9π.
fn add_m1_scroll(graph: &mut Graph, [from, to]: [f64; 2], clockwise: bool) -> NodeId {
    let laws = [Law::linear(46.0, 54.0), Law::linear(from, to)];
    add_scroll(graph, Profile::Polygon(gon(24, clockwise)), laws, 1.9 * PI)
}

/// M1's outer scroll, scaled 7 to 12, its profile anticlockwise, and its passage, 4 to 9,
/// clockwise, are each a closed solid of 26 faces, the 24 sides and the two ends, of the
/// volume Pappus's theorem gives: the 24-gon's area A₀ = 12 sin(π/12) at ρc, scaled by s²,
/// turned 1.9π, so A₀ · 1.9π · ∫₀¹ s² ρc dt, the integral 4680 and 2260 exactly. Its
/// triangulation's inscribed polygons leave it a little under, and above zero only if its
/// faces point out, so that a profile left anticlockwise fails the first.
#[test]
fn m1_s_scrolls_are_closed_solids_of_their_volume() {
    for (scale, integral, clockwise) in [([7.0, 12.0], 4680.0, false), ([4.0, 9.0], 2260.0, true)] {
        let mut graph = Graph::new(Unit::Millimetre);
        let root = add_m1_scroll(&mut graph, scale, clockwise);
        let mesh = one_solid_at(&graph, root, (26, &sided(24, START_END)), SCROLL_MESH_TOLERANCE);
        let exact = 12.0 * (PI / 12.0).sin() * 1.9 * PI * integral;
        let found = signed_volume(&mesh);
        assert!(found > 0.0, "volume {found}: the solid is turned inside out");
        assert!((found - exact).abs() < 0.01 * exact, "volume {found}, exactly {exact}");
    }
}

/// The field of the scroll of the polygon `profile` at z = 4 turned from 0 to `range`, at a
/// point `p` within its turn: s times the profile's distance in the point's half-plane, at
/// the angle's fraction t of the way, as stampino's scroll has it within its turn, away from
/// its ends. A point a rounding before the start reads as at it.
fn scroll_field(p: [f64; 3], profile: &[[f64; 2]], [centre, scale]: [&Law; 2], range: f64) -> f64 {
    let alpha = p[1].atan2(p[0]).rem_euclid(TAU);
    let alpha = if alpha > 0.5 * (range + TAU) { alpha - TAU } else { alpha };
    let t = (alpha / range).clamp(0.0, 1.0);
    let at = |law: &Law| {
        let (a, b) = (law.knots()[0], law.knots()[law.knots().len() - 1]);
        stampino::law::value::<f64>(law, a + t * (b - a)).unwrap()
    };
    let (rho, s) = (at(centre), at(scale));
    s * stampino::sdf::polygon([(p[0].hypot(p[1]) - rho) / s, (p[2] - 4.0) / s], profile)
}

/// The largest |field| of a scroll of a polygon on the side faces of `brep`, each sampled
/// at 17 × 1025 parameters, between the points it was fitted through: the ends, planes, are
/// left out.
fn worst_on_sides(brep: &Brep, profile: &[[f64; 2]], laws: [&Law; 2], range: f64) -> f64 {
    let mut worst: f64 = 0.0;
    for (surface, _) in solid(brep, 0).faces() {
        let Surface::Nurbs(surface) = surface else { continue };
        for i in 0..=16 {
            for j in 0..=1024 {
                let p = surface.eval(f64::from(i) / 16.0, f64::from(j) / 1024.0).point;
                worst = worst.max(scroll_field([p.x, p.y, p.z], profile, laws, range).abs());
            }
        }
    }
    worst
}

/// M1's outer scroll's sides lie on its zero set between the points they were fitted
/// through, within 10⁻⁴ mm: the sides' error, measured 2026-10-28, is about 1.4 × 10⁻⁴ mm at
/// 65 points along the turn and 8.9 × 10⁻⁶ mm at 129, and the scroll is fitted at 123,
/// 1.07 × 10⁻⁵ mm (2026-10-29). The field is evaluated from the scroll's definition, not
/// from the points the sides were fitted through.
#[test]
fn a_scroll_s_sides_lie_on_its_zero_set() {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = add_m1_scroll(&mut graph, [7.0, 12.0], false);
    let brep = brep(&graph, root).unwrap();
    let laws = [Law::linear(46.0, 54.0), Law::linear(7.0, 12.0)];
    let worst = worst_on_sides(&brep, &gon(24, false), [&laws[0], &laws[1]], 1.9 * PI);
    assert!(worst < FIT_TOLERANCE, "a side lies {worst} from the zero set");
}

/// A scroll whose centre's law bends at t = 1/2, from ρ 46 up to 52 and back to 48, is cut
/// there: its sides lie on its zero set within 10⁻⁴ mm, which a side fitted across the bend
/// does not, checked first; then it is a closed solid of 24 × 2 sides and the two ends.
#[test]
fn a_scroll_is_cut_where_its_laws_bend() {
    let centre = Law::new(1, vec![0.0, 0.0, 0.5, 1.0, 1.0], vec![46.0, 52.0, 48.0], vec![1.0; 3]);
    let scale = Law::linear(7.0, 12.0);
    let mut graph = Graph::new(Unit::Millimetre);
    let laws = [centre.clone(), scale.clone()];
    let root = add_scroll(&mut graph, Profile::Polygon(gon(24, false)), laws, 1.9 * PI);
    let brep = brep(&graph, root).unwrap();
    let worst = worst_on_sides(&brep, &gon(24, false), [&centre, &scale], 1.9 * PI);
    assert!(worst < FIT_TOLERANCE, "a side lies {worst} from the zero set");
    one_solid_at(&graph, root, (50, &sided(24, START_END)), SCROLL_MESH_TOLERANCE);
}

/// A scroll's faces come in the order its sides, in the profile's order, then its start and
/// its end (ARCHITECTURE.md §6), each named as it lies: a square of side 2 at ρ 10, z 4,
/// turned from 0 to 1 rad, its side k's corners on the square's edge k at both angles, its
/// start the plane at angle 0, its end at 1.
#[test]
fn a_scroll_s_faces_are_sides_start_end_in_order() {
    let square = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let mut graph = Graph::new(Unit::Millimetre);
    let laws = [Law::constant(10.0), Law::constant(1.0)];
    let root = add_scroll(&mut graph, Profile::Polygon(square.to_vec()), laws, 1.0);
    let brep = brep(&graph, root).unwrap();
    let wanted: Vec<String> =
        (0..4).map(|k| format!("side {k}")).chain(["start".to_owned(), "end".to_owned()]).collect();
    assert_eq!(face_kinds(&brep), wanted, "the faces' names in order");
    for ((surface, _), name) in solid(&brep, 0).faces().iter().zip(&wanted) {
        let corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(u, v)| {
            let p = surface.eval(u, v).point;
            (p.x.hypot(p.y) - 10.0, p.z - 4.0, p.y.atan2(p.x))
        });
        for (x, y, angle) in corners {
            match name.as_str() {
                "start" => assert!(angle.abs() < 1e-12, "the start at {angle} rad"),
                "end" => assert!((angle - 1.0).abs() < 1e-12, "the end at {angle} rad"),
                side => {
                    let k: usize = side.trim_start_matches("side ").parse().unwrap();
                    let ([x0, y0], [x1, y1]) = (square[k], square[(k + 1) % 4]);
                    let off = ((x1 - x0) * (y - y0) - (y1 - y0) * (x - x0)).abs() / 2.0;
                    assert!(off < 1e-9, "face {name}'s corner lies {off} from edge {k}");
                    let near_end = (angle.abs() < 1e-9) || ((angle - 1.0).abs() < 1e-9);
                    assert!(near_end, "face {name}'s corner at {angle} rad");
                }
            }
        }
    }
}

/// A circle of radius 1 scaled by 2 at ρ 10, turned half a turn each way round, is a closed
/// solid of six faces, the circle's four quarters and the two ends, of volume
/// π · 2² · 10 · π by Pappus's theorem, a little under it for the triangulation's inscribed
/// polygons, and above zero only if its faces point out.
#[test]
fn a_curve_s_scroll_is_its_circle_turned() {
    for clockwise in [false, true] {
        let mut graph = Graph::new(Unit::Millimetre);
        let circle = add_circle(&mut graph, [0.0, 0.0], 1.0, clockwise);
        let laws = [Law::constant(10.0), Law::constant(2.0)];
        let root = add_scroll(&mut graph, Profile::Curve(circle), laws, PI);
        let mesh = one_solid(&graph, root, (6, &sided(4, START_END)));
        let (found, exact) = (signed_volume(&mesh), PI * 4.0 * 10.0 * PI);
        assert!(found > 0.0, "volume {found}: the solid is turned inside out");
        assert!((found - exact).abs() < 0.01 * exact, "volume {found}, exactly {exact}");
    }
}

/// A full turn whose ends meet, the circle of [`a_curve_s_scroll_is_its_circle_turned`]
/// turned 2π, is a closed solid of its four quarters, a face each, without ends, of volume
/// π · 2² · 10 · 2π; one
/// whose centre moves, M1's outer scroll's laws, ends elsewhere and is refused.
#[test]
fn a_full_turn_closes_on_itself_or_is_refused() {
    let mut graph = Graph::new(Unit::Millimetre);
    let circle = add_circle(&mut graph, [0.0, 0.0], 1.0, false);
    let laws = [Law::constant(10.0), Law::constant(2.0)];
    let root = add_scroll(&mut graph, Profile::Curve(circle), laws, TAU);
    let mesh = one_solid(&graph, root, (4, &sided(4, &[])));
    let (found, exact) = (signed_volume(&mesh), PI * 4.0 * 10.0 * TAU);
    assert!(found > 0.0 && (found - exact).abs() < 0.01 * exact, "volume {found}, {exact}");
    let laws = [Law::linear(46.0, 54.0), Law::linear(7.0, 12.0)];
    let root = add_scroll(&mut graph, Profile::Polygon(gon(24, false)), laws, TAU);
    let refused = brep(&graph, root).err();
    assert_eq!(refused, Some(BrepError::Profile { node: root, problem: ProfileProblem::Seam }));
}

/// A cubic loop of one knot span, turned half a turn about ρ 10, is a closed solid of three
/// faces: its one side, on one closed edge at each end, and the two ends; above zero only if
/// its faces point out, each way round.
#[test]
fn a_curve_of_one_span_is_one_side() {
    for points in [
        [[0.0, 0.0], [3.0, 0.0], [0.0, 3.0], [0.0, 0.0]],
        [[0.0, 0.0], [0.0, 3.0], [3.0, 0.0], [0.0, 0.0]],
    ] {
        let mut graph = Graph::new(Unit::Millimetre);
        let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
        let curve = Curve::new(3, knots, points.to_vec(), vec![1.0; 4]);
        let curve = graph.add(Node::Curve(curve)).unwrap();
        let laws = [Law::constant(10.0), Law::constant(1.0)];
        let root = add_scroll(&mut graph, Profile::Curve(curve), laws, PI);
        let mesh = one_solid(&graph, root, (3, &sided(1, START_END)));
        assert!(signed_volume(&mesh) > 0.0, "the solid is turned inside out");
    }
}

/// The law (1 − t)²a + 2t(1 − t)b + t²c of `[a, b, c]`.
fn quadratic([a, b, c]: [f64; 3]) -> Law {
    Law::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], vec![a, b, c], vec![1.0; 3])
}

/// A scroll reaching the z axis only between the points its faces are fitted through is
/// refused. Turned π/32, its points along are at t = 0, 1/4, 1/2, 3/4 and 1, five, the
/// fewest; 64(t − 3/8)² + 1/2, the quadratic law of 9.5, −14.5 and 25.5, is at least 3/2 at
/// all five and 1/2 at 3/8. As the centre's ρ of a 24-gon of radius 1 scaled by 1, its
/// vertex at u = −1 reaching ρ − 1/2 at 3/8, it is refused as reaching the axis. (A scale
/// falling below zero so is refused by the graph, a control value not above zero; ADR-0012,
/// amended 2026-11-10.) A centre's ρ of
/// 64(t − 3/10)² + 1 brings it to the axis at 3/10, and is refused, not shown more than
/// 10⁻⁷ mm off it; so is one 5 × 10⁻⁸ mm off it, which a margin of zero would show clear;
/// 10⁻⁶ mm off it is built.
#[test]
fn a_scroll_reaching_the_axis_between_its_points_is_refused() {
    let mut graph = Graph::new(Unit::Millimetre);
    let mut built = |centre: Law, scale: Law| {
        let root =
            add_scroll(&mut graph, Profile::Polygon(gon(24, false)), [centre, scale], PI / 32.0);
        (root, brep(&graph, root).err())
    };
    let profile = |node, problem| Some(BrepError::Profile { node, problem });
    let (node, error) = built(quadratic([9.5, -14.5, 25.5]), Law::constant(1.0));
    assert_eq!(error, profile(node, ProfileProblem::Touch));
    let touching = |off: f64| quadratic([6.76 + off, -12.44 + off, 32.36 + off]);
    for off in [0.0, 5e-8] {
        let (node, error) = built(touching(off), Law::constant(1.0));
        assert_eq!(error, profile(node, ProfileProblem::Touch), "{off} mm off");
    }
    let (_, error) = built(touching(1e-6), Law::constant(1.0));
    assert_eq!(error, None);
}

/// A curve's scroll is checked at the curve's least u, not its control points': the
/// quadratic closed curve through (1, 0), its controls (1, 1), (−1, 0) and (1, −1), reaches
/// u = −1/2 only, at the middle of the span its control at −1 shapes. About ρ 10 scaled by
/// 15 its nearest is 2.5 from the axis, built, where its controls would have it 5 past;
/// scaled by 25 it reaches 2.5 past, refused.
#[test]
fn a_curve_s_scroll_is_checked_at_the_curve() {
    let mut graph = Graph::new(Unit::Millimetre);
    let points = vec![[1.0, 0.0], [1.0, 1.0], [-1.0, 0.0], [1.0, -1.0], [1.0, 0.0]];
    let knots = vec![0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0, 3.0];
    let curve = graph.add(Node::Curve(Curve::new(2, knots, points, vec![1.0; 5]))).unwrap();
    let mut built = |scale: f64| {
        let laws = [Law::constant(10.0), Law::constant(scale)];
        let root = add_scroll(&mut graph, Profile::Curve(curve), laws, PI);
        (root, brep(&graph, root).err())
    };
    assert_eq!(built(15.0).1, None);
    let (node, error) = built(25.0);
    assert_eq!(error, Some(BrepError::Profile { node, problem: ProfileProblem::Touch }));
}

/// A scroll no B-rep is built from is refused, named, with what it does: one reaching past
/// the z axis, a circle of radius 2 about ρ 1; one whose scale falls from 1 to 5 × 10⁻⁸,
/// above zero, as the graph asks (ADR-0012, amended 2026-11-10), but not above the margin of
/// 10⁻⁷ mm; and one whose curve crosses itself, a figure of eight, naming the curve.
#[test]
fn a_scroll_with_no_b_rep_is_refused_by_name() {
    let mut graph = Graph::new(Unit::Millimetre);
    let mut refused = |profile: Vec<[f64; 2]>, laws: [Law; 2]| {
        let root = add_scroll(&mut graph, Profile::Polygon(profile), laws, PI);
        (root, brep(&graph, root).err())
    };
    let profile = |node, problem| Some(BrepError::Profile { node, problem });
    let (node, error) = refused(gon(24, false), [Law::constant(1.0), Law::constant(2.0)]);
    assert_eq!(error, profile(node, ProfileProblem::Touch));
    let (node, error) = refused(gon(24, false), [Law::constant(10.0), Law::linear(1.0, 5e-8)]);
    assert_eq!(error, profile(node, ProfileProblem::Scale));
    let curve = graph.add(Node::Curve(figure_of_eight())).unwrap();
    let laws = [Law::constant(10.0), Law::constant(1.0)];
    let root = add_scroll(&mut graph, Profile::Curve(curve), laws, PI);
    let error = brep(&graph, root).err();
    assert_eq!(error, Some(BrepError::Eval(EvalError::Crossing { node: curve })));
}

/// Faces past 2¹⁶ are refused before anything is built, naming the shape whose faces pass
/// it: a revolution of a 65 537-gon, a face for each edge, and 1024 copies of a 63-gon's
/// extrusion, 65 each.
#[test]
fn faces_past_the_limit_are_refused_before_anything_is_built() {
    let mut graph = Graph::new(Unit::Millimetre);
    let ring = gon(65_537, true).into_iter().map(|[x, y]| [3.0 + x, y]).collect();
    let ring = graph.add(Node::Revolution(Revolution::new(ring))).unwrap();
    let started = std::time::Instant::now();
    let refused = brep(&graph, ring).err();
    assert_eq!(refused, Some(BrepError::TooManyFaces { node: ring, limit: 1 << 16 }));
    let prism = graph.add(Node::Extrusion(Extrusion::new(gon(63, false), 0.0, 1.0))).unwrap();
    let copies = graph.add(Node::CircularPattern(CircularPattern::new(prism, 1024))).unwrap();
    let refused = brep(&graph, copies).err();
    assert_eq!(refused, Some(BrepError::TooManyFaces { node: prism, limit: 1 << 16 }));
    assert!(started.elapsed().as_secs_f64() < 1.0, "refused after {:?}", started.elapsed());
}

/// A scroll whose sides are fitted through 2²⁰ points, the most a B-rep is, is built in
/// time, 0.58 s measured alone (2026-10-29): a 4096-gon turned 126.5π/64, 128 points along
/// each of its 4096 sides of two across. One more side passes the limit and is refused,
/// named, before anything is built.
#[test]
fn a_scroll_at_the_limit_of_points_is_built_in_time() {
    let laws = || [Law::linear(46.0, 54.0), Law::linear(7.0, 12.0)];
    let range = 126.5 * PI / 64.0;
    let mut graph = Graph::new(Unit::Millimetre);
    let root = add_scroll(&mut graph, Profile::Polygon(gon(4096, false)), laws(), range);
    let started = std::time::Instant::now();
    let built = brep(&graph, root);
    let took = started.elapsed();
    assert!(built.is_ok(), "refused: {:?}", built.err());
    assert!(took.as_secs_f64() < 3.0, "built in {took:?}");
    let root = add_scroll(&mut graph, Profile::Polygon(gon(4097, false)), laws(), range);
    let refused = brep(&graph, root).err();
    assert_eq!(refused, Some(BrepError::TooManyPoints { node: root, limit: 1 << 20 }));
}

/// Shapes whose faces are exact, and a curve's, each a solid that arris's full check passes,
/// which checks each use's pcurve against its edge between their ends, not only at them, as
/// the fast check every write runs does (ADR-0030): an L extruded, a cylinder, a ring, M1's
/// hub, a circle extruded, and a cubic loop extruded, each in 0.1 s at most in the dev
/// profile; a torus took 5.4 s, a blade and a scroll minutes, past the gate's time, and are
/// checked by hand (ADR-0030).
#[test]
fn exact_shapes_pass_arris_s_full_check() {
    let mut graph = Graph::new(Unit::Millimetre);
    let mut add = |node| graph.add(node).unwrap();
    let ell = add(Node::Extrusion(Extrusion::new(ELL.to_vec(), 0.0, 1.0)));
    let cylinder = add(Node::Cylinder(Cylinder::new(1.6, -1.0, 4.0)));
    let ring = add(Node::Revolution(Revolution::new(vec![
        [2.0, 0.0],
        [3.0, 0.0],
        [3.0, 1.0],
        [2.0, 1.0],
    ])));
    let hub = vec![[0.0, -3.0], [40.0, -3.0], [40.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
    let hub = add(Node::Revolution(Revolution::new(hub)));
    let shapes = [ell, cylinder, ring, hub];
    let disc = add_circle(&mut graph, [0.0, 0.0], 1.6, false);
    let disc = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(disc), 0.0, 1.0))).unwrap();
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let points = vec![[0.0, 0.0], [3.0, 0.0], [0.0, 3.0], [0.0, 0.0]];
    let loop_ = graph.add(Node::Curve(Curve::new(3, knots, points, vec![1.0; 4]))).unwrap();
    let cubic = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(loop_), 0.0, 1.0))).unwrap();
    for root in shapes.into_iter().chain([disc, cubic]) {
        let brep = brep(&graph, root).unwrap();
        let report = check(brep.model(), brep.bodies()[0], Level::Full);
        assert!(report.is_ok(), "node {root}: the full check finds {report}");
    }
}

/// Each use of an edge is drawn on its face where the edge runs: at 17 points of each edge,
/// its face's surface at the pcurve's point is within 10⁻⁹ mm of the edge's curve, on a
/// blade's patches, a circle's extrusion and a torus, whose pcurves are lines along their
/// surfaces' sides or curves projected on planes, and M1's outer scroll, whose ends' edges
/// are fitted through points of their planes, within 10⁻⁶.
#[test]
fn each_pcurve_lies_where_its_edge_runs() {
    let (mut graph, blade, _) = blade(0.7, Law::linear(0.4, 1.2));
    let disc = add_circle(&mut graph, [0.0, 0.0], 1.6, false);
    let disc = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(disc), 0.0, 1.0))).unwrap();
    let off = add_circle(&mut graph, [3.0, 0.0], 1.0, false);
    let torus = graph.add(Node::Revolution(Revolution::of(Profile::Curve(off)))).unwrap();
    let scroll = add_m1_scroll(&mut graph, [7.0, 12.0], false);
    for (root, tolerance) in [(blade, 1e-9), (disc, 1e-9), (torus, 1e-9), (scroll, 1e-6)] {
        let brep = brep(&graph, root).unwrap();
        let m = brep.model();
        let mut worst: f64 = 0.0;
        for handle in m.faces(brep.bodies()[0]).unwrap() {
            let face = m.face(handle.id).unwrap();
            let surface = m.surface(face.surface()).unwrap();
            for coedge in face.loops().iter().flat_map(|l| l.coedges()) {
                let (curve, range) = m.edge(coedge.edge()).unwrap().curve().unwrap();
                let (curve, pcurve) = (m.curve(curve).unwrap(), m.curve2(coedge.pcurve()).unwrap());
                for s in 0..=16 {
                    let t = range.lo() + f64::from(s) / 16.0 * (range.hi() - range.lo());
                    let uv = pcurve.point(t);
                    worst = worst.max((surface.point(uv.x, uv.y) - curve.point(t)).norm());
                }
            }
        }
        assert!(worst < tolerance, "node {root}: a pcurve is {worst} from its edge");
    }
}

/// A cube under transforms enough that its path passes `MAX_PATH` bytes is refused before
/// any face is named, one transform fewer written (ADR-0043): the path, `moved by #<id>/`
/// a transform, counted apart.
#[test]
fn a_path_past_the_most_bytes_names_no_face() {
    let chained = |transforms: usize| {
        let mut graph = Graph::new(Unit::Millimetre);
        let mut x = cuboid(&mut graph, [1.0, 1.0, 1.0]).unwrap();
        let mut bytes = 0;
        for _ in 0..transforms {
            x = graph.add(Node::Transform(Transform::new(x).moved([0.0, 0.0, 0.0]))).unwrap();
            bytes += format!("moved by {x}/").len();
        }
        (graph, x, bytes)
    };
    let mut n = 1;
    while chained(n + 1).2 <= stampino::MAX_PATH {
        n += 1;
    }
    let (graph, root, _) = chained(n);
    assert_eq!(brep(&graph, root).unwrap().face_names().len(), 6);
    let (graph, root, bytes) = chained(n + 1);
    assert!(bytes > stampino::MAX_PATH, "{bytes} bytes");
    let refused = brep(&graph, root);
    assert!(matches!(refused, Err(BrepError::Eval(EvalError::PathTooLong { .. }))), "{refused:?}");
}

/// A quarter circle of radius `r` about z at height 0, from (r, 0, 0) to (0, r, 0), one
/// rational span.
fn quarter_arc(r: f64) -> Curve3d {
    let w = std::f64::consts::FRAC_1_SQRT_2;
    Curve3d::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        vec![[r, 0.0, 0.0], [r, r, 0.0], [0.0, r, 0.0]],
        vec![1.0, w, 1.0],
    )
}

/// The full circle of radius `r` about z at height 0, four rational quarters, closed.
fn full_arc(r: f64) -> Curve3d {
    let w = std::f64::consts::FRAC_1_SQRT_2;
    Curve3d::new(
        2,
        vec![0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0],
        vec![
            [r, 0.0, 0.0],
            [r, r, 0.0],
            [0.0, r, 0.0],
            [-r, r, 0.0],
            [-r, 0.0, 0.0],
            [-r, -r, 0.0],
            [0.0, -r, 0.0],
            [r, -r, 0.0],
            [r, 0.0, 0.0],
        ],
        vec![1.0, w, 1.0, w, 1.0, w, 1.0, w, 1.0],
    )
}

/// The sweep of `profile` along `path`, scaled and twisted by `laws` where given, added to
/// `graph`.
fn add_sweep(graph: &mut Graph, profile: Profile, path: Curve3d, laws: [Option<Law>; 2]) -> NodeId {
    let path = graph.add(Node::Curve3d(path)).unwrap();
    let [scale, twist] = laws.map(|law| law.map(|l| graph.add(Node::Law(l)).unwrap()));
    let mut sweep = Sweep::new(profile, path, 2.0);
    if let Some(law) = scale {
        sweep = sweep.scaled(law);
    }
    if let Some(law) = twist {
        sweep = sweep.twisted(law);
    }
    graph.add(Node::Sweep(sweep)).unwrap()
}

/// The largest |field| on the side faces of `brep` of a sweep along a circle of radius 10
/// about z, by `field`, each side sampled at 17 × 257 parameters, between the points it was
/// fitted through: the ends, planes, are left out.
fn worst_on_sweep_sides(brep: &Brep, field: &dyn Fn([f64; 3]) -> f64) -> f64 {
    let mut worst: f64 = 0.0;
    for (surface, _) in solid(brep, 0).faces() {
        let Surface::Nurbs(surface) = surface else { continue };
        for i in 0..=16 {
            for j in 0..=256 {
                let p = surface.eval(f64::from(i) / 16.0, f64::from(j) / 256.0).point;
                worst = worst.max(field([p.x, p.y, p.z]).abs());
            }
        }
    }
    worst
}

/// A square of side 2 cm along a straight `Curve3d` from z = 0.3 cm to 4.3 cm, in a graph in
/// centimetres, is a closed solid in millimetres of six faces, its sides in the profile's
/// order, then its start and its end (ARCHITECTURE.md §6), of volume 20 · 20 · 40 mm³, which
/// arris's full check passes; its start the plane z = 3 mm, its end z = 43 mm.
#[test]
fn a_straight_sweep_is_its_prism() {
    let square = vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let mut graph = Graph::new(Unit::Centimetre);
    let line = Curve3d::polyline(vec![[0.0, 0.0, 0.3], [0.0, 0.0, 4.3]]);
    let root = add_sweep(&mut graph, Profile::Polygon(square), line, [None, None]);
    let built = brep(&graph, root).unwrap();
    let wanted: Vec<String> =
        (0..4).map(|k| format!("side {k}")).chain(["start".to_owned(), "end".to_owned()]).collect();
    assert_eq!(face_kinds(&built), wanted, "the faces' names in order");
    let report = check(built.model(), built.bodies()[0], Level::Full);
    assert!(report.is_ok(), "the full check finds {report}");
    for ((surface, _), name) in solid(&built, 0).faces().iter().zip(&wanted) {
        let z = surface.eval(0.5, 0.5).point.z;
        match name.as_str() {
            "start" => assert!((z - 3.0).abs() < 1e-9, "the start at z = {z}"),
            "end" => assert!((z - 43.0).abs() < 1e-9, "the end at z = {z}"),
            _ => {}
        }
    }
    let mesh = one_solid(&graph, root, (6, &sided(4, START_END)));
    let found = signed_volume(&mesh);
    assert!((found - 16_000.0).abs() < 1e-6, "volume {found}, exactly 16 000");
}

/// A square of side 2 along a straight path from z = 0.3 to 4.3, twisted a full turn and
/// scaled from 1 up to 1.5 at half way and down to 1.2, a law bending there: its sides lie on
/// its zero set within 10⁻⁴ mm, the field worked out from the line's frame, u = x and v = y,
/// the axis least along the tangent z being x; at height z, t = (z − 0.3)/4, the point turned
/// back by the twist and scaled down, against the square. The twist alone sets its points
/// along, the tangent not turning, and the law's knot cuts it in two pieces: eight faces and
/// the two ends.
#[test]
fn a_twisted_straight_sweep_s_sides_lie_on_its_zero_set() {
    let square = vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let mut graph = Graph::new(Unit::Millimetre);
    let line = Curve3d::polyline(vec![[0.0, 0.0, 0.3], [0.0, 0.0, 4.3]]);
    let scale = Law::new(1, vec![0.0, 0.0, 0.5, 1.0, 1.0], vec![1.0, 1.5, 1.2], vec![1.0; 3]);
    let laws = [Some(scale), Some(Law::linear(0.0, TAU))];
    let root = add_sweep(&mut graph, Profile::Polygon(square.clone()), line, laws);
    let field = |[x, y, z]: [f64; 3]| {
        let t = ((z - 0.3) / 4.0).clamp(0.0, 1.0);
        let s = if t < 0.5 { 1.0 + t } else { 1.5 - 0.6 * (t - 0.5) };
        let (sin, cos) = (TAU * t).sin_cos();
        let (a, b) = (cos * x + sin * y, -sin * x + cos * y);
        s * stampino::sdf::polygon([a / s, b / s], &square)
    };
    let worst = worst_on_sweep_sides(&brep(&graph, root).unwrap(), &field);
    assert!(worst < FIT_TOLERANCE, "a side lies {worst} from the zero set");
    one_solid(&graph, root, (10, &sided(4, START_END)));
}

/// A circle of radius 2 along the quarter circle of radius 10 about z, as a `Curve3d` and as
/// an `OnMap` on the cylinder ρ = 10, is a closed solid of six faces, the circle's four
/// quarters and the two ends, of volume 2² π · 10 π/2 by Pappus's theorem, a little under it
/// for the triangulation's inscribed polygons, and above zero only if its faces point out;
/// its sides lie on the torus, (ρ − 10)² + z² = 2², within 10⁻⁴ mm.
#[test]
fn a_sweep_along_a_quarter_circle_is_a_quarter_torus() {
    let mut graph = Graph::new(Unit::Millimetre);
    let circle = add_circle(&mut graph, [0.0, 0.0], 2.0, false);
    let arc = add_sweep(&mut graph, Profile::Curve(circle), quarter_arc(10.0), [None, None]);
    let meridian = graph.add(Node::Curve(Curve::polyline(vec![[10.0, -5.0], [10.0, 5.0]])));
    let map = graph.add(Node::MeridionalMap(MeridionalMap::new(meridian.unwrap()))).unwrap();
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.5, 0.0], [0.5, PI / 2.0]])));
    let on_map = graph.add(Node::OnMap(OnMap::new(map, line.unwrap()))).unwrap();
    let mapped = graph.add(Node::Sweep(Sweep::new(Profile::Curve(circle), on_map, 2.0))).unwrap();
    let torus = |[x, y, z]: [f64; 3]| (x.hypot(y) - 10.0).hypot(z) - 2.0;
    for root in [arc, mapped] {
        let mesh = one_solid(&graph, root, (6, &sided(4, START_END)));
        let (found, exact) = (signed_volume(&mesh), 4.0 * PI * 10.0 * PI / 2.0);
        assert!(found > 0.0, "node {root}: volume {found}: the solid is turned inside out");
        assert!((found - exact).abs() < 0.01 * exact, "node {root}: volume {found}, {exact}");
        let worst = worst_on_sweep_sides(&brep(&graph, root).unwrap(), &torus);
        assert!(worst < FIT_TOLERANCE, "node {root}: a side lies {worst} from the torus");
    }
}

/// A circle of radius 2 along the closed circle of radius 10 is a closed solid of its four
/// quarters along each of the path's four spans, 16 faces, without ends, of volume
/// 2² π · 2π · 10, its sides on the torus within 10⁻⁴ mm.
#[test]
fn a_sweep_along_a_closed_circle_is_a_torus_without_ends() {
    let mut graph = Graph::new(Unit::Millimetre);
    let circle = add_circle(&mut graph, [0.0, 0.0], 2.0, false);
    let root = add_sweep(&mut graph, Profile::Curve(circle), full_arc(10.0), [None, None]);
    let mesh = one_solid(&graph, root, (16, &sided(4, &[])));
    let (found, exact) = (signed_volume(&mesh), 4.0 * PI * TAU * 10.0);
    assert!(found > 0.0 && (found - exact).abs() < 0.01 * exact, "volume {found}, {exact}");
    let torus = |[x, y, z]: [f64; 3]| (x.hypot(y) - 10.0).hypot(z) - 2.0;
    let worst = worst_on_sweep_sides(&brep(&graph, root).unwrap(), &torus);
    assert!(worst < FIT_TOLERANCE, "a side lies {worst} from the torus");
}

/// A square of side 2 along the quarter circle of radius 10, scaled from 1 to 1.5 and
/// turned a quarter turn along the way: its sides lie on its zero set within 10⁻⁴ mm, the
/// field worked out from the arc's own frame, u = e_ρ and v = −e_z there, the axis least
/// along the first tangent (0, 1, 0) being x; at a point of angle θ, t the arc's parameter
/// there, the angle of ((1 − t)² + √2 t(1 − t), √2 t(1 − t) + t²) found by halving, its
/// offset from the arc read in the twisted frame and scaled down, against the square.
#[test]
fn a_scaled_twisted_sweep_s_sides_lie_on_its_zero_set() {
    let square = vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let mut graph = Graph::new(Unit::Millimetre);
    let laws = [Some(Law::linear(1.0, 1.5)), Some(Law::linear(0.0, PI / 2.0))];
    let root = add_sweep(&mut graph, Profile::Polygon(square.clone()), quarter_arc(10.0), laws);
    let angle_at = |t: f64| {
        let middle = std::f64::consts::SQRT_2 * t * (1.0 - t);
        (middle + t * t).atan2((1.0 - t) * (1.0 - t) + middle)
    };
    let field = |[x, y, z]: [f64; 3]| {
        let theta = y.atan2(x).clamp(0.0, PI / 2.0);
        let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
        for _ in 0..64 {
            let mid = 0.5 * (lo + hi);
            if angle_at(mid) < theta { lo = mid } else { hi = mid }
        }
        let t = 0.5 * (lo + hi);
        let (s, (sin, cos)) = (1.0 + 0.5 * t, (PI / 2.0 * t).sin_cos());
        let (r, down) = (x.hypot(y) - 10.0, -z);
        let (a, b) = (cos * r + sin * down, -sin * r + cos * down);
        s * stampino::sdf::polygon([a / s, b / s], &square)
    };
    let built = brep(&graph, root).unwrap();
    let worst = worst_on_sweep_sides(&built, &field);
    assert!(worst < FIT_TOLERANCE, "a side lies {worst} from the zero set");
    one_solid(&graph, root, (6, &sided(4, START_END)));
}

/// A square of half-side 100 around the closed circle of radius 300, twisted a turn and
/// 5 × 10⁻¹⁰ rad, within the graph's `SEAM_ANGLE`, which moves its corners about 7 × 10⁻⁸ mm
/// at the seam, past the 10⁻⁹ that makes two points one: it is closed there all the same, a
/// solid of its four sides along each of the path's four spans.
#[test]
fn a_closed_sweep_within_its_seam_angle_closes() {
    let square = vec![[-100.0, -100.0], [100.0, -100.0], [100.0, 100.0], [-100.0, 100.0]];
    let mut graph = Graph::new(Unit::Millimetre);
    let twist = Law::linear(0.0, TAU + 5e-10);
    let root =
        add_sweep(&mut graph, Profile::Polygon(square), full_arc(300.0), [None, Some(twist)]);
    one_solid_at(&graph, root, (16, &sided(4, &[])), 1.0);
}

/// A closed C1 cubic whose control polygon follows a trefoil at 12 points, three times
/// (x = sin t + 2 sin 2t, y = cos t − 2 cos 2t, z = −sin 3t), its first and last legs alike:
/// 12 spans.
fn trefoil_path() -> Curve3d {
    let n = 12;
    let c: Vec<[f64; 3]> = (0..n)
        .map(|k| {
            let t = TAU * f64::from(k) / f64::from(n);
            [t.sin() + 2.0 * (2.0 * t).sin(), t.cos() - 2.0 * (2.0 * t).cos(), -(3.0 * t).sin()]
                .map(|v| 3.0 * v)
        })
        .collect();
    let e = [0, 1, 2].map(|i| 0.25 * (c[1][i] - c[c.len() - 1][i]));
    let mut points = vec![c[0], [0, 1, 2].map(|i| c[0][i] + e[i])];
    points.extend_from_slice(&c[1..]);
    points.push([0, 1, 2].map(|i| c[0][i] - e[i]));
    points.push(c[0]);
    let spans = points.len() - 3;
    let mut knots = vec![0.0; 4];
    knots.extend((1..spans).map(|i| f64::from(u32::try_from(i).unwrap()) / 12.0));
    knots.extend([1.0; 4]);
    let count = points.len();
    Curve3d::new(3, knots, points, vec![1.0; count])
}

/// A rectangle of half-sides 1 and 0.2 along the closed trefoil, whose frame meets itself
/// only once its holonomy is undone, is a closed solid of its four sides along each of the
/// path's 12 spans, 48 faces, without ends, of volume the rectangle's area 0.8 times the
/// path's length (its centroid on the path, its plane normal to it: Pappus's theorem along
/// a curve), the length by Simpson's rule on the tangent's length at 4097 points.
#[test]
fn a_sweep_along_a_closed_trefoil_is_closed() {
    let rectangle = vec![[-1.0, -0.2], [1.0, -0.2], [1.0, 0.2], [-1.0, 0.2]];
    let mut graph = Graph::new(Unit::Millimetre);
    let path = trefoil_path();
    let root = add_sweep(&mut graph, Profile::Polygon(rectangle), path.clone(), [None, None]);
    let mesh = one_solid(&graph, root, (48, &sided(4, &[])));
    let speed = |u: f64| {
        let side =
            if u < 1.0 { stampino::curve::Side::After } else { stampino::curve::Side::Before };
        let [a, b, c]: [f64; 3] = stampino::curve::tangent_3d(&path, u, side).unwrap();
        a.hypot(b).hypot(c)
    };
    let n = 4096;
    let length: f64 = (0..=n)
        .map(|k| {
            let weight = if k == 0 || k == n {
                1.0
            } else if k % 2 == 1 {
                4.0
            } else {
                2.0
            };
            weight * speed(f64::from(k) / f64::from(n))
        })
        .sum::<f64>()
        / (3.0 * f64::from(n));
    let (found, exact) = (signed_volume(&mesh), 0.8 * length);
    assert!(found > 0.0 && (found - exact).abs() < 0.01 * exact, "volume {found}, {exact}");
}

/// The loft of `sections`, each a fraction and a profile, along `path`, added to `graph`.
fn add_loft(graph: &mut Graph, path: Curve3d, sections: Vec<(f64, Profile)>) -> NodeId {
    let path = graph.add(Node::Curve3d(path)).unwrap();
    let sections = sections.into_iter().map(|(at, profile)| Section::new(at, profile)).collect();
    graph.add(Node::Loft(Loft::new(path, sections, 4.0))).unwrap()
}

/// The square of half-side `s` about the origin, anticlockwise, or clockwise if `clockwise`.
fn square_of(s: f64, clockwise: bool) -> Vec<[f64; 2]> {
    let mut square = vec![[-s, -s], [s, -s], [s, s], [-s, s]];
    if clockwise {
        square.reverse();
    }
    square
}

/// Squares of half-sides 1 cm and 2 cm along a straight `Curve3d` from z = 0.3 cm to 4.3 cm,
/// in a graph in centimetres, the sections both anticlockwise, both clockwise, or the second
/// the same square as a polyline curve, so that the first is read as a curve of degree 1:
/// each a closed solid in millimetres of six faces, its sides then its start and its end,
/// its start the plane z = 3 mm, its end z = 43 mm, and of the frustum's volume,
/// 40/3 · (20² + 40² + 20 · 40) mm³, its sides planes; the clockwise one, rewound, passes
/// arris's full check, which takes most of the test's time.
#[test]
fn a_straight_loft_of_two_squares_is_its_frustum() {
    let line = || Curve3d::polyline(vec![[0.0, 0.0, 0.3], [0.0, 0.0, 4.3]]);
    let wanted = sided(4, START_END);
    let mut closed = square_of(2.0, false);
    closed.extend(closed.first().copied());
    let fixtures = [
        (Profile::Polygon(square_of(1.0, false)), Some(square_of(2.0, false)), false),
        (Profile::Polygon(square_of(1.0, true)), Some(square_of(2.0, true)), true),
        (Profile::Polygon(square_of(1.0, false)), None, false),
    ];
    for (first, second, full) in fixtures {
        let mut graph = Graph::new(Unit::Centimetre);
        let second = match second {
            Some(square) => Profile::Polygon(square),
            None => {
                Profile::Curve(graph.add(Node::Curve(Curve::polyline(closed.clone()))).unwrap())
            }
        };
        let root = add_loft(&mut graph, line(), vec![(0.0, first), (1.0, second)]);
        let built = brep(&graph, root).unwrap();
        assert_eq!(face_kinds(&built), wanted, "the faces' names in order");
        if full {
            let report = check(built.model(), built.bodies()[0], Level::Full);
            assert!(report.is_ok(), "the full check finds {report}");
        }
        for ((surface, _), name) in solid(&built, 0).faces().iter().zip(&wanted) {
            let z = surface.eval(0.5, 0.5).point.z;
            match name.as_str() {
                "start" => assert!((z - 3.0).abs() < 1e-9, "the start at z = {z}"),
                "end" => assert!((z - 43.0).abs() < 1e-9, "the end at z = {z}"),
                _ => {}
            }
        }
        let mesh = one_solid(&graph, root, (6, &wanted));
        let (found, exact) = (signed_volume(&mesh), 40.0 / 3.0 * (400.0 + 1600.0 + 800.0));
        assert!((found - exact).abs() < 1e-6, "volume {found}, exactly {exact}");
    }
}

/// Squares of half-sides 1, 2 and 1 at 0, a tenth of the way and the end along a straight
/// path from z = 0.3 to 4.3, Q34's F4: a piece each side of the middle section, eight sides
/// and two ends, their sides on the zero set within 10⁻⁴ mm, the field at height z, t =
/// (z − 0.3)/4, the square of half-side s(t) rising linearly to 2 at t = 0.1 and falling
/// back to 1; and of the two frusta's volume, 0.4/3 · 28 + 3.6/3 · 28.
#[test]
fn a_loft_through_three_squares_bends_at_its_middle_section() {
    let mut graph = Graph::new(Unit::Millimetre);
    let line = Curve3d::polyline(vec![[0.0, 0.0, 0.3], [0.0, 0.0, 4.3]]);
    let sections = [(0.0, 1.0), (0.1, 2.0), (1.0, 1.0)]
        .map(|(at, s)| (at, Profile::Polygon(square_of(s, false))));
    let root = add_loft(&mut graph, line, sections.to_vec());
    let unit = square_of(1.0, false);
    let field = |[x, y, z]: [f64; 3]| {
        let t = ((z - 0.3) / 4.0).clamp(0.0, 1.0);
        let s = if t < 0.1 { 1.0 + 10.0 * t } else { 2.0 - (t - 0.1) / 0.9 };
        s * stampino::sdf::polygon([x / s, y / s], &unit)
    };
    let worst = worst_on_sweep_sides(&brep(&graph, root).unwrap(), &field);
    assert!(worst < FIT_TOLERANCE, "a side lies {worst} from the zero set");
    let mesh = one_solid(&graph, root, (10, &sided(4, START_END)));
    let (found, exact) = (signed_volume(&mesh), 0.4 / 3.0 * 28.0 + 3.6 / 3.0 * 28.0);
    assert!((found - exact).abs() < 1e-9, "volume {found}, exactly {exact}");
}

/// The circle of radius `r` lofted, by `alpha`, towards the diamond of radius `r` on its
/// knots, its middle control points at the midpoints of its sides: their homogeneous
/// control coordinates blended linearly (ADR-0052).
fn circle_to_diamond(r: f64, alpha: f64) -> Curve {
    let circle = Curve::circle([0.0, 0.0], r);
    let (points, weights) = circle
        .points()
        .iter()
        .zip(circle.weights())
        .enumerate()
        .map(|(k, ([x, y], w))| {
            let diamond = if k % 2 == 1 { [x / 2.0, y / 2.0] } else { [*x, *y] };
            let (a, b) = ((1.0 - alpha) * w, alpha);
            let weight = a + b;
            ([(a * x + b * diamond[0]) / weight, (a * y + b * diamond[1]) / weight], weight)
        })
        .unzip();
    Curve::new(2, circle.knots().to_vec(), points, weights)
}

/// The fraction t of the way along the quarter circle of radius 10 about z at the point
/// `p`, its angle found by halving, and `p` in the arc's own frame there, u = e_ρ and
/// v = −e_z, the axis least along the first tangent (0, 1, 0) being x.
fn on_quarter_arc([x, y, z]: [f64; 3]) -> (f64, [f64; 2]) {
    let angle_at = |t: f64| {
        let middle = std::f64::consts::SQRT_2 * t * (1.0 - t);
        (middle + t * t).atan2((1.0 - t) * (1.0 - t) + middle)
    };
    let theta = y.atan2(x).clamp(0.0, PI / 2.0);
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for _ in 0..64 {
        let mid = 0.5 * (lo + hi);
        if angle_at(mid) < theta { lo = mid } else { hi = mid }
    }
    (0.5 * (lo + hi), [x.hypot(y) - 10.0, -z])
}

/// The fraction t of the way along the straight path from z = 0.3 to 4.3 at the point
/// `p`, and `p` in its frame, u = x and v = y, the axis least along the tangent z being x.
fn on_straight_line([x, y, z]: [f64; 3]) -> (f64, [f64; 2]) {
    (((z - 0.3) / 4.0).clamp(0.0, 1.0), [x, y])
}

/// A circle of radius 2 lofted to the diamond of radius 2 at 0.4 of the way and back to the
/// circle, along the quarter circle of radius 10 about z and along the straight path from
/// z = 0.3 to 4.3, where the tangent does not turn and a piece has the fewest points: a
/// piece each side of the diamond, eight sides and two ends, their sides within 10⁻⁴ mm of
/// the zero set along the arc, and within 10⁻⁶ mm along the line, where a loft's 17 points
/// along a piece leave 3.393 × 10⁻⁸ and a sweep's 5 would leave 6.991 × 10⁻⁶ (2026-12-02),
/// the field worked out from the path's own frame, the section at the point's fraction t
/// the two neighbours' homogeneous control coordinates blended, against the curve's signed
/// distance at the point's offset in that frame.
#[test]
fn a_circle_lofted_to_a_diamond_and_back_lies_on_its_zero_set() {
    let line = Curve3d::polyline(vec![[0.0, 0.0, 0.3], [0.0, 0.0, 4.3]]);
    type Place = fn([f64; 3]) -> (f64, [f64; 2]);
    let fixtures: [(Curve3d, Place, f64); 2] =
        [(quarter_arc(10.0), on_quarter_arc, FIT_TOLERANCE), (line, on_straight_line, 1e-6)];
    for (path, place, bound) in fixtures {
        let mut graph = Graph::new(Unit::Millimetre);
        let diamond = graph.add(Node::Curve(circle_to_diamond(2.0, 1.0))).unwrap();
        let circle = add_circle(&mut graph, [0.0, 0.0], 2.0, false);
        let sections = vec![
            (0.0, Profile::Curve(circle)),
            (0.4, Profile::Curve(diamond)),
            (1.0, Profile::Curve(circle)),
        ];
        let root = add_loft(&mut graph, path, sections);
        let field = |p: [f64; 3]| {
            let (t, q) = place(p);
            let alpha = if t < 0.4 { t / 0.4 } else { (1.0 - t) / 0.6 };
            let curve = circle_to_diamond(2.0, alpha);
            stampino::curve::signed_distance(&curve, q, 1.0, &Search::DEFAULT).unwrap()
        };
        let worst = worst_on_sweep_sides(&brep(&graph, root).unwrap(), &field);
        assert!(worst < bound, "a side lies {worst} from the zero set, past {bound}");
        let mesh = one_solid(&graph, root, (10, &sided(4, START_END)));
        assert!(signed_volume(&mesh) > 0.0, "the solid is turned inside out");
    }
}
