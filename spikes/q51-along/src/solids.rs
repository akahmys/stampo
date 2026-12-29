//! Whole solids, by each search: their SDFs and Hermite data, their B-reps, their time.

use std::collections::BTreeMap;

use crate::Fails;
use crate::shapes::{Way, clamped, made};
use stampo::brodo::tree::Axis;
use stampo::{Sdf, Settings, Unit, along, evaluate};
use stampo_param::*;

fn way(g: &mut Graph, w: Way) -> Result<NodeId, Fails> {
    Ok(match w {
        Way::Space(c) => g.add(Node::Curve3d(c))?,
        Way::Map(m, c) => { let m = g.add(Node::Curve(m))?; let map = g.add(Node::MeridionalMap(MeridionalMap::new(m)))?; let c = g.add(Node::Curve(c))?; g.add(Node::OnMap(OnMap::new(map, c)))? }
    })
}

/// `blade`, a thickening between a kind's two paths; `sweep` and `loft` along a kind's one
/// path: `use:kind,degree,weights,seed`, or a graph's file. `plain` paths are cubics of even
/// weights, as M1's.
pub fn graph(name: &str) -> Result<(Graph, NodeId), Fails> {
    if name.ends_with(".json") { return Ok(stampo_param::read(&std::fs::read(name)?)?); }
    let (how, what) = name.split_once(':').ok_or("use:kind")?;
    let v: Vec<&str> = what.split(',').collect();
    let [kind, degree, weight, seed] = v[..] else { return Err("kind,degree,weights,seed".into()) };
    let mut g = Graph::new(Unit::Millimetre);
    if kind == "plain" { let root = plain(&mut g, how, degree == "map")?; return Ok((g, root)); }
    let s = made(kind, how != "blade", degree.parse()?, weight.parse()?, seed.parse()?)?;
    let a = way(&mut g, s.a)?;
    let root = solid(&mut g, how, a, |g| way(g, s.b.ok_or("no second path")?))?;
    Ok((g, root))
}

fn solid(g: &mut Graph, how: &str, a: NodeId, b: impl FnOnce(&mut Graph) -> Result<NodeId, Fails>) -> Result<NodeId, Fails> {
    let square = |k: f64| Profile::Polygon([[-0.43, -0.31], [0.39, -0.31], [0.39, 0.37], [-0.43, 0.37]].map(|q| [k * q[0], k * q[1]]).to_vec());
    let node = match how {
        "blade" => { let b = b(g)?; let r = g.add(Node::Ruled(Ruled::new(a, b)))?; let l = g.add(Node::Law(Law::linear(0.41, 1.23)))?; Node::Thickening(Thickening::new(r, l, 1.61)) }
        "sweep" => { let s = g.add(Node::Law(Law::linear(1.0, 0.61)))?; let t = g.add(Node::Law(Law::linear(0.0, 1.57)))?; Node::Sweep(Sweep::new(square(1.0), a, 1.53).scaled(s).twisted(t)) }
        "loft" => Node::Loft(Loft::new(a, vec![Section::new(0.0, square(1.0)), Section::new(1.0, square(0.6))], 2.03)),
        _ => return Err("no such use".into()),
    };
    Ok(g.add(node)?)
}

fn plain(g: &mut Graph, how: &str, map: bool) -> Result<NodeId, Fails> {
    let one = |g: &mut Graph, z: f64, th: f64| -> Result<NodeId, Fails> {
        if map {
            let m = Curve::polyline(vec![[1.53, z], [6.03, z]]);
            return way(g, Way::Map(m, Curve::new(3, clamped(3, &[]), vec![[0.0, 0.0], [0.4, 0.9 * th], [0.9, 0.2 * th], [1.3, th]], vec![1.0; 4])));
        }
        let p = [[-6.03, -5.07, 0.31], [-2.03, -4.37, 1.31], [1.97, -1.03, 0.71], [4.97, 2.03, 0.31], [7.03, 6.03, 3.31]].map(|q| [q[0], q[1] * th, q[2] + z]);
        way(g, Way::Space(Curve3d::new(3, clamped(3, &[0.43]), p.to_vec(), vec![1.0; 5])))
    };
    let a = one(g, -3.03, 1.0)?;
    solid(g, how, a, |g| one(g, -0.07, 1.21))
}

type Cross = (u32, [f32; 3], String);
fn turn(x: &Cross, y: &Cross) -> f32 { (0..3).map(|i| (x.1[i] - y.1[i]).powi(2)).sum::<f32>().sqrt() }
type Records = (BTreeMap<[i32; 3], f32>, BTreeMap<([i32; 3], usize), Cross>);
fn records(sdf: &Sdf) -> Result<Records, Fails> {
    let (mut values, mut crossings) = (BTreeMap::new(), BTreeMap::new());
    let t = sdf.grid.topology();
    for n in t.leaf_numbers() { for v in t.leaf_voxels(n)? { values.insert(v, sdf.grid.value_at(v)?); } }
    if let Some(h) = &sdf.hermite {
        let t = h.topology();
        for n in t.leaf_numbers() { for (k, v) in t.leaf_voxels(n)?.enumerate() { for (i, a) in Axis::ALL.into_iter().enumerate() {
            if let Some(c) = h.crossings().get(n, a, k) { crossings.insert((v, i), (c.fraction.to_bits(), c.normal, h.group_names().get(usize::try_from(c.group)?).ok_or("no name")?.clone())); }
        } } }
    }
    Ok((values, crossings))
}
fn voxel(name: &str) -> f64 { if name.ends_with(".json") { 1.0 } else { 0.5 } }
fn settings(voxel: f64) -> Result<Settings, Fails> { Ok(Settings::new(voxel, 3)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?) }

/// A face's own name, without the path to its shape.
fn last(name: &str) -> String { name.rsplit(['/', ':']).next().unwrap_or(name).to_owned() }

#[derive(Default)]
struct Unlike { values: usize, past: usize, most: f32, signs: usize, crossings: usize, alone: usize, turned: usize, turn: f32, names: usize, pairs: BTreeMap<(String, String), usize> }
impl Unlike {
    fn of(a: &Records, b: &Records) -> Self {
        let mut u = Self { values: a.0.len(), crossings: a.1.len(), ..Self::default() };
        for (k, x) in &a.0 { if let Some(y) = b.0.get(k) { let e = (x - y).abs(); u.most = u.most.max(e); u.past += usize::from(e > 1e-5); u.signs += usize::from((*x < 0.0) != (*y < 0.0)); } else { u.past += 1; } }
        u.alone = a.1.keys().filter(|k| !b.1.contains_key(k)).count() + b.1.keys().filter(|k| !a.1.contains_key(k)).count();
        for (k, x) in &a.1 { if let Some(y) = b.1.get(k) { let t = turn(x, y); u.turn = u.turn.max(t); u.turned += usize::from(t > 1e-3); if x.2 != y.2 { u.names += 1; *u.pairs.entry((last(&x.2), last(&y.2))).or_default() += 1; } } }
        u
    }
    fn shown(&self) -> String { format!("{} of {} values past 1e-5, {:.1e} the most, {} signs; of {} crossings {} in one alone, {} turned past 1e-3, {:.1e} the most, {} names", self.past, self.values, self.most, self.signs, self.crossings, self.alone, self.turned, self.turn, self.names) + &if self.pairs.is_empty() { String::new() } else { format!(", the faces' own names, here and there: {:?}", self.pairs) } }
    fn add(&mut self, o: &Self) { self.values += o.values; self.past += o.past; self.most = self.most.max(o.most); self.signs += o.signs; self.crossings += o.crossings; self.alone += o.alone; self.turned += o.turned; self.turn = self.turn.max(o.turn); self.names += o.names; for (k, n) in &o.pairs { *self.pairs.entry(k.clone()).or_default() += n; } }
}

/// Today's search and the bounds' against today's with 64 times the samples, 1024 a span, or 32
/// times for a graph's file, one solid a line, then the sums.
pub fn solids(names: &[&str]) -> Result<(), Fails> {
    let mut sums = [Unlike::default(), Unlike::default()];
    for name in names {
        let short = name.rsplit('/').next().unwrap_or(name);
        let (g, root) = match graph(name) { Ok(g) => g, Err(e) => { println!("{short}: not built: {e}"); continue; } };
        let by = |m: u32, n: u32| -> Result<Records, Fails> { along::set_mode(m); along::set_samples(n); let r = records(&evaluate(&g, root, &settings(voxel(name))?)?); along::set_samples(1); r };
        let dense = match by(along::A, if name.ends_with(".json") { 32 } else { 64 }) { Ok(d) => d, Err(e) => { println!("{short}: refused: {e}"); continue; } };
        for (k, (label, m)) in [("A", along::A), ("B", along::B)].into_iter().enumerate() {
            match by(m, 1) { Ok(r) => { let u = Unlike::of(&r, &dense); println!("{short} {label}: {}", u.shown()); sums[k].add(&u); } Err(e) => println!("{short} {label}: refused: {e}") }
        }
    }
    println!("together A: {}", sums[0].shown()); println!("together B: {}", sums[1].shown());
    Ok(())
}

/// Where the voxels and the crossings' normals by B are unlike the dense search's, past 1e-5 and
/// 1e-3: how far apart the nearest points each finds are, in distance and in parameter.
pub fn apart(names: &[&str]) -> Result<(), Fails> {
    for name in names {
        let short = name.rsplit('/').next().unwrap_or(name);
        let (g, root) = graph(name)?;
        let n = if name.ends_with(".json") { 32 } else { 64 };
        let find: Box<dyn Fn([f64; 3]) -> Result<(f64, f64), Fails>> = match g.get(root)? {
            Node::Thickening(t) => { let r = stampo::surface::Ruled::of(&g, t.surface())?; Box::new(move |p| { let q = r.nearest(p)?; Ok((q.distance, q.t)) }) }
            Node::Sweep(s) => { let r = stampo::path::Path::of(&g, s.path())?; Box::new(move |p| { let q = r.nearest(p)?; Ok((q.distance, q.t)) }) }
            _ => return Err("neither a blade nor a sweep".into()),
        };
        let by = |m: u32, n: u32| -> Result<Records, Fails> { along::set_mode(m); along::set_samples(n); records(&evaluate(&g, root, &settings(voxel(name))?)?) };
        let (dense, b) = (by(along::A, n)?, by(along::B, 1)?);
        let mut values = Vec::new();
        for (v, x) in &b.0 { if let Some(y) = dense.0.get(v) { if (x - y).abs() > 1e-5 { values.push(v.map(|c| (f64::from(c) + 0.5) * voxel(name))); } } }
        let mut normals = Vec::new();
        for (k, x) in &b.1 { if let Some(y) = dense.1.get(k) { if turn(x, y) > 1e-3 {
            let mut p = k.0.map(|c| f64::from(c) + 0.5);
            p[k.1] += f64::from(f32::from_bits(x.0));
            normals.push(p.map(|c| c * voxel(name)));
        } } }
        for (what, points) in [("voxels", values), ("normals", normals)] {
            let (mut nearer, mut farther, mut far, mut close) = (0.0_f64, 0.0_f64, 0, 0.0_f64);
            for p in &points {
                along::set_mode(along::A); along::set_samples(n); let d = find(*p)?;
                along::set_mode(along::B); along::set_samples(1); let e = find(*p)?;
                nearer = nearer.max(d.0 - e.0); farther = farther.max(e.0 - d.0);
                let gap = (d.1 - e.1).abs();
                if gap > 1e-6 { far += 1; } else { close = close.max(gap); }
            }
            println!("{short}: {} {what} unlike: B's nearest point nearer by {nearer:.1e} at most, farther by {farther:.1e}; at {far} another point of the path, at the others within {close:.1e} of it", points.len());
        }
    }
    along::set_samples(1);
    Ok(())
}

/// B-reps by each search: their faces' names, and their volume.
pub fn breps(names: &[&str]) -> Result<(), Fails> {
    for name in names {
        let short = name.rsplit('/').next().unwrap_or(name);
        let (g, root) = graph(name)?;
        let by = |m: u32| -> Result<(Vec<String>, String, f64), Fails> {
            along::set_mode(m);
            let Representation::Brep(shape) = g.representation(root)? else { return Err("no B-rep".into()) };
            let b = stampo_brep::brep(&shape)?;
            // The impeller's volume takes minutes; its STEP file's bytes say more.
            let volume = if name.ends_with(".json") { f64::NAN } else { b.mass_properties()?.volume };
            Ok((b.face_names().to_vec(), b.step()?, volume))
        };
        match (by(along::A), by(along::B)) {
            (Ok(a), Ok(b)) => println!("{short}: {} faces, names alike {}, STEP files alike {}, volumes {:.9e} and {:.9e}", a.0.len(), a.0 == b.0, a.1 == b.1, a.2, b.2),
            (a, b) => println!("{short}: A {}, B {}", a.map_or_else(|e| e.to_string(), |_| "made".into()), b.map_or_else(|e| e.to_string(), |_| "made".into())),
        }
    }
    Ok(())
}

/// The least of `runs` evaluations with their Hermite data, A, A again and B in turn.
pub fn time(way: &str, runs: u32, name: &str) -> Result<(), Fails> {
    let (g, root) = graph(name)?;
    let h = voxel(name) * if way == "fine" { 0.5 } else { 1.0 };
    let mut least = [f64::INFINITY; 3];
    for _ in 0..runs { for (k, m) in [along::A, along::A, along::B].into_iter().enumerate() {
        along::set_mode(m);
        let from = std::time::Instant::now();
        std::hint::black_box(evaluate(&g, root, &settings(h)?)?);
        least[k] = least[k].min(from.elapsed().as_secs_f64());
    } }
    println!("{}: A {:.3} s, again {:.3}, B {:.3}", name.rsplit('/').next().unwrap_or(name), least[0], least[1] / least[0], least[2] / least[0]);
    Ok(())
}
