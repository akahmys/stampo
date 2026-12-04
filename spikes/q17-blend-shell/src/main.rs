//! Q17's spike (ROADMAP.md §3): does arris build the B-rep of a blend's, a chamfer's and a
//! shell's node, agreeing with the SDF the product evaluates, and which edges must it be
//! given?
//!
//! Each fixture is a graph: its hard counterpart (the union or the difference, or the
//! shell's solid) is built as a B-rep by `stampino_brep::brep` and fused; the edges between
//! the two operands' faces are found twice, by the faces' names and by the operands' fields
//! both vanishing at the edge's midpoint; arris fillets, chamfers or shells; and the result
//! is checked at `Level::Full`, points on each of its faces are taken in the product's
//! pointwise field of the soft node (`stampino::phi_at`, added by `phi.patch`), its volume
//! set against the SDF's with ADR-0047's estimate, and its STEP read by OpenCASCADE's
//! DRAWEXE.
//!
//! `q17-blend-shell <fixture>… [--dir D]`, `all` for every fixture.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;
use std::process::Command;
use std::time::Instant;

use arris::Control;
use arris::check::{Level, check};
use arris::io::step;
use arris::mesh::{MeshRequest, tessellate_with};
use arris::ops::measure::mass_properties;
use arris::ops::{ShellSide, chamfer, fillet, shell};
use arris::topo::provenance::Provenance;
use arris::topo::{Body, Edge, EntityId, FaceId, Model, Orientation, Shape};
use stampino::{Settings, Unit, faces_at, phi_at};
use stampino_param::{
    Blend, BlendOperation, Chamfer, Curve, Cylinder, Difference, Extrusion, Graph, Law,
    MeridionalMap, Node, NodeId, OnMap, Representation, Ruled, Shell, Thickening, Transform,
    Union, primitives,
};

type BoxError = Box<dyn std::error::Error>;

/// The chord the B-rep is tessellated at, mm: the most a face's trimmed boundary lies off
/// the triangles the points are taken in.
const CHORD: f64 = 1e-5;
/// The most spacing of the points taken in a triangle, mm.
const SPACING: f64 = 0.05;
/// The voxel the SDF is evaluated at, and the band in voxels.
const H: f64 = 0.1;
const BAND: u32 = 8;
/// The bound on |φ| at a point, mm, unless ten times the reference's own error is larger.
const BOUND: f64 = 1e-4;
/// The most an arris operation may take, s.
const LIMIT: u64 = 600;
/// The two operands' fields both within this of zero at an edge's midpoint, or ten times
/// the reference's own error if larger: a seam.
const ON: f64 = 1e-7;

/// What is done to a fixture's operands.
#[derive(Clone, Copy)]
enum Op {
    Blend(BlendOperation, f64),
    Chamfer(BlendOperation, f64),
    Shell(f64),
}

impl Op {
    /// The length the corners' neighbourhood is measured by: twice the radius, the
    /// distance, or the thickness.
    const fn reach(self) -> f64 {
        match self {
            Self::Blend(_, x) | Self::Chamfer(_, x) | Self::Shell(x) => 2.0 * x,
        }
    }
}

type Make = fn(&mut Graph) -> Result<Vec<NodeId>, BoxError>;

struct Fixture {
    name: &'static str,
    /// What it is chosen to exercise.
    property: &'static str,
    make: Make,
    op: Op,
}

fn add(g: &mut Graph, node: Node) -> Result<NodeId, BoxError> {
    Ok(g.add(node)?)
}

fn placed(g: &mut Graph, node: NodeId, by: [f64; 3]) -> Result<NodeId, BoxError> {
    add(g, Node::Transform(Transform::new(node).moved(by)))
}

/// The plate: 20.31 × 16.73 × 3.117, its top at z = 3.1296. Every plane and radius below
/// lies off the lattices of h = 0.1 and 0.05.
fn plate(g: &mut Graph) -> Result<NodeId, BoxError> {
    let c = primitives::cuboid(g, [20.31, 16.73, 3.117])?;
    placed(g, c, [0.137, -0.071, 1.5711])
}

/// A box standing in the plate, its foot at z = 1.9535.
fn boxes(g: &mut Graph) -> Result<Vec<NodeId>, BoxError> {
    let p = plate(g)?;
    let b = primitives::cuboid(g, [6.317, 5.113, 4.919])?;
    Ok(vec![p, placed(g, b, [0.413, 0.229, 4.413])?])
}

/// A cylinder standing in the plate.
fn post(g: &mut Graph) -> Result<Vec<NodeId>, BoxError> {
    let p = plate(g)?;
    let c = add(g, Node::Cylinder(Cylinder::new(2.713, 1.313, 7.917)))?;
    Ok(vec![p, placed(g, c, [0.413, -0.237, 0.0])?])
}

/// A cylinder through the plate, to be taken out: a difference's operands are shapes,
/// unplaced, so the plate's profile is moved instead of the cylinder.
fn hole(g: &mut Graph) -> Result<Vec<NodeId>, BoxError> {
    let r = vec![[-10.568, -8.128], [9.742, -8.128], [9.742, 8.602], [-10.568, 8.602]];
    let p = add(g, Node::Extrusion(Extrusion::new(r, 0.0126, 3.1296)))?;
    let c = add(g, Node::Cylinder(Cylinder::new(2.713, -1.017, 4.313)))?;
    Ok(vec![p, c])
}

/// The L's profile, its wall 2.404 thick.
const ELL: [[f64; 2]; 6] = [
    [-5.113, -4.317],
    [4.913, -4.317],
    [4.913, -1.913],
    [-2.717, -1.913],
    [-2.717, 5.313],
    [-5.113, 5.313],
];

/// An L-shaped wall standing in the plate: its seams meet its own edges at their feet.
fn ell_wall(g: &mut Graph) -> Result<Vec<NodeId>, BoxError> {
    let p = plate(g)?;
    let l = add(g, Node::Extrusion(Extrusion::new(ELL.to_vec(), 1.713, 8.317)))?;
    Ok(vec![p, placed(g, l, [0.043, 0.061, 0.0])?])
}

/// A wall leaning at 60° standing in the plate: its seams at 60° and 120°.
fn leaning(g: &mut Graph) -> Result<Vec<NodeId>, BoxError> {
    let p = plate(g)?;
    let (low, high) = (1.713, 8.317);
    let run = (high - low) / 3.0_f64.sqrt();
    let profile = vec![[-1.313, low], [1.313, low], [1.313 + run, high], [-1.313 + run, high]];
    let w = add(g, Node::Extrusion(Extrusion::new(profile, -5.317, 4.913)))?;
    // Turned about x by 90°: the profile's y is z, the extrusion's z is −y.
    let t = add(g, Node::Transform(Transform::new(w).turned([1.0, 0.0, 0.0], FRAC_PI_2)))?;
    Ok(vec![p, placed(g, t, [-0.317, 0.0, 0.0])?])
}

/// m′ from ρ = 1.5 to 6 on a disc: ln 4.
const LENGTH: f64 = 1.386_294_361_119_890_6;

/// A hub and tests/occt.rs's blade, its faces NURBS, through the hub's side.
fn hub_blade(g: &mut Graph) -> Result<Vec<NodeId>, BoxError> {
    let hub = add(g, Node::Cylinder(Cylinder::new(2.113, -0.613, 3.613)))?;
    let line = add(g, Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, 0.7 * LENGTH]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = add(g, Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = add(g, Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(add(g, Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = add(g, Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = add(g, Node::Law(Law::linear(0.4, 1.2)))?;
    Ok(vec![hub, add(g, Node::Thickening(Thickening::new(surface, law, 1.0)))?])
}

fn shell_box(g: &mut Graph) -> Result<Vec<NodeId>, BoxError> {
    let c = primitives::cuboid(g, [10.313, 8.717, 6.117])?;
    Ok(vec![placed(g, c, [0.137, -0.071, 3.071])?])
}

fn shell_ell(g: &mut Graph) -> Result<Vec<NodeId>, BoxError> {
    let l = add(g, Node::Extrusion(Extrusion::new(ELL.to_vec(), 0.313, 4.417)))?;
    Ok(vec![placed(g, l, [0.043, 0.061, 0.0])?])
}

fn shell_cylinder(g: &mut Graph) -> Result<Vec<NodeId>, BoxError> {
    let c = add(g, Node::Cylinder(Cylinder::new(4.313, 0.213, 7.117)))?;
    Ok(vec![placed(g, c, [0.413, -0.237, 0.0])?])
}

fn shell_sphere(g: &mut Graph) -> Result<Vec<NodeId>, BoxError> {
    let s = primitives::sphere(g, 4.313)?;
    Ok(vec![placed(g, s, [0.413, -0.237, 4.713])?])
}

const UNION: BlendOperation = BlendOperation::Union;
const DIFFERENCE: BlendOperation = BlendOperation::Difference;

#[rustfmt::skip]
const FIXTURES: [Fixture; 13] = [
    Fixture { name: "B1", property: "a box on a plate: four concave seams at right angles, meeting the box's edges", make: boxes, op: Op::Blend(UNION, 1.037) },
    Fixture { name: "B2", property: "a cylinder on a plate: a circular seam, plane to cylinder", make: post, op: Op::Blend(UNION, 1.037) },
    Fixture { name: "B3", property: "a hole through a plate: two convex circular seams of a difference", make: hole, op: Op::Blend(DIFFERENCE, 0.613) },
    Fixture { name: "B4", property: "an L wall on a plate: seams meeting a concave edge of the wall's own", make: ell_wall, op: Op::Blend(UNION, 0.737) },
    Fixture { name: "B5", property: "a hub and a blade: seams between NURBS faces and the hub's cylinder", make: hub_blade, op: Op::Blend(UNION, 0.213) },
    Fixture { name: "B6", property: "a leaning wall on a plate: seams at 60 and 120 degrees", make: leaning, op: Op::Blend(UNION, 0.737) },
    Fixture { name: "C1", property: "B1 chamfered", make: boxes, op: Op::Chamfer(UNION, 0.837) },
    Fixture { name: "C2", property: "B2 chamfered", make: post, op: Op::Chamfer(UNION, 0.837) },
    Fixture { name: "C3", property: "B6 chamfered: seams at 60 and 120 degrees", make: leaning, op: Op::Chamfer(UNION, 0.613) },
    Fixture { name: "S1", property: "a box hollowed: convex edges only", make: shell_box, op: Op::Shell(0.713) },
    Fixture { name: "S2", property: "an L prism hollowed: one concave edge", make: shell_ell, op: Op::Shell(0.713) },
    Fixture { name: "S3", property: "a cylinder hollowed", make: shell_cylinder, op: Op::Shell(0.713) },
    Fixture { name: "S4", property: "a sphere hollowed: NURBS faces of revolution", make: shell_sphere, op: Op::Shell(0.713) },
];

/// The graph, its hard root (the union, the difference, or the shell's solid), its soft root
/// (the blend, the chamfer, or the shell) and its operands.
fn graph_of(f: &Fixture) -> Result<(Graph, NodeId, NodeId, Vec<NodeId>), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let ops = (f.make)(&mut g)?;
    let (hard, soft) = match f.op {
        Op::Blend(o, r) => {
            let hard = hard_of(&mut g, o, &ops)?;
            (hard, add(&mut g, Node::Blend(Blend::new(o, ops[0], ops[1], r)))?)
        }
        Op::Chamfer(o, c) => {
            let hard = hard_of(&mut g, o, &ops)?;
            (hard, add(&mut g, Node::Chamfer(Chamfer::new(o, ops[0], ops[1], c)))?)
        }
        Op::Shell(t) => (ops[0], add(&mut g, Node::Shell(Shell::new(ops[0], t)))?),
    };
    Ok((g, hard, soft, ops))
}

fn hard_of(g: &mut Graph, o: BlendOperation, ops: &[NodeId]) -> Result<NodeId, BoxError> {
    match o {
        BlendOperation::Union => add(g, Node::Union(Union::new(ops.to_vec()))),
        BlendOperation::Difference => add(g, Node::Difference(Difference::new(ops[0], ops[1]))),
        BlendOperation::Intersection => Err("no intersection fixture".into()),
    }
}

/// The kind of a refusal, the entities named in it left out (Q13's).
fn kind(e: &impl std::fmt::Debug) -> String {
    let mut text = format!("{e:?}");
    for open in ["Shape {", "EdgeId {", "FaceId {", "VertexId {"] {
        while let Some(at) = text.find(open) {
            let mut depth = 0;
            let mut end = at;
            for (i, c) in text[at..].char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = at + i + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            text.replace_range(at..end, "_");
        }
    }
    text.chars().take(240).collect()
}

/// An edge's curve at its middle and at its two ends.
fn on_edge(m: &Model, e: Edge) -> Result<Option<[[f64; 3]; 3]>, BoxError> {
    let entity = m.edge(e.id)?;
    let Some((curve, range)) = entity.curve() else { return Ok(None) };
    let c = m.curve(curve)?;
    let p = [range.midpoint(), range.lo(), range.hi()].map(|t| c.point(t)).map(|q| [q.x, q.y, q.z]);
    Ok(Some(p))
}

/// The faces of `body` on each side of `e`.
fn sides(m: &Model, body: Body, e: Edge) -> Result<Vec<FaceId>, BoxError> {
    let own: BTreeSet<FaceId> = m.faces(body)?.into_iter().map(|f| f.id).collect();
    Ok(m.edge_uses(e.id)?.iter().map(|u| u.face).filter(|f| own.contains(f)).collect())
}

/// The largest |value| and where it is.
fn largest<'a>(values: impl IntoIterator<Item = (&'a f64, &'a [f64; 3])>) -> (f64, [f64; 3]) {
    let mut best = (0.0, [f64::NAN; 3]);
    for (v, p) in values {
        if !(v.abs() <= best.0) {
            best = (v.abs(), *p);
        }
    }
    best
}

fn settings(h: f64) -> Result<Settings, BoxError> {
    Ok(Settings::new(h, BAND)?)
}

/// What DRAWEXE reads of a STEP file: valid, faces, solids, free wires, volume.
fn occt(path: &str) -> Result<String, BoxError> {
    let script = format!(
        r#"set file {{{path}}}
pload ALL
proc count {{text kind}} {{
    if {{[regexp "$kind *: *(\[0-9\]+)" $text -> n]}} {{ return $n }}
    return 0
}}
stepread $file s *
set valid [expr {{[string match "*seems to be valid*" [checkshape s_1]] ? 1 : 0}}]
set shapes [nbshapes s_1]
freebounds s_1 0
set free [expr {{[count [nbshapes s_1_c] WIRE] + [count [nbshapes s_1_o] WIRE]}}]
regexp {{Mass\s*:\s*(\S+)}} [vprops s_1 1.e-9] -> volume
puts "RESULT valid $valid faces [count $shapes FACE] solids [count $shapes SOLID] free $free volume $volume"
"#
    );
    let tcl = format!("{path}.tcl");
    std::fs::write(&tcl, script)?;
    let out = Command::new("DRAWEXE").args(["-b", "-f"]).arg(&tcl).output()?;
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text.lines().find(|l| l.starts_with("RESULT")).unwrap_or("RESULT none").to_owned())
}

/// The B-rep of `root`, fused, its faces' names by id.
fn hard_brep(g: &Graph, root: NodeId) -> Result<(Model, Body, BTreeMap<FaceId, String>), BoxError> {
    let Representation::Brep(shape) = g.representation(root)? else {
        return Err("the hard root is SDF-only".into());
    };
    let brep = stampino_brep::brep(&shape)?.fused()?;
    if brep.bodies().len() != 1 {
        return Err(format!("{} lumps", brep.bodies().len()).into());
    }
    let (m, body) = (brep.model().clone(), brep.bodies()[0]);
    let faces = m.faces(body)?;
    let names = faces.iter().map(|f| f.id).zip(brep.face_names().iter().cloned()).collect();
    Ok((m, body, names))
}

/// Points on the faces `only` of `body` (every face if `None`), each with its face: over
/// each triangle of its tessellation at `CHORD`, a lattice of spacing at most `SPACING` in
/// the triangle's corners' (u, v), each the face's surface there, so on the face.
fn points(
    m: &Model,
    body: Body,
    only: Option<&BTreeSet<FaceId>>,
) -> Result<(Vec<[f64; 3]>, Vec<FaceId>), BoxError> {
    let mesh = tessellate_with(m, body, &MeshRequest::new(CHORD).with_corners(), &Control::NONE)?;
    let corners = mesh.corners().ok_or("no corners")?;
    let (uv, at) = (corners.uvs(), mesh.positions());
    let (mut out, mut faces) = (Vec::new(), Vec::new());
    for (range, cf) in mesh.faces().iter().zip(corners.faces()) {
        if only.is_some_and(|o| !o.contains(&cf.face)) {
            continue;
        }
        let surface = m.surface(m.face(range.face)?.surface())?;
        for k in range.triangles.clone() {
            let [a, b, c] = corners.triangles()[k].map(|i| i as usize);
            let p = [a, b, c].map(|i| at[corners.positions()[i] as usize]);
            // The lattice's steps by the triangle's area, so that a sliver is not sampled
            // along its length at the spacing.
            let n = ((2.0 * area(p)).sqrt() / SPACING).ceil().clamp(1.0, 100.0) as usize;
            if n == 1 {
                // A triangle under the spacing: its centre alone, its corners being others'.
                let u = (uv[a][0] + uv[b][0] + uv[c][0]) / 3.0;
                let v = (uv[a][1] + uv[b][1] + uv[c][1]) / 3.0;
                let q = surface.point(u, v);
                out.push([q.x, q.y, q.z]);
                faces.push(cf.face);
                continue;
            }
            for i in 0..=n {
                for j in 0..=n - i {
                    let (s, t) = (i as f64 / n as f64, j as f64 / n as f64);
                    let r = 1.0 - s - t;
                    let u = r * uv[a][0] + s * uv[b][0] + t * uv[c][0];
                    let v = r * uv[a][1] + s * uv[b][1] + t * uv[c][1];
                    let q = surface.point(u, v);
                    out.push([q.x, q.y, q.z]);
                    faces.push(cf.face);
                }
            }
        }
    }
    Ok((out, faces))
}

fn area([a, b, c]: [[f64; 3]; 3]) -> f64 {
    let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
    let w = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    0.5 * (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt()
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// A fixture's graph and what it is measured against.
struct Case<'f> {
    f: &'f Fixture,
    g: Graph,
    soft: NodeId,
    s: Settings,
    s2: Settings,
    /// The hard B-rep's points' most |φ_hard|.
    reference: f64,
    /// The ends of the seams that are not closed curves: the corners.
    ends: Vec<[f64; 3]>,
}

/// The field at points on arris's new faces and on the rest of `body`, against the bound.
/// Returns the bound and the number of points past it.
fn measure(case: &Case<'_>, m: &Model, body: Body, made: &BTreeSet<FaceId>) -> Result<(f64, usize), BoxError> {
    let (pts, faces) = points(m, body, None)?;
    let t = Instant::now();
    let phi = phi_at(&case.g, case.soft, &case.s, &pts)?;
    let phi2 = phi_at(&case.g, case.soft, &case.s2, &pts)?;
    let narrow = f64::from(BAND) * H / 2.0;
    let within = |a: f64, b: f64| a.abs() < narrow && b.abs() < narrow;
    let spread = phi.iter().zip(&phi2).filter(|(a, b)| within(**a, **b)).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    let beyond = phi.iter().zip(&phi2).filter(|(a, b)| !within(**a, **b)).count();
    println!(
        "  field at {} points in {:.3} s; |phi(h) - phi(h/2)| at most {spread:.3e} where both lie within {narrow} ({beyond} points beyond)",
        pts.len(),
        t.elapsed().as_secs_f64()
    );
    let reference = case.reference.max(spread);
    let bound = BOUND.max(10.0 * reference);
    println!("  reference error {reference:.3e}, bound {bound:.3e}");
    let reach = case.f.op.reach();
    let away = |p: &[f64; 3]| case.ends.iter().all(|e| dist(*e, *p) > reach);
    for (label, want) in [("arris's new faces", true), ("the others", false)] {
        let pick: Vec<usize> = (0..pts.len()).filter(|&i| made.contains(&faces[i]) == want).collect();
        let (most, at) = largest(pick.iter().map(|&i| (&phi[i], &pts[i])));
        let past = pick.iter().filter(|&&i| phi[i].abs() > bound).count();
        let far: Vec<usize> = pick.iter().copied().filter(|&i| away(&pts[i])).collect();
        let (most_far, at_far) = largest(far.iter().map(|&i| (&phi[i], &pts[i])));
        let past_far = far.iter().filter(|&&i| phi[i].abs() > bound).count();
        println!("  {label}: {} points, most |phi| {most:.3e} at {at:?}, {past} past the bound", pick.len());
        println!("    farther than {reach:.3} from a seam's end: {} points, most |phi| {most_far:.3e} at {at_far:?}, {past_far} past", far.len());
    }
    // The SDF's face at the new faces' points.
    let on: Vec<usize> = (0..pts.len()).filter(|&i| made.contains(&faces[i])).collect();
    let at: Vec<[f64; 3]> = on.iter().map(|&i| pts[i]).collect();
    let mut named: BTreeMap<String, (usize, f64, usize)> = BTreeMap::new();
    for (name, &i) in faces_at(&case.g, case.soft, &case.s, &at)?.into_iter().zip(&on) {
        let e = named.entry(name.unwrap_or_else(|| "none".into())).or_default();
        e.0 += 1;
        e.1 = e.1.max(phi[i].abs());
        e.2 += usize::from(phi[i].abs() > bound);
    }
    println!("  the SDF's face at the new faces' points: points, most |phi|, past the bound:");
    for (name, (n, most, past)) in &named {
        println!("    {name}: {n}, {most:.3e}, {past}");
    }
    Ok((bound, phi.iter().filter(|x| x.abs() > bound).count()))
}

fn run(f: &Fixture, dir: &str) -> Result<(), BoxError> {
    println!("\n### {}: {}", f.name, f.property);
    let (g, hard, soft, ops) = graph_of(f)?;
    let (s, s2) = (settings(H)?, settings(H / 2.0)?);
    let start = Instant::now();
    let (m0, body0, names) = hard_brep(&g, hard)?;
    println!(
        "hard B-rep: {} faces, {} edges, built and fused in {:.3} s",
        names.len(),
        m0.edges(body0)?.len(),
        start.elapsed().as_secs_f64()
    );

    // The reference's own error: the hard B-rep's points in the hard root's field, if its
    // faces can be tessellated at the chord.
    let reference = match points(&m0, body0, None) {
        Ok((p0, _)) => {
            let phi0 = phi_at(&g, hard, &s, &p0)?;
            let (reference, at) = largest(phi0.iter().zip(&p0));
            println!("reference: the hard B-rep's {} points, most |phi_hard| {reference:.3e} at {at:?}", p0.len());
            reference
        }
        Err(e) => {
            println!("reference: the hard B-rep not tessellated: {}", kind(&e));
            f64::INFINITY
        }
    };

    // The edges to give arris, and the ends of those that are not closed.
    let edges: Vec<Edge> = match f.op {
        Op::Shell(_) => Vec::new(),
        Op::Blend(..) | Op::Chamfer(..) => {
            seams(&g, &s, &ops, (&m0, body0), &names, ON.max(10.0 * reference))?
        }
    };
    let mut ends = Vec::new();
    for &e in &edges {
        if let Some([_, a, b]) = on_edge(&m0, e)?
            && dist(a, b) > 1e-9
        {
            ends.extend([a, b]);
        }
    }
    let case = Case { f, g, soft, s, s2, reference, ends };

    // arris's operation, stopped at LIMIT.
    let begun = Instant::now();
    let poll = move || begun.elapsed().as_secs() >= LIMIT;
    let control = Control::poll(&poll);
    let mut m = m0.clone();
    let made = match f.op {
        Op::Blend(_, r) => fillet(&mut m, body0, &edges, r, &control),
        Op::Chamfer(_, c) => chamfer(&mut m, body0, &edges, c, &control),
        Op::Shell(t) => shell(&mut m, body0, &[], t, ShellSide::Inward, &control),
    };
    let took = begun.elapsed().as_secs_f64();
    let (body, provenance) = match made {
        Ok(made) => made,
        Err(e) => {
            println!("arris: refused in {took:.3} s: {}", kind(&e));
            if edges.len() > 1 {
                alone(&case, &m0, body0, &edges)?;
            }
            println!("RESULT {} refused", f.name);
            return Ok(());
        }
    };
    println!("arris: made in {took:.3} s, {} faces", m.faces(body)?.len());
    let report = check(&m, body, Level::Full);
    println!("check Full: {} ({} violations)", if report.is_ok() { "valid" } else { "INVALID" }, report.violations().len());
    for v in report.violations().iter().take(5) {
        println!("  violation: {}", kind(v));
    }
    let made_faces = generated(&m, body, &provenance, &edges, &m0, body0)?;
    println!("arris's new faces: {}", made_faces.len());
    let (bound, past) = measure(&case, &m, body, &made_faces)?;

    // Volumes.
    let v_arris = mass_properties(&m, body, &Control::NONE)?.volume;
    let est = stampino::mass::estimated(&case.g, soft, &case.s)?;
    let dv = (v_arris - est.properties.volume).abs();
    println!(
        "volume: arris {v_arris:.6}, SDF {:.6} +- {:.6} (ADR-0047's estimate), apart {dv:.6}",
        est.properties.volume, est.volume
    );

    // STEP, read by OpenCASCADE.
    let path = format!("{dir}/{}.stp", f.name);
    std::fs::write(&path, step::write(&m, &[body])?)?;
    let read = occt(&path)?;
    println!("OpenCASCADE: {read}");
    let occt_ok = read.contains("valid 1 ") && read.contains("solids 1 ") && read.contains("free 0 ");

    let within = dv <= est.volume;
    let agrees = report.is_ok() && occt_ok && past == 0 && within;
    println!(
        "RESULT {} made valid={} occt={occt_ok} bound={bound:.3e} past={past} volume_within={within} agrees={agrees}",
        f.name,
        report.is_ok()
    );
    Ok(())
}

/// The edges between the two operands' faces, by the faces' names and by the operands'
/// fields at the edge's midpoint; the named ones are returned, the two sets compared.
fn seams(
    g: &Graph,
    s: &Settings,
    ops: &[NodeId],
    (m, body): (&Model, Body),
    names: &BTreeMap<FaceId, String>,
    on: f64,
) -> Result<Vec<Edge>, BoxError> {
    println!("seams by field: both operands' |phi| under {on:.3e} at the edge's middle");
    // Each operand's faces' names, as its own B-rep names them.
    let mut owner: Vec<BTreeSet<String>> = Vec::new();
    for &op in ops {
        let Representation::Brep(shape) = g.representation(op)? else {
            return Err("an operand is SDF-only".into());
        };
        owner.push(stampino_brep::brep(&shape)?.face_names().iter().cloned().collect());
    }
    let of = |name: &str| -> Option<usize> { owner.iter().position(|set| set.contains(name)) };
    let edges = m.edges(body)?;
    let (mut by_name, mut by_field) = (BTreeSet::new(), BTreeSet::new());
    let mut unowned = 0;
    let mut mids = Vec::new();
    for (k, &e) in edges.iter().enumerate() {
        let side = sides(m, body, e)?;
        let owners: Vec<Option<usize>> = side.iter().map(|f| names.get(f).and_then(|n| of(n))).collect();
        unowned += owners.iter().filter(|o| o.is_none()).count();
        if let [Some(a), Some(b)] = owners[..]
            && a != b
        {
            by_name.insert(k);
        }
        if let Some([p, ..]) = on_edge(m, e)? {
            mids.push((k, p));
        }
    }
    let at: Vec<[f64; 3]> = mids.iter().map(|(_, p)| *p).collect();
    let fa = phi_at(g, ops[0], s, &at)?;
    let fb = phi_at(g, ops[1], s, &at)?;
    for (((k, _), a), b) in mids.iter().zip(&fa).zip(&fb) {
        if a.abs() < on && b.abs() < on {
            by_field.insert(*k);
        }
    }
    // Each seam's property: the angle between the operands' normals at its middle, by
    // central differences of their fields, and its faces' surfaces' kinds.
    for (seam, &k) in by_name.iter().enumerate() {
        let Some([p, ..]) = on_edge(m, edges[k])? else { continue };
        let mut normal = [[0.0; 3]; 2];
        for (o, n) in normal.iter_mut().enumerate() {
            for (axis, c) in n.iter_mut().enumerate() {
                let (mut lo, mut hi) = (p, p);
                lo[axis] -= 1e-5;
                hi[axis] += 1e-5;
                let v = phi_at(g, ops[o], s, &[lo, hi])?;
                *c = v[1] - v[0];
            }
            let len = dist(*n, [0.0; 3]);
            *n = n.map(|c| c / len);
        }
        let dot: f64 = (0..3).map(|i| normal[0][i] * normal[1][i]).sum();
        let kinds: Vec<String> = sides(m, body, edges[k])?
            .iter()
            .map(|f| m.face(*f).and_then(|x| m.surface(x.surface())).map(|s| format!("{s:?}")))
            .map(|t| t.map(|t| t.split([' ', '(', '{']).next().unwrap_or("").to_owned()))
            .collect::<Result<_, _>>()?;
        println!("seam {seam}: normals {:.3} degrees apart, faces {kinds:?}", dot.clamp(-1.0, 1.0).acos().to_degrees());
    }
    let sample: Vec<&String> = names.values().take(3).collect();
    println!("faces' names, e.g. {sample:?}; {unowned} sides of edges named by neither operand");
    println!("seams: {} by name, {} by field, the same: {}", by_name.len(), by_field.len(), by_name == by_field);
    Ok(by_name.into_iter().map(|k| edges[k]).collect())
}

/// The faces of `body` that arris made: generated from an edge given, or for a shell, every
/// face neither the solid's nor recorded as a piece of one.
fn generated(
    m: &Model,
    body: Body,
    provenance: &Provenance,
    edges: &[Edge],
    m0: &Model,
    body0: Body,
) -> Result<BTreeSet<FaceId>, BoxError> {
    let mut out = BTreeSet::new();
    if edges.is_empty() {
        let mut outer: BTreeSet<FaceId> = BTreeSet::new();
        for f in m0.faces(body0)? {
            outer.insert(f.id);
            for s in provenance.modified_from(Shape::new(f.id, Orientation::Forward)) {
                if let EntityId::Face(x) = s.id {
                    outer.insert(x);
                }
            }
        }
        out.extend(m.faces(body)?.into_iter().map(|f| f.id).filter(|f| !outer.contains(f)));
        return Ok(out);
    }
    for e in edges {
        for s in provenance.generated_from(Shape::new(e.id, Orientation::Forward)) {
            if let EntityId::Face(x) = s.id {
                out.insert(x);
            }
        }
    }
    Ok(out)
}

/// Each edge given alone, where arris refused them together, each made one measured.
fn alone(case: &Case<'_>, m0: &Model, body0: Body, edges: &[Edge]) -> Result<(), BoxError> {
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut made = 0;
    let mut slowest = 0.0_f64;
    for (k, &e) in edges.iter().enumerate() {
        let mut m = m0.clone();
        let begun = Instant::now();
        let poll = move || begun.elapsed().as_secs() >= LIMIT;
        let control = Control::poll(&poll);
        let r = match case.f.op {
            Op::Blend(_, r) => fillet(&mut m, body0, &[e], r, &control),
            Op::Chamfer(_, c) => chamfer(&mut m, body0, &[e], c, &control),
            Op::Shell(_) => return Err("a shell has no edges".into()),
        };
        slowest = slowest.max(begun.elapsed().as_secs_f64());
        match r {
            Ok((body, provenance)) => {
                made += 1;
                println!(" seam {k} alone: made, {} faces", m.faces(body)?.len());
                let new = generated(&m, body, &provenance, &[e], m0, body0)?;
                measure(case, &m, body, &new)?;
            }
            Err(e) => {
                println!(" seam {k} alone: refused: {}", kind(&e));
                *kinds.entry(kind(&e)).or_default() += 1;
            }
        }
    }
    println!("  each seam alone: {made} of {} made, the slowest {slowest:.3} s", edges.len());
    for (k, n) in kinds {
        println!("  refused {n}: {k}");
    }
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut dir = String::from("out");
    let mut only = BTreeSet::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--dir" {
            dir = it.next().ok_or("--dir needs a directory")?.clone();
        } else {
            only.insert(a.clone());
        }
    }
    std::fs::create_dir_all(&dir)?;
    println!(
        "chord {CHORD:e} mm, spacing {SPACING} mm, h {H} and {} mm, band {BAND}, bound max({BOUND:e}, 10 x reference), limit {LIMIT} s",
        H / 2.0
    );
    for f in &FIXTURES {
        if (only.contains("all") || only.contains(f.name))
            && let Err(e) = run(f, &dir)
        {
            println!("RESULT {} error: {}", f.name, kind(&e));
        }
    }
    Ok(())
}
