//! The product's solids, whole: what each mode makes of them, and its time.

use std::collections::BTreeMap;
use std::time::Instant;

use crate::curves::{Random, Shape, circle, clamped, curve};
use crate::{Fails, Line, MODES};
use stampo::brodo::tree::Axis;
use stampo::{Sdf, Settings, Unit, evaluate, r7};
use stampo_param::*;

/// A curve's signed distance at the points, its region made once.
pub fn region(c: &Curve, ps: &[[f64; 3]]) -> Result<f64, Fails> {
    Ok(stampo::curve::signed_distances(c, ps)?)
}

pub fn profile(name: &str) -> Result<Shape<2>, Fails> {
    let mut parts = name.split(',');
    let family = parts.next().ok_or("family")?;
    if family == "circle" { return Ok(circle([0.03, 0.07], 4.13)); }
    let (degree, weight, seed): (usize, f64, u64) = (parts.next().ok_or("degree")?.parse()?, parts.next().ok_or("weight")?.parse()?, parts.next().ok_or("seed")?.parse()?);
    let mut r = Random::new(seed);
    if family != "ring" { return Ok(curve(family, degree, weight, &mut r)); }
    // As the preliminary measurement's: 13 points about a centre, or the degree's one span.
    let n = if degree >= 12 { degree + 1 } else { 13 };
    let mut points: Vec<[f64; 2]> = (0..n).map(|k| { let a = std::f64::consts::TAU * k as f64 / (n - 1) as f64; let q = r.from(1.0, 6.0); [q * a.cos() + 0.03, q * a.sin() + 0.07] }).collect();
    let mut weights: Vec<f64> = (0..n).map(|_| weight.powf(2.0 * r.unit() - 1.0)).collect();
    points[n - 1] = points[0]; weights[n - 1] = weights[0];
    let spans = n - degree;
    Ok(Shape { degree, knots: clamped(degree, &(1..spans).map(|i| i as f64 / spans as f64).collect::<Vec<_>>()), points, weights })
}

fn path(g: &mut Graph) -> Result<NodeId, Fails> {
    let p = [[-6.03, -5.07, 0.31], [-2.03, -4.37, 1.31], [1.97, -1.03, 0.71], [4.97, 2.03, 0.31], [7.03, 6.03, 3.31]];
    Ok(g.add(Node::Curve3d(Curve3d::new(3, clamped(3, &[0.43]), p.to_vec(), vec![1.0; 5])))?)
}
fn disc(g: &mut Graph, z: f64, th: f64) -> Result<NodeId, Fails> {
    let d = g.add(Node::Curve(Curve::polyline(vec![[1.53, z], [6.03, z]])))?;
    let map = g.add(Node::MeridionalMap(MeridionalMap::new(d)))?;
    let l = g.add(Node::Curve(Curve::new(3, clamped(3, &[]), vec![[0.0, 0.0], [0.4, 0.9 * th], [0.9, 0.2 * th], [1.3, th]], vec![1.0; 4])))?;
    Ok(g.add(Node::OnMap(OnMap::new(map, l)))?)
}

/// Two paths of a degree and spread of weights, `map` or `3d`, that turn to and fro along the
/// way, a blade between them.
fn wild(g: &mut Graph, what: &str) -> Result<(NodeId, NodeId), Fails> {
    let v: Vec<&str> = what.split(',').collect();
    let [on, degree, weight, seed] = v[..] else { return Err("map or 3d,degree,weight,seed".into()) };
    let (degree, weight, mut r): (usize, f64, Random) = (degree.parse()?, weight.parse()?, Random::new(seed.parse()?));
    let n = degree.max(9) + 1;
    let side: Vec<f64> = (0..n).map(|_| r.from(-1.0, 1.0)).collect();
    let weights: Vec<f64> = (0..n).map(|_| weight.powf(2.0 * r.unit() - 1.0)).collect();
    let spans = n - degree;
    let knots = clamped(degree, &(1..spans).map(|i| i as f64 / spans as f64).collect::<Vec<_>>());
    let along = |k: usize| k as f64 / (n - 1) as f64;
    let mut one = |z: f64| -> Result<NodeId, Fails> {
        if on == "3d" {
            let p = (0..n).map(|k| [-7.03 + 14.0 * along(k), 4.0 * side[k], z + 0.3 * side[n - 1 - k]]).collect();
            return Ok(g.add(Node::Curve3d(Curve3d::new(degree as u32, knots.clone(), p, weights.clone())))?);
        }
        let d = g.add(Node::Curve(Curve::polyline(vec![[1.53, z], [9.03, z]])))?;
        let map = g.add(Node::MeridionalMap(MeridionalMap::new(d)))?;
        let p = (0..n).map(|k| [1.7 * along(k), 0.9 * side[k]]).collect();
        let l = g.add(Node::Curve(Curve::new(degree as u32, knots.clone(), p, weights.clone())))?;
        Ok(g.add(Node::OnMap(OnMap::new(map, l)))?)
    };
    Ok((one(-3.03)?, one(-0.07)?))
}

/// `use:profile`, the shape a use makes of a profile, or a graph's file.
pub fn made(name: &str) -> Result<(Graph, NodeId), Fails> {
    if name.ends_with(".json") {
        return Ok(stampo_param::read(&std::fs::read(name)?)?);
    }
    let (how, what) = name.split_once(':').ok_or("use:profile")?;
    let mut g = Graph::new(Unit::Millimetre);
    if how == "blade" {
        let (a, b) = if what.contains(',') { wild(&mut g, what)? } else if what == "map" { (disc(&mut g, -3.03, 1.0)?, disc(&mut g, -0.07, 1.21)?) } else {
            let a = path(&mut g)?; let q = [[-6.03, -5.07, 4.31], [-1.03, -5.37, 4.31], [2.97, -0.03, 4.71], [3.97, 3.03, 4.31], [7.73, 6.03, 5.31]];
            (a, g.add(Node::Curve3d(Curve3d::new(3, clamped(3, &[0.43]), q.to_vec(), vec![1.0; 5])))?) };
        let r = g.add(Node::Ruled(Ruled::new(a, b)))?; let l = g.add(Node::Law(Law::linear(0.41, 1.23)))?;
        let root = g.add(Node::Thickening(Thickening::new(r, l, 1.61)))?;
        return Ok((g, root));
    }
    let mut s = profile(what)?;
    if how != "extrude" && how != "revolve" && how != "scroll" { for p in &mut s.points { *p = p.map(|c| 0.23 * c); } }
    if how == "revolve" { for p in &mut s.points { p[0] += 9.07; } }
    if how == "scroll" { for p in &mut s.points { *p = p.map(|c| 0.31 * c); } }
    if how == "pole" {
        // A profile that begins and ends on the axis.
        s = profile(what)?; let n = s.points.len();
        for (k, p) in s.points.iter_mut().enumerate() { let a = std::f64::consts::PI * (k as f64 / (n - 1) as f64 - 0.5); let q = p[0].hypot(p[1]); *p = [q * a.cos(), q * a.sin()]; }
        s.points[0][0] = 0.0; s.points[n - 1][0] = 0.0;
        // Closed by a straight span along the axis, of the same degree.
        let (from, to, d) = (s.points[n - 1], s.points[0], s.degree);
        for k in 1..=d { let t = k as f64 / d as f64; s.points.push([0.0, if k == d { to[1] } else { from[1] + t * (to[1] - from[1]) }]); s.weights.push(s.weights[0]); }
        let w = s.weights[0]; s.weights[n - 1] = w; let end = s.knots.len(); s.knots[end - 1] = 2.0; s.knots.extend(vec![2.0; d]);
    }
    let c = g.add(Node::Curve(Curve::made(&s)))?;
    let of = Profile::Curve(c);
    let node = match how {
        "extrude" => Node::Extrusion(Extrusion::of(of, -2.03, 2.11)),
        "revolve" | "pole" => Node::Revolution(Revolution::of(of)),
        "scroll" => { let a = g.add(Node::Law(Law::linear(6.03, 7.07)))?; let b = g.add(Node::Law(Law::linear(1.0, 1.5)))?; Node::Scroll(Scroll::new(of, [a, b], -2.03, [Value::Number(0.113), Value::Number(4.113)], 1.53)) }
        "sweep" => { let p = path(&mut g)?; let a = g.add(Node::Law(Law::linear(1.0, 0.61)))?; let b = g.add(Node::Law(Law::linear(0.0, 1.57)))?; Node::Sweep(Sweep::new(of, p, 1.53).scaled(a).twisted(b)) }
        "loft" => { let p = path(&mut g)?; let mut t = s.clone(); for q in &mut t.points { *q = [1.3 * q[0], 0.8 * q[1]]; } let e = g.add(Node::Curve(Curve::made(&t)))?;
            Node::Loft(Loft::new(p, vec![Section::new(0.0, of), Section::new(1.0, Profile::Curve(e))], 2.03)) }
        _ => return Err("no such use".into()),
    };
    let root = g.add(node)?;
    Ok((g, root))
}

type Cross = (u32, [f32; 3], u32);
fn records(sdf: &Sdf) -> Result<(BTreeMap<[i32; 3], f32>, BTreeMap<([i32; 3], usize), Cross>), Fails> {
    let (mut values, mut crossings) = (BTreeMap::new(), BTreeMap::new());
    let t = sdf.grid.topology();
    for n in t.leaf_numbers() { for v in t.leaf_voxels(n)? { values.insert(v, sdf.grid.value_at(v)?); } }
    if let Some(h) = &sdf.hermite {
        let t = h.topology();
        for n in t.leaf_numbers() { for (k, v) in t.leaf_voxels(n)?.enumerate() { for (i, a) in Axis::ALL.into_iter().enumerate() {
            if let Some(c) = h.crossings().get(n, a, k) { crossings.insert((v, i), (c.fraction.to_bits(), c.normal, c.group)); }
        } } }
    }
    Ok((values, crossings))
}

fn settings(voxel: f64) -> Result<Settings, Fails> { Ok(Settings::new(voxel, 3)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?) }

/// Two results: values unlike and by how much at most, signs unlike, crossings unlike.
fn unlike(a: &Sdf, b: &Sdf) -> Result<String, Fails> {
    let ((va, ca), (vb, cb)) = (records(a)?, records(b)?);
    let (mut n, mut most, mut signs, mut past) = (0, 0.0_f32, 0, 0);
    for (k, x) in &va { if let Some(y) = vb.get(k) { let e = (x - y).abs(); n += u32::from(x.to_bits() != y.to_bits()); most = most.max(e); past += u32::from(e > 1e-5); signs += u32::from((*x < 0.0) != (*y < 0.0)); } else { n += 1; } }
    let (mut c, mut turn, mut names, mut absent, mut moved) = (0, 0.0_f32, 0, ca.keys().filter(|k| !cb.contains_key(k)).count(), 0.0_f32);
    absent += cb.keys().filter(|k| !ca.contains_key(k)).count();
    for (k, x) in &ca { if let Some(y) = cb.get(k) { c += u32::from(x != y); names += u32::from(x.2 != y.2); moved = moved.max((f32::from_bits(x.0) - f32::from_bits(y.0)).abs()); turn = turn.max((0..3).map(|i| (x.1[i] - y.1[i]).powi(2)).sum::<f32>().sqrt()); } }
    Ok(format!("{n} of {} values unlike, by {most:.1e} at most, {past} past 1e-5, {signs} signs; of {} crossings {c} unlike, {absent} in one alone, moved {moved:.1e}, turned {turn:.1e}, {names} names", va.len(), ca.len()))
}

/// Each solid by A, B and C against today's search of 1024 samples a span.
pub fn solids(names: &[&str]) -> Result<(), Fails> {
    for name in names {
        let (g, root) = made(name)?;
        let voxel = if name.ends_with(".json") { 1.0 } else { 0.25 };
        let by = |m: u32| { r7::set_mode(m); evaluate(&g, root, &settings(voxel)?).map_err(Fails::from) };
        let short = name.rsplit('/').next().unwrap_or(name);
        let dense = match by(r7::DENSE) { Ok(d) => d, Err(e) => { println!("{short}: refused by D: {e}"); continue; } };
        for (label, m) in MODES.into_iter().take(3) {
            match by(m) { Ok(s) => println!("{short} {label} against D: {}", unlike(&s, &dense)?), Err(e) => println!("{short} {label}: refused: {e}") }
        }
        let by_b = by(r7::B)?; let by_a = by(r7::A)?;
        println!("{short} B against A: {}", unlike(&by_b, &by_a)?);
    }
    Ok(())
}

/// Closed profiles extruded, 20 of a kind: the voxels in the middle, by each mode, for
/// `reference` to set against the exact distance.
pub fn grid(degree: usize, weight: f64) -> Result<(), Fails> {
    for seed in 0..20_u64 {
        let s = profile(&format!("ring,{degree},{weight},{}", seed + 1))?;
        let mut g = Graph::new(Unit::Millimetre);
        let c = g.add(Node::Curve(Curve::made(&s)));
        let Ok(c) = c else { continue };
        let Ok(root) = g.add(Node::Extrusion(Extrusion::of(Profile::Curve(c), -2.0, 2.0))) else { continue };
        let mut found = Vec::new();
        for (_, m) in MODES { r7::set_mode(m); found.push(records(&evaluate(&g, root, &Settings::new(0.25, 3)?)?)?.0); }
        println!("curve|ring {degree} {weight}|2|{degree}|{}|{}|{}", crate::hex(s.knots.clone()), crate::hex(s.points.iter().flatten().copied()), crate::hex(s.weights.clone()));
        for (v, _) in found[0].iter().filter(|(v, _)| v[2] == 0) {
            let p = [0, 1].map(|i| (f64::from(v[i]) + 0.5) * 0.25);
            println!("ask|voxel|{}|{}", crate::hex(p), crate::hex(found.iter().map(|f| f.get(v).map_or(f64::NAN, |x| f64::from(x.abs())))));
        }
    }
    Ok(())
}

/// The searches along a path on a map or a ruled surface, today's samples against 8 and 32
/// times as many: the misses counted, no way mended.
pub fn along(names: &[&str]) -> Result<(), Fails> {
    for name in names {
        let (g, root) = made(name)?;
        let voxel = if name.ends_with(".json") { 1.0 } else { 0.5 };
        r7::set_mode(r7::B);
        let by = |n: u32| { r7::set_along(n); let out = evaluate(&g, root, &settings(voxel)?).map_err(Fails::from); r7::set_along(1); out };
        let (one, eight, most) = (by(1)?, by(8)?, by(32)?);
        let short = name.rsplit('/').next().unwrap_or(name);
        println!("{short} 16 against 512: {}", unlike(&one, &most)?);
        println!("{short} 128 against 512: {}", unlike(&eight, &most)?);
    }
    Ok(())
}

/// The least CPU-quiet wall time of `runs` evaluations, in turn, with the Hermite data.
pub fn times(runs: u32, voxel: f64, names: &[&str]) -> Result<(), Fails> {
    for name in names {
        let (g, root) = made(name)?;
        let order = [("A", r7::A), ("A again", r7::A), ("B", r7::B), ("C", r7::C)];
        let mut least = [f64::INFINITY; 4];
        for _ in 0..runs { for (k, (_, m)) in order.iter().enumerate() { r7::set_mode(*m); let from = Instant::now(); std::hint::black_box(evaluate(&g, root, &settings(voxel)?)?); least[k] = least[k].min(from.elapsed().as_secs_f64()); } }
        println!("{}: A {:.3} s, again {:.3}, B {:.3}, C {:.3}", name.rsplit('/').next().unwrap_or(name), least[0], least[1] / least[0], least[2] / least[0], least[3] / least[0]);
    }
    Ok(())
}
