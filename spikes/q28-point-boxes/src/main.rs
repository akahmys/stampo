//! Q28: the point field skipping a shape whose box, grown by the widened band, does not hold
//! the point, as the patched copy's `stampino::q28::set_mode` sets it (0 HEAD, 1 skip,
//! 2 skip and check the value skipped).
//!
//! `digests`: each fixture's Hermite data and named mesh, their bits folded into digests,
//! under HEAD and skipping, and the least value a skipped shape held. `row N MODE`: a row
//! of N cubes of 2, 3 apart, its named mesh at a voxel of 0.5, `xtask boundary n2`'s case,
//! timed by the caller.

use brodo::tree::Axis;
use stampino::{Settings, Unit, evaluate, named_mesh};
use stampino_param::{
    Blend, BlendOperation, Cylinder, Difference, Extrusion, Graph, Intersection, LinearPattern,
    Node, NodeId, Shell, Tpms, TpmsKind, Transform, Union,
};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

#[cfg(feature = "instrumented")]
fn set_mode(mode: u8) {
    stampino::q28::set_mode(mode);
}
#[cfg(not(feature = "instrumented"))]
fn set_mode(_: u8) {}
#[cfg(feature = "instrumented")]
fn take() -> (u64, f64) {
    stampino::q28::take()
}
#[cfg(not(feature = "instrumented"))]
fn take() -> (u64, f64) {
    (0, f64::INFINITY)
}

struct Fold(u64);
impl Fold {
    fn eat(&mut self, w: u32) {
        for b in w.to_le_bytes() {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// The digests of `root`'s Hermite data and named mesh at a voxel of `h`, and their sizes.
fn digests(graph: &Graph, root: NodeId, h: f64) -> Result<(u64, usize, u64, usize), BoxError> {
    let settings = Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let set = evaluate(graph, root, &settings)?.hermite.ok_or("no Hermite data")?;
    let t = set.topology();
    let (mut f, mut crossings) = (Fold(0xcbf2_9ce4_8422_2325), 0);
    for n in t.leaf_numbers() {
        for a in Axis::ALL {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                if let Some(c) = set.crossings().get(n, a, i) {
                    crossings += 1;
                    v.iter().for_each(|x| f.eat(x.cast_unsigned()));
                    f.eat(c.fraction.to_bits());
                    c.normal.iter().for_each(|x| f.eat(x.to_bits()));
                    f.eat(c.group);
                }
            }
        }
    }
    set.group_names().iter().for_each(|s| s.bytes().for_each(|b| f.eat(u32::from(b))));
    let plain = Settings::new(h, Settings::DEFAULT_BAND)?;
    let (_, named) = named_mesh(graph, root, &plain)?;
    let mut g = Fold(0xcbf2_9ce4_8422_2325);
    named.faces().iter().for_each(|x| g.eat(*x));
    for v in &named.mesh().vertices {
        v.iter().for_each(|c| { let b = c.to_bits(); g.eat(b as u32); g.eat((b >> 32) as u32); });
    }
    named.names().iter().for_each(|s| s.bytes().for_each(|b| g.eat(u32::from(b))));
    Ok((f.0, crossings, g.0, named.faces().len()))
}

fn cube(graph: &mut Graph, lo: [f64; 3], hi: [f64; 3]) -> Result<NodeId, BoxError> {
    let square = vec![[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]];
    Ok(graph.add(Node::Extrusion(Extrusion::new(square, lo[2], hi[2])))?)
}

fn golden(name: &str) -> Result<(Graph, NodeId), BoxError> {
    let bytes = std::fs::read(format!("{}/../../crates/stampino/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR")))?;
    Ok(stampino_param::read(&bytes)?)
}

fn fixtures() -> Result<Vec<(String, Graph, NodeId, f64)>, BoxError> {
    let mut out = Vec::new();
    for (name, h) in [("m1_radial_impeller", 1.0), ("m1_volute", 2.0), ("m3_bracket", 1.0), ("m4_housing", 1.0)] {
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
    out.push(("a scaled cylinder and a box".to_owned(), g.clone(), r, 0.25));
    Ok(out)
}

fn run_digests() -> Result<(), BoxError> {
    for (name, graph, root, h) in fixtures()? {
        let started = std::time::Instant::now();
        set_mode(0);
        let head = digests(&graph, root, h)?;
        set_mode(2);
        let _ = take();
        let skip = digests(&graph, root, h)?;
        let (skipped, least) = take();
        set_mode(0);
        println!(
            "{name}, h {h}: Hermite {:016x} of {} crossings {} skipping; named mesh {:016x} of {} faces {} skipping; {skipped} shapes skipped, the least value skipped {least:e}; {:.2} s",
            head.0, head.1, if head.0 == skip.0 && head.1 == skip.1 { "the same" } else { "CHANGED" },
            head.2, head.3, if head.2 == skip.2 && head.3 == skip.3 { "the same" } else { "CHANGED" },
            started.elapsed().as_secs_f64()
        );
    }
    Ok(())
}

fn run_row(n: u32, mode: u8) -> Result<(), BoxError> {
    set_mode(mode);
    let mut g = Graph::new(Unit::Millimetre);
    let c = cube(&mut g, [0.0, 0.0, 0.0], [2.0, 2.0, 2.0])?;
    let row = g.add(Node::LinearPattern(LinearPattern::new(c, [3.0, 0.0, 0.0], f64::from(n))))?;
    let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?;
    let started = std::time::Instant::now();
    let (_, named) = named_mesh(&g, row, &settings)?;
    println!("row of {n} cubes, mode {mode}: {} faces, {:.3} s", named.faces().len(), started.elapsed().as_secs_f64());
    Ok(())
}

fn run_m1(mode: u8) -> Result<(), BoxError> {
    set_mode(mode);
    let (graph, root) = golden("m1_radial_impeller")?;
    let settings = Settings::new(1.0, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let started = std::time::Instant::now();
    let sdf = evaluate(&graph, root, &settings)?;
    let n = sdf.hermite.as_ref().map_or(0, |set| set.crossings().len());
    println!("M1's impeller's Hermite data at 1, mode {mode}: {n} crossings, {:.3} s", started.elapsed().as_secs_f64());
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    println!("Q28, {} build, {:?}", if cfg!(feature = "instrumented") { "the patched copy's" } else { "HEAD's" }, &args[1..]);
    match args.get(1).map(String::as_str) {
        Some("row") => run_row(args[2].parse()?, args[3].parse()?),
        Some("m1") => run_m1(args[2].parse()?),
        _ => run_digests(),
    }
}
