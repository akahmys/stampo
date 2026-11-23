//! Q26: a TPMS sheet's shell whose Hermite data fails as `NoNormal`.
//!
//! For each fixture the shell's Hermite data is asked for. HEAD's build prints whether it is
//! made or the error; the patched copy's, built with `instrumented`, records every crossing
//! that would have been `NoNormal`, gives it a stand-in, and prints them counted by where
//! the normal was lost and what decided the crossing, with each one's evidence.

use std::collections::BTreeMap;

use stampino::{Settings, Unit, evaluate};
use stampino_param::{Cylinder, Extrusion, Graph, Node, NodeId, Shell, Tpms, TpmsKind, Transform};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

fn sheet(graph: &mut Graph, kind: TpmsKind) -> Result<NodeId, BoxError> {
    let square = vec![[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]];
    let cube = graph.add(Node::Extrusion(Extrusion::new(square, -2.0, 5.0)))?;
    Ok(graph.add(Node::Tpms(Tpms::new(kind, cube, 4.0, 1.0)))?)
}

/// A miss as printed, and its evidence for the inner surface: whether `inner_normal`'s
/// direction points against the edge, and the solid's φ and the mesh's distance there.
struct Miss {
    line: String,
    against: bool,
    solid_phi: f64,
    mesh: f64,
}

#[cfg(feature = "instrumented")]
fn misses() -> Vec<Miss> {
    stampino::q26_misses()
        .into_iter()
        .map(|m| {
            let along = m.face_normal.map_or(0.0, |n| n[m.axis]);
            // A normal points out of the inside end: along +axis where the lower end is inside.
            let against = if m.inside { along <= 0.0 } else { along >= 0.0 };
            Miss {
                line: format!(
                    "{}|{}|v {:?} axis {} inside {}|p {:?}|value {:e}|solid φ {:e}|mesh {:e}|away {:?}",
                    m.site, m.kind, m.v, m.axis, m.inside, m.p, m.value, m.solid_phi, m.mesh, m.face_normal
                ),
                against,
                solid_phi: m.solid_phi,
                mesh: m.mesh,
            }
        })
        .collect()
}

#[cfg(not(feature = "instrumented"))]
fn misses() -> Vec<Miss> {
    Vec::new()
}

fn measure(name: &str, graph: &Graph, root: NodeId, h: f64, t: f64) -> Result<(), BoxError> {
    let started = std::time::Instant::now();
    let _ = misses();
    let settings = Settings::new(h, 3)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let made = evaluate(graph, root, &settings);
    let found = misses();
    let outcome = match &made {
        Ok(sdf) => format!("made, {} crossings", sdf.hermite.as_ref().map_or(0, |set| set.crossings().len())),
        Err(e) => format!("refused: {e:?}"),
    };
    let mut by: BTreeMap<String, usize> = BTreeMap::new();
    for m in &found {
        let key: Vec<&str> = m.line.splitn(3, '|').take(2).collect();
        *by.entry(key.join(" by ")).or_default() += 1;
    }
    let against = found.iter().filter(|m| m.against).count();
    let farthest_phi = found.iter().map(|m| m.solid_phi.abs()).fold(0.0, f64::max);
    let nearest_mesh = found.iter().map(|m| m.mesh).fold(f64::INFINITY, f64::min);
    let past_half = found.iter().filter(|m| m.mesh > 0.5 * t).count();
    println!(
        "{name}: {outcome}; {} would-be NoNormal, {by:?}; {against} with inner_normal against the \
         edge; the solid's |φ| {farthest_phi:e} at most; the mesh {nearest_mesh:e} away at least, \
         {past_half} past t/2; {:.2} s",
        found.len(),
        started.elapsed().as_secs_f64()
    );
    for m in found.iter().take(6) {
        println!("  {}", m.line);
    }
    Ok(())
}

fn main() -> Result<(), BoxError> {
    println!("Q26, {} build", if cfg!(feature = "instrumented") { "the patched copy's" } else { "HEAD's" });
    let small = std::env::args().any(|a| a == "--small");
    let mut graph = Graph::new(Unit::Millimetre);
    let gyroid = sheet(&mut graph, TpmsKind::Gyroid)?;
    let finding = graph.add(Node::Shell(Shell::new(gyroid, 0.2)))?;
    measure("(a) gyroid hollowed to 0.2, h 0.5", &graph, finding, 0.5, 0.2)?;
    if small {
        return Ok(());
    }
    measure("(b) gyroid hollowed to 0.2, h 0.25", &graph, finding, 0.25, 0.2)?;
    for t in [0.1, 0.4] {
        let root = graph.add(Node::Shell(Shell::new(gyroid, t)))?;
        measure(&format!("(c) gyroid hollowed to {t}, h 0.5"), &graph, root, 0.5, t)?;
    }
    for (label, kind) in [("Schwarz's D", TpmsKind::Diamond), ("Schwarz's P", TpmsKind::SchwarzP)] {
        let s = sheet(&mut graph, kind)?;
        let root = graph.add(Node::Shell(Shell::new(s, 0.2)))?;
        measure(&format!("(d) {label} hollowed to 0.2, h 0.5"), &graph, root, 0.5, 0.2)?;
    }
    let c = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 8.0)))?;
    let moved = graph.add(Node::Transform(Transform::new(c).moved([0.03, 0.07, 0.11])))?;
    let root = graph.add(Node::Shell(Shell::new(moved, 1.0)))?;
    measure("(e) cylinder hollowed to 1, h 0.25", &graph, root, 0.25, 1.0)?;
    Ok(())
}
