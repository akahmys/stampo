//! Q26: a TPMS sheet's shell whose Hermite data fails as `NoNormal`.
//!
//! For each fixture the shell's Hermite data is asked for. HEAD's build prints whether it is
//! made or the error; the patched copy's, built with `instrumented`, records every crossing
//! that would have been `NoNormal`, gives it a stand-in, and prints them counted by where
//! the normal was lost and what decided the crossing, with each one's evidence.

use std::collections::BTreeMap;

use stampino::{Settings, Unit, evaluate};
use std::f64::consts::PI;

use brodo::hermite::Hermite;
use brodo::tree::Axis;
use stampino_param::{
    Curve, Cylinder, Extrusion, Graph, Law, MeridionalMap, Node, NodeId, OnMap, Profile, Ruled,
    Scroll, Shell, Thickening, Tpms, TpmsKind, Transform, Union, Value,
};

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

type Crossings = BTreeMap<([i32; 3], usize), (f32, [f32; 3])>;

const LENGTH: f64 = 1.386_294_361_119_890_6;

fn blade(graph: &mut Graph, thickness: f64) -> Result<NodeId, BoxError> {
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, 0.3 * LENGTH]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(Law::constant(thickness)))?;
    Ok(graph.add(Node::Thickening(Thickening::new(surface, law, 1.5)))?)
}

fn scroll(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)))?;
    let rho = graph.add(Node::Law(Law::linear(10.0, 12.5)))?;
    let scale = graph.add(Node::Law(Law::linear(1.0, 2.5)))?;
    Ok(graph.add(Node::Scroll(Scroll::new(
        Profile::Curve(circle),
        [rho, scale],
        0.0,
        [Value::Number(0.0), Value::Number(1.5 * PI)],
        1.5,
    )))?)
}

/// `shell.rs`'s L, the union of two boxes 10 by 3, 8 high.
fn ell(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let x = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 3.0], [0.0, 3.0]];
    let y = vec![[0.0, 0.0], [3.0, 0.0], [3.0, 10.0], [0.0, 10.0]];
    let a = graph.add(Node::Extrusion(Extrusion::new(x, 0.0, 8.0)))?;
    let b = graph.add(Node::Extrusion(Extrusion::new(y, 0.0, 8.0)))?;
    Ok(graph.add(Node::Union(Union::new(vec![a, b])))?)
}

fn crossings(set: &Hermite) -> Result<Crossings, BoxError> {
    let t = set.topology();
    let mut out = BTreeMap::new();
    for n in t.leaf_numbers() {
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                if let Some(c) = set.crossings().get(n, a, i) {
                    out.insert((v, axis), (c.fraction, c.normal));
                }
            }
        }
    }
    Ok(out)
}

fn angle(a: [f32; 3], b: [f32; 3]) -> f64 {
    let (a, b) = (a.map(f64::from), b.map(f64::from));
    let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    cross.iter().map(|c| c * c).sum::<f64>().sqrt().atan2(dot)
}

#[cfg(feature = "instrumented")]
fn set_k2(mode: u8) {
    stampino::q26_set_k2(mode);
}

#[cfg(not(feature = "instrumented"))]
fn set_k2(_: u8) {}

/// One build of `root` with K2f `on`: its grid, its crossings and its misses.
fn build(graph: &Graph, root: NodeId, h: f64, mode: u8) -> Result<(stampino::brodo::grid::Grid<f32>, Crossings, usize), BoxError> {
    set_k2(mode);
    let _ = misses();
    let settings = Settings::new(h, 3)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(graph, root, &settings)?;
    let found = misses().len();
    let c = crossings(sdf.hermite.as_ref().ok_or("no Hermite data")?)?;
    Ok((sdf.grid, c, found))
}

/// K2f against HEAD's wall on one shell: the voxels of the box from `lo` to `hi` whose value
/// changes and by how much at most, the crossings that would be NoNormal, and the outer
/// crossings, at the operand's fraction, whose normal lies past 5e-10 rad off the operand's.
fn compare(name: &str, graph: &Graph, operand: NodeId, root: NodeId, h: f64, (lo, hi): ([f64; 3], [f64; 3])) -> Result<(), BoxError> {
    let started = std::time::Instant::now();
    let settings = Settings::new(h, 3)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let alone = crossings(evaluate(graph, operand, &settings)?.hermite.as_ref().ok_or("no Hermite data")?)?;
    let (g0, c0, m0) = build(graph, root, h, 0)?;
    for (label, mode) in [("K2f", 1), ("K2g", 2)] {
    let (g1, c1, m1) = build(graph, root, h, mode)?;
    set_k2(0);
    let (mut changed, mut most, mut voxels) = (0, 0.0_f64, 0);
    let v = |x: f64| (x / h).floor() as i32;
    for z in v(lo[2])..v(hi[2]) {
        for y in v(lo[1])..v(hi[1]) {
            for x in v(lo[0])..v(hi[0]) {
                voxels += 1;
                let (a, b) = (g0.value_at([x, y, z])?, g1.value_at([x, y, z])?);
                if a.to_bits() != b.to_bits() {
                    changed += 1;
                    most = most.max((f64::from(a) - f64::from(b)).abs());
                }
            }
        }
    }
    let off = |c: &Crossings| {
        let (mut judged, mut off) = (0, 0);
        for (edge, &(f, n)) in c {
            if let Some(&(af, an)) = alone.get(edge) {
                if (f64::from(af) - f64::from(f)).abs() <= 1e-14 {
                    judged += 1;
                    off += usize::from(angle(n, an) > 5e-10);
                }
            }
        }
        (judged, off)
    };
    let ((j0, o0), (j1, o1)) = (off(&c0), off(&c1));
    println!(
        "{label} {name}: {changed} of {voxels} voxels changed, by {most:e} at most; NoNormal {m0} -> {m1}; \
         outer crossings off {o0} of {j0} -> {o1} of {j1}; crossings {} -> {}; {:.2} s",
        c0.len(),
        c1.len(),
        started.elapsed().as_secs_f64()
    );
    }
    Ok(())
}

fn k2f() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let box_sheet = ([-6.0, -6.0, -3.0], [6.0, 6.0, 6.0]);
    let g = sheet(&mut graph, TpmsKind::Gyroid)?;
    let root = graph.add(Node::Shell(Shell::new(g, 0.2)))?;
    compare("(a) gyroid hollowed to 0.2, h 0.5", &graph, g, root, 0.5, box_sheet)?;
    let d = sheet(&mut graph, TpmsKind::Diamond)?;
    let root = graph.add(Node::Shell(Shell::new(d, 0.2)))?;
    compare("(d) Schwarz's D hollowed to 0.2, h 0.5", &graph, d, root, 0.5, box_sheet)?;
    let b = blade(&mut graph, 0.6)?;
    let root = graph.add(Node::Shell(Shell::new(b, 0.2)))?;
    compare("Q25 (b) blade 0.6 hollowed to 0.2, h 0.5", &graph, b, root, 0.5, ([-8.0, -8.0, -2.0], [8.0, 8.0, 5.0]))?;
    let sc = scroll(&mut graph)?;
    let root = graph.add(Node::Shell(Shell::new(sc, 0.3)))?;
    compare("Q25 (d) scroll hollowed to 0.3, h 0.5", &graph, sc, root, 0.5, ([-16.0, -16.0, -4.0], [16.0, 16.0, 4.0]))?;
    let l = ell(&mut graph)?;
    let root = graph.add(Node::Shell(Shell::new(l, 1.0)))?;
    compare("shell.rs's L hollowed to 1, h 0.25", &graph, l, root, 0.25, ([-2.0, -2.0, -2.0], [12.0, 12.0, 10.0]))?;
    let c = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 8.0)))?;
    let moved = graph.add(Node::Transform(Transform::new(c).moved([0.03, 0.07, 0.11])))?;
    let root = graph.add(Node::Shell(Shell::new(moved, 1.0)))?;
    compare("(e) cylinder hollowed to 1, h 0.25", &graph, moved, root, 0.25, ([-7.0, -7.0, -2.0], [7.0, 7.0, 10.0]))?;
    Ok(())
}

fn main() -> Result<(), BoxError> {
    println!("Q26, {} build", if cfg!(feature = "instrumented") { "the patched copy's" } else { "HEAD's" });
    if std::env::args().any(|a| a == "--k2f") {
        return k2f();
    }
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
