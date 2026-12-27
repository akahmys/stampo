//! Q49 and Q48's measurements (REPORT.md): `r6-normals measure MODE VOXEL CASE…`.

mod reference;
mod shapes;

use std::collections::BTreeMap;
use rayon::prelude::*;
use reference::{self as r, F, V};
use shapes::{Fs, Made, R, Rule};
use stampo::brodo::tree::Axis;
use stampo::{Sdf, Settings, evaluate, r6};

/// A crossing: its point, normal, group's name.
pub type Set = BTreeMap<([i32; 3], usize), (V, [f32; 3], String)>;

pub fn mode(w: &str) -> u32 {
    if w == "A" { return 0; }
    let all = r6::NEW | r6::EXACT | r6::MAP | r6::NEWTON | r6::FEET | r6::RULE | r6::ENDS;
    let (base, less) = w.split_once('-').unwrap_or((w, ""));
    let mut m = match base { "B" => all & !r6::NEWTON | r6::ANDERSON, "Bn" => all, "C" => all & !(r6::MAP | r6::FEET | r6::NEWTON) | r6::ANDERSON | r6::DIFFERENCES, "long" => r6::LONG, _ => 0 };
    for c in less.chars() { m &= !match c { 'e' => r6::EXACT, 'm' => r6::MAP, 'f' => r6::NEWTON | r6::ANDERSON, 'o' => r6::FEET, 'r' => r6::RULE, 'n' => r6::ENDS, _ => 0 }; if c == 'g' { m |= r6::EDGE; } if c == '1' { m |= r6::BREAK_ALONG; } if c == '2' { m |= r6::BREAK_AWAY; } if c == '3' { m |= r6::BREAK_FOOT; } if c == 's' { m |= r6::SLOPES; } if c == 'd' { m |= r6::DIFFERENCES; } }
    m
}
pub fn settings(v: f64) -> R<Settings> { Ok(Settings::new(v, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?) }
pub fn crossings(sdf: &Sdf, h: f64) -> R<Set> {
    let set = sdf.hermite.as_ref().ok_or("none")?; let (t, names) = (set.topology(), set.group_names()); let mut out = Set::new();
    for n in t.leaf_numbers() { for (p, v) in t.leaf_voxels(n)?.enumerate() { for (x, axis) in [Axis::X, Axis::Y, Axis::Z].into_iter().enumerate() {
        if let Some(c) = set.crossings().get(n, axis, p) { let mut q = v.map(|c| f64::from(c) * h); q[x] += f64::from(c.fraction) * h; out.insert((v, x), (q, c.normal, names[c.group as usize].clone())); } } } }
    Ok(out)
}
/// The SDF's bytes, as brodo freezes them.
pub fn bytes(sdf: &Sdf) -> R<Vec<u8>> { Ok(stampo::brodo::frozen::freeze(sdf.grid.topology(), sdf.grid.field())?.as_bytes().to_vec()) }

fn boxed(f: &Fs) -> F { let f = f.clone(); Box::new(move |p| f(p)) }
/// How many crossings a report has judged by rays, each a second's part: 12 at most, the
/// others unjudged.
static RAYS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// What a crossing is judged to be: its angle off, on a smooth place or not; none unjudged.
fn judge(rule: &Rule, x: V, n: V) -> Option<(f64, bool)> {
    let line = |f: &F, x: V| -> (f64, bool) { let (g, doubt) = r::gradient(f, x); let off = r::apart(g, n); if doubt < 1e-7 && f(x).abs() < 1e-6 && off < 1e-6 { return (off, true); }
        let faces = r::about(f, x); if doubt < 1e-7 && faces.iter().all(|h| r::apart(*h, g) < 1e-6) { return (off, true); }
        (r::outside(&faces, n), false) };
    match rule {
        Rule::Gradient(f) => Some(line(&boxed(f), x)),
        Rule::Foot(f, d) => { let f = boxed(f); if !f(x).is_finite() { return None; } let y = r::feet(&f, x, 1.2 * d);
            let off = y.iter().map(|y| r::apart(r::sub(x, *y), n)).fold(f64::INFINITY, f64::min);
            if off < 1e-6 { return Some((off, true)); }
            // A face's foot as far as the mesh has the surface: the normal should be its.
            if y.first().is_some_and(|y| (r::len(r::sub(x, *y)) - d).abs() < 0.01 * d) { return Some((off, true)); }
            // No face's foot: the shortest ray about the normal's own, either way along it.
            if RAYS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= 12 { return None; }
            let away = |s: f64| r::by_rays(&f, x, n.map(|c| c * s), *d);
            let near = [away(1.0), away(-1.0)].into_iter().flatten().map(|d| r::apart(d, n)).fold(off, f64::min);
            near.is_finite().then_some((near, false)) }
        Rule::Ball(a, b, d) => { let side = |f: &Fs, rays: bool| -> Option<(f64, V)> { let g = boxed(f); if !f(x).is_finite() { return None; }
            // A field that is its distance gives the direction itself.
            let (q, doubt) = r::gradient(&g, x); if doubt < 1e-7 && (r::len(q) - 1.0).abs() < 1e-9 { let y = r::add(x, -f(x), q); if f(y).abs() < 1e-9 { return Some((f(x), q)); } }
            if rays { let (e, l) = r::shortest(&g, x, 1.1 * d)?; let e = r::by_rays(&g, x, e, l)?; let (mut lo, mut hi) = (0.8 * l, 1.01 * l); let here = f(x) < 0.0; for _ in 0..50 { let m = 0.5 * (lo + hi); if (f(r::add(x, m, e)) < 0.0) == here { lo = m } else { hi = m } }
                let s = if here { 1.0 } else { -1.0 }; return Some((-s * hi, e.map(|c| c * s))); }
            let y = r::nearest(&g, x, *d)?; let away = r::sub(x, y); let l = r::len(away); let s = if f(x) < 0.0 { -1.0 } else { 1.0 }; Some((s * l, r::unit(away).map(|c| c * s))) };
            let off = |rays: bool| -> Option<f64> { let ((a, ga), (b, gb)) = (side(a, rays)?, side(b, rays)?); Some(r::apart(r::add(ga.map(|c| c * (d - a)), d - b, gb), n)) };
            if let Some(o) = off(false) && o < 1e-6 { return Some((o, true)); }
            if RAYS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= 12 { return None; } off(true).map(|o| (o, false)) }
    }
}
#[derive(Default)]
struct Tally { n: usize, worst: f64, past: [usize; 3], kinks: usize, kink_worst: f64, kink_past: usize, unjudged: usize, /// Past 1e-6 where the reference's surface is not the product's: the crossing off it.
    jumps: usize, elsewhere: f64, at: V, off: f64 }

/// Of each mode: shapes, refused, crossings, smooth past 1e-6, 1e-4, 1e-2, at an edge, those
/// past 1e-6, elsewhere, unjudged, `cut`, by the mesh or differences; the worst smooth, the worst cut; seconds.
type Sum = ([usize; 12], [f64; 3]);
static SUMS: std::sync::Mutex<BTreeMap<String, Sum>> = std::sync::Mutex::new(BTreeMap::new());
fn summed(md: &str, add: impl FnOnce(&mut Sum)) { if let Ok(mut s) = SUMS.lock() { add(s.entry(md.into()).or_default()); } }
fn totals() { if let Ok(s) = SUMS.lock() { for (md, (n, w)) in s.iter() {
    println!("TOTAL {md}: {} shapes, {} refused, {} crossings; smooth past 1e-6 {} 1e-4 {} 1e-2 {} worst {:.1e}; at an edge {} past 1e-6 {}; off the reference's surface {}; unjudged {}; cut {} by {:.1e} at most; by mesh or differences {}; {:.2} s", n[0], n[1], n[2], n[3], n[4], n[5], w[0], n[6], n[7], n[8], n[9], n[10], w[1], n[11], w[2]); } } }

fn report(md: &str, w: &str, m: &Made, set: &Set, by: &BTreeMap<([i32; 3], usize), r6::Record>) {
    RAYS.store(0, std::sync::atomic::Ordering::Relaxed);
    let judged: Vec<_> = set.par_iter().map(|(k, (x, n, name))| {
        let last = name.rsplit('/').next().unwrap_or(name); let node = last.split(':').next().unwrap_or("");
        let id: String = node.chars().filter(char::is_ascii_digit).collect(); let kind: String = node.chars().filter(|c| !c.is_ascii_digit()).collect();
        let (mut p, mut v) = (*x, n.map(f64::from));
        if let Some(b) = &m.back { p = b(p); } if let Some(t) = &m.turn { v = t(v); }
        let rule = m.rules.get(&id);
        // Of a row's two instances, the one whose surface it is on.
        if w.starts_with("row") && let Some(Rule::Gradient(f)) = rule { let q = [p[0], p[1], p[2] - 9.0]; if f(q).abs() < f(p).abs() { p = q; } }
        let got = rule.and_then(|r| judge(r, p, v)); let off = match rule { Some(Rule::Gradient(f)) if f(p).abs() > 1e-6 => f(p).abs(), _ => 0.0 };
        let rec = by.get(k); (kind, rec.map_or("?", |r| r.by), rec.map_or(0.0, |r| r.cut), got, *x, off) }).collect();
    let mut t: BTreeMap<(String, &str), (Tally, f64)> = BTreeMap::new();
    for (kind, by, cut, got, x, off) in judged { let (e, c) = t.entry((kind, by)).or_default(); e.n += 1; e.off = e.off.max(off); *c = c.max(cut);
        match got { None => e.unjudged += 1, Some((a, _)) if off > 1e-6 && a > 1e-6 => { e.jumps += 1; e.elsewhere = e.elsewhere.max(a); } Some((a, true)) => { if a > e.worst { e.worst = a; e.at = x; } for (i, b) in [1e-6, 1e-4, 1e-2].into_iter().enumerate() { e.past[i] += usize::from(a > b); } } Some((a, false)) => { e.kinks += 1; e.kink_worst = e.kink_worst.max(a); e.kink_past += usize::from(a > 1e-6); } } }
    for ((_, by), (e, cut)) in &t { summed(md, |(n, w)| { for (a, b) in n[2..].iter_mut().zip([e.n, e.past[0], e.past[1], e.past[2], e.kinks, e.kink_past, e.jumps, e.unjudged, if *by == "cut" { e.n } else { 0 }, if matches!(*by, "mesh" | "difference") { e.n } else { 0 }]) { *a += b; } w[0] = w[0].max(e.worst); w[1] = w[1].max(*cut); }); }
    for ((kind, by), (e, cut)) in t { println!("    {kind:11} {by:10} {:6}  smooth worst {:.1e} past 1e-6/-4/-2 {:?}  ridge {} worst {:.1e} past {}  unjudged {}  cut {:.1e}  field {:.0e}  elsewhere {} worst {:.1e}  at {:.3?}", e.n, e.worst, e.past, e.kinks, e.kink_worst, e.kink_past, e.unjudged, cut, e.off, e.jumps, e.elsewhere, e.at); }
}
pub struct Run { pub sdf: Result<Sdf, String>, pub secs: f64, pub by: BTreeMap<([i32; 3], usize), r6::Record> }
pub fn run(m: &Made, v: f64, md: u32) -> R<Run> {
    r6::set(md, true); r6::take(); let t = std::time::Instant::now(); let sdf = evaluate(&m.graph, m.root, &settings(v)?).map_err(|e| format!("{e:?}")); let secs = t.elapsed().as_secs_f64();
    Ok(Run { sdf, secs, by: r6::take().into_iter().map(|r| ((r.voxel, r.axis), r)).collect() }) }

/// How two sets differ: crossings of one alone, fractions, names, normals moved past 1e-6.
fn against(a: &Set, b: &Set) -> String {
    let alone = a.keys().filter(|k| !b.contains_key(*k)).count() + b.keys().filter(|k| !a.contains_key(*k)).count();
    let (mut f, mut n, mut m, mut most) = (0, 0, 0, 0.0_f64);
    for (k, x) in a { if let Some(y) = b.get(k) { f += usize::from(x.0 != y.0); n += usize::from(x.2 != y.2); let d = r::apart(x.1.map(f64::from), y.1.map(f64::from)); m += usize::from(d > 1e-6); most = most.max(d); } }
    format!("alone {alone} moved {f} renamed {n} turned {m} by {most:.1e}")
}

/// Q48: 200 triangles and quadrilaterals with whole vertices, drawn from `seed` as
/// `spikes/r3-profile` drew them from 7, extruded and turned, as polygons and as polylines.
fn lattice(modes: Vec<&str>, mut seed: u64, v: f64) -> R<()> {
    use stampo_param::*;
    let mut whole = |low: f64, wide: u64| { seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407); low + ((seed >> 33) % wide) as f64 };
    let mut shapes: Vec<Vec<[f64; 2]>> = vec![];
    while shapes.len() < 200 { let n = 3 + shapes.len() % 2; let p: Vec<[f64; 2]> = (0..n).map(|_| [whole(1.0, 8), whole(-4.0, 9)]).collect();
        if Graph::new(stampo::Unit::Millimetre).add(Node::Extrusion(Extrusion::new(p.clone(), 0.0, 2.0))).is_ok() { shapes.push(p); } }
    for turned in [false, true] { for curve in [false, true] {
        println!("LATTICE {} {} at {v}", if curve { "polylines" } else { "polygons" }, if turned { "turned" } else { "extruded" });
        for md in &modes { let (mut none, mut other) = (0, 0); let mut all: BTreeMap<&str, (usize, usize, usize, f64, f64, V)> = BTreeMap::new(); let mut unlike = 0; let (mut far, mut sum, mut many) = (0.0_f64, 0.0, 0usize);
            for p in &shapes { let mut g = Graph::new(stampo::Unit::Millimetre);
                let profile = if curve { let mut q = p.clone(); q.push(p[0]); Profile::Curve(g.add(Node::Curve(Curve::polyline(q)))?) } else { Profile::Polygon(p.clone()) };
                let root = g.add(if turned { Node::Revolution(Revolution::of(profile)) } else { Node::Extrusion(Extrusion::of(profile, 0.0, 2.0)) })?;
                let q = p.clone(); let f: Fs = std::sync::Arc::new(move |x: V| if turned { r::polygon([x[0].hypot(x[1]), x[2]], &q) } else { r::extrude(r::polygon([x[0], x[1]], &q), (-x[2]).max(x[2] - 2.0)) });
                let m = Made { graph: g, root, rules: BTreeMap::new(), back: None, turn: None }; let got = run(&m, v, mode(md))?;
                match &got.sdf { Err(e) if e.contains("NoNormal") => none += 1, Err(_) => other += 1, Ok(s) => { let set = crossings(s, v)?;
                    if let Ok(h) = run(&m, v, 0)?.sdf { unlike += usize::from(!against(&crossings(&h, v)?, &set).contains("alone 0 moved 0 renamed 0")); }
                    if let Ok(mesh) = stampo::dual_contouring(s) { for p in &mesh.vertices { let d = f(*p).abs(); far = far.max(d); sum += d; many += 1; } }
                    let rule = Rule::Gradient(f.clone()); let judged: Vec<_> = set.par_iter().map(|(k, (x, n, _))| (*k, *x, judge(&rule, *x, n.map(f64::from)))).collect();
                    for (k, x, j) in judged { let by = got.by.get(&k).map_or("?", |r| r.by); let e = all.entry(by).or_default(); e.0 += 1; if let Some((off, smooth)) = j { if smooth { e.1 += usize::from(off > 1e-6); if off > e.3 { e.3 = off; e.5 = x; } } else { e.2 += usize::from(off > 1e-6); if off > e.4 { e.4 = off; if e.3 == 0.0 { e.5 = x; } } } } } } } }
            println!("  {md} refused {none} otherwise {other} unlike A's places or names {unlike}; {many} vertices off the surface {:.2e} at the mean, {far:.2e} at most", sum / many as f64); for (by, e) in all { println!("    {by:10} {:7}  smooth past 1e-6 {} worst {:.1e}  ridge past {} worst {:.1e}  at {:?}", e.0, e.1, e.3, e.2, e.4, e.5); } } } }
    Ok(())
}

fn main() -> R<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a[0].as_str() {
        "measure" => { let v: f64 = a[2].parse()?; for w in &a[3..] { let m = shapes::made(w)?; let head = run(&m, v, 0)?;
            for md in a[1].split(',') { let got = run(&m, v, mode(md))?; summed(md, |(n, w)| { n[0] += 1; n[1] += usize::from(got.sdf.is_err()); w[2] += got.secs; });
                match &got.sdf { Err(e) => println!("{w} {md} REFUSED {e}"), Ok(s) => { let set = crossings(s, v)?;
                    let versus = match &head.sdf { Ok(h) => format!("sdf same {} {}", bytes(h)? == bytes(s)?, against(&crossings(h, v)?, &set)), Err(_) => "A refused".into() };
                    println!("{w} {md} {} crossings {:.2}s {versus}", set.len(), got.secs); report(md, w, &m, &set, &got.by); } } } } totals(); }
        "mode" => println!("{}", mode(&a[1])),
        "lattice" => lattice(a[1].split(',').collect(), a[2].parse()?, a[3].parse()?)?,
        "parts" => { let v: f64 = a[2].parse()?; for f in &a[3..] { let (graph, root) = stampo_param::read(&std::fs::read(f)?)?; let m = Made { graph, root, rules: if f.ends_with("m4_housing.json") { shapes::housing() } else { BTreeMap::new() }, back: None, turn: None };
            let head = run(&m, v, 0)?; for md in a[1].split(',') { let got = run(&m, v, mode(md))?; let name = f.rsplit('/').next().unwrap_or(f);
                match (&head.sdf, &got.sdf) { (Ok(h), Ok(s)) => { let set = crossings(s, v)?; println!("{name} {md} {} crossings {:.2}s sdf same {} {}", set.len(), got.secs, bytes(h)? == bytes(s)?, against(&crossings(h, v)?, &set)); report(md, "part", &m, &set, &got.by); } (_, s) => println!("{name} {md} {:?}", s.as_ref().map(|_| "made, A refused").unwrap_or_else(|e| e)) } } } }
        "times" => { let (v, rounds): (f64, usize) = (a[2].parse()?, a[3].parse()?); let modes: Vec<&str> = a[1].split(',').collect();
            println!("TIMES at {v}, the median of {rounds} rounds each mode in turn, as a part of A's: {modes:?}");
            for w in &a[4..] { let m = if w.ends_with(".json") { let (graph, root) = stampo_param::read(&std::fs::read(w)?)?; Made { graph, root, rules: BTreeMap::new(), back: None, turn: None } } else { shapes::made(w)? };
                let mut took = vec![vec![]; modes.len()]; let set = settings(v)?;
                for round in 0..=rounds { for (md, t) in modes.iter().zip(took.iter_mut()) { r6::set(mode(md), false); let from = std::time::Instant::now(); let mut turns = 0; while turns == 0 || from.elapsed().as_secs_f64() < 0.1 { std::hint::black_box(evaluate(&m.graph, m.root, &set).is_ok()); turns += 1; } if round > 0 { t.push(from.elapsed().as_secs_f64() / f64::from(turns)); } } }
                let mid: Vec<f64> = took.iter_mut().map(|t| { t.sort_by(f64::total_cmp); t[t.len() / 2] }).collect();
                println!("  {:28} A {:9.2} ms  {}", w.rsplit('/').next().unwrap_or(w), 1e3 * mid[0], mid.iter().map(|t| format!("{:.3}", t / mid[0])).collect::<Vec<_>>().join("  ")); } }
        _ => return Err("what".into()),
    }
    Ok(())
}
