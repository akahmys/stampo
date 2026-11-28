//! Q29d's reference and tallies.
//!
//! ```text
//! reference points <q29c OUTPUT.txt>       the points file `q29d phi` reads
//! reference torus <points> <phi files...>  each φ set against the exact distance
//! reference judged <trace>                 3lx's traced samples on m3, classed
//! reference crossings <dump a> <dump b>    two runs' crossings set side by side
//! reference edge <points>                  the two samples on a boss's edge
//! reference frames <sample a> <sample b>   two profiles' heaviest frames
//! ```
//!
//! The reference: M3's curve, `m3_bracket.json` node 9, as stored, its four spans rational
//! quadratic Béziers (each knot doubled), evaluated in binary fixed point of 266 and of 400
//! bits after the point (about 80 and 120 digits; a square root of a value near zero keeps
//! half of them) from its control points' and weights' f64s, which both hold exactly; a
//! point's distance from it the least over each span's ends and
//! the zeros of (C − q)·C′, found by sampling, bisection and Newton's method. Its error is the
//! two precisions' difference. A point's coordinates and the faces' functions at it are
//! exact rationals.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Add, Div, Mul, Neg, Sub};
use std::path::Path;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// The two precisions, bits after the point.
const LOW: u32 = 266;
const HIGH: u32 = 400;

/// A binary fixed-point number, `v / 2^b`: products and quotients rounded down to `b` bits.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct R {
    v: BigInt,
    b: u32,
}

impl R {
    fn int(n: i64, b: u32) -> R {
        R { v: BigInt::from(n) << b, b }
    }
    fn rat(q: &BigRational, b: u32) -> R {
        R { v: (q.numer() << b) / q.denom(), b }
    }
    fn f(x: f64, b: u32) -> R {
        R::rat(&exact(x), b)
    }
    fn sqrt(&self) -> R {
        R { v: (&self.v << self.b).sqrt(), b: self.b }
    }
    fn abs(&self) -> R {
        R { v: self.v.abs(), b: self.b }
    }
    fn rational(&self) -> BigRational {
        BigRational::new(self.v.clone(), BigInt::one() << self.b)
    }
    fn to_f64(&self) -> f64 {
        self.rational().to_f64().unwrap_or(f64::NAN)
    }
}

impl Add for R {
    type Output = R;
    fn add(self, o: R) -> R {
        R { v: self.v + o.v, b: self.b }
    }
}
impl Sub for R {
    type Output = R;
    fn sub(self, o: R) -> R {
        R { v: self.v - o.v, b: self.b }
    }
}
impl Mul for R {
    type Output = R;
    fn mul(self, o: R) -> R {
        R { v: (self.v * o.v) >> self.b, b: self.b }
    }
}
impl Div for R {
    type Output = R;
    fn div(self, o: R) -> R {
        R { v: (self.v << self.b) / o.v, b: self.b }
    }
}
impl Neg for R {
    type Output = R;
    fn neg(self) -> R {
        R { v: -self.v, b: self.b }
    }
}

type Q = BigRational;

fn exact(x: f64) -> Q {
    Q::from_float(x).expect("a finite f64")
}

fn qi(n: i64) -> Q {
    Q::from_integer(BigInt::from(n))
}

fn f64_of(q: &Q) -> f64 {
    q.to_f64().unwrap_or(f64::NAN)
}

fn bits(s: &str) -> Result<f64, BoxError> {
    Ok(f64::from_bits(u64::from_str_radix(s.trim_start_matches("0x"), 16)?))
}

fn hex(x: f64) -> String {
    format!("0x{:016x}", x.to_bits())
}

/// Python's `{:.Ne}`: the exponent signed and of two digits at least.
fn pe(x: f64, n: usize) -> String {
    let s = format!("{x:.n$e}");
    let (m, e) = s.split_once('e').expect("an exponent");
    let e: i32 = e.parse().expect("an exponent");
    format!("{m}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
}

/// A point as Python prints a tuple of floats.
fn tup(p: &[f64; 3]) -> String {
    format!("({:?}, {:?}, {:?})", p[0], p[1], p[2])
}

fn stem(path: &str) -> String {
    Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The stored curve: control points and weights, each span's three.
struct Curve {
    points: Vec<(f64, f64)>,
    weights: Vec<f64>,
}

fn curve() -> Result<Curve, BoxError> {
    let path = format!(
        "{}/../../crates/stampino/tests/golden/m3_bracket.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let json: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
    let c = &json["nodes"][9]["Curve"];
    let list = |v: &serde_json::Value| -> Result<Vec<f64>, BoxError> {
        v.as_array()
            .ok_or("not a list")?
            .iter()
            .map(|x| bits(x.as_str().ok_or("not a string")?))
            .collect()
    };
    let knots = list(&c["knots"])?;
    if c["degree"] != 2 || knots != [0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0]
    {
        return Err("not the curve this reference takes".into());
    }
    let mut points = Vec::new();
    for p in c["points"].as_array().ok_or("no points")? {
        let xy = list(p)?;
        points.push((xy[0], xy[1]));
    }
    Ok(Curve { points, weights: list(&c["weights"])? })
}

type Span = [(R, R, R); 3];

/// Span i as a rational quadratic Bézier.
fn span(c: &Curve, i: usize, b: u32) -> Span {
    let at = |j: usize| {
        let (x, y) = c.points[2 * i + j];
        (R::f(x, b), R::f(y, b), R::f(c.weights[2 * i + j], b))
    };
    [at(0), at(1), at(2)]
}

/// C, C′ and C″ by t on a span.
fn at(sp: &Span, t: &R) -> [[R; 2]; 3] {
    let b = t.b;
    let n = |k: i64| R::int(k, b);
    let u = n(1) - t.clone();
    let bs = [u.clone() * u.clone(), n(2) * t.clone() * u.clone(), t.clone() * t.clone()];
    let db = [n(-2) * u, n(2) - n(4) * t.clone(), n(2) * t.clone()];
    let ddb = [n(2), n(-4), n(2)];
    let comb = |c: &[R; 3]| {
        let (mut ax, mut ay, mut w) = (n(0), n(0), n(0));
        for (cj, (x, y, wj)) in c.iter().zip(sp) {
            let cw = cj.clone() * wj.clone();
            ax = ax + cw.clone() * x.clone();
            ay = ay + cw.clone() * y.clone();
            w = w + cw;
        }
        (ax, ay, w)
    };
    let ((ax, ay, w), (dax, day, dw), (ddax, dday, ddw)) = (comb(&bs), comb(&db), comb(&ddb));
    let c = [ax / w.clone(), ay / w.clone()];
    let d1 = [
        (dax - dw.clone() * c[0].clone()) / w.clone(),
        (day - dw.clone() * c[1].clone()) / w.clone(),
    ];
    let d2 = [
        (ddax - n(2) * dw.clone() * d1[0].clone() - ddw.clone() * c[0].clone()) / w.clone(),
        (dday - n(2) * dw * d1[1].clone() - ddw * c[1].clone()) / w,
    ];
    [c, d1, d2]
}

const ON_CURVE: [(f64, f64); 4] = [(10.0, 0.0), (8.0, 2.0), (6.0, 0.0), (8.0, -2.0)];

/// Every point `q29d phi` takes, a line each.
fn points(c: &Curve, q29c_output: &str) -> Result<(), BoxError> {
    let mut out = Vec::new();
    let put = |out: &mut Vec<String>, fixture: &str, label: &str, p: [f64; 3]| {
        out.push(format!("{fixture} {label} {} {} {}", hex(p[0]), hex(p[1]), hex(p[2])));
    };
    let rev: [[f64; 3]; 13] = [
        [10.0, 0.0, 0.0],
        [0.0, 10.0, 0.0],
        [6.0, 8.0, 0.0],
        [-8.0, 6.0, 0.0],
        [-6.0, -8.0, 0.0],
        [8.0, -6.0, 0.0],
        [6.0, 0.0, 0.0],
        [0.0, -6.0, 0.0],
        [-6.0, 0.0, 0.0],
        [8.0, 0.0, 2.0],
        [0.0, 8.0, 2.0],
        [-8.0, 0.0, -2.0],
        [0.0, -8.0, -2.0],
    ];
    let ext: Vec<[f64; 3]> =
        ON_CURVE.iter().flat_map(|&(x, y)| [0.0, 1.5, -2.0].map(|z| [x, y, z])).collect();
    let scroll: Vec<[f64; 3]> = ON_CURVE.iter().map(|&(r, z)| [0.0, r, z]).collect();
    let knot3: [(&str, Vec<[f64; 3]>); 3] =
        [("rev", rev.to_vec()), ("ext", ext), ("scroll", scroll)];
    for (fixture, ps) in &knot3 {
        for p in ps {
            put(&mut out, fixture, "knot", *p);
        }
        for i in 0..4 {
            let sp = span(c, i, HIGH);
            for (t, tenths) in [("0.2", 2), ("0.5", 5), ("0.8", 8)] {
                let [cc, _, _] = at(&sp, &(R::int(tenths, HIGH) / R::int(10, HIGH)));
                let (fx, fy) = (cc[0].to_f64(), cc[1].to_f64());
                let (nx, ny) = (fx - 8.0, fy);
                let ln = (nx * nx + ny * ny).sqrt();
                let (nx, ny) = (nx / ln, ny / ln);
                for k in 1..13 {
                    for s in [1_i32, -1] {
                        let e = f64::from(s) * 10.0_f64.powf(-f64::from(k));
                        let (a, b) = (fx + e * nx, fy + e * ny);
                        let p = match *fixture {
                            "rev" => [a, 0.0, b],
                            "ext" => [a, b, 0.0],
                            _ => [0.0, a, b],
                        };
                        put(&mut out, fixture, &format!("off,k={k},s={s:+},span={i},t={t}"), p);
                    }
                }
            }
        }
    }
    let edges = [[0.0, 18.0, 3.0], [3.0, -15.0, 3.0]];
    let text = std::fs::read_to_string(q29c_output)?;
    for (n, line) in text.lines().filter(|l| l.starts_with("judged")).enumerate() {
        let (fixture, p, local) = sample_of(line)?;
        put(&mut out, &fixture, &format!("judged,{n}"), p);
        if edges.contains(&local) {
            for part in ["m3:0", "m3:8"] {
                put(
                    &mut out,
                    &format!("{part}{}", fixture.strip_prefix("m3").unwrap_or(&fixture)),
                    "edge",
                    p,
                );
            }
            put(&mut out, &fixture, "edge", p);
        }
    }
    println!("{}", out.join("\n"));
    Ok(())
}

/// A traced line's sample: its fixture, as `q29d phi` names it, the sample's point, and the
/// local point the trace prints. At Q29c's placement `alike 0.5` the fixture is moved by
/// 0.5·h, the local point the f64 difference of the sample, an SDF's (i + 0.5)·h or Hermite
/// data's k·h, and the move.
fn sample_of(line: &str) -> Result<(String, [f64; 3], [f64; 3]), BoxError> {
    let bad = || format!("not a traced sample: {line}");
    let rest = line.strip_prefix("judged ").ok_or_else(bad)?;
    let (path, rest) = rest.split_once(" h ").ok_or_else(bad)?;
    let (h_text, rest) = rest.split_once(' ').ok_or_else(bad)?;
    let (where_, rest) = rest.split_once(": local [").ok_or_else(bad)?;
    let (local_text, _) = rest.split_once(']').ok_or_else(bad)?;
    let h: f64 = h_text.parse()?;
    let v: Vec<f64> = local_text.split(',').map(|t| t.trim().parse()).collect::<Result<_, _>>()?;
    let local: [f64; 3] = v.try_into().map_err(|_| bad())?;
    match where_ {
        "on" => Ok(("m3".to_owned(), local, local)),
        "alike 0.5" => {
            let p = if path == "sdf" {
                local.map(|c| ((c / h).round_ties_even() + 0.5) * h)
            } else {
                local.map(|c| ((c + 0.5 * h) / h).round_ties_even() * h)
            };
            if p.map(|c| c - 0.5 * h) != local {
                return Err(format!("the sample does not give the local point: {line}").into());
            }
            Ok((format!("m3@{h_text}@0.5"), p, local))
        }
        _ => Err(bad().into()),
    }
}

/// p in the fixture's own frame, exactly: less its move f·h, the f64 product.
fn local_of(fixture: &str, p: &[f64; 3]) -> Result<[Q; 3], BoxError> {
    let parts: Vec<&str> = fixture.split('@').collect();
    let mv = if parts.len() == 3 {
        exact(parts[2].parse::<f64>()? * parts[1].parse::<f64>()?)
    } else {
        Q::zero()
    };
    Ok(p.map(|c| exact(c) - &mv))
}

/// M3's point p, exact, in the nearer torus's curve plane: (ρ², x ∓ 31), ρ² = y² + z².
fn torus_q(p: &[Q; 3]) -> (Q, Q) {
    let cx = if p[0].is_negative() { -31 } else { 31 };
    (&p[1] * &p[1] + &p[2] * &p[2], &p[0] - qi(cx))
}

fn exact_on_torus(p: &[Q; 3]) -> bool {
    let (s, w) = torus_q(p);
    let r = f64_of(&s).sqrt().round_ties_even() as i64;
    qi(r * r) == s && qi((r - 8) * (r - 8)) + &w * &w == qi(4)
}

/// The signed distance the fixture's φ stands for at p, exact in its own frame, at `b` bits:
/// in the curve's plane, (x, y) for `ext`, (ρ, z) for `rev` and `scroll`, (ρ, |x ∓ 31|) of
/// the nearer torus for `m3`.
fn reference(c: &Curve, fixture: &str, p: &[Q; 3], b: u32) -> R {
    let (qx, qy) = match fixture {
        "m3" => {
            let (s, w) = torus_q(p);
            (R::rat(&s, b).sqrt(), R::rat(&w.abs(), b))
        }
        "ext" => (R::rat(&p[0], b), R::rat(&p[1], b)),
        _ => (R::rat(&(&p[0] * &p[0] + &p[1] * &p[1]), b).sqrt(), R::rat(&p[2], b)),
    };
    let d = distance_d(c, &qx, &qy, b);
    let dx = qx - R::int(8, b);
    let inside = dx.clone() * dx + qy.clone() * qy < R::int(4, b);
    if inside { -d } else { d }
}

/// The unsigned distance of (qx, qy) from the stored curve, at `b` bits: the least over 32
/// samples a span, its ends among them, and the zeros of (C − q)·C′, each bracketed by the
/// samples, bisected 30 times and taken on by Newton's method kept within the bracket.
fn distance_d(c: &Curve, qx: &R, qy: &R, b: u32) -> R {
    let mut best: Option<R> = None;
    let mut consider = |sp: &Span, t: &R| {
        let [cc, _, _] = at(sp, t);
        let (ex, ey) = (cc[0].clone() - qx.clone(), cc[1].clone() - qy.clone());
        let d = (ex.clone() * ex + ey.clone() * ey).sqrt();
        if best.as_ref().is_none_or(|x| d < *x) {
            best = Some(d);
        }
    };
    let g = |sp: &Span, t: &R| {
        let [cc, d1, _] = at(sp, t);
        (cc[0].clone() - qx.clone()) * d1[0].clone() + (cc[1].clone() - qy.clone()) * d1[1].clone()
    };
    let zero = R::int(0, b);
    for i in 0..4 {
        let sp = span(c, i, b);
        consider(&sp, &R::int(0, b));
        consider(&sp, &R::int(1, b));
        let n = 32;
        let ts: Vec<R> = (0..=n).map(|k| R::int(k, b) / R::int(n, b)).collect();
        let gs: Vec<R> = ts.iter().map(|t| g(&sp, t)).collect();
        for k in 0..ts.len() - 1 {
            consider(&sp, &ts[k]);
            if gs[k] < zero && zero < gs[k + 1] {
                let (mut lo, mut hi) = (ts[k].clone(), ts[k + 1].clone());
                for _ in 0..30 {
                    let m = (lo.clone() + hi.clone()) / R::int(2, b);
                    if g(&sp, &m) < zero {
                        lo = m;
                    } else {
                        hi = m;
                    }
                }
                let mut t = (lo.clone() + hi.clone()) / R::int(2, b);
                for _ in 0..10 {
                    let [cc, d1, d2] = at(&sp, &t);
                    let (ex, ey) = (cc[0].clone() - qx.clone(), cc[1].clone() - qy.clone());
                    let gv = ex.clone() * d1[0].clone() + ey.clone() * d1[1].clone();
                    let gd = d1[0].clone() * d1[0].clone()
                        + d1[1].clone() * d1[1].clone()
                        + ex * d2[0].clone()
                        + ey * d2[1].clone();
                    if gd == zero {
                        break;
                    }
                    t = (t - gv / gd).max(lo.clone()).min(hi.clone());
                }
                consider(&sp, &t);
            }
        }
    }
    best.expect("a span considered")
}

/// One line of a points file: fixture, label and point.
fn read_points(path: &str) -> Result<Vec<(String, String, [f64; 3])>, BoxError> {
    let mut out = Vec::new();
    for line in std::fs::read_to_string(path)?.lines().filter(|l| !l.is_empty()) {
        let w: Vec<&str> = line.split_whitespace().collect();
        let [f, label, x, y, z] = w[..] else { return Err(format!("bad line {line}").into()) };
        out.push((f.to_owned(), label.to_owned(), [bits(x)?, bits(y)?, bits(z)?]));
    }
    Ok(out)
}

fn key(p: &[f64; 3]) -> [u64; 3] {
    p.map(f64::to_bits)
}

/// Each φ set against the reference, by fixture, mode and kind of point.
fn torus(c: &Curve, points_file: &str, phi_files: &[String]) -> Result<(), BoxError> {
    let mut pts = Vec::new();
    for (f, label, p) in read_points(points_file)? {
        if f.starts_with("m3:") || label == "edge" {
            continue;
        }
        if f.starts_with("m3") && !exact_on_torus(&local_of(&f, &p)?) {
            continue;
        }
        pts.push((f, label, p));
    }
    println!("reference: {} points, the m3 samples among them those exactly on a torus", pts.len());
    let mut refs: BTreeMap<(String, [u64; 3]), R> = BTreeMap::new();
    let mut worst_ref = Q::zero();
    for (f, _, p) in &pts {
        let base = f.split('@').next().unwrap_or(f);
        let local = local_of(f, p)?;
        let (a, b) = (reference(c, base, &local, LOW), reference(c, base, &local, HIGH));
        let e = (a.rational() - b.rational()).abs();
        if e > worst_ref {
            worst_ref = e;
        }
        refs.insert((f.clone(), key(p)), b);
    }
    println!(
        "reference: its own error, {LOW} against {HIGH} bits, at most {}",
        pe(f64_of(&worst_ref), 3)
    );
    let mut dev = R::int(0, HIGH);
    for i in 0..4 {
        let sp = span(c, i, HIGH);
        for k in 0..257 {
            let [cc, _, _] = at(&sp, &(R::int(k, HIGH) / R::int(256, HIGH)));
            let dx = cc[0].clone() - R::int(8, HIGH);
            let r = (dx.clone() * dx + cc[1].clone() * cc[1].clone()).sqrt();
            dev = dev.max((r - R::int(2, HIGH)).abs());
        }
    }
    println!(
        "reference: the stored curve's distance from the circle of radius 2 about (8, 0), at most {}, at 1025 parameters",
        pe(dev.to_f64(), 3)
    );
    let mut worst: BTreeMap<String, (R, R)> = BTreeMap::new();
    for path in phi_files {
        let mode = stem(path).strip_prefix("phi-").map(str::to_owned).unwrap_or_else(|| stem(path));
        let mut values: BTreeMap<(String, String, [u64; 3]), f64> = BTreeMap::new();
        for line in std::fs::read_to_string(path)?.lines() {
            let Some(rest) = line.strip_prefix("phi ") else { continue };
            let (f, rest) = rest.split_once(' ').ok_or("bad phi line")?;
            let (label, rest) = rest.split_once(" [").ok_or("bad phi line")?;
            let (p_text, rest) = rest.split_once("] ").ok_or("bad phi line")?;
            let v: Vec<f64> =
                p_text.split(',').map(|t| t.trim().parse()).collect::<Result<_, _>>()?;
            let p: [f64; 3] = v.try_into().map_err(|_| "bad phi point")?;
            let b = rest.split_whitespace().next().ok_or("bad phi line")?;
            values.insert((f.to_owned(), label.to_owned(), key(&p)), bits(b)?);
        }
        let mut rows: Vec<((String, String), (usize, R))> = Vec::new();
        for (f, label, p) in &pts {
            let v = values.get(&(f.clone(), label.clone(), key(p))).ok_or("a point without φ")?;
            let r = &refs[&(f.clone(), key(p))];
            let e = (R::f(*v, HIGH) - r.clone()).abs();
            let kind = if label == "knot" {
                "knot".to_owned()
            } else if f.starts_with("m3") {
                "on a torus".to_owned()
            } else {
                label.split(',').nth(1).unwrap_or("").to_owned()
            };
            let k = (f.split('@').next().unwrap_or(f).to_owned(), kind);
            match rows.iter_mut().find(|(key, _)| *key == k) {
                Some((_, (n, top))) => {
                    *n += 1;
                    if e > *top {
                        *top = e;
                    }
                }
                None => rows.push((k, (1, e))),
            }
        }
        rows.sort_by(|a, b| {
            (&a.0.0, a.0.1.chars().count(), &a.0.1).cmp(&(&b.0.0, b.0.1.chars().count(), &b.0.1))
        });
        for ((f, kind), (n, top)) in &rows {
            println!(
                "torus {mode}: {f} {kind}: {n} points, |φ − reference| at most {}",
                pe(top.to_f64(), 3)
            );
        }
        let on_kind = |k: &str| k == "knot" || k == "on a torus";
        let top_of = |on: bool| {
            rows.iter()
                .filter(|((_, k), _)| on_kind(k) == on)
                .map(|(_, (_, t))| t.clone())
                .max()
                .unwrap_or_else(|| R::int(0, HIGH))
        };
        let (on, off) = (top_of(true), top_of(false));
        println!(
            "torus {mode}: on the curve at most {}; off it at most {}",
            pe(on.to_f64(), 3),
            pe(off.to_f64(), 3)
        );
        worst.insert(mode, (on, off));
    }
    for b in ["0", "3lx"] {
        let (Some(head), Some(t12), Some(s)) = (
            worst.get(&format!("{b}-head")),
            worst.get(&format!("{b}-t12")),
            worst.get(&format!("{b}-s")),
        ) else {
            continue;
        };
        let r1 = t12.0.clone() * R::int(50, HIGH) <= head.0;
        let r2 = s.0.rational() <= Q::new(BigInt::from(14), BigInt::from(10).pow(15));
        let py = |x: bool| if x { "True" } else { "False" };
        println!(
            "rule {b}: on the curve, t12 at most a fiftieth of HEAD's search: {} ({} against {})",
            py(r1),
            pe(t12.0.to_f64(), 3),
            pe(head.0.to_f64(), 3)
        );
        println!(
            "rule {b}: on the curve, s within 8 ulps of 10, 1.4e-14: {} ({})",
            py(r2),
            pe(s.0.to_f64(), 3)
        );
        println!(
            "bound {b}: HEAD's search, at most {} over every point",
            pe(head.0.clone().max(head.1.clone()).to_f64(), 3)
        );
    }
    Ok(())
}

/// The nearer boss's centre and its cone's function, (x − cx)² + (y − cy)² − (3 − (z − 3)/8)².
fn cone(p: &[Q; 3]) -> (i64, i64, Q) {
    let mut cx = -20;
    for k in [0, 20] {
        if (&p[0] - qi(k)).abs() < (&p[0] - qi(cx)).abs() {
            cx = k;
        }
    }
    let cy = if p[1].is_negative() { -15 } else { 15 };
    let (dx, dy) = (&p[0] - qi(cx), &p[1] - qi(cy));
    let r = qi(3) - (&p[2] - qi(3)) / qi(8);
    (cx, cy, &dx * &dx + &dy * &dy - &r * &r)
}

/// 3lx's traced samples on m3 that M_d's sign is not taken at, classed exactly.
fn judged(trace: &str) -> Result<(), BoxError> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut bump = |k: String| *counts.entry(k).or_default() += 1;
    for line in std::fs::read_to_string(trace)?.lines() {
        if !line.starts_with("judged") {
            continue;
        }
        let (fixture, p, printed) = sample_of(line)?;
        let local = local_of(&fixture, &p)?;
        let kind = if exact_on_torus(&local) { "on a torus exactly" } else { "not on a torus" };
        bump(kind.to_owned());
        let same = printed.iter().zip(&local).all(|(a, b)| exact(*a) == *b);
        bump(format!("{kind}, the printed local point {}", if same { "exact" } else { "rounded" }));
        if kind != "not on a torus" {
            continue;
        }
        let (cx, cy, cone) = cone(&local);
        let plate = &local[2] - qi(3);
        let side = |v: &Q| {
            if v.is_zero() {
                "zero"
            } else if v.is_positive() {
                "+"
            } else {
                "-"
            }
        };
        // Inside the solid where inside the cone (above the plate's top, within its height)
        // or below the plate's top (within its outline).
        let z = &local[2];
        let solid = if (cone.is_negative() && *z >= qi(3) && *z <= qi(11))
            || (plate.is_negative() && local[0].abs() <= qi(30) && local[1].abs() <= qi(20))
        {
            "inside"
        } else if cone.is_zero() || plate.is_zero() {
            "on"
        } else {
            "outside"
        };
        let d = line
            .split_once("inside by d ")
            .and_then(|(_, r)| r.split([',', ' ']).next())
            .ok_or("no d")?;
        let told = told(line).ok_or("no sign or value")?;
        // Hermite data's sign 1 is inside; an SDF's value below zero is.
        let ours = match told.strip_prefix("sign ") {
            Some(s) => s == "1",
            None => told.strip_prefix("value ").ok_or("no value")?.parse::<f64>()? < 0.0,
        };
        let truth = solid == "inside";
        if solid != "on" {
            for (who, said) in [("stampino", ours), ("M_d", d == "true")] {
                bump(format!(
                    "{who} {} in exact arithmetic",
                    if said == truth { "right" } else { "wrong" }
                ));
            }
        }
        println!(
            "judged not on a torus: {} at {}, local {}; exactly: cone about ({cx}, {cy}) {} {}, plate's top {} {}, so {solid}; inside by d {d}, {told}",
            line.split(':').next().unwrap_or(line),
            tup(&printed),
            if same { "exact" } else { "rounded" },
            side(&cone),
            pe(f64_of(&cone), 3),
            side(&plate),
            pe(f64_of(&plate), 3),
        );
    }
    let get = |k: &str| counts.get(k).copied().unwrap_or(0);
    for kind in ["on a torus exactly", "not on a torus"] {
        println!("judged: {kind}: {}", get(kind));
        for how in ["exact", "rounded"] {
            println!(
                "judged: {kind}, the printed local point {how}: {}",
                get(&format!("{kind}, the printed local point {how}"))
            );
        }
    }
    for who in ["stampino", "M_d"] {
        for how in ["right", "wrong"] {
            println!(
                "judged not on a torus: {who} {how} in exact arithmetic: {}",
                get(&format!("{who} {how} in exact arithmetic"))
            );
        }
    }
    Ok(())
}

/// The first `sign X` or `value X` followed by a comma, X without spaces.
fn told(line: &str) -> Option<&str> {
    let mut i = 0;
    while i < line.len() {
        let rest = &line[i..];
        for word in ["sign ", "value "] {
            if let Some(after) = rest.strip_prefix(word) {
                let token = after.split(' ').next().unwrap_or("");
                if let Some(c) = token.rfind(',')
                    && c > 0
                {
                    return Some(&rest[..word.len() + c]);
                }
            }
        }
        i += rest.chars().next().map_or(1, char::len_utf8);
    }
    None
}

/// The two samples on a boss's base circle on the plate's top, exactly: the sample less its
/// fixture's move, set against the f64 difference the trace printed, and the nearer boss's
/// cone and the plate's top, z − 3, at it.
fn edge(points_file: &str) -> Result<(), BoxError> {
    let mut seen = BTreeSet::new();
    for (f, label, p) in read_points(points_file)? {
        if label != "edge" || !f.starts_with("m3@") || !seen.insert(f.clone()) {
            continue;
        }
        let local = local_of(&f, &p)?;
        let parts: Vec<&str> = f.split('@').collect();
        let mv = parts[2].parse::<f64>()? * parts[1].parse::<f64>()?;
        let printed = p.map(|x| x - mv);
        let (cx, cy, cone) = cone(&local);
        let same = printed.iter().zip(&local).all(|(a, b)| exact(*a) == *b);
        let z3 = &local[2] - qi(3);
        println!(
            "edge {f}: sample {}, local in f64 {}, exactly {}; cone about ({cx}, {cy}) {} ({}), plate's top {} ({})",
            tup(&p),
            tup(&printed),
            if same { "the same" } else { "not" },
            pe(f64_of(&cone), 6),
            if cone.is_zero() {
                "zero"
            } else if cone.is_positive() {
                "outside"
            } else {
                "inside"
            },
            pe(f64_of(&z3), 6),
            if z3.is_zero() {
                "zero"
            } else if z3.is_positive() {
                "above"
            } else {
                "below"
            },
        );
        for (name, v) in ["x", "y", "z"].iter().zip(&local) {
            let near = f64_of(v);
            if exact(near) != *v {
                println!(
                    "edge {f}: local {name} is not an f64: {v} = {near:?} + {}",
                    pe(f64_of(&(v - exact(near))), 6)
                );
            }
        }
    }
    Ok(())
}

type Crossing = (u32, [u32; 3], u32);

/// Two runs' crossings by voxel and axis: in one alone, and where both have one, what differs.
fn crossings(a: &str, b: &str) -> Result<(), BoxError> {
    let read = |path: &str| -> Result<BTreeMap<[i64; 4], Crossing>, BoxError> {
        let mut out = BTreeMap::new();
        for line in std::fs::read_to_string(path)?.lines() {
            let Some(rest) = line.strip_prefix("x ") else { continue };
            let w: Vec<&str> = rest.split_whitespace().collect();
            let [x, y, z, k, fr, nx, ny, nz, g] = w[..] else {
                return Err(format!("bad line {line}").into());
            };
            let h = |s: &str| u32::from_str_radix(s.trim_start_matches("0x"), 16);
            out.insert(
                [x.parse()?, y.parse()?, z.parse()?, k.parse()?],
                (h(fr)?, [h(nx)?, h(ny)?, h(nz)?], g.parse()?),
            );
        }
        Ok(out)
    };
    let (ca, cb) = (read(a)?, read(b)?);
    let only_a = ca.keys().filter(|k| !cb.contains_key(*k)).count();
    let only_b = cb.keys().filter(|k| !ca.contains_key(*k)).count();
    let both: Vec<&[i64; 4]> = ca.keys().filter(|k| cb.contains_key(*k)).collect();
    let ulps = |u: u32, v: u32| {
        let s = |u: u32| if u < 1 << 31 { i64::from(u) } else { (1_i64 << 31) - i64::from(u) };
        (s(u) - s(v)).unsigned_abs()
    };
    let band = |d: u64| match d {
        0 => "0",
        1 => "1",
        2..16 => "2-15",
        16..1024 => "16-1023",
        _ => "1024+",
    };
    let mut fr: BTreeMap<&str, usize> = BTreeMap::new();
    let mut nulps: BTreeMap<&str, usize> = BTreeMap::new();
    let mut angles = Vec::new();
    let mut group = 0;
    for k in &both {
        let ((fa, na, ga), (fb, nb, gb)) = (ca[*k], cb[*k]);
        if na != nb {
            let u = na.iter().zip(&nb).map(|(x, y)| ulps(*x, *y)).max().unwrap_or(0);
            *nulps.entry(band(u)).or_default() += 1;
            let (va, vb) = (
                na.map(|c| f64::from(f32::from_bits(c))),
                nb.map(|c| f64::from(f32::from_bits(c))),
            );
            let dot = va.iter().zip(&vb).fold(0.0, |s, (x, y)| s + x * y);
            let norm = |v: &[f64; 3]| v.iter().fold(0.0, |s, x| s + x * x).sqrt();
            let la = norm(&va) * norm(&vb);
            angles.push(if la != 0.0 {
                (dot / la).clamp(-1.0, 1.0).acos().to_degrees()
            } else {
                180.0
            });
        }
        *fr.entry(band(ulps(fa, fb))).or_default() += 1;
        group += usize::from(ga != gb);
    }
    let (sa, sb) = (stem(a), stem(b));
    let get = |m: &BTreeMap<&str, usize>, k: &str| m.get(k).copied().unwrap_or(0);
    println!(
        "crossings {sa} against {sb}: {} and {}; {only_a} in the first alone, {only_b} in the second alone; {} in both",
        ca.len(),
        cb.len(),
        both.len()
    );
    let list = |m: &BTreeMap<&str, usize>, keys: &[&str]| {
        keys.iter().map(|k| format!("{k} {}", get(m, k))).collect::<Vec<_>>().join(", ")
    };
    println!(
        "crossings {sa} against {sb}: the fraction's ulps apart: {}",
        list(&fr, &["0", "1", "2-15", "16-1023", "1024+"])
    );
    let bins: [(f64, f64, &str); 8] = [
        (0.0, 1e-6, "[0, 1e-06)"),
        (1e-6, 1e-5, "[1e-06, 1e-05)"),
        (1e-5, 1e-4, "[1e-05, 0.0001)"),
        (1e-4, 1e-3, "[0.0001, 0.001)"),
        (1e-3, 0.1, "[0.001, 0.1)"),
        (0.1, 1.0, "[0.1, 1)"),
        (1.0, 10.0, "[1, 10)"),
        (10.0, 181.0, "[10, 181)"),
    ];
    let by_degree = bins
        .iter()
        .map(|(lo, hi, name)| {
            format!("{name} {}", angles.iter().filter(|x| lo <= *x && *x < hi).count())
        })
        .collect::<Vec<_>>()
        .join(", ");
    println!(
        "crossings {sa} against {sb}: {} normals differ, by degrees: {by_degree}",
        angles.len()
    );
    println!(
        "crossings {sa} against {sb}: those normals' largest component's ulps apart (0: a zero's sign alone): {}",
        list(&nulps, &["0", "1", "2-15", "16-1023", "1024+"])
    );
    println!("crossings {sa} against {sb}: {group} groups differ");
    Ok(())
}

/// A symbol's crate hash, `Cs` and letters and digits up to `_`, left out: it differs
/// between two builds, so that a function is one frame in both.
fn unhashed(name: &str) -> String {
    let s = name.as_bytes();
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with(b"Cs") {
            let mut j = i + 2;
            while j < s.len() && s[j].is_ascii_alphanumeric() {
                j += 1;
            }
            if j > i + 2 && j < s.len() && s[j] == b'_' {
                i = j + 1;
                continue;
            }
        }
        out.push(s[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Two whole runs' profiles by `sample`, each frame's samples at the top of the stack (its
/// "Sort by top of stack" list): each run's total and its 15 heaviest, then the 15 frames
/// whose count changes most from the first to the second.
fn frames(a: &str, b: &str) -> Result<(), BoxError> {
    let read = |path: &str| -> Result<Vec<(String, i64)>, BoxError> {
        let text = std::fs::read_to_string(path)?;
        let mut lines = text.lines().skip_while(|l| !l.starts_with("Sort by top of stack"));
        lines.next().ok_or("no list by top of stack")?;
        let mut out: Vec<(String, i64)> = Vec::new();
        for l in lines {
            if !l.starts_with(char::is_whitespace) {
                break;
            }
            let t = l.trim_end();
            let Some((front, n)) = t.rsplit_once(char::is_whitespace) else { break };
            let Ok(n) = n.parse::<i64>() else { break };
            if n < 0 || front.trim().is_empty() {
                break;
            }
            let name = unhashed(front.trim());
            match out.iter_mut().find(|(k, _)| *k == name) {
                Some((_, c)) => *c += n,
                None => out.push((name, n)),
            }
        }
        Ok(out)
    };
    let (fa, fb) = (read(a)?, read(b)?);
    for (name, f) in [(stem(a), &fa), (stem(b), &fb)] {
        println!(
            "frames {name}: {} samples at the top of the stack",
            f.iter().map(|r| r.1).sum::<i64>()
        );
        let mut sorted = f.clone();
        sorted.sort_by_key(|r| -r.1);
        for (frame, n) in sorted.iter().take(15) {
            println!("frames {name}: {n} {frame}");
        }
    }
    let count = |f: &[(String, i64)], k: &str| f.iter().find(|r| r.0 == k).map_or(0, |r| r.1);
    let mut change: Vec<(String, i64)> = Vec::new();
    for (k, _) in fa.iter().chain(&fb) {
        if !change.iter().any(|r| r.0 == *k) {
            change.push((k.clone(), count(&fb, k) - count(&fa, k)));
        }
    }
    let (sa, sb) = (stem(a), stem(b));
    println!("frames {sb} less {sa}: {} samples in all", change.iter().map(|r| r.1).sum::<i64>());
    change.sort_by_key(|r| -r.1.abs());
    for (frame, n) in change.iter().take(15) {
        println!("frames {sb} less {sa}: {n:+} {frame}");
    }
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    let arg = |i: usize| args.get(i).map(String::as_str).ok_or("too few arguments");
    match arg(1)? {
        "points" => points(&curve()?, arg(2)?),
        "torus" => torus(&curve()?, arg(2)?, &args[3..]),
        "judged" => judged(arg(2)?),
        "edge" => edge(arg(2)?),
        "crossings" => crossings(arg(2)?, arg(3)?),
        "frames" => frames(arg(2)?, arg(3)?),
        _ => Err("reference points|torus|judged|edge|crossings|frames ...".into()),
    }
}
