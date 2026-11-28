//! Q30e: at every point inside a union near its seams, where Q30c finds the deciding term's
//! nearest point hidden in another operand, the distance to the union's boundary by method
//! 1 (`stampino::q30e::by_terms`, the patched copy's) at its three stages, set against an
//! exact reference made apart: a box's distance where the union is one box (`stack`,
//! `ring`), and for `boss`, a box and a cylinder on it, the least distance to the boundary's
//! parts worked out by hand. On M3's bracket and M1's impeller, where no exact distance is
//! had, against the search (`by_search`) and a mesh at an eighth of the voxel. The tolerance
//! is the model's box's diagonal times 10⁻⁹. `time <m1|m3> <evaluate|hidden>` is timed by
//! the caller (`timed.py`).

use stampino::{Settings, Unit, evaluate};
use stampino_param::{CircularPattern, Cylinder, Difference, Extrusion, Graph, Intersection, Node, NodeId, Transform, Union};

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type Build = fn(&mut Graph) -> Result<NodeId, BoxError>;
type Exact = fn([f64; 3]) -> f64;

fn cuboid(g: &mut Graph, lo: [f64; 3], hi: [f64; 3]) -> Result<NodeId, BoxError> {
    let square = vec![[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]];
    Ok(g.add(Node::Extrusion(Extrusion::new(square, lo[2], hi[2])))?)
}

fn stack(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-2.0, -2.0, -2.0], [2.0, 2.0, 0.0])?;
    let b = cuboid(g, [-2.0, -2.0, 0.0], [2.0, 2.0, 2.0])?;
    Ok(g.add(Node::Union(Union::new(vec![a, b])))?)
}

fn edge(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-2.0, -2.0, -2.0], [0.0, 2.0, 0.0])?;
    let b = cuboid(g, [0.0, -2.0, 0.0], [2.0, 2.0, 2.0])?;
    Ok(g.add(Node::Union(Union::new(vec![a, b])))?)
}

fn flush(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-3.0, -3.0, -2.0], [3.0, 3.0, 2.0])?;
    let b = cuboid(g, [-1.0, -1.0, 0.0], [1.0, 1.0, 2.0])?;
    Ok(g.add(Node::Difference(Difference::new(a, b)))?)
}

fn coplanar(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-2.0, -2.0, -2.0], [2.0, 2.0, 2.0])?;
    let b = cuboid(g, [0.0, -2.0, -2.0], [4.0, 2.0, 2.0])?;
    Ok(g.add(Node::Intersection(Intersection::new(a, b)))?)
}

fn ring(g: &mut Graph) -> Result<NodeId, BoxError> {
    let block = cuboid(g, [0.0, 0.0, -1.0], [2.0, 2.0, 1.0])?;
    Ok(g.add(Node::CircularPattern(CircularPattern::new(block, 4)))?)
}

fn boss(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-3.0, -3.0, -2.0], [3.0, 3.0, 0.0])?;
    let c = g.add(Node::Cylinder(Cylinder::new(1.5, 0.0, 3.0)))?;
    Ok(g.add(Node::Union(Union::new(vec![a, c])))?)
}

/// The distance from `p` to the box from `lo` to `hi`'s boundary.
fn box_boundary(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> f64 {
    let q: [f64; 3] = [0, 1, 2].map(|a| (p[a] - 0.5 * (lo[a] + hi[a])).abs() - 0.5 * (hi[a] - lo[a]));
    (q.iter().map(|x| x.max(0.0).powi(2)).sum::<f64>().sqrt() + q[0].max(q[1]).max(q[2]).min(0.0)).abs()
}

/// The point of the rectangle from `lo` to `hi` in a plane nearest (x, y).
fn clamp2(x: f64, y: f64, lo: [f64; 2], hi: [f64; 2]) -> [f64; 2] {
    [x.clamp(lo[0], hi[0]), y.clamp(lo[1], hi[1])]
}

/// The distance from `p` to the boundary of `boss`, worked out by its parts: the box's
/// bottom and four sides whole; its top less the disc the cylinder stands on, the annulus's
/// nearest point the projection where it lies outside the disc, else the disc's rim at p's
/// angle (anywhere on it where p is on the axis); the cylinder's side from z 0 to 3 and its
/// top disc.
fn boss_boundary(p: [f64; 3]) -> f64 {
    let (r, [x, y, z]) = (1.5, p);
    let mut best = f64::INFINITY;
    let mut near = |q: [f64; 3]| {
        let d = ((x - q[0]).powi(2) + (y - q[1]).powi(2) + (z - q[2]).powi(2)).sqrt();
        best = best.min(d);
    };
    // The box's bottom, at z −2.
    let b = clamp2(x, y, [-3.0, -3.0], [3.0, 3.0]);
    near([b[0], b[1], -2.0]);
    // Its sides, x or y ±3, z from −2 to 0.
    for s in [-3.0, 3.0] {
        near([s, y.clamp(-3.0, 3.0), z.clamp(-2.0, 0.0)]);
        near([x.clamp(-3.0, 3.0), s, z.clamp(-2.0, 0.0)]);
    }
    // Its top less the disc, at z 0.
    let t = clamp2(x, y, [-3.0, -3.0], [3.0, 3.0]);
    let rho = t[0].hypot(t[1]);
    if rho >= r {
        near([t[0], t[1], 0.0]);
    } else if rho > 0.0 {
        near([r * t[0] / rho, r * t[1] / rho, 0.0]);
    } else {
        near([r, 0.0, 0.0]);
    }
    // The cylinder's side, z from 0 to 3, and its top disc at z 3.
    let rho = x.hypot(y);
    let (cx, cy) = if rho > 0.0 { (r * x / rho, r * y / rho) } else { (r, 0.0) };
    near([cx, cy, z.clamp(0.0, 3.0)]);
    let k = if rho > r { r / rho } else { 1.0 };
    near([x * k, y * k, 3.0]);
    best
}

/// A golden graph, as read from the repository.
fn golden(name: &str) -> Result<(Graph, NodeId), BoxError> {
    let path = format!("{}/../../crates/stampino/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
    Ok(stampino_param::read(&std::fs::read(path)?)?)
}

/// The tallies of a fixture's hidden points.
#[derive(Default)]
struct Tally {
    points: u64,
    found: [u64; 3],
    past: [u64; 3],
    worst: [f64; 3],
    search_found: u64,
    search_past: u64,
    search_worst: f64,
    fine_past: u64,
    fine_worst: f64,
}

fn tally(t: &mut Tally, graph: &Graph, root: NodeId, h: f64, exact: Option<&dyn Fn([f64; 3]) -> f64>, tolerance: f64) -> Result<(), BoxError> {
    let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
    let fine = exact.is_none();
    for (p, _, m, search, mesh) in stampino::q30e::hidden(graph, root, &settings, fine)? {
        t.points += 1;
        let reference = exact.map(|e| e(p));
        for s in 0..3 {
            let Some(d) = m[s] else { continue };
            t.found[s] += 1;
            if let Some(r) = reference {
                let off = (d - r).abs();
                t.worst[s] = t.worst[s].max(off);
                t.past[s] += u64::from(off > tolerance);
            }
        }
        if let (Some(d), Some(s)) = (m[2], search) {
            t.search_found += 1;
            let off = (d - s).abs();
            t.search_worst = t.search_worst.max(off);
            t.search_past += u64::from(off > tolerance);
        }
        if let (Some(d), Some(f)) = (m[2], mesh) {
            // How much nearer the fine mesh lies than method 1's point, past its error.
            let nearer = d - f - 1.2 * h / 8.0;
            t.fine_worst = t.fine_worst.max(d - f);
            t.fine_past += u64::from(nearer > 0.0);
        }
    }
    Ok(())
}

fn print(name: &str, t: &Tally, tolerance: f64, exact: bool) {
    println!("{name}: {} hidden points, the tolerance {tolerance:e}", t.points);
    for (s, label) in ["own points", "and curves", "and vertices"].iter().enumerate() {
        if exact {
            println!("{name} {label}: {} found, {} past the tolerance, the largest {:e}", t.found[s], t.past[s], t.worst[s]);
        } else {
            println!("{name} {label}: {} found", t.found[s]);
        }
    }
    if !exact {
        println!("{name} against the search: {} both found, {} past the tolerance, the largest {:e}", t.search_found, t.search_past, t.search_worst);
        println!("{name} against the fine mesh: {} nearer past its error, the largest d − mesh {:e}", t.fine_past, t.fine_worst);
    }
}

/// The diagonal of the box the evaluated leaves hold, for the tolerance.
fn diagonal(graph: &Graph, root: NodeId, h: f64) -> Result<f64, BoxError> {
    let sdf = evaluate(graph, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?;
    let t = sdf.grid.topology();
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for n in t.leaf_numbers() {
        for (v, value) in t.leaf_voxels(n)?.zip(sdf.grid.field().leaf(t, n)?) {
            if *value < 0.0 {
                for a in 0..3 {
                    let c = (f64::from(v[a]) + 0.5) * h;
                    lo[a] = lo[a].min(c);
                    hi[a] = hi[a].max(c);
                }
            }
        }
    }
    Ok((0..3).map(|a| (hi[a] - lo[a]).powi(2)).sum::<f64>().sqrt())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("time") {
        let (which, what) = (args.get(2).ok_or("time <m1|m3> <evaluate|hidden>")?, args.get(3).ok_or("what")?);
        let (name, h) = if which == "m1" { ("m1_radial_impeller", 1.0) } else { ("m3_bracket", 0.5) };
        let (graph, root) = golden(name)?;
        let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
        if what == "hidden" {
            let n = stampino::q30e::hidden(&graph, root, &settings, false)?.len();
            println!("{which} h {h} hidden: {n} points");
        } else {
            let sdf = evaluate(&graph, root, &settings)?;
            println!("{which} h {h} evaluate: {} leaves", sdf.grid.topology().leaf_count());
        }
        return Ok(());
    }
    let exact_stack: Exact = |p| box_boundary(p, [-2.0, -2.0, -2.0], [2.0, 2.0, 2.0]);
    let exact_ring: Exact = |p| box_boundary(p, [-2.0, -2.0, -1.0], [2.0, 2.0, 1.0]);
    let small: [(&str, Build, Option<Exact>, f64); 6] = [
        ("stack", stack, Some(exact_stack), 48.0_f64.sqrt()),
        ("edge", edge, None, 48.0_f64.sqrt()),
        ("flush", flush, None, 88.0_f64.sqrt()),
        ("coplanar", coplanar, None, 24.0_f64.sqrt()),
        ("ring", ring, Some(exact_ring), 36.0_f64.sqrt()),
        ("boss", boss, Some(boss_boundary as Exact), 97.0_f64.sqrt()),
    ];
    let h = 0.25;
    for (name, build, exact, diag) in small {
        let tolerance = diag * 1e-9;
        let mut t = Tally::default();
        for m in [[0.0; 3], [0.5 * h; 3], [0.0371 * h, 0.0529 * h, 0.0613 * h]] {
            let mut g = Graph::new(Unit::Millimetre);
            let local = build(&mut g)?;
            let root = if m == [0.0; 3] { local } else { g.add(Node::Transform(Transform::new(local).moved(m)))? };
            let moved = exact.map(|e| move |p: [f64; 3]| e([0, 1, 2].map(|a| p[a] - m[a])));
            match &moved {
                Some(e) => tally(&mut t, &g, root, h, Some(e), tolerance)?,
                None => tally(&mut t, &g, root, h, None, tolerance)?,
            }
        }
        print(&format!("{name} h {h}, three placements"), &t, tolerance, exact.is_some());
    }
    for (name, label, h) in [("m3_bracket", "m3", 0.5), ("m1_radial_impeller", "m1", 1.0)] {
        let (graph, root) = golden(name)?;
        let tolerance = diagonal(&graph, root, h)? * 1e-9;
        let mut t = Tally::default();
        tally(&mut t, &graph, root, h, None, tolerance)?;
        print(&format!("{label} h {h}"), &t, tolerance, false);
    }
    Ok(())
}
