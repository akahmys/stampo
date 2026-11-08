//! Q11's spike (ROADMAP.md §3): does arris 0.9.1's `ops::common` intersect, and its
//! `transform` and `mirror` place, stampino's solids, valid to OpenCASCADE?
//!
//! `q11-arris-common <dir> [case…]`: each solid built by stampino-brep's own `brep`
//! (PLANNING.md §3.4), the two operands of an intersection as a union's two solids, in the
//! model `brep` built them in. Placements: each solid translated, turned about a slanted axis,
//! and mirrored in a slanted plane, by `arris::ops::transform` and `mirror`. Intersections:
//! pairs of solids, one operand placed by `transform` where the case says. One line for each
//! operation: its time, its faces, and how its faces map to its operands'. Every operand and
//! result is written to `<dir>/<case>*.stp` by `arris::io::step::write`, and `<dir>/cases.tcl`
//! lists them for `check.tcl`, with OpenCASCADE's own command for each placement. With cases
//! named, only those are run.

use std::collections::BTreeSet;
use std::error::Error;
use std::f64::consts::PI;
use std::fmt::Write as _;
use std::time::Instant;

use arris::io::step;
use arris::math::nalgebra::{Unit, UnitQuaternion};
use arris::math::{Control, Isometry, Point3, Reflection, Vec3};
use arris::ops::{common, mirror, transform};
use arris::topo::provenance::Origin;
use arris::topo::{Body, EntityId, FaceId, Model, Orientation, Provenance, Shape};
use stampino::Unit as Length;
use stampino_brep::Brep;
use stampino_param::{
    Curve, Cylinder, Extrusion, Graph, Law, MeridionalMap, Node, NodeId, OnMap, Profile,
    Representation, Revolution, Ruled, Scroll, Thickening, Union, Value,
};

type BoxError = Box<dyn Error>;

/// m′ from ρ = 1.5 to 6 on a disc: ln 4, as tests/occt.rs has it.
const LENGTH: f64 = 1.386_294_361_119_890_6;

/// The B-rep stampino-brep builds of `root`, in millimetres.
fn brep(graph: &Graph, root: NodeId) -> Result<Brep, BoxError> {
    match graph.representation(root)? {
        Representation::Brep(shape) => Ok(stampino_brep::brep(&shape, Length::Millimetre)?),
        Representation::SdfOnly(_) => Err("SDF only".into()),
    }
}

fn add(graph: &mut Graph, node: Node) -> Result<NodeId, BoxError> {
    Ok(graph.add(node)?)
}

fn cylinder(graph: &mut Graph, r: f64, z: [f64; 2]) -> Result<NodeId, BoxError> {
    add(graph, Node::Cylinder(Cylinder::new(r, z[0], z[1])))
}

/// The rectangle [x0, x1] × [y0, y1], anticlockwise, extruded over `z`.
fn block(graph: &mut Graph, [x0, x1, y0, y1]: [f64; 4], z: [f64; 2]) -> Result<NodeId, BoxError> {
    let rect = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    add(graph, Node::Extrusion(Extrusion::new(rect, z[0], z[1])))
}

/// An L of polygon, extruded from z = 0 to 2.
fn ell(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let l = vec![[0.0, 0.0], [4.0, 0.0], [4.0, 1.0], [1.0, 1.0], [1.0, 3.0], [0.0, 3.0]];
    add(graph, Node::Extrusion(Extrusion::new(l, 0.0, 2.0)))
}

/// A circle of radius 2 about (1, 1), extruded from z = −1 to 3.
fn disc(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let circle = add(graph, Node::Curve(Curve::circle([1.0, 1.0], 2.0)))?;
    add(graph, Node::Extrusion(Extrusion::of(Profile::Curve(circle), -1.0, 3.0)))
}

/// tests/occt.rs's hub, a polygon in (ρ, z) turned.
fn hub(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let hub = vec![[0.0, -3.0], [40.0, -3.0], [40.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
    add(graph, Node::Revolution(Revolution::new(hub)))
}

/// A circle of radius 1 about (ρ, z) = (3, 0) turned: a torus.
fn torus(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let ring = add(graph, Node::Curve(Curve::circle([3.0, 0.0], 1.0)))?;
    add(graph, Node::Revolution(Revolution::of(Profile::Curve(ring))))
}

/// tests/occt.rs's pattern's blade: θ = 0.7·m′ on the discs z = 0 and 3, ρ from 1.5 to 6,
/// thickened from 0.4 to 1.2.
fn blade(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let line = [[0.0, 0.0], [LENGTH, 0.7 * LENGTH]];
    let line = add(graph, Node::Curve(Curve::polyline(line.to_vec())))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = add(graph, Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = add(graph, Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(add(graph, Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = add(graph, Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = add(graph, Node::Law(Law::linear(0.4, 1.2)))?;
    add(graph, Node::Thickening(Thickening::new(surface, law, 1.0)))
}

/// M1's outer scroll, as tests/occt.rs has it: a 24-gon at ρ 46 to 54 scaled 7 to 12, at
/// z = 4, turned 0 to 1.9π.
fn scroll(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let gon: Vec<[f64; 2]> =
        (0..24_u32).map(|k| f64::from(k) * PI / 12.0).map(|a| [a.cos(), a.sin()]).collect();
    let centre = add(graph, Node::Law(Law::linear(46.0, 54.0)))?;
    let scale = add(graph, Node::Law(Law::linear(7.0, 12.0)))?;
    let angles = [Value::Number(0.0), Value::Number(1.9 * PI)];
    add(graph, Node::Scroll(Scroll::new(Profile::Polygon(gon), [centre, scale], 4.0, angles, 1.5)))
}

type Make = fn(&mut Graph) -> Result<NodeId, BoxError>;

fn plain_cylinder(graph: &mut Graph) -> Result<NodeId, BoxError> {
    cylinder(graph, 5.0, [0.0, 10.0])
}

/// The solids placed, by name.
const SOLIDS: [(&str, Make); 7] = [
    ("cylinder", plain_cylinder),
    ("ell", ell),
    ("disc", disc),
    ("hub", hub),
    ("torus", torus),
    ("blade", blade),
    ("scroll", scroll),
];

/// A turn by `angle` about the axis through `at` along `axis`.
fn turn(at: Vec3, axis: Vec3, angle: f64) -> Isometry {
    let q = UnitQuaternion::from_axis_angle(&Unit::new_normalize(axis), angle);
    Isometry::new(q, at - q * at)
}

/// The three placements: arris's motion, and OpenCASCADE's command moving the shape `m` so.
enum Motion {
    Rigid(Isometry),
    Mirror(Reflection),
}

fn motions() -> Result<Vec<(&'static str, Motion, String)>, BoxError> {
    let degrees = 0.7_f64.to_degrees();
    Ok(vec![
        (
            "translate",
            Motion::Rigid(Isometry::from_translation(Vec3::new(3.0, -2.0, 5.0))),
            "ttranslate m 3 -2 5".into(),
        ),
        (
            "rotate",
            Motion::Rigid(turn(Vec3::new(1.0, 2.0, 3.0), Vec3::new(1.0, 2.0, 3.0), 0.7)),
            format!("trotate m 1 2 3 1 2 3 {degrees:?}"),
        ),
        (
            "mirror",
            Motion::Mirror(Reflection::plane_through(
                Point3::new(1.0, 0.0, 0.0),
                Vec3::new(1.0, 1.0, 0.0),
            )?),
            "tmirror m 1 0 0 1 1 0".into(),
        ),
    ])
}

fn faces(m: &Model, body: Body) -> Result<Vec<FaceId>, BoxError> {
    Ok(m.faces(body)?.into_iter().map(|f| f.id).collect())
}

fn forward(id: impl Into<EntityId>) -> Shape {
    Shape::new(id, Orientation::Forward)
}

fn keep(dir: &str, name: &str, m: &Model, body: Body) -> Result<(), BoxError> {
    std::fs::write(format!("{dir}/{name}.stp"), step::write(m, &[body])?)?;
    Ok(())
}

/// Each solid placed by each motion: its time, its faces, and whether the k-th face of the
/// result is recorded as the k-th of the solid's, alone.
fn placements(dir: &str, only: &BTreeSet<String>, tcl: &mut String) -> Result<(), BoxError> {
    for (name, make) in SOLIDS {
        if !only.is_empty() && !only.contains(name) {
            continue;
        }
        let mut graph = Graph::new();
        let root = make(&mut graph)?;
        let start = Instant::now();
        let built = brep(&graph, root)?;
        let mut m = built.model().clone();
        let body = built.bodies()[0];
        let before = faces(&m, body)?;
        println!("{name}: built in {:.3} s, {} faces", start.elapsed().as_secs_f64(), before.len());
        keep(dir, name, &m, body)?;
        for (motion_name, motion, command) in motions()? {
            let start = Instant::now();
            let made = match &motion {
                Motion::Rigid(iso) => transform(&mut m, body, iso, &Control::NONE),
                Motion::Mirror(plane) => mirror(&mut m, body, plane, &Control::NONE),
            };
            let time = start.elapsed().as_secs_f64();
            let (moved, provenance) = match made {
                Ok(done) => done,
                Err(e) => {
                    println!("  {motion_name}: refused in {time:.3} s: {e:?}");
                    continue;
                }
            };
            let after = faces(&m, moved)?;
            let one_to_one = before.len() == after.len()
                && before.iter().zip(&after).all(|(b, a)| {
                    provenance.modified_from(forward(*b)).iter().map(|s| s.id).eq([EntityId::Face(*a)])
                });
            println!(
                "  {motion_name}: {} faces in {time:.3} s, face k from face k alone: {one_to_one}",
                after.len()
            );
            keep(dir, &format!("{name}-{motion_name}"), &m, moved)?;
            writeln!(tcl, "lappend moves [list {name} {motion_name} {{{command}}}]")?;
        }
        // The check's own reach: OpenCASCADE's motion a hundredth off arris's.
        if ["cylinder", "blade"].contains(&name) {
            writeln!(tcl, "lappend moves [list {name} translate {{ttranslate m 3.01 -2 5}} misplaced]")?;
        }
    }
    Ok(())
}

/// Whether every face of `result` is an operand's face kept whole or recorded in
/// `provenance` as made from one, as stampino-brep's names are kept (`kernel::names_after`).
fn named(operands: &BTreeSet<FaceId>, provenance: &Provenance, result: &[FaceId]) -> bool {
    let mut made = BTreeSet::new();
    for output in provenance.outputs() {
        if let EntityId::Face(piece) = output.id {
            let from_operand = provenance.origins(output).into_iter().any(|(_, origin)| {
                matches!(origin, Origin::Entity(s) if matches!(s.id, EntityId::Face(f) if operands.contains(&f)))
            });
            if from_operand {
                made.insert(piece);
            }
        }
    }
    result.iter().all(|f| operands.contains(f) || made.contains(f))
}

/// An intersection: its operands, each a node of one graph (one node twice when the second
/// is the first moved), the second moved by `motion`, and its volume where exact.
struct Pair {
    name: &'static str,
    graph: Graph,
    nodes: Vec<NodeId>,
    motion: Option<Isometry>,
    exact: Option<f64>,
}

fn pair(
    name: &'static str,
    make: impl FnOnce(&mut Graph) -> Result<Vec<NodeId>, BoxError>,
    motion: Option<Isometry>,
    exact: Option<f64>,
) -> Result<Pair, BoxError> {
    let mut graph = Graph::new();
    let nodes = make(&mut graph)?;
    Ok(Pair { name, graph, nodes, motion, exact })
}

fn pairs() -> Result<Vec<Pair>, BoxError> {
    let about_x = turn(Vec3::zeros(), Vec3::x(), PI / 2.0);
    let about_y = turn(Vec3::zeros(), Vec3::y(), PI / 2.0);
    let about_z = turn(Vec3::zeros(), Vec3::z(), 0.1);
    Ok(vec![
        // Two cylinders of radius 5 crossing at right angles, each longer than 2r both ways:
        // Steinmetz's solid, 16r³/3.
        pair(
            "steinmetz",
            |g| Ok(vec![cylinder(g, 5.0, [-10.0, 10.0])?, cylinder(g, 5.0, [-11.0, 11.0])?]),
            Some(about_x),
            Some(16.0 * 125.0 / 3.0),
        )?,
        // A cube of side 10 and a cylinder of radius 4 turned along x through it, inside it
        // across: π · 16 · 10.
        pair(
            "cube-cylinder",
            |g| Ok(vec![block(g, [-5.0, 5.0, -5.0, 5.0], [-5.0, 5.0])?, cylinder(g, 4.0, [-10.0, 10.0])?]),
            Some(about_y),
            Some(PI * 16.0 * 10.0),
        )?,
        // The torus and the box over x ≥ 0 holding its half: 2π²Rr² / 2 = 3π².
        pair(
            "torus-half",
            |g| Ok(vec![torus(g)?, block(g, [0.0, 5.0, -5.0, 5.0], [-2.0, 2.0])?]),
            None,
            Some(3.0 * PI * PI),
        )?,
        pair("hub-box", |g| Ok(vec![hub(g)?, block(g, [0.0, 30.0, -10.0, 10.0], [-5.0, 2.0])?]), None, None)?,
        pair("blade-cylinder", |g| Ok(vec![blade(g)?, cylinder(g, 4.5, [-1.0, 4.0])?]), None, None)?,
        pair("scroll-cylinder", |g| Ok(vec![scroll(g)?, cylinder(g, 50.0, [-10.0, 20.0])?]), None, None)?,
        pair("blade-blade", |g| Ok(vec![blade(g)?]), Some(about_z), None)?,
        pair(
            "disjoint",
            |g| Ok(vec![plain_cylinder(g)?]),
            Some(Isometry::from_translation(Vec3::new(20.0, 0.0, 0.0))),
            None,
        )?,
        pair(
            "touching",
            |g| Ok(vec![plain_cylinder(g)?]),
            Some(Isometry::from_translation(Vec3::new(0.0, 0.0, 10.0))),
            None,
        )?,
    ])
}

/// Each pair intersected: its time, its faces, and whether each face is named after an
/// operand's.
fn intersections(dir: &str, only: &BTreeSet<String>, tcl: &mut String) -> Result<(), BoxError> {
    for p in pairs()? {
        if !only.is_empty() && !only.contains(p.name) {
            continue;
        }
        let union = p.graph.clone();
        let mut graph = union;
        let root = match p.nodes.as_slice() {
            [one] => *one,
            two => graph.add(Node::Union(Union::new(two.to_vec())))?,
        };
        let start = Instant::now();
        let built = brep(&graph, root)?;
        let mut m = built.model().clone();
        let (a, mut b) = match built.bodies() {
            [a] => (*a, *a),
            [a, b] => (*a, *b),
            other => return Err(format!("{}: {} solids", p.name, other.len()).into()),
        };
        if let Some(motion) = &p.motion {
            b = transform(&mut m, b, motion, &Control::NONE).map_err(|e| format!("{e:?}"))?.0;
        }
        let operands: BTreeSet<FaceId> = faces(&m, a)?.into_iter().chain(faces(&m, b)?).collect();
        println!(
            "{}: operands built in {:.3} s, {} and {} faces",
            p.name,
            start.elapsed().as_secs_f64(),
            faces(&m, a)?.len(),
            faces(&m, b)?.len()
        );
        keep(dir, &format!("{}-a", p.name), &m, a)?;
        keep(dir, &format!("{}-b", p.name), &m, b)?;
        let start = Instant::now();
        let made = common(&mut m, a, b, &Control::NONE);
        let time = start.elapsed().as_secs_f64();
        let exact = p.exact.map_or("-".to_string(), |v| format!("{v:?}"));
        match made {
            Ok((result, provenance)) => {
                let after = faces(&m, result)?;
                println!(
                    "  common: {} faces in {time:.3} s, each face named after an operand's: {}",
                    after.len(),
                    named(&operands, &provenance, &after)
                );
                keep(dir, &format!("{}-r", p.name), &m, result)?;
                writeln!(tcl, "lappend commons [list {} {exact} 1]", p.name)?;
            }
            Err(e) => {
                println!("  common: refused in {time:.3} s: {e:?}");
                writeln!(tcl, "lappend commons [list {} {exact} 0]", p.name)?;
            }
        }
    }
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let mut args = std::env::args().skip(1);
    let dir = args.next().ok_or("usage: q11-arris-common <dir> [case…]")?;
    let only: BTreeSet<String> = args.collect();
    std::fs::create_dir_all(&dir)?;
    let start = Instant::now();
    let mut tcl = String::from("set moves {}\nset commons {}\n");
    placements(&dir, &only, &mut tcl)?;
    intersections(&dir, &only, &mut tcl)?;
    std::fs::write(format!("{dir}/cases.tcl"), tcl)?;
    println!("all in {:.3} s", start.elapsed().as_secs_f64());
    Ok(())
}
