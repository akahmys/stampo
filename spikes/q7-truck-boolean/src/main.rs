//! Q7's spike (ROADMAP.md §3): can truck-shapeops build M1's volute, a scroll less a scroll
//! and a cylinder, as a B-rep?
//!
//! `q7-truck-boolean <mode> <wall> <room> <tolerance> [<name>]`: the volute of
//! tests/acceptance.rs, its wall and its room's radius given, the outer scroll less the
//! passage, then less the room, by truck-shapeops' `and` with the second operand turned
//! inside out, at the tolerance given. The mode `volute` is M1's; `overhang` turns the
//! passage a hundredth of a radian past the outer scroll's ends, so that no faces of the two
//! lie in one plane; `room` takes the outer scroll less the room alone; `box` takes the outer
//! scroll less a box across its far side, planes against its fitted sides alone, for the
//! room; `control` takes, for comparison, a circle's extrusion, its faces truck's own sweeps,
//! less the same box. One line: whether each difference was made, its time, its shells and
//! faces, whether its triangulation is closed and oriented, its volume by that
//! triangulation, and how far the triangulation's points lie from the nearest of the
//! operands' surfaces. Given a name, the three operands and the result are written as STEP
//! to `target/step/<name>-*.stp` for `check.tcl`, and the difference is made a second time
//! and its STEP data compared.

use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::{PI, TAU};
use std::time::Instant;

use stampino::Unit;
use stampino_brep::brep;
use stampino_param::{Curve, Cylinder, Extrusion, Graph, Law, Node, NodeId, Profile, Scroll, Value};
use truck_meshalgo::prelude::{MeshableShape, MeshedShape, OptimizingFilter, PolygonMesh};
use truck_modeling::{Shell, Solid};
use truck_topology::shell::ShellCondition;

type BoxError = Box<dyn Error>;

/// The volute's laws and turn, as tests/acceptance.rs has them.
const RHO: [f64; 2] = [46.0, 54.0];
const RADIUS: [f64; 2] = [4.0, 9.0];
const Z: f64 = 4.0;
const TURN: f64 = 1.9 * PI;

/// The triangulation's tolerance for the checks: M1's outer scroll at 0.1 took 0.74 s
/// (crates/stampino-brep/tests/write.rs).
const MESH_TOLERANCE: f64 = 0.1;

/// A regular 24-gon of radius 1 about the origin, anticlockwise.
fn polygon() -> Vec<[f64; 2]> {
    (0..24_u32).map(|k| f64::from(k) * PI / 12.0).map(|a| [a.cos(), a.sin()]).collect()
}

fn law(graph: &mut Graph, [from, to]: [f64; 2]) -> Result<NodeId, BoxError> {
    Ok(graph.add(Node::Law(Law::linear(from, to)))?)
}

/// The one solid stampino-brep makes of `root`.
fn solid(graph: &Graph, root: NodeId) -> Result<Solid, BoxError> {
    let brep = brep(graph, root, Unit::Millimetre)?;
    match brep.solids() {
        [solid] => Ok(solid.clone()),
        other => Err(format!("{} solids", other.len()).into()),
    }
}

/// The scroll grown by `grow` beyond the passage, turned `overhang` further at each end, its
/// laws carried on so that its surface within the volute's turn is the same.
fn scroll(grow: f64, overhang: f64) -> Result<Solid, BoxError> {
    let mut graph = Graph::new();
    let past = |[a, b]: [f64; 2]| {
        let slope = (b - a) / TURN;
        [a - slope * overhang, b + slope * overhang]
    };
    let centre = law(&mut graph, past(RHO))?;
    let scale = law(&mut graph, past([RADIUS[0] + grow, RADIUS[1] + grow]))?;
    let span = [Value::Number(-overhang), Value::Number(TURN + overhang)];
    let root = graph.add(Node::Scroll(Scroll::new(
        Profile::Polygon(polygon()),
        [centre, scale],
        Z,
        span,
        1.5,
    )))?;
    solid(&graph, root)
}

/// The room: a cylinder of `radius`, 3 up and down from the passage's centre.
fn room(radius: f64) -> Result<Solid, BoxError> {
    let mut graph = Graph::new();
    let root = graph.add(Node::Cylinder(Cylinder::new(radius, Z - 3.0, Z + 3.0)))?;
    solid(&graph, root)
}

/// `a` less `b`: truck-shapeops' `and` of `a` and `b` turned inside out.
fn less(a: &Solid, b: &Solid, tolerance: f64) -> (Option<Solid>, f64) {
    let mut b = b.clone();
    b.not();
    let start = Instant::now();
    let result = truck_shapeops::and(a, &b, tolerance);
    (result, start.elapsed().as_secs_f64())
}

fn mesh_at(shell: &Shell, tolerance: f64) -> PolygonMesh {
    let mut mesh = shell.triangulation(tolerance).to_polygon();
    mesh.put_together_same_attrs(truck_modeling::TOLERANCE);
    mesh
}

/// Directed edges of a triangulation without their reverse, and directed edges more than
/// once: closed and oriented when both are none (crates/stampino-brep/tests/write.rs).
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

fn signed_volume(mesh: &PolygonMesh) -> f64 {
    let p = mesh.positions();
    let mut sum = 0.0;
    for face in mesh.face_iter() {
        for k in 1..face.len() - 1 {
            let (a, b, c) = (p[face[0].pos], p[face[k].pos], p[face[k + 1].pos]);
            sum += a.x * (b.y * c.z - b.z * c.y) - a.y * (b.x * c.z - b.z * c.x)
                + a.z * (b.x * c.y - b.y * c.x);
        }
    }
    sum / 6.0
}

/// How far `p` lies from the surface of the scroll grown by `grow`: its sides by s times the
/// profile's distance in the point's half-plane at the angle's fraction t of the turn (the
/// field within the turn, crates/stampino-brep/tests/write.rs), or its end planes θ = 0 and
/// θ = 1.9π, where the point lies within the end's profile.
fn from_scroll(p: [f64; 3], grow: f64) -> f64 {
    let alpha = p[1].atan2(p[0]).rem_euclid(TAU);
    let alpha = if alpha > 0.5 * (TURN + TAU) { alpha - TAU } else { alpha };
    let at = |t: f64, [a, b]: [f64; 2]| a + t * (b - a);
    let profile = polygon();
    let side = |t: f64| {
        let (rho, s) = (at(t, RHO), at(t, [RADIUS[0] + grow, RADIUS[1] + grow]));
        let r = p[0].hypot(p[1]);
        s * stampino::sdf::polygon([(r - rho) / s, (p[2] - Z) / s], &profile)
    };
    let t = (alpha / TURN).clamp(0.0, 1.0);
    let mut d = side(t).abs();
    for (end, angle) in [(0.0, 0.0), (1.0, TURN)] {
        // The distance to the end's plane, and whether the foot lies within the profile.
        let (c, s) = (f64::cos(angle), f64::sin(angle));
        let off = -p[0] * s + p[1] * c;
        let along = p[0] * c + p[1] * s;
        let (rho, scale) = (at(end, RHO), at(end, [RADIUS[0] + grow, RADIUS[1] + grow]));
        let inside = scale * stampino::sdf::polygon([(along - rho) / scale, (p[2] - Z) / scale], &profile);
        if inside <= 1e-6 && along > 0.0 {
            d = d.min(off.abs());
        }
    }
    d
}

/// A box across the outer scroll at θ = π, from x −70 to −40, y −5 to 5 and z 0 to 20.
fn cuboid() -> Solid {
    use truck_modeling::{Point3, Vector3, builder};
    let v = builder::vertex(Point3::new(-70.0, -5.0, 0.0));
    let e = builder::tsweep(&v, 30.0 * Vector3::unit_x());
    let f = builder::tsweep(&e, 10.0 * Vector3::unit_y());
    builder::tsweep(&f, 20.0 * Vector3::unit_z())
}

/// A circle of radius 8 about (−40, 0), extruded from z 1 to 8.
fn extrusion() -> Result<Solid, BoxError> {
    let mut graph = Graph::new();
    let circle = Profile::Curve(graph.add(Node::Curve(Curve::circle([-40.0, 0.0], 8.0)))?);
    let root = graph.add(Node::Extrusion(Extrusion::of(circle, 1.0, 8.0)))?;
    solid(&graph, root)
}

/// How far `p` lies from the room's surface.
fn from_room(p: [f64; 3], radius: f64) -> f64 {
    stampino::sdf::cylinder(p, radius, Z - 3.0, Z + 3.0).abs()
}

/// The STEP text of a solid as truck writes it, and its data section alone: the header holds
/// the time of writing.
fn step_of(solid: &Solid) -> (String, String) {
    let text = truck_stepio::out::CompleteStepDisplay::new(
        truck_stepio::out::StepModel::from(&solid.compress()),
        Default::default(),
    )
    .to_string();
    let data = text.split_once("DATA;").map_or_else(String::new, |(_, d)| d.to_owned());
    (text, data)
}

fn keep(name: &str, text: &str) -> Result<(), BoxError> {
    std::fs::create_dir_all("target/step")?;
    std::fs::write(format!("target/step/{name}.stp"), text)?;
    Ok(())
}

fn faces(solid: &Solid) -> usize {
    solid.boundaries().iter().map(|s| s.len()).sum()
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [wall, radius, tolerance] = [1, 2, 3].map(|k| args.get(k).and_then(|a| a.parse::<f64>().ok()));
    let (Some(mode), Some(wall), Some(radius), Some(tolerance)) = (args.first(), wall, radius, tolerance) else {
        return Err("usage: q7-truck-boolean <mode> <wall> <room> <tolerance> [<name>]".into());
    };
    let overhang = match mode.as_str() {
        "overhang" => 0.01,
        "volute" | "room" | "box" | "control" => 0.0,
        _ => return Err(format!("no mode {mode}").into()),
    };
    let name = args.get(4);
    let room = if mode == "box" || mode == "control" { cuboid() } else { room(radius)? };
    let outer = if mode == "control" { extrusion()? } else { scroll(wall, 0.0)? };
    let passage = scroll(0.0, overhang)?;
    print!("{mode} wall {wall} room {radius} tol {tolerance}:");
    let (shell, first) = if matches!(mode.as_str(), "room" | "box" | "control") {
        (Some(outer.clone()), 0.0)
    } else {
        less(&outer, &passage, tolerance)
    };
    let Some(shell) = shell else {
        println!(" outer less passage: None in {first:.2} s");
        return Ok(());
    };
    print!(" outer less passage {first:.2} s, {} shells {} faces;", shell.boundaries().len(), faces(&shell));
    let (volute, second) = less(&shell, &room, tolerance);
    let Some(volute) = volute else {
        println!(" less room: None in {second:.2} s");
        return Ok(());
    };
    let closed = volute.boundaries().iter().all(|s| s.shell_condition() == ShellCondition::Closed);
    print!(
        " less room {second:.2} s, {} shells {} faces, closed {closed};",
        volute.boundaries().len(),
        faces(&volute)
    );
    let (mut volume, mut worst, mut open, mut points) = (0.0, 0.0_f64, (0, 0), 0);
    for shell in volute.boundaries() {
        let mesh = mesh_at(shell, MESH_TOLERANCE);
        let h = holes(&mesh);
        open = (open.0 + h.0, open.1 + h.1);
        volume += signed_volume(&mesh);
        points += mesh.positions().len();
        // The control's operands are not the scrolls the distance is taken from.
        for q in mesh.positions().iter().filter(|_| mode != "control") {
            let p = [q.x, q.y, q.z];
            let d = from_scroll(p, wall).min(from_scroll(p, 0.0)).min(from_room(p, radius));
            worst = worst.max(d);
        }
    }
    println!(
        " mesh at {MESH_TOLERANCE}: {points} points, holes {open:?}, volume {volume:.3}, worst distance {worst:.3e}"
    );
    if let Some(name) = name {
        for (part, solid) in [("outer", &outer), ("passage", &passage), ("room", &room), ("volute", &volute)] {
            keep(&format!("{name}-{part}"), &step_of(solid).0)?;
        }
        let again = less(&outer, &passage, tolerance).0.and_then(|s| less(&s, &room, tolerance).0);
        let same = again.is_some_and(|v| step_of(&v).1 == step_of(&volute).1);
        println!("  STEP written; made again, the same data: {same}");
    }
    Ok(())
}
