//! Q28: the point field skipping a shape whose box, grown by the widened band, does not hold
//! the point, as the patched copy's `stampino::q28::set_mode` sets it (0 HEAD, 1 skip,
//! 2 skip and check the value skipped).
//!
//! `digests`: each fixture's Hermite data and named mesh, their bits folded into digests,
//! under HEAD and skipping, and the least value a skipped shape held. `row N MODE`: a row
//! of N cubes of 2, 3 apart, its named mesh at a voxel of 0.5, `xtask boundary n2`'s case,
//! timed by the caller.
//!
//! Extended (R1): each step's reach, a tree of a union's parts' reaches, a walk down from
//! the root, and the named mesh's edges in parallel, as `stampino::q28::set_r1` and
//! `set_par` set them. `MODE` is `0` HEAD, `1` B1, `r` R1, `p` in parallel, `rp` both.
//! `digests2 [FROM]`: each fixture's, from the FROM-th, digests under HEAD, R1, in parallel and both. `chain N
//! MODE`: N unions nested, each of the one before and one cube, timed.

use brodo::tree::Axis;
use stampino::{Settings, Unit, evaluate, named_mesh};
use stampino_param::{
    Blend, BlendOperation, CircularPattern, Composite, Cylinder, Difference, Extrusion, Graph,
    Intersection, LinearPattern, Node, NodeId, Parameter, Shell, Tpms, TpmsKind, Transform, Union,
};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

#[cfg(feature = "instrumented")]
fn set_mode(mode: u8) {
    stampino::q28::set_mode(mode);
}
#[cfg(not(feature = "instrumented"))]
fn set_mode(_: u8) {}
#[cfg(feature = "instrumented")]
fn set_r1(r1: bool, par: bool) {
    stampino::q28::set_r1(r1);
    stampino::q28::set_par(par);
}
#[cfg(not(feature = "instrumented"))]
fn set_r1(_: bool, _: bool) {}

/// Sets B1, R1 and the parallel edges by `mode`.
fn set(mode: &str) -> Result<(), BoxError> {
    let (b1, r1, par) = match mode {
        "0" => (0, false, false),
        "1" => (1, false, false),
        "r" => (0, true, false),
        "p" => (0, false, true),
        "rp" => (0, true, true),
        _ => return Err(format!("no mode {mode}").into()),
    };
    set_mode(b1);
    set_r1(r1, par);
    Ok(())
}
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
        set_r1(false, false);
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

fn run_row(n: u32, mode: &str) -> Result<(), BoxError> {
    set(mode)?;
    let mut g = Graph::new(Unit::Millimetre);
    let c = cube(&mut g, [0.0, 0.0, 0.0], [2.0, 2.0, 2.0])?;
    let row = g.add(Node::LinearPattern(LinearPattern::new(c, [3.0, 0.0, 0.0], f64::from(n))))?;
    let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?;
    let started = std::time::Instant::now();
    let (_, named) = named_mesh(&g, row, &settings)?;
    println!("row of {n} cubes, mode {mode}: {} faces, {:.3} s", named.faces().len(), started.elapsed().as_secs_f64());
    Ok(())
}

fn run_m1(mode: &str) -> Result<(), BoxError> {
    set(mode)?;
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
        Some("row") => run_row(args[2].parse()?, &args[3]),
        Some("m1") => run_m1(&args[2]),
        Some("chain") => run_chain(args[2].parse()?, &args[3]),
        Some("digests2") => run_digests2(args.get(2).map_or(Ok(0), |a| a.parse())?),
        _ => run_digests(),
    }
}

/// N unions nested, each of the one before and the same cube, or of one moved along a row.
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

/// The fixtures R1 adds: a deep chain, patterns nested, a row of each join, a composite and
/// shells nested to the most.
fn fixtures2() -> Result<Vec<(String, Graph, NodeId, f64)>, BoxError> {
    let mut out = fixtures()?;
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
    // A TPMS is not placed (`TransformedSheet`): one beside the row, unmoved.
    let far = cube(&mut g, [-20.07, -1.43, 1.07], [-15.07, 3.57, 6.07])?;
    let sheet = g.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, far, 2.0, 0.6)))?;
    let mut placed = Vec::new();
    for (i, j) in joins.into_iter().enumerate() {
        let y = 10.0 * f64::from(u32::try_from(i)?);
        let moved = g.add(Node::Transform(Transform::new(j).moved([0.0, y, 0.0])))?;
        placed.push(moved);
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

fn run_digests2(from: usize) -> Result<(), BoxError> {
    for (name, graph, root, h) in fixtures2()?.into_iter().skip(from) {
        let mut got = Vec::new();
        for mode in ["0", "r", "p", "rp"] {
            set(mode)?;
            let started = std::time::Instant::now();
            got.push((mode, digests(&graph, root, h)?, started.elapsed().as_secs_f64()));
        }
        set("0")?;
        let head = got[0].1;
        let line: Vec<String> = got
            .iter()
            .map(|(m, d, t)| {
                let same = d.0 == head.0 && d.1 == head.1 && d.2 == head.2 && d.3 == head.3;
                format!("{m} {} {t:.2} s", if same { "the same" } else { "CHANGED" })
            })
            .collect();
        println!(
            "{name}, h {h}: Hermite {:016x} of {} crossings, named mesh {:016x} of {} faces; {}",
            head.0, head.1, head.2, head.3, line.join(", ")
        );
    }
    Ok(())
}

fn run_chain(n: u32, mode: &str) -> Result<(), BoxError> {
    set(mode)?;
    let mut g = Graph::new(Unit::Millimetre);
    let root = chain(&mut g, n, true)?;
    let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?;
    let started = std::time::Instant::now();
    let (_, named) = named_mesh(&g, root, &settings)?;
    println!("chain of {n} unions along a row, mode {mode}: {} faces, {:.3} s", named.faces().len(), started.elapsed().as_secs_f64());
    Ok(())
}
