//! The cases: a base shape, off the lattice or on it, under one operation, with the rule its
//! crossings' normals are judged by, node by node.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::reference::{self as r, F, V, P};
use stampo::Unit;
use stampo_param::*;

pub type R<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub type Fs = Arc<dyn Fn(V) -> f64 + Sync + Send>;

/// How a node's crossings' normals are judged.
pub enum Rule {
    /// The field's gradient.
    Gradient(Fs),
    /// The direction from the field's surface's nearest point, within a radius.
    Foot(Fs, f64),
    /// The rolling ball of the radius over the distances to two surfaces.
    Ball(Fs, Fs, f64),
}
pub struct Made { pub graph: Graph, pub root: NodeId, pub rules: BTreeMap<String, Rule>, pub back: Option<Box<dyn Fn(V) -> V + Sync>>, pub turn: Option<Box<dyn Fn(V) -> V + Sync>> }

const NODES: [V; 4] = [[-6.03, -5.07, 0.31], [-2.03, -4.37, 0.31], [1.97, -1.03, 0.31], [4.97, 2.03, 0.31]];
const SQUARE: [[f64; 2]; 4] = [[-0.83, -0.71], [0.79, -0.71], [0.79, 0.87], [-0.83, 0.87]];
fn curve3(g: &mut Graph, p: [V; 4]) -> R<NodeId> { Ok(g.add(Node::Curve3d(Curve3d::new(3, vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], p.to_vec(), vec![1.0; 4])))?) }
fn on_disc(g: &mut Graph, from: [f64; 2], to: [f64; 2], m: f64, th: f64) -> R<NodeId> { let d = g.add(Node::Curve(Curve::polyline(vec![from, to])))?; let map = g.add(Node::MeridionalMap(MeridionalMap::new(d)))?;
    let l = g.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [m, th]])))?; Ok(g.add(Node::OnMap(OnMap::new(map, l)))?) }

/// The bases' names.
pub const BASES: [&str; 14] = ["block", "rod", "scroll", "sweep", "loft", "blade-constant", "blade-linear", "blade-bent", "blade-cone", "blade3-constant", "blade3-bent", "gyroid", "schwarz", "diamond"];

/// The base `w`, and its field.
fn base(g: &mut Graph, w: &str) -> R<(NodeId, Fs, Option<f64>)> {
    let (w, on) = w.strip_suffix("-on").map_or((w, false), |w| (w, true));
    let plain = |id: NodeId, f: F| Ok((id, Arc::from(f), None));
    if let Some((kind, rest)) = w.split_once('=') {
        let (k, kind) = match kind { "gyroid" => (0, TpmsKind::Gyroid), "schwarz" => (1, TpmsKind::SchwarzP), _ => (2, TpmsKind::Diamond) };
        let (period, part) = rest.split_once('/').ok_or("period/part")?; let (period, part): (f64, f64) = (period.parse()?, part.parse()?);
        // The thickness's half, a part of the surface's least radius of curvature.
        let thick = 2.0 * part * period * r::sharpest(k);
        let q = vec![[0.13, 0.17], [7.31, 0.17], [7.31, 7.29], [0.13, 7.29]];
        let c = g.add(Node::Extrusion(Extrusion::new(q, 0.11, 7.37)))?;
        let id = g.add(Node::Tpms(Tpms::new(kind, c, period, thick)))?;
        return Ok((id, Arc::from(r::tpms(k, period)), Some(0.5 * thick)));
    }
    match w {
        "block" => { let (v, lo, hi) = if on { (vec![[2.0, -1.0], [7.25, -1.0], [7.25, 0.75], [4.25, 0.75], [4.25, 2.5], [2.0, 2.5]], -1.0, 3.25) } else { (vec![[2.13, -1.07], [7.31, -1.07], [7.31, 0.89], [4.17, 0.89], [4.17, 2.61], [2.13, 2.61]], -0.93, 3.17) };
            let id = g.add(Node::Extrusion(Extrusion::new(v.clone(), lo, hi)))?; plain(id, Box::new(move |p| r::extrude(r::polygon([p[0], p[1]], &v), (lo - p[2]).max(p[2] - hi)))) }
        "rod" => { let (x, y, rad, lo, hi) = if on { (4.0, 0.0, 1.5, -2.0, 4.25) } else { (4.03, 0.07, 1.63, -2.11, 4.37) }; let c = g.add(Node::Cylinder(Cylinder::new(rad, lo, hi)))?; let _ = c;
            let id = g.add(Node::Transform(Transform::new(c).moved([x, y, 0.0])))?; plain(id, Box::new(move |p| r::extrude((p[0] - x).hypot(p[1] - y) - rad, (lo - p[2]).max(p[2] - hi)))) }
        "scroll" => { let (z, from) = if on { (-2.0, 0.0) } else { (-2.03, 0.113) }; let c = g.add(Node::Curve(Curve::circle([1.03, 0.51], 1.97)))?; let a = g.add(Node::Law(Law::linear(6.03, 7.07)))?; let b = g.add(Node::Law(Law::linear(1.0, 1.5)))?;
            let id = g.add(Node::Scroll(Scroll::new(Profile::Curve(c), [a, b], z, [Value::Number(from), Value::Number(from + 4.0)], 1.53)))?; plain(id, r::scroll([1.03, 0.51], 1.97, [6.03, 7.07], [1.0, 1.5], z, (from, 4.0))) }
        "sweep" => { let p = curve3(g, NODES)?; let a = g.add(Node::Law(Law::linear(1.0, 0.61)))?; let b = g.add(Node::Law(Law::linear(0.0, 1.57)))?;
            let id = g.add(Node::Sweep(Sweep::new(Profile::Polygon(SQUARE.to_vec()), p, 1.53).scaled(a).twisted(b)))?; plain(id, r::sweep(r::bezier(NODES), |_| SQUARE.to_vec(), [1.0, 0.61], [0.0, 1.57])) }
        "loft" => { let p = curve3(g, NODES)?; let s: [(f64, [[f64; 2]; 4]); 3] = [(0.0, [[-0.61, -0.53], [0.67, -0.53], [0.67, 0.59], [-0.61, 0.59]]), (0.37, [[-0.29, -1.43], [1.41, -0.31], [0.33, 1.37], [-1.39, 0.27]]), (1.0, [[-0.43, -0.41], [0.47, -0.41], [0.47, 0.39], [-0.43, 0.39]])];
            let id = g.add(Node::Loft(Loft::new(p, s.iter().map(|(t, q)| Section::new(*t, Profile::Polygon(q.to_vec()))).collect(), 2.03)))?;
            plain(id, r::sweep(r::bezier(NODES), move |t| { let (a, b) = if t <= 0.37 { (&s[0], &s[1]) } else { (&s[1], &s[2]) }; let k = (t - a.0) / (b.0 - a.0); (0..4).map(|i| [0, 1].map(|c| (1.0 - k) * a.1[i][c] + k * b.1[i][c])).collect() }, [1.0, 1.0], [0.0, 0.0])) }
        _ => { let (path, law) = w.split_once('-').ok_or("base")?; let (z0, z1) = if on { (-3.0, 0.0) } else { (-3.03, -0.07) };
            let (from, to, a, b): (NodeId, NodeId, P, P) = match (path, law) {
                ("blade3", _) => { let (p, mut q) = (NODES, NODES); for (k, c) in q.iter_mut().enumerate() { c[2] = 3.13; c[0] += 0.31 * k as f64; } (curve3(g, p)?, curve3(g, q)?, r::bezier(p), r::bezier(q)) }
                (_, "cone") => { let k = 0.31; let a = [1.53, z0]; let b = [1.53, z1]; (on_disc(g, a, [7.53, z0 + 6.0 * k], 1.3, 1.0)?, on_disc(g, b, [7.53, z1 + 6.0 * k], 1.3, 1.21)?, r::conical(1.53, z0, k, 1.3, 1.0), r::conical(1.53, z1, k, 1.3, 1.21)) }
                _ => (on_disc(g, [1.53, z0], [6.03, z0], 1.3, 1.0)?, on_disc(g, [1.53, z1], [6.03, z1], 1.3, 1.21)?, r::spiral(1.53, z0, 1.3, 1.0), r::spiral(1.53, z1, 1.3, 1.21)) };
            let s = g.add(Node::Ruled(Ruled::new(from, to)))?;
            let (l, v): (Law, r::L) = match law { "constant" => (Law::constant(0.61), Box::new(|_| 0.61)), "linear" => (Law::linear(0.41, 1.23), Box::new(|t| 0.41 + 0.82 * t)),
                _ => (Law::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], vec![0.41, 1.63, 0.53], vec![1.0; 3]), Box::new(|t: f64| { let u = 1.0 - t; 0.41 * u * u + 2.0 * 1.63 * u * t + 0.53 * t * t })) };
            let l = g.add(Node::Law(l))?; let id = g.add(Node::Thickening(Thickening::new(s, l, 1.61)))?; plain(id, r::thickening(a, b, v)) }
    }
}

/// The operations' names.
pub const OPS: [&str; 18] = ["alone", "cut", "cutby", "blend", "chamfer", "shell", "offset", "inset", "opening", "closing", "placed", "mirrored", "row", "tilted", "cutoffset", "shelloffset", "cutshell", "blendcut"];

fn key(id: NodeId) -> String { id.to_string().chars().filter(char::is_ascii_digit).collect() }

/// The exact distances behind the fillets of M4's housing as its graph has them: a box of
/// 40 × 30 × 20 hollowed to a wall of 2, a boss of radius 6 from 0 to 16 joined by a ball of
/// 2, and a hole of radius 3 cut by one of 1.
pub fn housing() -> BTreeMap<String, Rule> {
    let boxed = |p: V, h: V| { let q = [0, 1, 2].map(|k| p[k].abs() - h[k]); r::len(q.map(|c| c.max(0.0))) + q[0].max(q[1]).max(q[2]).min(0.0) };
    let wall: Fs = Arc::new(move |p| { let (o, i) = (boxed(p, [20.0, 15.0, 10.0]), boxed(p, [18.0, 13.0, 8.0])); if o > 0.0 { o } else if i < 0.0 { -i } else { -(-o).min(i) } });
    let round = |r: f64, z0: f64, z1: f64| -> Fs { Arc::new(move |p: V| r::extrude(p[0].hypot(p[1]) - r, (z0 - p[2]).max(p[2] - z1))) };
    let (boss, hole, near) = (round(6.0, 0.0, 16.0), round(3.0, -20.0, 30.0), wall.clone());
    let (both, other): (Fs, Fs) = { let b = boss.clone(); (Arc::new(move |p| -near(p).min(b(p))), hole) };
    BTreeMap::from([("3".into(), Rule::Ball(wall, boss, 2.0)), ("5".into(), Rule::Ball(other, both, 1.0))])
}

/// `op:base`.
pub fn made(w: &str) -> R<Made> {
    let (op, b) = w.split_once(':').unwrap_or(("alone", w));
    let mut graph = Graph::new(Unit::Millimetre); let g = &mut graph; let mut rules = BTreeMap::new();
    let (a, f, sheet) = base(g, b)?;
    if let Ok(Node::Tpms(t)) = g.get(a) { let q = vec![[0.13, 0.17], [7.31, 0.17], [7.31, 7.29], [0.13, 7.29]]; rules.insert(key(t.body()), Rule::Gradient(Arc::new(move |p: V| r::extrude(r::polygon([p[0], p[1]], &q), (0.11 - p[2]).max(p[2] - 7.37))))); }
    let shape = |f: &Fs| match sheet { Some(h) => Rule::Foot(f.clone(), h), None => Rule::Gradient(f.clone()) };
    // A moved rod's crossings are its cylinder's.
    let own = |g: &Graph, id: NodeId| match g.get(id) { Ok(Node::Transform(t)) => key(t.operand()), _ => key(id) };
    rules.insert(own(g, a), shape(&f));
    // The solid's own surface, for the operations that measure from it.
    let solid: Fs = match sheet { Some(_) => Arc::new(|_| f64::NAN), None => f.clone() };
    // A block's and a rod's fields are their distances, whose gradients are the directions.
    let exact = b.starts_with("block") || b.starts_with("rod");
    let far = |f: &Fs, d: f64| if exact { Rule::Gradient(f.clone()) } else { Rule::Foot(f.clone(), d) };
    let (cx, cy, cr, lo, hi) = (4.03, 1.07, 1.63, -4.11, 6.37);
    let near: Fs = Arc::new(move |p: V| r::extrude((p[0] - cx).hypot(p[1] - cy) - cr, (lo - p[2]).max(p[2] - hi)));
    let mut rod = |g: &mut Graph, rules: &mut BTreeMap<String, Rule>| -> R<NodeId> { let c = g.add(Node::Cylinder(Cylinder::new(cr, lo, hi)))?; rules.insert(key(c), Rule::Gradient(near.clone())); Ok(g.add(Node::Transform(Transform::new(c).moved([cx, cy, 0.0])))?) };
    let (mut back, mut turn): (Option<Box<dyn Fn(V) -> V + Sync>>, Option<Box<dyn Fn(V) -> V + Sync>>) = (None, None);
    let mut place = |axis: V, angle: f64, scale: f64, mirror: Option<V>, by: V| { let k = r::unit(axis);
        let rot = move |v: V| { let (s, c) = (-angle).sin_cos(); r::add(r::add(v.map(|e| e * c), s, r::cross(k, v)), (1.0 - c) * r::dot(k, v), k) };
        let flip = move |v: V| match mirror { Some(m) => { let m = r::unit(m); r::add(v, -2.0 * r::dot(v, m), m) } None => v };
        back = Some(Box::new(move |p| flip(rot(r::sub(p, by))).map(|e| e / scale))); turn = Some(Box::new(move |v| flip(rot(v)))); };
    let root = match op {
        "alone" => a,
        "cut" => { let c = rod(g, &mut rules)?; g.add(Node::Difference(Difference::new(a, c)))? }
        "cutby" => { let c = rod(g, &mut rules)?; g.add(Node::Difference(Difference::new(c, a)))? }
        "blend" | "blendcut" => { let c = rod(g, &mut rules)?; let (o, x, y) = if op == "blend" { (BlendOperation::Union, a, c) } else { (BlendOperation::Difference, c, a) }; let id = g.add(Node::Blend(Blend::new(o, x, y, 0.51)))?;
            let minus = |f: &Fs| -> Fs { let f = f.clone(); Arc::new(move |p| -f(p)) }; rules.insert(key(id), if op == "blend" { Rule::Ball(solid.clone(), near.clone(), 0.51) } else { Rule::Ball(minus(&near), solid.clone(), 0.51) }); id }
        "chamfer" => { let c = rod(g, &mut rules)?; g.add(Node::Chamfer(Chamfer::new(BlendOperation::Union, a, c, 0.51)))? }
        "shell" => { let id = g.add(Node::Shell(Shell::new(a, 0.33)))?; rules.insert(key(id), far(&solid, 0.33)); id }
        "offset" => { let id = g.add(Node::Offset(Offset::new(a, 0.27)))?; rules.insert(key(id), far(&solid, 0.27)); id }
        "inset" => { let id = g.add(Node::Offset(Offset::new(a, -0.17)))?; rules.insert(key(id), far(&solid, 0.17)); id }
        "opening" => { let id = g.add(Node::Opening(Opening::new(a, 0.23)))?; id }
        "closing" => g.add(Node::Closing(Closing::new(a, 0.23)))?,
        "placed" => { place([1.0, 2.0, 3.0], 0.73, 1.21, None, [0.31, -0.23, 0.17]); g.add(Node::Transform(Transform::new(a).scaled(1.21).turned([1.0, 2.0, 3.0], 0.73).moved([0.31, -0.23, 0.17])))? }
        "mirrored" => { place([1.0, 2.0, 3.0], 0.73, 0.83, Some([1.0, 0.37, -0.51]), [0.31, -0.23, 0.17]); g.add(Node::Transform(Transform::new(a).scaled(0.83).mirrored([1.0, 0.37, -0.51]).turned([1.0, 2.0, 3.0], 0.73).moved([0.31, -0.23, 0.17])))? }
        "tilted" => { place([1.0, 2.0, 3.0], 0.003, 1.0, None, [0.0; 3]); g.add(Node::Transform(Transform::new(a).turned([1.0, 2.0, 3.0], 0.003)))? }
        "row" => g.add(Node::LinearPattern(LinearPattern::new(a, [0.0, 0.0, 9.0], 2.0)))?,
        "cutoffset" => { let o = g.add(Node::Offset(Offset::new(a, 0.27)))?; rules.insert(key(o), far(&solid, 0.27)); let c = rod(g, &mut rules)?; g.add(Node::Difference(Difference::new(c, o)))? }
        "cutshell" => { let o = g.add(Node::Shell(Shell::new(a, 0.33)))?; rules.insert(key(o), far(&solid, 0.33)); let c = rod(g, &mut rules)?; g.add(Node::Difference(Difference::new(c, o)))? }
        "shelloffset" => { let o = g.add(Node::Offset(Offset::new(a, 0.27)))?; rules.insert(key(o), far(&solid, 0.27)); g.add(Node::Shell(Shell::new(o, 0.31)))? }
        _ => return Err(format!("no operation {op}").into()),
    };
    Ok(Made { graph, root, rules, back, turn })
}
