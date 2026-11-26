//! Q29: the sampling lattice moved by θ voxels along each axis, θ read from `Q29_SHIFT` by
//! the patched copy's `stampino::q29`, and the failures a face two operands share causes
//! where a sample lies on it, measured (REPORT.md).
//!
//! `sweep`: M3's bracket, M4's housing and M1's volute at each voxel of `VOXELS`: Hermite
//! data made or refused (F1); M3's SDF and Hermite signs against its operands' closed
//! sets (F2); the samples whose φ is exactly zero (Z); the least distance, in voxels, from
//! a lattice point to a plane face along an axis (D). `q28`: Q28's eighteen fixtures, each
//! at its own voxel, Hermite data and a named mesh made or refused, and Z. `roundtrip`: M3's
//! SDF and Hermite data at 1 written to a cache file by brodo and read back.

use brodo::cache::{CacheEntry, from_bytes, to_bytes};
use brodo::frozen::freeze;
use brodo::hermite::HermiteView;
use stampino::{Settings, Unit, evaluate, named_mesh, surface_nets};
use stampino_param::{
    Blend, BlendOperation, CircularPattern, Composite, Cylinder, Difference, Extrusion, Graph,
    Intersection, LinearPattern, Node, NodeId, Parameter, Shell, Tpms, TpmsKind, Transform, Union,
};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// The voxels swept, 6/7 written so that its centres land on z = 3.
const VOXELS: [f64; 14] =
    [0.25, 0.3, 0.4, 0.5, 0.6, 0.75, 0.8, 6.0 / 7.0, 0.9, 1.0, 1.2, 1.5, 2.0, 3.0];

fn golden(name: &str) -> Result<(Graph, NodeId), BoxError> {
    let path =
        format!("{}/../../crates/stampino/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
    Ok(stampino_param::read(&std::fs::read(path)?)?)
}

/// Whether `p` lies in M3's bracket, each operand a closed set, as its golden graph builds
/// it: the plate; the upright, a cylinder of 12 cut by a box, turned a quarter about x and
/// raised 13; six bosses, cones from radius 3 to 2 over 8, on the plate; two tori of 8 and
/// 2 about x at x = ∓31, the second the first mirrored.
fn in_bracket([x, y, z]: [f64; 3]) -> bool {
    let plate = x.abs() <= 30.0 && y.abs() <= 20.0 && z.abs() <= 3.0;
    // The quarter turn about x takes (x, y, z) to (x, −z, y); its inverse (X, Y, Z) to (X, Z, −Y).
    let [lx, ly, lz] = [x, z - 13.0, -y];
    let upright = lx.abs() <= 15.0
        && ly.abs() <= 10.0
        && lz.abs() <= 15.0
        && lx.hypot(ly) <= 12.0
        && lz.abs() <= 10.0;
    let boss = |cx: f64, cy: f64| {
        let h = z - 3.0;
        (0.0..=8.0).contains(&h) && (x - cx).hypot(y - cy) <= 3.0 - h / 8.0
    };
    let bosses = [-20.0, 0.0, 20.0].iter().any(|cx| [-15.0, 15.0].iter().any(|cy| boss(*cx, *cy)));
    let torus = |cx: f64| (y.hypot(z) - 8.0).powi(2) + (x - cx).powi(2) <= 4.0;
    plate || upright || bosses || torus(-31.0) || torus(31.0)
}

/// Where `p` lies against the bracket: inside with every point `e` away along each axis
/// inside too (−1), outside (+1), or on its boundary within `e` (0).
fn side(p: [f64; 3], e: f64) -> i8 {
    if !in_bracket(p) {
        return 1;
    }
    for axis in 0..3 {
        for s in [-e, e] {
            let mut q = p;
            q[axis] += s;
            if !in_bracket(q) {
                return 0;
            }
        }
    }
    -1
}

/// Each fixture's plane faces along an axis: x's, y's and z's coordinates.
fn planes(name: &str) -> [Vec<f64>; 3] {
    match name {
        "m3_bracket" => [
            vec![-30.0, 30.0, -15.0, 15.0],
            vec![-20.0, 20.0, -10.0, 10.0],
            vec![-3.0, 3.0, 11.0, 23.0],
        ],
        "m4_housing" => [
            vec![-20.0, 20.0, -18.0, 18.0],
            vec![-15.0, 15.0, -13.0, 13.0],
            vec![-10.0, 10.0, -8.0, 8.0, 0.0, 16.0, -20.0, 30.0],
        ],
        _ => [vec![], vec![], vec![1.0, 7.0]],
    }
}

/// The least distance, in voxels, from a voxel corner (i + θ)·h or centre (i + ½ + θ)·h to
/// any of `name`'s plane faces.
fn least_distance(name: &str, h: f64, theta: f64) -> f64 {
    let mut least = f64::INFINITY;
    for c in planes(name).iter().flatten() {
        for offset in [theta, theta + 0.5] {
            let x = c / h - offset;
            least = least.min((x - x.round()).abs());
        }
    }
    least
}

/// The point of voxel `v` at `offset` voxels past its index, θ added: 0 its corner, ½ its
/// centre.
fn at(v: [i32; 3], h: f64, offset: f64) -> [f64; 3] {
    let theta = stampino::q29::shift();
    v.map(|i| (f64::from(i) + offset + theta) * h)
}

/// The counts F2 makes of samples: compared, wrong, and those whose side differs between a
/// margin of 10⁻⁶·h and of 10⁻⁷·h (the reference's own error).
#[derive(Default)]
struct Signs {
    compared: u64,
    wrong: u64,
    unsure: u64,
}

impl Signs {
    fn add(&mut self, p: [f64; 3], h: f64, inside: bool) {
        let (a, b) = (side(p, 1e-6 * h), side(p, 1e-7 * h));
        if a != b {
            self.unsure += 1;
        }
        if a == 0 {
            return;
        }
        self.compared += 1;
        if inside != (a < 0) {
            self.wrong += 1;
        }
    }
}

/// M3's SDF leaves' signs at their centres, against the bracket.
fn sdf_signs(sdf: &stampino::Sdf, h: f64) -> Result<Signs, BoxError> {
    let mut s = Signs::default();
    let t = sdf.grid.topology();
    for n in t.leaf_numbers() {
        for v in t.leaf_voxels(n)? {
            s.add(at(v, h, 0.5), h, sdf.grid.value_at(v)? < 0.0);
        }
    }
    Ok(s)
}

/// M3's Hermite data's leaf signs at their corners, against the bracket.
fn hermite_signs(set: &brodo::hermite::Hermite, h: f64) -> Result<Signs, BoxError> {
    let mut s = Signs::default();
    let t = set.topology();
    for n in t.leaf_numbers() {
        for (v, sign) in t.leaf_voxels(n)?.zip(set.signs().leaf(t, n)?) {
            s.add(at(v, h, 0.0), h, *sign == 1);
        }
    }
    Ok(s)
}

/// The SDF mesh's vertices within a boss's or the upright's foot near z = 3, inside the
/// bracket: the count the first probe made (not a measure the rule reads).
fn feet(sdf: &stampino::Sdf, h: f64) -> Result<usize, BoxError> {
    let mesh = surface_nets(sdf)?;
    let near = |z: f64| (z - 3.0).abs() < 0.6 * h;
    let boss = |x: f64, y: f64| {
        [-20.0, 0.0, 20.0].iter().any(|cx| [-15.0, 15.0].iter().any(|cy| (x - cx).hypot(y - cy) < 2.0))
    };
    let upright = |x: f64, y: f64| x.abs() < 5.0 && y.abs() < 8.0;
    Ok(mesh.vertices.iter().filter(|[x, y, z]| near(*z) && (boss(*x, *y) || upright(*x, *y))).count())
}

fn run_sweep() -> Result<(), BoxError> {
    let theta = stampino::q29::shift();
    for name in ["m3_bracket", "m4_housing", "m1_volute"] {
        let (graph, root) = golden(name)?;
        for h in VOXELS {
            let _ = stampino::q29::take_zeros();
            let plain = Settings::new(h, Settings::DEFAULT_BAND)?;
            let sdf = evaluate(&graph, root, &plain)?;
            let [z_sdf, _] = stampino::q29::take_zeros();
            let with = plain.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
            let made = evaluate(&graph, root, &with);
            let [_, z_hermite] = stampino::q29::take_zeros();
            let f1 = match &made {
                Ok(_) => "made".to_owned(),
                Err(e) => format!("refused {e:?}"),
            };
            let d = least_distance(name, h, theta);
            let mut line = format!(
                "{name} h {h:.6} θ {theta}: F1 {f1}; Z sdf {z_sdf} hermite {z_hermite}; D {d:.6}"
            );
            if name == "m3_bracket" {
                let s = sdf_signs(&sdf, h)?;
                line += &format!(
                    "; F2 sdf {} wrong of {} ({} unsure)",
                    s.wrong, s.compared, s.unsure
                );
                if let Ok(made) = &made {
                    let set = made.hermite.as_ref().ok_or("no Hermite data")?;
                    let s = hermite_signs(set, h)?;
                    line += &format!(
                        "; F2 hermite {} wrong of {} ({} unsure)",
                        s.wrong, s.compared, s.unsure
                    );
                }
                line += &format!("; feet {}", feet(&sdf, h)?);
            }
            println!("{line}");
        }
    }
    Ok(())
}

fn cube(graph: &mut Graph, lo: [f64; 3], hi: [f64; 3]) -> Result<NodeId, BoxError> {
    let square = vec![[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]];
    Ok(graph.add(Node::Extrusion(Extrusion::new(square, lo[2], hi[2])))?)
}

fn chain(g: &mut Graph, n: u32, spread: bool) -> Result<NodeId, BoxError> {
    let mut last = cube(g, [0.0, 0.0, 0.0], [2.0, 2.0, 2.0])?;
    let same = cube(g, [0.5, 0.5, 0.5], [2.5, 2.5, 2.5])?;
    for i in 1..n {
        let next = if spread {
            let x = 3.0 * f64::from(i);
            cube(g, [x, 0.0, 0.0], [x + 2.0, 2.0, 2.0])?
        } else {
            same
        };
        last = g.add(Node::Union(Union::new(vec![last, next])))?;
    }
    Ok(last)
}

/// Q28's eighteen fixtures, each with its voxel, as `spikes/q28-point-boxes/src/main.rs`'s
/// `fixtures2` builds them.
fn fixtures() -> Result<Vec<(String, Graph, NodeId, f64)>, BoxError> {
    let mut out = Vec::new();
    for (name, h) in
        [("m1_radial_impeller", 1.0), ("m1_volute", 2.0), ("m3_bracket", 1.0), ("m4_housing", 1.0)]
    {
        let (g, r) = golden(name)?;
        out.push((name.to_owned(), g, r, h));
    }
    let mut g = Graph::new(Unit::Millimetre);
    let a = g.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 4.0)))?;
    let b = cube(&mut g, [1.0, -2.0, 1.0], [5.0, 2.0, 5.0])?;
    let far = cube(&mut g, [20.0, -2.0, 0.0], [24.0, 2.0, 4.0])?;
    let roots = [
        ("union with a far box", Node::Union(Union::new(vec![a, b, far]))),
        ("difference", Node::Difference(Difference::new(a, b))),
        ("intersection", Node::Intersection(Intersection::new(a, b))),
        ("blend by 1", Node::Blend(Blend::new(BlendOperation::Union, a, b, 1.0))),
        ("shell", Node::Shell(Shell::new(a, 0.5))),
        ("tpms in the box", Node::Tpms(Tpms::new(TpmsKind::Gyroid, b, 2.0, 0.5))),
        ("row of 10 boxes", Node::LinearPattern(LinearPattern::new(b, [6.0, 0.0, 0.0], 10.0))),
    ];
    for (name, node) in roots {
        let r = g.add(node)?;
        out.push((name.to_owned(), g.clone(), r, 0.25));
    }
    let moved = g.add(Node::Transform(Transform::new(a).scaled(2.0).moved([0.0, 12.0, 0.0])))?;
    let r = g.add(Node::Union(Union::new(vec![moved, b])))?;
    out.push(("a scaled cylinder and a box".to_owned(), g, r, 0.25));
    let mut g = Graph::new(Unit::Millimetre);
    let r = chain(&mut g, 10_000, false)?;
    out.push(("a chain of 10 000 unions of one cube".to_owned(), g, r, 0.25));
    let mut g = Graph::new(Unit::Millimetre);
    let r = chain(&mut g, 200, true)?;
    out.push(("a chain of 200 unions along a row".to_owned(), g, r, 0.5));
    let mut g = Graph::new(Unit::Millimetre);
    let pin = cube(&mut g, [4.07, -0.43, 0.07], [5.07, 0.57, 2.07])?;
    let ring = g.add(Node::CircularPattern(CircularPattern::new(pin, 6)))?;
    let r = g.add(Node::LinearPattern(LinearPattern::new(ring, [12.0, 0.0, 0.0], 8.0)))?;
    out.push(("a row of rings of pins".to_owned(), g, r, 0.25));
    let mut g = Graph::new(Unit::Millimetre);
    let a = g.add(Node::Cylinder(Cylinder::new(2.0, 0.0, 3.0)))?;
    let b = cube(&mut g, [1.07, -1.43, 1.07], [4.07, 1.57, 4.07])?;
    let joins = [
        g.add(Node::Blend(Blend::new(BlendOperation::Union, a, b, 0.75)))?,
        g.add(Node::Blend(Blend::new(BlendOperation::Difference, a, b, 0.75)))?,
        g.add(Node::Blend(Blend::new(BlendOperation::Intersection, a, b, 0.75)))?,
        g.add(Node::Shell(Shell::new(a, 0.6)))?,
        g.add(Node::Difference(Difference::new(a, b)))?,
        g.add(Node::Intersection(Intersection::new(a, b)))?,
    ];
    let far = cube(&mut g, [-20.07, -1.43, 1.07], [-15.07, 3.57, 6.07])?;
    let sheet = g.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, far, 2.0, 0.6)))?;
    let mut placed = Vec::new();
    for (i, j) in joins.into_iter().enumerate() {
        let y = 10.0 * f64::from(u32::try_from(i)?);
        placed.push(g.add(Node::Transform(Transform::new(j).moved([0.0, y, 0.0])))?);
    }
    let one = g.add(Node::Union(Union::new(placed)))?;
    let row = g.add(Node::LinearPattern(LinearPattern::new(one, [10.0, 0.0, 0.0], 4.0)))?;
    let r = g.add(Node::Union(Union::new(vec![row, sheet])))?;
    out.push(("a row of each join and a TPMS".to_owned(), g.clone(), r, 0.25));
    let p = g.add(Node::Parameter(Parameter::new("r", 1.0)))?;
    let c = g.add(Node::Composite(Composite::new("part", vec![p, one])))?;
    let stack = g.add(Node::LinearPattern(LinearPattern::new(c, [0.0, 0.0, 8.0], 3.0)))?;
    let r = g.add(Node::Union(Union::new(vec![stack, sheet])))?;
    out.push(("a row of a composite".to_owned(), g, r, 0.25));
    let mut g = Graph::new(Unit::Millimetre);
    let mut s = g.add(Node::Cylinder(Cylinder::new(6.0, 0.0, 6.0)))?;
    for _ in 0..16 {
        s = g.add(Node::Shell(Shell::new(s, 0.3)))?;
    }
    out.push(("16 shells nested".to_owned(), g, s, 0.25));
    Ok(out)
}

fn run_q28() -> Result<(), BoxError> {
    let theta = stampino::q29::shift();
    let all = fixtures()?;
    println!("q28 θ {theta}: {} fixtures", all.len());
    for (name, graph, root, h) in all {
        let _ = stampino::q29::take_zeros();
        let with = Settings::new(h, Settings::DEFAULT_BAND)?
            .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let hermite = match evaluate(&graph, root, &with) {
            Ok(made) => {
                let set = made.hermite.ok_or("no Hermite data")?;
                format!("made, {} leaves", set.topology().leaf_count())
            }
            Err(e) => format!("refused {e:?}"),
        };
        let named = match named_mesh(&graph, root, &Settings::new(h, Settings::DEFAULT_BAND)?) {
            Ok((_, n)) => format!("made, {} faces", n.faces().len()),
            Err(e) => format!("refused {e:?}"),
        };
        let [z_sdf, z_hermite] = stampino::q29::take_zeros();
        println!(
            "{name}, h {h} θ {theta}: Hermite {hermite}; named mesh {named}; Z sdf {z_sdf} hermite {z_hermite}"
        );
    }
    Ok(())
}

fn run_roundtrip() -> Result<(), BoxError> {
    let theta = stampino::q29::shift();
    let (graph, root) = golden("m3_bracket")?;
    let settings =
        Settings::new(1.0, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(&graph, root, &settings)?;
    let set = sdf.hermite.as_ref().ok_or("no Hermite data")?;
    let mut entries = vec![CacheEntry::new(&sdf.meta, sdf.grid.topology(), sdf.grid.field())?];
    entries.extend(set.entries("bracket", &sdf.hermite_meta())?);
    let dir = std::env::temp_dir().join(format!("q29-roundtrip-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("bracket.cache");
    brodo::cache::write(&path, &entries)?;
    let bytes = std::fs::read(&path)?;
    std::fs::remove_dir_all(&dir)?;
    let same_bytes = bytes == to_bytes(&entries)?;
    let file = from_bytes(&bytes)?;
    let first = file.grids().into_iter().next().ok_or("no grid")?;
    let transform = first.meta().transform;
    let (t, f) = first.view::<f32>()?.thaw()?;
    let same_sdf = freeze(&t, &f)?.as_bytes() == freeze(sdf.grid.topology(), sdf.grid.field())?.as_bytes();
    HermiteView::find(&file, "bracket")?;
    println!(
        "roundtrip θ {theta}: file is to_bytes's {same_bytes}; SDF read back the same {same_sdf}; Hermite set found and checked; transform {transform:?}"
    );
    Ok(())
}

fn main() -> Result<(), BoxError> {
    match std::env::args().nth(1).as_deref() {
        Some("sweep") => run_sweep(),
        Some("q28") => run_q28(),
        Some("roundtrip") => run_roundtrip(),
        _ => Err("usage: q29 sweep | q28 | roundtrip".into()),
    }
}
