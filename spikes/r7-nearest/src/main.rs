//! Q50's measurements (REPORT.md): one part to a run, named by the first argument.

mod curves;
mod reference;
mod scale;
mod solids;

use std::fmt::Write as _;
use std::hint::black_box;
use std::time::Instant;

use curves::{FAMILIES, Random, Shape, circle, curve};
use stampo::curve::{Search, nearest, nearest_3d, point, point_3d, tangent, tangent_3d};
use stampo::r7;
use stampo_param::bspline::Side;
use stampo_param::{Curve, Curve3d};

pub type Fails = Box<dyn std::error::Error + Send + Sync>;
pub const MODES: [(&str, u32); 4] = [("A", r7::A), ("B", r7::B), ("C", r7::C), ("D", r7::DENSE)];
/// The modes `dump` and `circles` ask: those, or the one `R7_ONLY` numbers, B with a part taken
/// out, whose most pieces are then its own.
fn asked_by() -> Vec<(&'static str, u32)> {
    match std::env::var("R7_ONLY").ok().and_then(|v| v.parse().ok()) { Some(m) => vec![("", m)], None => MODES.to_vec() }
}

/// Of either dimension: its search, its point and its tangent.
pub trait Line<const D: usize> {
    fn made(s: &Shape<D>) -> Self;
    fn near(&self, p: [f64; D]) -> Result<f64, Fails>;
    fn at(&self, u: f64) -> Result<[f64; D], Fails>;
    fn rate(&self, u: f64) -> Result<[f64; D], Fails>;
}
impl Line<2> for Curve {
    fn made(s: &Shape<2>) -> Self { Self::new(s.degree as u32, s.knots.clone(), s.points.clone(), s.weights.clone()) }
    fn near(&self, p: [f64; 2]) -> Result<f64, Fails> { Ok(nearest(self, p, &Search::DEFAULT)?.distance) }
    fn at(&self, u: f64) -> Result<[f64; 2], Fails> { Ok(point(self, u)?) }
    fn rate(&self, u: f64) -> Result<[f64; 2], Fails> { Ok(tangent(self, u, Side::After)?) }
}
impl Line<3> for Curve3d {
    fn made(s: &Shape<3>) -> Self { Self::new(s.degree as u32, s.knots.clone(), s.points.clone(), s.weights.clone()) }
    fn near(&self, p: [f64; 3]) -> Result<f64, Fails> { Ok(nearest_3d(self, p, &Search::DEFAULT)?.distance) }
    fn at(&self, u: f64) -> Result<[f64; 3], Fails> { Ok(point_3d(self, u)?) }
    fn rate(&self, u: f64) -> Result<[f64; 3], Fails> { Ok(tangent_3d(self, u, Side::After)?) }
}

/// The points asked of a curve, by kind: anywhere, far, on it, just off it, about its centre of
/// curvature, at its knots and just off them.
fn asked<const D: usize, L: Line<D>>(family: &str, s: &Shape<D>, line: &L, r: &mut Random, each: usize) -> Result<Vec<(&'static str, [f64; D])>, Fails> {
    let mut out = Vec::new();
    let (lo, hi) = (s.knots[s.degree], s.knots[s.points.len()]);
    for _ in 0..each {
        let mut p = [(); D].map(|()| r.from(-7.0, 7.0));
        if family == "symmetric" { p[0] = 0.0; }
        out.push(("about", p));
        out.push(("far", [(); D].map(|()| r.from(-5000.0, 5000.0))));
        let u = r.from(lo, hi);
        let (q, t) = (line.at(u)?, line.rate(u)?);
        out.push(("on", q));
        let off = 10_f64.powf(r.from(-9.0, -1.0));
        let l = t.iter().map(|c| c * c).sum::<f64>().sqrt();
        let mut n = [0.0; D]; n[0] = -t[1] / l; n[1] = t[0] / l;
        let moved = |k: f64| -> [f64; D] { std::array::from_fn(|c| q[c] + k * n[c]) };
        if l > 0.0 {
            out.push(("off", moved(off)));
            // The centre of curvature, by a difference of tangents.
            let h = 1e-5 * (hi - lo);
            if u + h < hi {
                let (a, b) = (line.at(u + h)?, line.rate(u + h)?);
                // The normals at the two meet: (a + j·m − q)·t = 0, m the second's.
                let lb = b.iter().map(|c| c * c).sum::<f64>().sqrt();
                let m = [-b[1] / lb, b[0] / lb];
                let j = -((a[0] - q[0]) * t[0] + (a[1] - q[1]) * t[1]) / (m[0] * t[0] + m[1] * t[1]);
                if j.is_finite() && j.abs() < 50.0 { out.push(("evolute", moved(j))); }
            }
        }
        let k = s.degree + (r.unit() * (s.points.len() - s.degree) as f64) as usize;
        let at = line.at(s.knots[k])?;
        out.push(("knot", at));
        out.push(("by a knot", at.map(|c| c + r.from(-0.1, 0.1))));
    }
    Ok(out)
}

/// Every number as its bits, for `reference` to read exactly.
fn hex(v: impl IntoIterator<Item = f64>) -> String {
    let mut out = String::new();
    for x in v { let _ = write!(out, "{:016x} ", x.to_bits()); }
    out
}

fn put<const D: usize, L: Line<D>>(name: &str, s: &Shape<D>, asked: &[(&str, [f64; D])]) -> Result<(), Fails> {
    let line = L::made(s);
    let asked: Vec<_> = asked.iter().filter(|(_, p)| p.iter().all(|c| c.is_finite())).copied().collect();
    let mut found = Vec::new();
    // Unclamped knots of a high degree leave C and D searching a flat run of samples outside
    // the curve, seconds a point: not run there, and counted as refused.
    let slow = name.ends_with("loose") && s.degree >= 12;
    for (_, m) in asked_by() {
        r7::set_mode(m);
        let skip = slow && r7::samples(m);
        found.push(asked.iter().map(|(_, p)| if skip { f64::NAN } else { line.near(*p).unwrap_or(f64::NAN) }).collect::<Vec<_>>());
    }
    println!("curve|{name}|{D}|{}|{}|{}|{}", s.degree, hex(s.knots.clone()), hex(s.points.iter().flatten().copied()), hex(s.weights.clone()));
    for (i, (kind, p)) in asked.iter().enumerate() { println!("ask|{kind}|{}|{}", hex(*p), hex(found.iter().map(|f| f[i]))); }
    Ok(())
}

/// Every family's curves of one degree and spread of weights, with the distances each mode finds.
fn dump(degree: usize, weight: f64, curves: usize, each: usize, seed: u64) -> Result<(), Fails> {
    for family in FAMILIES {
        if family == "many" && degree >= 12 { continue; }
        let how = if family == "many" { 1 } else { curves };
        for k in 0..how {
            let mut r = Random::new(seed + 1000 * k as u64 + family.len() as u64 * 77 + degree as u64);
            let s: Shape<2> = curve(family, degree, weight, &mut r);
            let q = asked(family, &s, &Curve::made(&s), &mut r, each)?;
            put::<2, Curve>(&format!("{degree} {weight} {family}"), &s, &q)?;
            let s: Shape<3> = curve(family, degree, weight, &mut r);
            let q = asked(family, &s, &Curve3d::made(&s), &mut r, each)?;
            put::<3, Curve3d>(&format!("{degree} {weight} {family}"), &s, &q)?;
        }
    }
    eprintln!("degree {degree} weights to {weight}: most pieces a span {}, deepest {}, ended by width {}", r7::PIECES.load(std::sync::atomic::Ordering::Relaxed), r7::DEEPEST.load(std::sync::atomic::Ordering::Relaxed), r7::NARROW.load(std::sync::atomic::Ordering::Relaxed));
    Ok(())
}

/// Circles, whose distance is known: at the centre, 1e-12 to 1 off it, and about.
fn circles() -> Result<(), Fails> {
    let mut r = Random::new(3);
    for k in 0..20 {
        let (c, q) = ([r.from(-9.0, 9.0), r.from(-9.0, 9.0)], r.from(0.1, 20.0));
        let s = circle(c, q);
        let mut ask = vec![("centre", c)];
        for e in [-12, -9, -6, -3, -1] { let (d, a) = (10_f64.powi(e) * q, r.from(0.0, 6.28)); ask.push(("by the centre", [c[0] + d * a.cos(), c[1] + d * a.sin()])); }
        for _ in 0..10 { ask.push(("about", [c[0] + r.from(-2.0 * q, 2.0 * q), c[1] + r.from(-2.0 * q, 2.0 * q)])); }
        put::<2, Curve>(&format!("2 circle {}", if k == 0 { "a" } else { "b" }), &s, &ask)?;
    }
    // The same circle written at degrees up to 25: its slope at the centre is rounding alone.
    for more in [1, 3, 10, 23] {
        for k in 0..4 {
            let (c, q) = ([r.from(-9.0, 9.0), r.from(-9.0, 9.0)], r.from(0.1, 20.0));
            let s = curves::raised(&circle(c, q), more);
            let mut ask = vec![("raised, centre", c)];
            for e in [-15, -12, -9, -6, -3] { let (d, a) = (10_f64.powi(e) * q, r.from(0.0, 6.28)); ask.push(("raised, by the centre", [c[0] + d * a.cos(), c[1] + d * a.sin()])); }
            for _ in 0..5 { ask.push(("raised, about", [c[0] + r.from(-2.0 * q, 2.0 * q), c[1] + r.from(-2.0 * q, 2.0 * q)])); }
            put::<2, Curve>(&format!("{} raised circle {k}", 2 + more), &s, &ask)?;
        }
    }
    eprintln!("circles: most pieces a span {}, deepest {}, ended by width {}", r7::PIECES.load(std::sync::atomic::Ordering::Relaxed), r7::DEEPEST.load(std::sync::atomic::Ordering::Relaxed), r7::NARROW.load(std::sync::atomic::Ordering::Relaxed));
    Ok(())
}

/// The seconds a search alone takes in each mode, the least of three passes.
fn search() -> Result<(), Fails> {
    println!("ns a point, a curve made once and asked 2000 points about it, by `Path` and `signed_distance` where the product keeps the pieces");
    for (degree, weight, family) in [(2, 1.0, "closed"), (3, 1.0, "closed"), (3, 10.0, "closed"), (3, 1.0, "many"), (5, 1.0, "closed"), (12, 1.0, "closed"), (25, 1.0, "closed"), (25, 10.0, "closed"), (3, 100.0, "closed")] {
        let mut r = Random::new(9);
        let s: Shape<2> = curve(family, degree, weight, &mut r);
        let t: Shape<3> = curve(family, degree, weight, &mut r);
        let (c, e) = (Curve::made(&s), Curve3d::made(&t));
        let ps: Vec<[f64; 3]> = (0..2000).map(|_| [(); 3].map(|()| r.from(-7.0, 7.0))).collect();
        print!("{degree} {weight} {family}:");
        for (name, m) in MODES.into_iter().take(3).chain([("B whole", r7::B_NO_BOX), ("B halving", r7::B_NO_NEWTON), ("B no flat", r7::B_NO_FLAT)]) {
            r7::set_mode(m);
            let mut least = [f64::INFINITY; 2];
            for _ in 0..3 {
                let from = Instant::now();
                black_box(solids::region(&c, &ps)?);
                least[0] = least[0].min(from.elapsed().as_secs_f64());
                let from = Instant::now();
                let path = stampo::path::Path::from_curve3d(&e);
                for p in &ps { black_box(path.nearest(*p, &Search::DEFAULT)?); }
                least[1] = least[1].min(from.elapsed().as_secs_f64());
            }
            print!(" {name} {:.0}/{:.0}", least[0] / 2000.0 * 1e9, least[1] / 2000.0 * 1e9);
        }
        println!();
    }
    Ok(())
}

fn main() -> Result<(), Fails> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["dump", degree, weight, curves, each, seed] => dump(degree.parse()?, weight.parse()?, curves.parse()?, each.parse()?, seed.parse()?),
        ["circles"] => circles(),
        ["search"] => search(),
        ["reference", halvings] => reference::run(halvings.parse()?, "ABCD"),
        ["reference", halvings, modes] => reference::run(halvings.parse()?, modes),
        ["scale", how, ref names @ ..] => scale::run(how == "brep", names),
        ["solids", ref names @ ..] => solids::solids(names),
        ["grid", degree, weight] => solids::grid(degree.parse()?, weight.parse()?),
        ["along", ref names @ ..] => solids::along(names),
        ["times", runs, voxel, ref names @ ..] => solids::times(runs.parse()?, voxel.parse()?, names),
        _ => Err("no such part".into()),
    }
}
