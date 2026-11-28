//! Q30c: at every leaf voxel's centre within the band, the stage by which φ is shown to be
//! the distance to the boundary (`stampino::q30c`, the patched copy's): 1 by the other
//! terms' values, 2 by the deciding term's nearest point, or not, its nearest point hidden or
//! the deciding term no distance. Counted within the band, the values an offset's result
//! takes, and within 1 and 0.5, a shell's wall and an offset's sign. Where the solid is one
//! box, each φ shown is set against the box's exact distance. Q29a's fixtures at three
//! placements, M3's bracket and M1's impeller. `time <m1|m3> <evaluate|stages>` is timed by
//! the caller (`timed.py`).

use std::collections::BTreeMap;

use stampino::q30c::Stage;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{CircularPattern, Cylinder, Difference, Extrusion, Graph, Intersection, Node, NodeId, Transform, Union};

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type Build = fn(&mut Graph) -> Result<NodeId, BoxError>;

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

/// A golden graph, as read from the repository.
fn golden(name: &str) -> Result<(Graph, NodeId), BoxError> {
    let path = format!("{}/../../crates/stampino/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
    Ok(stampino_param::read(&std::fs::read(path)?)?)
}

/// The exact distance from `p` to the box from `lo` to `hi`.
fn box_sdf(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> f64 {
    let q: [f64; 3] = [0, 1, 2].map(|a| (p[a] - 0.5 * (lo[a] + hi[a])).abs() - 0.5 * (hi[a] - lo[a]));
    q.iter().map(|x| x.max(0.0).powi(2)).sum::<f64>().sqrt() + q[0].max(q[1]).max(q[2]).min(0.0)
}

/// The layers counted, by their half-width in voxels; `None` the band.
const LAYERS: [(&str, Option<f64>); 3] = [("band", None), ("within 1", Some(1.0)), ("within 0.5", Some(0.5))];

/// Counts by layer and stage, and the shown φ off the exact distance past 10⁻⁹ of a voxel.
#[derive(Default)]
struct Tally {
    by: BTreeMap<(&'static str, Stage), u64>,
    wrong: u64,
    worst: f64,
}

fn tally(t: &mut Tally, graph: &Graph, root: NodeId, h: f64, boxed: Option<([f64; 3], [f64; 3])>) -> Result<(), BoxError> {
    let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
    let band = settings.band_width();
    for (p, phi, stage) in stampino::q30c::stages(graph, root, &settings, band)? {
        for (name, within) in LAYERS {
            if within.is_none_or(|w| phi.abs() < w) {
                *t.by.entry((name, stage)).or_insert(0) += 1;
            }
        }
        if let (Some((lo, hi)), Stage::Values | Stage::Witness) = (boxed, stage) {
            let off = (phi - box_sdf(p, lo, hi)).abs() / h;
            t.worst = t.worst.max(off);
            t.wrong += u64::from(off > 1e-9);
        }
    }
    Ok(())
}

fn print(name: &str, t: &Tally) {
    for (layer, _) in LAYERS {
        let n = |s: Stage| t.by.get(&(layer, s)).copied().unwrap_or(0);
        let all: u64 = [Stage::Values, Stage::Witness, Stage::Hidden, Stage::NotDistance].iter().map(|&s| n(s)).sum();
        #[expect(clippy::cast_precision_loss, reason = "counts far below 2^52")]
        let share = |k: u64| 100.0 * k as f64 / all.max(1) as f64;
        println!(
            "{name} {layer}: {all} voxels, values {} ({:.3}%), witness {} ({:.3}%), hidden {} ({:.3}%), no distance {} ({:.3}%)",
            n(Stage::Values), share(n(Stage::Values)), n(Stage::Witness), share(n(Stage::Witness)),
            n(Stage::Hidden), share(n(Stage::Hidden)), n(Stage::NotDistance), share(n(Stage::NotDistance))
        );
    }
    println!("{name} shown against the exact distance: {} off past 1e-9 voxels, the largest {:e}", t.wrong, t.worst);
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("time") {
        let (which, what) = (args.get(2).ok_or("time <m1|m3> <evaluate|stages>")?, args.get(3).ok_or("what")?);
        let (name, h) = if which == "m1" { ("m1_radial_impeller", 1.0) } else { ("m3_bracket", 0.5) };
        let (graph, root) = golden(name)?;
        let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
        if what == "stages" {
            let n = stampino::q30c::stages(&graph, root, &settings, settings.band_width())?.len();
            println!("{which} h {h} stages: {n} voxels");
        } else {
            let sdf = evaluate(&graph, root, &settings)?;
            println!("{which} h {h} evaluate: {} leaves", sdf.grid.topology().leaf_count());
        }
        return Ok(());
    }
    let small: [(&str, Build, Option<([f64; 3], [f64; 3])>); 6] = [
        ("stack", stack, Some(([-2.0, -2.0, -2.0], [2.0, 2.0, 2.0]))),
        ("edge", edge, None),
        ("flush", flush, None),
        ("coplanar", coplanar, Some(([0.0, -2.0, -2.0], [2.0, 2.0, 2.0]))),
        ("ring", ring, Some(([-2.0, -2.0, -1.0], [2.0, 2.0, 1.0]))),
        ("boss", boss, None),
    ];
    let h = 0.25;
    for (name, build, boxed) in small {
        let mut t = Tally::default();
        for m in [[0.0; 3], [0.5 * h; 3], [0.0371 * h, 0.0529 * h, 0.0613 * h]] {
            let mut g = Graph::new(Unit::Millimetre);
            let local = build(&mut g)?;
            let root = if m == [0.0; 3] { local } else { g.add(Node::Transform(Transform::new(local).moved(m)))? };
            let moved = boxed.map(|(lo, hi)| ([0, 1, 2].map(|a| lo[a] + m[a]), [0, 1, 2].map(|a| hi[a] + m[a])));
            tally(&mut t, &g, root, h, moved)?;
        }
        print(&format!("{name} h {h}, three placements"), &t);
    }
    for (name, label, h) in [("m3_bracket", "m3", 0.5), ("m1_radial_impeller", "m1", 1.0)] {
        let (graph, root) = golden(name)?;
        let mut t = Tally::default();
        tally(&mut t, &graph, root, h, None)?;
        print(&format!("{label} h {h}"), &t);
    }
    Ok(())
}
