//! Every kind of path and surface asked for its nearest points, by each search and by the
//! reference; and the bounds the prototype rests on, set against the paths themselves.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use crate::Fails;
use crate::reference::Reference;
use crate::shapes::{PAIRS, Random, SINGLES, Shape, cone, made};
use stampo::along;
use stampo::curve::Side;

pub const DEGREES: [usize; 7] = [1, 2, 3, 5, 8, 12, 25];
pub const WEIGHTS: [f64; 4] = [1.0, 10.0, 100.0, 1000.0];
/// Today's, today's with 32 times the samples, and the bounds', whole and with a part taken out.
const MODES: [(&str, u32, u32); 8] = [("A", along::A, 1), ("C", along::A, 32), ("B", along::B, 1), ("B, no speed", along::B_NO_SPEED, 1), ("B, no bend", along::B_NO_BEND, 1), ("B, no corners", along::B_NO_CORNERS, 1), ("B, no slope", along::B_NO_SLOPE, 1), ("B, by its own parameter", along::B_OWN, 1)];
/// The gap the reference closes to, and the most accepted, over the size.
const GAP: f64 = 1e-6;
const MOST: usize = 400_000;
/// What a distance may be past the reference's.
const PAST: f64 = 1e-9;

type P = [f64; 3];
fn far(a: P, b: P) -> f64 { (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt() }

/// Runs `f` over `n` items on 8 threads, their results in order.
fn spread<T: Send>(n: usize, f: impl Fn(usize) -> Result<T, Fails> + Sync) -> Result<Vec<T>, Fails> {
    let next = AtomicUsize::new(0);
    let mut all: Vec<(usize, Result<T, Fails>)> = std::thread::scope(|s| {
        let hands: Vec<_> = (0..8).map(|_| s.spawn(|| { let mut own = Vec::new(); loop { let k = next.fetch_add(1, Relaxed); if k >= n { return own; } own.push((k, f(k))); } })).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    all.sort_by_key(|(k, _)| *k);
    all.into_iter().map(|(_, r)| r).collect()
}

/// A shape's point at (s, t), t from 0 to 1.
fn at(s: &Shape, across: f64, t: f64) -> Result<P, Fails> {
    if let Some(r) = s.ruled()? { return Ok(r.point(across, t)?); }
    let p = s.a.path()?; let [a, b] = p.domain(); Ok(p.point(a + t * (b - a))?)
}

/// A parameter at which the first path crosses a corner of its meridian, or none.
fn turned(s: &Shape, r: &mut Random) -> Result<Option<f64>, Fails> {
    let crate::shapes::Way::Map(m, c) = &s.a else { return Ok(None) };
    if m.degree() != 1 || m.points().len() < 3 { return Ok(None); }
    let map = stampo::map::Meridional::new(m)?;
    let corner = map.coordinate(m.knots()[2 + (r.unit() * (m.points().len() - 2) as f64) as usize])?;
    let over = |t: f64| -> Result<f64, Fails> { let [x, _]: [f64; 2] = stampo::curve::point(c, t)?; Ok(x - corner) };
    let from = (r.unit() * 200.0) as usize;
    for k in 0..200 {
        let k = (k + from) % 200;
        let (mut a, mut b) = (k as f64 / 200.0, (k + 1) as f64 / 200.0);
        if (over(a)? < 0.0) == (over(b)? < 0.0) { continue; }
        for _ in 0..60 { let t = 0.5 * (a + b); if (over(a)? < 0.0) == (over(t)? < 0.0) { a = t; } else { b = t; } }
        return Ok(Some(b));
    }
    Ok(None)
}

fn asked(s: &Shape, r: &mut Random, each: usize) -> Result<Vec<(&'static str, P)>, Fails> {
    let mut out = Vec::new();
    let knots: Vec<f64> = { let p = s.a.path()?; let [a, b] = p.domain(); p.knots().iter().map(|k| (k - a) / (b - a)).collect() };
    for _ in 0..each {
        let [x, y] = [at(s, r.unit(), r.unit())?, at(s, r.unit(), r.unit())?];
        out.push(("about", std::array::from_fn(|i| 0.5 * (x[i] + y[i]) + r.from(-1.5, 1.5))));
        out.push(("far", std::array::from_fn(|_| r.from(-5000.0, 5000.0))));
        let q = at(s, r.unit(), r.unit())?;
        out.push(("on", q));
        let off = 10_f64.powf(r.from(-9.0, -1.0));
        out.push(("off", q.map(|c| c + off * r.from(-1.0, 1.0))));
        let k = knots[(r.unit() * knots.len() as f64) as usize];
        out.push(("knot", at(s, r.unit(), k)?.map(|c| c + r.from(-0.1, 0.1))));
        // As near two of its points as makes them meet: halfway between, where the shape folds.
        out.push(("between", std::array::from_fn(|i| 0.5 * (x[i] + y[i]))));
        out.push(("axis", [0.0, 0.0, r.from(-5.0, 3.0)]));
        // By where the first path turns at once: a corner of the meridian it runs across.
        if let Some(t) = turned(s, r)? { out.push(("corner", at(s, 0.0, t)?.map(|c| c + r.from(-1.0, 1.0)))); }
    }
    Ok(out)
}

/// One fixture asked: each point's kind, the reference's two distances and each mode's.
struct Asked { size: f64, rows: Vec<(&'static str, f64, f64, Vec<f64>)>, halved: usize }

fn ask(s: &Shape, points: &[(&'static str, P)], modes: &[Vec<f64>]) -> Result<Asked, Fails> {
    let reference = Reference::new(s);
    let (ruled, path) = (s.ruled()?, s.a.path()?);
    let [a, b] = path.domain();
    let ends: Vec<P> = (0..=64).flat_map(|k| [0.0, 1.0].map(|c| at(s, c, k as f64 / 64.0))).collect::<Result<_, _>>()?;
    let size = (0..3).map(|c| ends.iter().map(|p| p[c]).fold(f64::MIN, f64::max) - ends.iter().map(|p| p[c]).fold(f64::MAX, f64::min)).fold(0.0, f64::max);
    let (mut rows, mut halved) = (Vec::new(), 0);
    for (k, (kind, p)) in points.iter().enumerate() {
        let f = |t: f64| -> Result<f64, Fails> {
            let Some(r) = &ruled else { return Ok(far(path.point(a + t * (b - a))?, *p)) };
            let (x, y) = (r.point(0.0, t)?, r.point(1.0, t)?);
            let d: P = std::array::from_fn(|i| y[i] - x[i]);
            let l: f64 = d.iter().map(|c| c * c).sum();
            let s = if l > 0.0 { (0..3).map(|i| (p[i] - x[i]) * d[i]).sum::<f64>() / l } else { 0.0 }.clamp(0.0, 1.0);
            Ok(far(std::array::from_fn(|i| x[i] + s * d[i]), *p))
        };
        // Past the size, rounding is the point's own.
        let own = size.max(1e-3 * p.iter().fold(0.0_f64, |m, c| m.max(c.abs())));
        let found = reference.ask(GAP * own, MOST, &f)?;
        halved = halved.max(found.halved);
        rows.push((*kind, found.distance / own, found.least / own, modes.iter().map(|m| m[k] / own).collect()));
    }
    Ok(Asked { size, rows, halved })
}

fn searched(s: &Shape, points: &[(&'static str, P)]) -> Result<Vec<f64>, Fails> {
    let (ruled, path) = (s.ruled()?, s.a.path()?);
    Ok(points.iter().map(|(_, p)| match &ruled { Some(r) => r.nearest(*p).map_or(f64::NAN, |n| n.distance), None => path.nearest(*p).map_or(f64::NAN, |n| n.distance) }).collect())
}

#[derive(Default, Clone)]
struct Tally { asked: usize, open: usize, refused: usize, past: usize, far: usize, worst: f64, under: usize, unlike_a: usize }
impl Tally {
    fn add(&mut self, found: f64, least: f64, d: f64, a: f64) {
        self.asked += 1;
        if !d.is_finite() { self.refused += 1; return; }
        if found - least > 2.0 * GAP { self.open += 1; }
        let e = d - found;
        self.past += usize::from(e > PAST); self.far += usize::from(e > 1e-5); self.worst = self.worst.max(e);
        self.under += usize::from(d < least - PAST);
        self.unlike_a += usize::from((a - found).abs() <= PAST && (d - a).abs() > PAST);
    }
    fn shown(&self) -> String { format!("past 1e-9 {}, past 1e-5 {}, worst {:.1e}, under the reference's least {}, unlike A where A is right {}, refused {}", self.past, self.far, self.worst, self.under, self.unlike_a, self.refused) }
}

fn total(title: &str, modes: &[(&str, u32, u32)], all: &[Asked], names: &[String]) {
    let mut groups: Vec<&str> = names.iter().map(String::as_str).collect();
    groups.sort_unstable(); groups.dedup();
    for (m, (mode, ..)) in modes.iter().enumerate() {
        let mut whole = Tally::default();
        let mut by: Vec<Tally> = vec![Tally::default(); groups.len()];
        let mut kinds: std::collections::BTreeMap<&str, Tally> = std::collections::BTreeMap::new();
        for (one, name) in all.iter().zip(names) {
            let g = groups.iter().position(|g| g == name).unwrap_or(0);
            for (kind, found, least, d) in &one.rows {
                whole.add(*found, *least, d[m], d[0]); by[g].add(*found, *least, d[m], d[0]);
                kinds.entry(kind).or_default().add(*found, *least, d[m], d[0]);
            }
        }
        println!("{title} {mode}: of {} points: {}; the reference's gap not closed at {}", whole.asked, whole.shown(), whole.open);
        for (g, t) in groups.iter().zip(&by) { if t.past + t.under + t.refused > 0 { println!("    {g}: of {}: {}", t.asked, t.shown()); } }
        for (k, t) in &kinds { if t.past + t.under + t.refused > 0 { println!("    asked {k}: of {}: past 1e-9 {}, worst {:.1e}", t.asked, t.past, t.worst); } }
    }
}

/// Cones, whose distance is known: the reference and each mode against it.
pub fn known() -> Result<(), Fails> {
    let mut r = Random::new(5);
    let (mut n, mut worst, mut under, mut modes) = (0, 0.0_f64, 0.0_f64, [0.0_f64; 3]);
    for _ in 0..40 {
        let c = cone(&mut r);
        let mut points = Vec::new(); let mut wanted = Vec::new();
        for k in 0..12 {
            let (rho, t, z) = (if k == 0 { 0.0 } else if k == 1 { 1e-7 } else { r.from(0.0, 8.0) }, c.half * r.from(-1.0, 1.0), r.from(-6.0, 9.0));
            points.push(("cone", [rho * t.cos(), rho * t.sin(), z])); wanted.push(c.distance(rho, z));
        }
        let mut by = Vec::new();
        for (_, m, k) in &MODES[..3] { along::set_mode(*m); along::set_samples(*k); by.push(searched(&c.shape, &points)?); }
        let a = ask(&c.shape, &points, &by)?;
        for (k, (_, found, least, d)) in a.rows.iter().enumerate() {
            let want = wanted[k] / a.size.max(1e-3 * points[k].1.iter().fold(0.0_f64, |m, c| m.max(c.abs())));
            n += 1; worst = worst.max((found - want).abs()); under = under.max(least - want);
            for (m, d) in modes.iter_mut().zip(d) { *m = m.max((d - want).abs()); }
        }
    }
    println!("cones, {n} points: the reference off by {worst:.1e} at most, its least over the distance by {under:.1e}; A off by {:.1e}, C {:.1e}, B {:.1e}", modes[0], modes[1], modes[2]);
    Ok(())
}

/// Every kind at every degree and spread of weights: A, C and B, or in `parts` B with each part
/// taken out, a search past 100 000 pieces then given up and counted as refused.
pub fn every(seeds: u64, each: usize, parts: bool) -> Result<(), Fails> {
    let modes: Vec<_> = if parts { [&MODES[..1], &MODES[2..]].concat() } else { MODES[..3].to_vec() };
    if parts { along::MOST_HALVED.store(100_000, Relaxed); }
    let mut work = Vec::new();
    for degree in DEGREES { for w in WEIGHTS { for seed in 0..seeds {
        for k in PAIRS { if k != "many" || degree <= 5 { work.push((k, false, degree, w, seed)); } }
        for k in SINGLES { work.push((k, true, degree, w, seed)); }
    } } }
    let shapes = spread(work.len(), |i| { let (k, one, d, w, s) = work[i]; let shape = made(k, one, d, w, s)?; let mut r = Random::new(i as u64 + 9); let p = asked(&shape, &mut r, each)?; Ok((shape, p)) })?;
    along::COUNTED.store(1, Relaxed);
    let mut by: Vec<Vec<Vec<f64>>> = vec![Vec::new(); shapes.len()];
    for &(name, m, k) in &modes {
        along::set_mode(m); along::set_samples(k);
        for c in [&along::PIECES, &along::DEEPEST, &along::ASKED, &along::HALVED] { c.store(0, Relaxed); }
        for (all, one) in by.iter_mut().zip(spread(shapes.len(), |i| searched(&shapes[i].0, &shapes[i].1))?) { all.push(one); }
        let read = |c: &std::sync::atomic::AtomicU64| c.load(Relaxed);
        if m != along::A { println!("{name}: {} asked, {:.1} pieces halved each, {} the most, the deepest {}", read(&along::ASKED), read(&along::HALVED) as f64 / read(&along::ASKED) as f64, read(&along::PIECES), read(&along::DEEPEST)); }
    }
    along::set_mode(along::B); along::set_samples(1);
    let all = spread(shapes.len(), |i| ask(&shapes[i].0, &shapes[i].1, &by[i]))?;
    println!("the reference halved {} pieces at most", all.iter().map(|a| a.halved).max().unwrap_or(0));
    let (mut names, mut plain) = (Vec::new(), Vec::new());
    for (w, (s, _)) in work.iter().zip(&shapes) { names.push(s.name.clone()); plain.push(format!("degree {} weights to {}", w.2, w.3)); }
    total("by kind,", &modes, &all, &names);
    if !parts { total("by degree,", &modes, &all, &plain); }
    Ok(())
}

/// The points B halves the most pieces for.
pub fn heaviest(seeds: u64, each: usize) -> Result<(), Fails> {
    along::set_mode(along::B); along::COUNTED.store(1, Relaxed);
    let mut all = Vec::new();
    for degree in DEGREES { for w in WEIGHTS { for seed in 0..seeds { for (k, one) in PAIRS.map(|k| (k, false)).into_iter().chain(SINGLES.map(|k| (k, true))) {
        if k == "many" && degree > 5 { continue; }
        let s = made(k, one, degree, w, seed)?; let mut r = Random::new(all.len() as u64 + 9);
        let cells = s.a.path()?.cells()?.len();
        for p in asked(&s, &mut r, each)? { along::PIECES.store(0, Relaxed); let _ = searched(&s, &[p])?; all.push((along::PIECES.load(Relaxed), s.name.clone(), degree, w, p, cells)); }
    } } } }
    all.sort_by_key(|a| std::cmp::Reverse(a.0));
    for q in [0, all.len() / 1000, all.len() / 100, all.len() / 10, all.len() / 2] { println!("place {q}: {} pieces", all[q].0); }
    for (n, name, d, w, (kind, p), cells) in all.iter().take(25) { println!("{n}: {name}, degree {d}, weights to {w}, asked {kind} at {p:.3?}, {cells} cells"); }
    Ok(())
}

/// Points past a blade's two ends, whose nearest point is on the end: how often each search
/// gives that end's parameter, 0 or 1, by which a blade's end faces are named, and how far off
/// it is otherwise.
pub fn ends() -> Result<(), Fails> {
    for (label, m) in [("A", along::A), ("B", along::B)] {
        along::set_mode(m); along::set_samples(1);
        let (mut n, mut exact, mut off) = (0, 0, 0.0_f64);
        for kind in ["alike", "straight", "curved"] { for seed in 0..20 {
            let s = made(kind, false, 3, 1.0, seed)?;
            let Some(r) = s.ruled()? else { continue };
            for (t, inside) in [(0.0, 0.02), (1.0, 0.98)] { for across in [0.25, 0.5, 0.75] {
                // Off the end the way the surface runs out of it, by a tenth.
                let (q, i) = (r.point(across, t)?, r.point(across, inside)?);
                let l = far(q, i);
                let near = r.nearest(std::array::from_fn(|c| q[c] + 0.1 * (q[c] - i[c]) / l))?;
                n += 1; exact += usize::from(near.t.to_bits() == f64::to_bits(t)); off = off.max((near.t - t).abs());
            } }
        } }
        println!("past the ends, {label}: of {n} points {exact} given the end itself, the others within {off:.1e} of it");
    }
    Ok(())
}

/// The near-standing meridian's map cut 16 times finer: its inverse, and B's misses then.
pub fn smooth() -> Result<(), Fails> {
    for finer in [1, 16] {
        along::FINER.store(finer, Relaxed);
        println!("the map cut {finer} times as fine:");
        inverse()?;
        let mut work = Vec::new();
        for d in DEGREES { for w in WEIGHTS { for seed in 0..2 { for one in [false, true] { work.push((d, w, seed, one)); } } } }
        let shapes = spread(work.len(), |i| { let (d, w, seed, one) = work[i]; let s = made("cusped", one, d, w, seed)?; let p = asked(&s, &mut Random::new(i as u64 + 70), 4)?; Ok((s, p)) })?;
        along::set_mode(along::B); along::set_samples(1);
        let found = spread(shapes.len(), |i| Ok(vec![searched(&shapes[i].0, &shapes[i].1)?]))?;
        let all = spread(shapes.len(), |i| ask(&shapes[i].0, &shapes[i].1, &found[i]))?;
        let mut t = Tally::default();
        for a in &all { for (_, f, l, d) in &a.rows { t.add(*f, *l, d[0], d[0]); } }
        println!("B on it: of {} points past 1e-9 {}, the worst {:.1e}", t.asked, t.past, t.worst);
    }
    along::FINER.store(1, Relaxed);
    Ok(())
}

/// A blade between two cubics of `count` points, asked `n` points about it by one search.
pub fn many(way: &str, count: usize, n: usize) -> Result<(), Fails> {
    use stampo_param::Curve3d;
    along::set_mode(if way == "A" { along::A } else { along::B });
    let mut r = Random::new(4);
    let knots = crate::shapes::clamped(3, &(1..count - 3).map(|i| i as f64 / (count - 3) as f64).collect::<Vec<_>>());
    let line = |z: f64, r: &mut Random| Curve3d::new(3, knots.clone(), (0..count).map(|k| { let a = 40.0 * k as f64 / count as f64; [5.0 * a.cos() + r.from(-0.01, 0.01), 5.0 * a.sin(), z + 0.3 * a] }).collect(), vec![1.0; count]);
    let (a, b) = (line(0.0, &mut r), line(1.0, &mut r));
    let s = stampo::surface::Ruled::new(stampo::path::Path::from_curve3d(&a), stampo::path::Path::from_curve3d(&b));
    let mut sum = 0.0;
    for _ in 0..n { sum += s.nearest([r.from(-6.0, 6.0), r.from(-6.0, 6.0), r.from(0.0, 12.0)])?.distance; }
    println!("{way}: {count} points a path, {n} asked, their distances' sum {sum:.9}");
    Ok(())
}

/// How far the map's m′ ↦ u, an interpolant, is from the integral it stands for.
pub fn inverse() -> Result<(), Fails> {
    for k in SINGLES {
        let s = made(k, true, 3, 1.0, 0)?;
        let crate::shapes::Way::Map(m, _) = &s.a else { continue };
        let map = stampo::map::Meridional::new(m)?;
        let mut worst = [0.0_f64; 2];
        for i in 0..20_000 {
            let at = map.length() * (f64::from(i) + 0.5) / 20_000.0;
            let u = map.parameter(at)?;
            let off = (map.coordinate(u)? - at).abs() / map.length();
            worst[0] = worst[0].max(off);
            if at > 0.05 * map.length() { worst[1] = worst[1].max(off); }
        }
        println!("the map about {k}: m′ off by {:.1e} of its length at most, {:.1e} past its first twentieth", worst[0], worst[1]);
    }
    Ok(())
}

/// The bounds against the paths: each cell's speed and bend against the tangent and its
/// difference at 16 points inside.
pub fn bounds(seeds: u64) -> Result<(), Fails> {
    along::set_mode(along::B);
    let mut work = Vec::new();
    for degree in DEGREES { for w in WEIGHTS { for seed in 0..seeds { for k in PAIRS { if k != "many" || degree <= 5 { work.push((k, degree, w, seed)); } } } } }
    let all = spread(work.len(), |i| {
        let (k, d, w, s) = work[i]; let shape = made(k, false, d, w, s)?;
        // Points, speeds past the bound, bends past it, bends unread, corners' cells, cells, and the largest of each ratio.
        let mut n = [0_usize; 6]; let mut most = [0.0_f64; 2];
        for way in [Some(&shape.a), shape.b.as_ref()].into_iter().flatten() {
            let path = way.path()?;
            let cells = path.cells()?; n[5] += cells.len();
            for c in &cells {
                let h = c.to - c.from;
                if !c.bend.is_finite() { n[4] += 1; }
                for j in 0..16 {
                    let t = c.from + h * (j as f64 + 0.5) / 16.0;
                    let v = path.tangent(t, Side::After)?;
                    let fast = far(v, [0.0; 3]);
                    n[0] += 1; n[1] += usize::from(fast > c.speed * (1.0 + 1e-9));
                    if c.speed > 0.0 { most[0] = most[0].max(fast / c.speed); }
                    if !c.bend.is_finite() { continue; }
                    // A difference over 2e, its own error of the third derivative left in: over e and e/2 alike, or unread.
                    // Less α times the tangent, as the bound is.
                    let over = |e: f64| -> Result<f64, Fails> {
                        let (x, y) = (path.tangent(t + e, Side::After)?, path.tangent(t - e, Side::After)?);
                        Ok(far(std::array::from_fn(|i| (x[i] - y[i]) / (2.0 * e) - c.alpha * v[i]), [0.0; 3]))
                    };
                    let (x, y) = (over(1e-2 * h)?, over(5e-3 * h)?);
                    // The tangents' own rounding over the step must be far below the bound, too.
                    if (x - y).abs() > 1e-3 * y || c.speed * 1e-14 / (5e-3 * h) > 1e-3 * c.bend { n[3] += 1; continue; }
                    n[2] += usize::from(y > c.bend * (1.0 + 2e-3));
                    if c.bend > 0.0 { most[1] = most[1].max(y / c.bend); }
                }
            }
        }
        Ok((n, most))
    })?;
    let (mut n, mut most) = ([0_usize; 6], [0.0_f64; 2]);
    for (a, m) in all { for (x, y) in n.iter_mut().zip(a) { *x += y; } for (x, y) in most.iter_mut().zip(m) { *x = x.max(y); } }
    println!("bounds: {} cells, {} of them by the speed alone; at {} points: {} faster than the bound, the most {:.6} of it; {} bending past it, the most {:.6} of it, {} not read", n[5], n[4], n[0], n[1], most[0], n[2], most[1], n[3]);
    Ok(())
}
