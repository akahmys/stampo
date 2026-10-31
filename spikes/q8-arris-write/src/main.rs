//! Q8's spike (ROADMAP.md §3): can stampino-brep's B-reps be built in arris?
//!
//! `q8-arris-write <mode>`: the solids stampino-brep builds with truck for each kind of root
//! of writing's units, W1 to W5, rebuilt in arris from the same geometry: each vertex and
//! edge once, each curve and surface as a NURBS of the same control points (truck's
//! revolutions by `NurbsSurface::revolution` of their curve), the pcurves by arris's
//! `pcurve_on`, a face's orientation from the sign of its loops' area in (u, v), and the
//! faces assembled into one solid each by `Builder::assemble` and `build`, which checks it
//! whole. Written by arris's STEP writer, each face named as stampino names it, in the
//! order arris writes them. `volute` cuts M1's volute in arris from the operands so built.
//! One line for each solid: its faces, its volume by arris, and the time. Writes
//! `target/step/<mode>-truck.stp` and `<mode>-arris.stp` for `check.tcl`, and reports
//! whether a second build in the same process writes the same text.

use std::collections::HashMap;
use std::error::Error;
use std::f64::consts::PI;
use std::time::Instant;

use arris::geom::{Curve as ACurve, NurbsCurve as ANurbsCurve, NurbsSurface as ANurbsSurface};
use arris::geom::{Surface as ASurface, pcurve_on};
use arris::math::{Control, Frame, Interval, Meter, Point3 as APoint, UnitVec3, Vec3};
use arris::ops::{BuildKeys, build, cut, measure::mass_properties};
use arris::topo::builder::{Assembly, Builder, EdgeKey, EdgeSpec, FaceSpec, UseSpec, VertexKey, VertexSpec};
use arris::topo::entity::EdgeGeometry;
use arris::topo::provenance::{ConsumerKey, Role};
use arris::topo::{Body, Model, Orientation};
use stampino::Unit;
use stampino_brep::brep;
use stampino_param::{
    CircularPattern, Curve, Cylinder, Extrusion, Graph, Law, MeridionalMap, Node, NodeId, OnMap,
    Profile, Revolution, Ruled, Scroll, Thickening, Union, Value,
};
use truck_modeling::{Matrix4, Point3, Solid, Transform, Vector4};

type BoxError = Box<dyn Error>;

/// Whether the body is checked at `Level::Fast` alone: the second argument `fast`.
static FAST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

thread_local! {
    /// Seconds spent computing pcurves, and in `build`, which checks the body whole.
    static PCURVES: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
    static BUILD: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

/// m′ from ρ = 1.5 to 6 on a disc: ln 4 (crates/stampino-brep/tests/write.rs).
const LENGTH: f64 = 1.386_294_361_119_890_6;

/// The blade of crates/stampino-brep/tests/write.rs, `θ = k·m′`, thickened by `law`.
fn add_blade(graph: &mut Graph, k: f64, law: Law) -> Result<NodeId, BoxError> {
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, k * LENGTH]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(law))?;
    Ok(graph.add(Node::Thickening(Thickening::new(surface, law, 1.0)))?)
}

/// M1's volute's scroll grown by `grow` beyond the passage (spikes/q7-arris).
fn add_scroll(graph: &mut Graph, grow: f64) -> Result<NodeId, BoxError> {
    let polygon = (0..24_u32).map(|k| f64::from(k) * PI / 12.0).map(|a| [a.cos(), a.sin()]).collect();
    let centre = graph.add(Node::Law(Law::linear(46.0, 54.0)))?;
    let scale = graph.add(Node::Law(Law::linear(4.0 + grow, 9.0 + grow)))?;
    let span = [Value::Number(0.0), Value::Number(1.9 * PI)];
    Ok(graph.add(Node::Scroll(Scroll::new(Profile::Polygon(polygon), [centre, scale], 4.0, span, 1.5)))?)
}

/// Each mode's graphs, by name: one root, or, for the volute, the outer scroll, the passage
/// and the room.
fn roots(mode: &str) -> Result<Vec<(Graph, NodeId)>, BoxError> {
    let mut graph = Graph::new();
    let one = |graph: Graph, root| Ok(vec![(graph, root)]);
    match mode {
        // W1: the plate, k = 0, 1 thick.
        "plate" => {
            let root = add_blade(&mut graph, 0.0, Law::constant(1.0))?;
            one(graph, root)
        }
        // W2 and W4a: three curved blades turned about z, and a hub.
        "pattern" => {
            let blade = add_blade(&mut graph, 0.7, Law::linear(0.4, 1.2))?;
            let pattern = graph.add(Node::CircularPattern(CircularPattern::new(blade, 3)))?;
            let hub = graph.add(Node::Cylinder(Cylinder::new(1.6, -1.0, 4.0)))?;
            let root = graph.add(Node::Union(Union::new(vec![hub, pattern])))?;
            one(graph, root)
        }
        // W4b: a polygon's extrusion, a ring clear of the axis, and M1's hub along it.
        "polygons" => {
            let prism = vec![[0.0, 0.0], [2.0, 0.0], [3.0, 1.5], [1.0, 2.5], [-0.5, 1.0]];
            let prism = graph.add(Node::Extrusion(Extrusion::new(prism, 0.0, 2.0)))?;
            let ring = vec![[2.0, 0.0], [3.0, 0.0], [3.0, 1.0], [2.0, 1.0]];
            let ring = graph.add(Node::Revolution(Revolution::new(ring)))?;
            let hub = vec![[0.0, -3.0], [40.0, -3.0], [40.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
            let hub = graph.add(Node::Revolution(Revolution::new(hub)))?;
            let root = graph.add(Node::Union(Union::new(vec![prism, ring, hub])))?;
            one(graph, root)
        }
        // W4c: a circle's extrusion and its revolution, a torus.
        "curves" => {
            let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.6)))?;
            let disc = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(circle), 1.0, 4.0)))?;
            let off = graph.add(Node::Curve(Curve::circle([3.0, 0.0], 1.0)))?;
            let torus = graph.add(Node::Revolution(Revolution::of(Profile::Curve(off))))?;
            let root = graph.add(Node::Union(Union::new(vec![disc, torus])))?;
            one(graph, root)
        }
        // W5: M1's outer scroll.
        "scroll" => {
            let root = add_scroll(&mut graph, 3.0)?;
            one(graph, root)
        }
        "volute" => {
            let outer = add_scroll(&mut graph, 3.0)?;
            let mut passage = Graph::new();
            let inner = add_scroll(&mut passage, 0.0)?;
            let mut room = Graph::new();
            let cylinder = room.add(Node::Cylinder(Cylinder::new(46.0, 1.0, 7.0)))?;
            Ok(vec![(graph, outer), (passage, inner), (room, cylinder)])
        }
        _ => Err(format!("no mode {mode}").into()),
    }
}

fn point(p: Point3) -> APoint {
    APoint::new(p.x, p.y, p.z)
}

/// A truck curve as an arris NURBS, its points mapped by `matrix`.
fn curve(c: &truck_modeling::Curve, matrix: &Matrix4) -> Result<ANurbsCurve, BoxError> {
    use truck_modeling::Curve as T;
    let (degree, knots, points, weights): (usize, Vec<f64>, Vec<APoint>, Vec<f64>) = match c {
        T::Line(line) => (1, vec![0.0, 0.0, 1.0, 1.0], vec![point(line.0), point(line.1)], vec![1.0; 2]),
        T::BSplineCurve(b) => (
            b.degree(),
            b.knot_vec().to_vec(),
            b.control_points().iter().map(|p| point(*p)).collect(),
            vec![1.0; b.control_points().len()],
        ),
        T::NurbsCurve(n) => {
            let b = n.non_rationalized();
            let (points, weights) = b.control_points().iter().map(|v: &Vector4| (point(Point3::new(v.x / v.w, v.y / v.w, v.z / v.w)), v.w)).unzip();
            (b.degree(), b.knot_vec().to_vec(), points, weights)
        }
        T::IntersectionCurve(_) => return Err("an intersection curve".into()),
    };
    let points = points.into_iter().map(|p| point(matrix.transform_point(Point3::new(p.x, p.y, p.z)))).collect();
    Ok(ANurbsCurve::new(degree, knots, points, weights)?)
}

/// A truck surface as an arris surface: a plane as a plane, the rest as NURBS.
fn surface(s: &truck_modeling::Surface) -> Result<ASurface, BoxError> {
    use truck_modeling::Surface as T;
    let net = |rows: Vec<Vec<(APoint, f64)>>| {
        let (points, weights): (Vec<APoint>, Vec<f64>) = rows.into_iter().flatten().unzip();
        (points, weights)
    };
    Ok(match s {
        T::Plane(plane) => {
            let o = plane.origin();
            let (x, n) = (plane.u_axis(), plane.normal());
            let frame = Frame::new(point(o), Vec3::new(n.x, n.y, n.z), Vec3::new(x.x, x.y, x.z))?;
            ASurface::Plane { frame }
        }
        T::BSplineSurface(b) => {
            let (u, v) = b.knot_vecs();
            let rows = b.control_points().iter().map(|r| r.iter().map(|p| (point(*p), 1.0)).collect()).collect();
            let (points, weights) = net(rows);
            ASurface::Nurbs(ANurbsSurface::new([b.udegree(), b.vdegree()], [u.to_vec(), v.to_vec()], points, weights)?)
        }
        T::NurbsSurface(n) => {
            let b = n.non_rationalized();
            let (u, v) = b.knot_vecs();
            let rows = b
                .control_points()
                .iter()
                .map(|r| r.iter().map(|q| (point(Point3::new(q.x / q.w, q.y / q.w, q.z / q.w)), q.w)).collect())
                .collect();
            let (points, weights) = net(rows);
            ASurface::Nurbs(ANurbsSurface::new([b.udegree(), b.vdegree()], [u.to_vec(), v.to_vec()], points, weights)?)
        }
        T::RevolutedCurve(processor) => {
            let matrix = *processor.transform();
            let revolution = processor.entity();
            let profile = curve(revolution.entity_curve(), &matrix)?;
            let origin = matrix.transform_point(revolution.origin());
            let axis = matrix.transform_vector(revolution.axis());
            let axis = UnitVec3::new_normalize(Vec3::new(axis.x, axis.y, axis.z));
            ASurface::Nurbs(ANurbsSurface::revolution(&profile, point(origin), axis, Interval::TURN)?)
        }
    })
}

/// `solid` built in arris, its faces keyed from `first`: the body.
fn rebuild(m: &mut Model, solid: &Solid, first: u64) -> Result<Body, BoxError> {
    let tol = m.precision().default_tolerance;
    let identity = Matrix4::from_scale(1.0);
    let mut assembly = Assembly::default();
    // Looked up only: the order of the specs is the walk's.
    let mut vertices = HashMap::new();
    let mut edges = HashMap::new();
    let mut faces = Vec::new();
    for shell in solid.boundaries() {
        for face in shell.face_iter() {
            let target = surface(&face.surface())?;
            let mut loops = Vec::new();
            let mut area = 0.0;
            for wire in face.boundaries() {
                let mut uses = Vec::new();
                for edge in wire.edge_iter() {
                    let absolute = edge.absolute_clone();
                    let mut vertex = |v: &truck_modeling::Vertex| {
                        let next = assembly.vertices.len();
                        let k = *vertices.entry(v.id()).or_insert(next);
                        if k == next {
                            assembly.vertices.push(VertexSpec::New { point: point(v.point()), tolerance: tol });
                        }
                        k
                    };
                    let (front, back) = (vertex(absolute.front()), vertex(absolute.back()));
                    let next = assembly.edges.len();
                    let entry = edges.entry(absolute.id()).or_insert((next, None));
                    if entry.0 == next {
                        let c = curve(&absolute.curve(), &identity)?;
                        let range = c.domain();
                        let id = m.add_curve(ACurve::Nurbs(c));
                        entry.1 = Some((id, range));
                        assembly.edges.push(EdgeSpec::New {
                            geometry: EdgeGeometry::Curve { curve: id, range },
                            start: VertexKey::New(front),
                            end: VertexKey::New(back),
                            tolerance: tol,
                        });
                    }
                    let (index, Some((id, range))) = *entry else { return Err("an edge without its curve".into()) };
                    let c = m.curve(id)?.clone();
                    let started = Instant::now();
                    let pc = pcurve_on(&c, range, &target, m.precision().tolerance(), &mut Meter::default())?;
                    PCURVES.with(|t| t.set(t.get() + started.elapsed().as_secs_f64()));
                    // The loop's area in (u, v), walked as it is used.
                    let steps = 64;
                    let at = |t: f64| pc.point(range.lo() + t * (range.hi() - range.lo()));
                    for s in 0..steps {
                        let (a, b) = if edge.orientation() {
                            (at(s as f64 / steps as f64), at((s + 1) as f64 / steps as f64))
                        } else {
                            (at(1.0 - s as f64 / steps as f64), at(1.0 - (s + 1) as f64 / steps as f64))
                        };
                        area += 0.5 * (a.x * b.y - b.x * a.y);
                    }
                    let pcurve = m.add_curve2(pc);
                    let orientation = if edge.orientation() { Orientation::Forward } else { Orientation::Reversed };
                    uses.push(UseSpec { edge: EdgeKey::New(index), orientation, pcurve });
                }
                loops.push(uses);
            }
            let orientation = if area > 0.0 { Orientation::Forward } else { Orientation::Reversed };
            let id = m.add_surface(target);
            faces.push(FaceSpec::New { surface: id, orientation, loops, tolerance: tol });
        }
    }
    let count = faces.len();
    assembly.shells = vec![faces];
    let (builder, slots) = Builder::assemble(m, tol, assembly)?;
    // `fast`: the builder finished and the body checked at `Level::Fast`, as arris's STEP
    // reader checks what it reads, in place of `build`'s `Level::Full`.
    if FAST.load(std::sync::atomic::Ordering::Relaxed) {
        let started = Instant::now();
        let built = builder.finish(m, arris::topo::entity::BodyKind::Solid)?;
        let report = arris::check::check(m, built.body, arris::check::Level::Fast);
        BUILD.with(|t| t.set(t.get() + started.elapsed().as_secs_f64()));
        if !report.is_ok() {
            return Err(format!("the fast check: {report}").into());
        }
        let written = m.faces(built.body)?;
        for (k, (face, slot)) in written.iter().zip(slots.faces.iter().flatten()).enumerate() {
            if built.faces.get(slot) != Some(&face.id) {
                return Err(format!("face {k} of {count} is not its spec's").into());
            }
        }
        return Ok(built.body);
    }
    let keys = BuildKeys {
        namespace: 1,
        vertices: slots.vertices.iter().enumerate().map(|(i, r)| (*r, i as u64)).collect(),
        edges: slots.edges.iter().enumerate().map(|(i, r)| (*r, i as u64)).collect(),
        faces: slots.faces.iter().flatten().enumerate().map(|(i, r)| (*r, first + i as u64)).collect(),
        shells: vec![0],
        body: first,
    };
    let started = Instant::now();
    let (body, provenance) = build(m, builder, &keys, &Control::NONE)?;
    BUILD.with(|t| t.set(t.get() + started.elapsed().as_secs_f64()));
    // Each face is keyed by its place among the B-rep's faces.
    let written = m.faces(body)?;
    for (k, face) in written.iter().enumerate() {
        let key = Role::Consumer(ConsumerKey { namespace: 1, key: first + k as u64 });
        if !provenance.generated_from(key).iter().any(|s| s.id == face.id.into()) {
            return Err(format!("face {k} of {count} is not the face keyed so: arris holds its faces in another order").into());
        }
    }
    Ok(body)
}

/// The STEP text of `bodies`, each face named `names` in the order the text holds them.
fn named(m: &Model, bodies: &[Body], names: &[String]) -> Result<String, BoxError> {
    let text = arris::io::step::write(m, bodies)?;
    let mut parts = text.split("ADVANCED_FACE(''");
    let mut out = parts.next().unwrap_or_default().to_owned();
    let mut count = 0;
    for part in parts {
        let name = names.get(count).ok_or("more faces than names")?;
        out.push_str(&format!("ADVANCED_FACE('{name}'"));
        out.push_str(part);
        count += 1;
    }
    if count != names.len() {
        return Err(format!("{count} faces written, {} names", names.len()).into());
    }
    Ok(out)
}

/// Every solid of each root built in a model of its own: the STEP texts of truck and arris.
fn run(mode: &str, say: bool) -> Result<(String, String), BoxError> {
    let mut m = Model::default();
    let none = Control::NONE;
    let mut bodies = Vec::new();
    let (mut names, mut truck) = (Vec::new(), String::new());
    for (graph, root) in roots(mode)? {
        let started = Instant::now();
        let b = brep(&graph, root, Unit::Millimetre)?;
        if say {
            println!("  truck: {} solids in {:.3} s", b.solids().len(), started.elapsed().as_secs_f64());
        }
        if truck.is_empty() {
            truck = b.step()?;
        }
        let mut at = 0;
        for solid in b.solids() {
            let first = names.len() as u64;
            let start = Instant::now();
            let body = rebuild(&mut m, solid, first)?;
            let faces = m.faces(body)?.len();
            names.extend(b.face_names().get(at..at + faces).ok_or("fewer names than faces")?.iter().cloned());
            at += faces;
            if say {
                let volume = mass_properties(&m, body, &none).map(|p| p.volume);
                let (p, b) = (PCURVES.with(|t| t.replace(0.0)), BUILD.with(|t| t.replace(0.0)));
                println!("  solid: {faces} faces in {:.2} s (pcurves {p:.2} s, build {b:.2} s), volume {volume:?}", start.elapsed().as_secs_f64());
            }
            bodies.push(body);
        }
    }
    if mode == "volute" {
        let start = Instant::now();
        let (once, _) = cut(&mut m, bodies[0], bodies[1], &none)?;
        let (volute, _) = cut(&mut m, once, bodies[2], &none)?;
        if say {
            let volume = mass_properties(&m, volute, &none).map(|p| p.volume);
            println!("  volute: {} faces in {:.2} s, volume {volume:?}", m.faces(volute)?.len(), start.elapsed().as_secs_f64());
        }
        return Ok((truck, arris::io::step::write(&m, &[volute])?));
    }
    Ok((truck, named(&m, &bodies, &names)?))
}

fn main() -> Result<(), BoxError> {
    let mode = std::env::args().nth(1).ok_or("usage: q8-arris-write <mode> [fast]")?;
    let fast = std::env::args().nth(2).as_deref() == Some("fast");
    FAST.store(fast, std::sync::atomic::Ordering::Relaxed);
    println!("{mode}{}:", if fast { ", checked fast" } else { "" });
    let (truck, arris) = run(&mode, true)?;
    std::fs::create_dir_all("target/step")?;
    std::fs::write(format!("target/step/{mode}-truck.stp"), &truck)?;
    std::fs::write(format!("target/step/{mode}-arris.stp"), &arris)?;
    let (_, again) = run(&mode, false)?;
    println!("  STEP written; built again in the same process, the same text: {}", again == arris);
    Ok(())
}
