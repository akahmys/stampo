//! One shape at lengths scaled by powers of two, which rounding scales with exactly: what is
//! not the same is a tolerance's, held in the graph's unit.

use std::collections::BTreeMap;

use crate::Fails;
use stampo::brodo::tree::Axis;
use stampo::{Settings, Unit, evaluate};
use stampo_param::*;

type V = [f64; 3];
const NODES: [V; 4] = [[-6.03, -5.07, 0.31], [-2.03, -4.37, 0.31], [1.97, -1.03, 0.31], [4.97, 2.03, 0.31]];
const SQUARE: [[f64; 2]; 4] = [[-0.83, -0.71], [0.79, -0.71], [0.79, 0.87], [-0.83, 0.87]];

fn cubic(g: &mut Graph, s: f64, z: f64) -> Result<NodeId, Fails> {
    let p = NODES.map(|q| [s * q[0], s * q[1], s * (q[2] + z)]);
    Ok(g.add(Node::Curve3d(Curve3d::new(3, vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], p.to_vec(), vec![1.0; 4])))?)
}
fn disc(g: &mut Graph, s: f64, z: f64, th: f64) -> Result<NodeId, Fails> {
    let d = g.add(Node::Curve(Curve::polyline(vec![[1.53 * s, z * s], [6.03 * s, z * s]])))?;
    let map = g.add(Node::MeridionalMap(MeridionalMap::new(d)))?;
    let l = g.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [1.3, th]])))?;
    Ok(g.add(Node::OnMap(OnMap::new(map, l)))?)
}
fn shape(g: &mut Graph, w: &str, s: f64) -> Result<NodeId, Fails> {
    let square = |k: f64| SQUARE.map(|q| [k * s * q[0], k * s * q[1]]).to_vec();
    let node = match w {
        "block" => Node::Extrusion(Extrusion::new([[2.13, -1.07], [7.31, -1.07], [7.31, 0.89], [4.17, 0.89], [4.17, 2.61], [2.13, 2.61]].map(|q| [s * q[0], s * q[1]]).to_vec(), -0.93 * s, 3.17 * s)),
        "ring" => { let c = g.add(Node::Curve(Curve::circle([5.03 * s, 0.07 * s], 1.71 * s)))?; Node::Revolution(Revolution::of(Profile::Curve(c))) }
        "scroll" => { let c = g.add(Node::Curve(Curve::circle([1.03 * s, 0.51 * s], 1.97 * s)))?; let a = g.add(Node::Law(Law::linear(6.03 * s, 7.07 * s)))?; let b = g.add(Node::Law(Law::linear(1.0, 1.5)))?;
            Node::Scroll(Scroll::new(Profile::Curve(c), [a, b], -2.03 * s, [Value::Number(0.113), Value::Number(4.113)], 1.53)) }
        "sweep" => { let p = cubic(g, s, 0.0)?; let a = g.add(Node::Law(Law::linear(1.0, 0.61)))?; let b = g.add(Node::Law(Law::linear(0.0, 1.57)))?; Node::Sweep(Sweep::new(Profile::Polygon(square(1.0)), p, 1.53).scaled(a).twisted(b)) }
        "loft" => { let p = cubic(g, s, 0.0)?; Node::Loft(Loft::new(p, vec![Section::new(0.0, Profile::Polygon(square(0.7))), Section::new(0.37, Profile::Polygon(square(1.4))), Section::new(1.0, Profile::Polygon(square(0.5)))], 2.03)) }
        "blade" | "blade3" => { let (a, b) = if w == "blade" { (disc(g, s, -3.03, 1.0)?, disc(g, s, -0.07, 1.21)?) } else { (cubic(g, s, 0.0)?, cubic(g, s, 2.9)?) };
            let r = g.add(Node::Ruled(Ruled::new(a, b)))?; let l = g.add(Node::Law(Law::linear(0.41 * s, 1.23 * s)))?; Node::Thickening(Thickening::new(r, l, 1.61)) }
        "gyroid" => { let c = g.add(Node::Extrusion(Extrusion::new([[0.13, 0.17], [7.31, 0.17], [7.31, 7.29], [0.13, 7.29]].map(|q| [s * q[0], s * q[1]]).to_vec(), 0.11 * s, 7.37 * s)))?; Node::Tpms(Tpms::new(TpmsKind::Gyroid, c, 7.3 * s, 0.9 * s)) }
        _ => { let (op, of) = w.split_once('-').ok_or("shape")?; let a = shape(g, of, s)?;
            match op { "offset" => Node::Offset(Offset::new(a, 0.41 * s)), "shell" => Node::Shell(Shell::new(a, 0.33 * s)), "opening" => Node::Opening(Opening::new(a, 0.31 * s)),
                _ => { let c = g.add(Node::Cylinder(Cylinder::new(3.03 * s, -s, 1.13 * s)))?; Node::Blend(Blend::new(BlendOperation::Union, a, c, 0.75 * s)) } } }
    };
    Ok(g.add(node)?)
}

type Found = (BTreeMap<[i32; 3], f64>, BTreeMap<([i32; 3], usize), (u32, [f32; 3], u32)>);
fn made(w: &str, s: f64) -> Result<Found, Fails> {
    let mut g = Graph::new(Unit::Millimetre);
    let root = shape(&mut g, w, s)?;
    let sdf = evaluate(&g, root, &Settings::new(0.5 * s, 3)?.with_hermite(160)?)?;
    let (mut values, mut set) = (BTreeMap::new(), BTreeMap::new());
    let h = sdf.hermite.as_ref().ok_or("no Hermite data")?;
    let t = sdf.grid.topology();
    for n in t.leaf_numbers() { for v in t.leaf_voxels(n)? { values.insert(v, f64::from(sdf.grid.value_at(v)?) / s); } }
    let t = h.topology();
    for n in t.leaf_numbers() { for (k, v) in t.leaf_voxels(n)?.enumerate() { for (i, a) in Axis::ALL.into_iter().enumerate() {
        if let Some(c) = h.crossings().get(n, a, k) { set.insert((v, i), (c.fraction.to_bits(), c.normal, c.group)); }
    } } }
    Ok((values, set))
}

fn field(w: &str) -> Result<String, Fails> {
    let (v1, c1) = made(w, 1.0)?;
    let mut out = String::new();
    for e in [-40, -20, -10, 10, 20, 40] {
        let (v, c) = made(w, 2.0_f64.powi(e))?;
        let n = v1.iter().filter(|(k, x)| v.get(*k) != Some(*x)).count();
        let (mut m, mut turn, mut past) = (0, 0.0_f32, 0);
        for (k, x) in &c1 {
            let Some(y) = c.get(k) else { m += 1; continue };
            m += u32::from(x != y);
            let t = (0..3).map(|i| (x.1[i] - y.1[i]).abs()).fold(0.0, f32::max);
            past += u32::from(t > 1e-6); turn = turn.max(t);
        }
        out += &format!("{w} by 2^{e}: values {n} of {} unlike; crossings {m} of {} unlike, {past} turned past 1e-6, by {turn:.1e} at most\n", v1.len(), c1.len());
    }
    Ok(out)
}

fn solid(w: &str) -> String {
    let mut out = String::new();
    for e in [0, -30, -20, -16, -10, 10, 16, 20] {
        let s = 2.0_f64.powi(e);
        let run = || -> Result<String, Fails> {
            let mut g = Graph::new(Unit::Millimetre);
            let root = shape(&mut g, w, s)?;
            let Representation::Brep(b) = g.representation(root)? else { return Err("SDF only".into()) };
            let b = stampo_brep::brep(&b)?;
            let step = if b.step().is_ok() { "written" } else { "refused" };
            Ok(format!("{} faces, volume {:.9}, STEP {step}", b.face_names().len(), b.mass_properties()?.volume / s.powi(3)))
        };
        out += &format!("{w} B-rep by 2^{e}: {}\n", run().unwrap_or_else(|e| format!("refused, {}", e.to_string().chars().take(90).collect::<String>())));
    }
    out
}

pub fn run(breps: bool, names: &[&str]) -> Result<(), Fails> {
    let made: Vec<String> = std::thread::scope(|sc| {
        let all: Vec<_> = names.iter().map(|w| sc.spawn(move || if breps { Ok(solid(w)) } else { field(w) })).collect();
        all.into_iter().map(|t| t.join().map_err(|_| "a thread failed")?).collect::<Result<_, Fails>>()
    })?;
    print!("{}", made.concat());
    Ok(())
}
