//! Q7's second spike (ROADMAP.md §3): can arris build M1's volute, a scroll less a scroll and
//! a cylinder, from the STEP stampino writes?
//!
//! `q7-arris <mode>`: the operands of tests/acceptance.rs's volute, the wall 3 and the room
//! 46, written as STEP by stampino-brep (truck), read by arris, and cut by `arris::ops::cut`.
//! The modes are Q7's first spike's (`spikes/q7-truck-boolean`), so that the two compare:
//! `volute`, the outer scroll less the passage, then less the room; `overhang`, the passage
//! turned a hundredth of a radian past the outer scroll's ends; `room`, the outer scroll less
//! the room alone; `box`, the outer scroll less a box across its far side; `control`, a
//! circle's extrusion less the same box. The box is arris's own. One line for each cut: its
//! result or arris's refusal, its time, its faces and its volume by arris. The operands and
//! the result are written to `target/step/<mode>-*.stp` for `check.tcl`; the cuts are then
//! made again from the operands read again, and the result's STEP compared, and the first
//! cut made again in its own model from its operands.

use std::error::Error;
use std::f64::consts::PI;
use std::time::Instant;

use arris::io::step::{self, ReadOptions};
use arris::math::{Control, Point3};
use arris::ops::{cut, measure::mass_properties, primitive_box};
use arris::topo::{Body, Model};
use stampino::Unit;
use stampino_brep::brep;
use stampino_param::{Curve, Cylinder, Extrusion, Graph, Law, Node, NodeId, Profile, Scroll, Value};

type BoxError = Box<dyn Error>;

/// The volute's laws and turn, as tests/acceptance.rs has them.
const RHO: [f64; 2] = [46.0, 54.0];
const RADIUS: [f64; 2] = [4.0, 9.0];
const Z: f64 = 4.0;
const TURN: f64 = 1.9 * PI;
const WALL: f64 = 3.0;
const ROOM: f64 = 46.0;

/// A regular 24-gon of radius 1 about the origin, anticlockwise.
fn polygon() -> Vec<[f64; 2]> {
    (0..24_u32).map(|k| f64::from(k) * PI / 12.0).map(|a| [a.cos(), a.sin()]).collect()
}

fn law(graph: &mut Graph, [from, to]: [f64; 2]) -> Result<NodeId, BoxError> {
    Ok(graph.add(Node::Law(Law::linear(from, to)))?)
}

/// The STEP stampino writes for `root`.
fn step_of(graph: &Graph, root: NodeId) -> Result<String, BoxError> {
    Ok(brep(graph, root, Unit::Millimetre)?.step()?)
}

/// The scroll grown by `grow` beyond the passage, turned `overhang` further at each end.
fn scroll(grow: f64, overhang: f64) -> Result<String, BoxError> {
    let mut graph = Graph::new();
    let past = |[a, b]: [f64; 2]| {
        let slope = (b - a) / TURN;
        [a - slope * overhang, b + slope * overhang]
    };
    let centre = law(&mut graph, past(RHO))?;
    let scale = law(&mut graph, past([RADIUS[0] + grow, RADIUS[1] + grow]))?;
    let span = [Value::Number(-overhang), Value::Number(TURN + overhang)];
    let profile = Profile::Polygon(polygon());
    let root = graph.add(Node::Scroll(Scroll::new(profile, [centre, scale], Z, span, 1.5)))?;
    step_of(&graph, root)
}

/// The room: a cylinder of radius 46, 3 up and down from the passage's centre.
fn room() -> Result<String, BoxError> {
    let mut graph = Graph::new();
    let root = graph.add(Node::Cylinder(Cylinder::new(ROOM, Z - 3.0, Z + 3.0)))?;
    step_of(&graph, root)
}

/// A circle of radius 8 about (−40, 0), extruded from z 1 to 8.
fn extrusion() -> Result<String, BoxError> {
    let mut graph = Graph::new();
    let circle = Profile::Curve(graph.add(Node::Curve(Curve::circle([-40.0, 0.0], 8.0)))?);
    let root = graph.add(Node::Extrusion(Extrusion::of(circle, 1.0, 8.0)))?;
    step_of(&graph, root)
}

/// The one solid arris reads from `text`, or its refusal.
fn read(m: &mut Model, text: &str) -> Result<Body, BoxError> {
    let read = step::read(m, text, &ReadOptions::default(), &Control::NONE)?;
    match read.solids.as_slice() {
        [solid] => match &solid.result {
            Ok(body) => Ok(body.body),
            Err(refusal) => Err(format!("refused: {refusal:?}").into()),
        },
        other => Err(format!("{} solids", other.len()).into()),
    }
}

fn keep(name: &str, text: &str) -> Result<(), BoxError> {
    std::fs::create_dir_all("target/step")?;
    std::fs::write(format!("target/step/{name}.stp"), text)?;
    Ok(())
}

/// The operands' STEP: the first, then each taken from it in turn; a `None` is arris's box.
fn operands(mode: &str) -> Result<(String, Vec<Option<String>>), BoxError> {
    Ok(match mode {
        "volute" => (scroll(WALL, 0.0)?, vec![Some(scroll(0.0, 0.0)?), Some(room()?)]),
        "overhang" => (scroll(WALL, 0.0)?, vec![Some(scroll(0.0, 0.01)?), Some(room()?)]),
        "room" => (scroll(WALL, 0.0)?, vec![Some(room()?)]),
        "box" => (scroll(WALL, 0.0)?, vec![None]),
        "control" => (extrusion()?, vec![None]),
        _ => return Err(format!("no mode {mode}").into()),
    })
}

/// The cuts made in a model of their own, each line printed when `say`: the result's STEP, or
/// `None` at the first refusal.
fn cuts(first: &str, tools: &[Option<String>], say: bool) -> Result<Option<String>, BoxError> {
    let mut m = Model::default();
    let none = Control::NONE;
    let mut body = read(&mut m, first)?;
    let mut once = None;
    for (k, tool) in tools.iter().enumerate() {
        let tool = match tool {
            Some(text) => read(&mut m, text)?,
            None => primitive_box(&mut m, Point3::new(-70.0, -5.0, 0.0), Point3::new(-40.0, 5.0, 20.0), &none)?.0,
        };
        let start = Instant::now();
        let made = cut(&mut m, body, tool, &none);
        let time = start.elapsed().as_secs_f64();
        match made {
            Ok((result, _)) => {
                once.get_or_insert((body, tool, result));
                if say {
                    let volume = mass_properties(&m, result, &none).map(|p| p.volume);
                    println!("  cut {k}: {} faces in {time:.2} s, volume {volume:?}", m.faces(result)?.len());
                }
                body = result;
            }
            Err(e) => {
                if say {
                    println!("  cut {k}: refused in {time:.2} s: {e:?}");
                }
                return Ok(None);
            }
        }
    }
    // The first cut made again in the same model from its operands, which must be as they were.
    if let (true, Some((target, tool, result))) = (say, once) {
        let again = cut(&mut m, target, tool, &none).map(|(b, _)| mass_properties(&m, b, &none).map(|p| p.volume));
        let before = mass_properties(&m, result, &none).map(|p| p.volume);
        println!("  cut 0 again in the same model: {again:?}, first {before:?}");
    }
    Ok(Some(step::write(&m, &[body])?))
}

fn main() -> Result<(), BoxError> {
    let mode = std::env::args().nth(1).ok_or("usage: q7-arris <mode>")?;
    let (first, tools) = operands(&mode)?;
    keep(&format!("{mode}-a"), &first)?;
    for (k, tool) in tools.iter().enumerate() {
        if let Some(text) = tool {
            keep(&format!("{mode}-t{k}"), text)?;
        }
    }
    println!("{mode}:");
    let Some(result) = cuts(&first, &tools, true)? else { return Ok(()) };
    keep(&format!("{mode}-result"), &result)?;
    let again = cuts(&first, &tools, false)?;
    println!("  STEP written; made again from the operands read again, the same text: {}", again.as_deref() == Some(&result));
    Ok(())
}
