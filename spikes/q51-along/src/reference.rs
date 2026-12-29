//! The reference: a search by the speed alone, written apart from the prototype's. Each path's
//! speed is bounded on even parts of its spans from its control points, by the parts' own
//! Bernstein form; the piece that could hold the nearest point is halved until none could hold
//! one nearer than the nearest found by more than a gap. It gives the distance found, that of
//! a point there is, and a distance under which there is none.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::Fails;
use crate::shapes::{Shape, Way};

/// The parts of a span.
const PARTS: usize = 64;

/// The most a rational curve's homogeneous rows move, over `h` of the parameter.
fn speed(rows: &[Vec<f64>], h: f64) -> f64 {
    let d = rows[0].len() - 1;
    let q: Vec<Vec<f64>> = rows.iter().map(|r| r[..d].iter().map(|c| c / r[d]).collect()).collect();
    let far = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f64>().sqrt();
    let (mut step, mut wide, mut most, mut least, mut change) = (0.0_f64, 0.0_f64, 0.0_f64, f64::INFINITY, 0.0_f64);
    for (k, r) in rows.iter().enumerate() {
        (most, least) = (most.max(r[d]), least.min(r[d]));
        for other in &q { wide = wide.max(far(&q[k], other)); }
        if k > 0 { step = step.max(far(&q[k], &q[k - 1])); change = change.max((r[d] - rows[k - 1][d]).abs()); }
    }
    // w·C′ = p·Σ bᵢ·(wᵢ₊₁(Pᵢ₊₁ − Pᵢ) + (wᵢ₊₁ − wᵢ)(Pᵢ − C)), w at least the least weight.
    (rows.len() - 1) as f64 / h * (most * step + change * wide) / least * (1.0 + 1e-9)
}

/// The rows of the spline on [a, b] within its span from knot `k`: blossoms by de Boor's
/// recurrence written on the knots.
fn rows(p: usize, knots: &[f64], net: &[Vec<f64>], k: usize, a: f64, b: f64) -> Vec<Vec<f64>> {
    (0..=p).map(|r| {
        let mut d: Vec<Vec<f64>> = net[k - p..=k].to_vec();
        for l in 1..=p {
            let u = if l <= r { b } else { a };
            for j in (l..=p).rev() {
                let (x, y) = (knots[j + k - p], knots[j + 1 + k - l]);
                let f = (u - x) / (y - x);
                d[j] = d[j - 1].iter().zip(&d[j]).map(|(s, t)| (1.0 - f) * s + f * t).collect();
            }
        }
        d[p].clone()
    }).collect()
}

/// A path's parts: each its ends, scaled to the path's whole, and the most it moves over it.
fn parts(way: &Way) -> Vec<[f64; 3]> {
    let net = |points: Vec<Vec<f64>>, on: &[f64]| -> Vec<Vec<f64>> { points.into_iter().zip(on).map(|(p, w)| { let mut r: Vec<f64> = p.iter().map(|c| c * w).collect(); r.push(*w); r }).collect() };
    let (degree, knots, net, scale) = match way {
        Way::Space(c) => (c.degree(), c.knots(), net(c.points().iter().map(|p| p.to_vec()).collect(), c.weights()), 1.0),
        // A map scales both its directions by ρ, no more than its control points'.
        Way::Map(m, c) => (c.degree(), c.knots(), net(c.points().iter().map(|p| p.to_vec()).collect(), c.weights()), m.points().iter().map(|p| p[0]).fold(0.0, f64::max)),
    };
    let p = degree as usize;
    let (lo, whole) = (knots[0], knots[knots.len() - 1] - knots[0]);
    let mut out = Vec::new();
    for k in p..net.len() {
        let (a, b) = (knots[k], knots[k + 1]);
        if a >= b { continue; }
        for i in 0..PARTS {
            let at = |i: usize| if i == PARTS { b } else { a + (b - a) * i as f64 / PARTS as f64 };
            let (x, y) = (at(i), at(i + 1));
            out.push([(x - lo) / whole, (y - lo) / whole, scale * speed(&rows(p, knots, &net, k, x, y), y - x) * whole]);
        }
    }
    out
}

/// A piece left, by the least distance it could hold.
struct Left { least: f64, a: f64, b: f64, da: f64, db: f64, speed: f64 }
impl PartialEq for Left { fn eq(&self, o: &Self) -> bool { self.cmp(o) == Ordering::Equal } }
impl Eq for Left {}
impl PartialOrd for Left { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
impl Ord for Left { fn cmp(&self, o: &Self) -> Ordering { o.least.total_cmp(&self.least) } }
fn left(a: f64, b: f64, da: f64, db: f64, speed: f64) -> Left { Left { least: (0.5 * (da + db - speed * (b - a))).max(0.0), a, b, da, db, speed } }

pub struct Reference { cells: Vec<[f64; 3]> }
/// The distance found, the one under which none is, and the pieces halved.
pub struct Found { pub distance: f64, pub least: f64, pub halved: usize }

impl Reference {
    pub fn new(s: &Shape) -> Self {
        let a = parts(&s.a);
        let Some(b) = &s.b else { return Self { cells: a } };
        let b = parts(b);
        let mut breaks: Vec<f64> = a.iter().chain(&b).flat_map(|c| [c[0], c[1]]).collect();
        breaks.sort_by(f64::total_cmp);
        breaks.dedup();
        let at = |cells: &[[f64; 3]], x: f64, y: f64| { let i = cells.partition_point(|c| c[1] <= x); cells[i.min(cells.len() - 1)..].iter().take_while(|c| c[0] < y).map(|c| c[2]).fold(0.0, f64::max) };
        Self { cells: breaks.windows(2).map(|w| [w[0], w[1], at(&a, w[0], w[1]).max(at(&b, w[0], w[1]))]).collect() }
    }

    /// To a gap, by at most `most` halvings; `f` the distance by the parameter from 0 to 1.
    pub fn ask(&self, gap: f64, most: usize, f: &dyn Fn(f64) -> Result<f64, Fails>) -> Result<Found, Fails> {
        let mut heap = BinaryHeap::new();
        let mut before = f(self.cells[0][0])?;
        let (mut at, mut best) = (self.cells[0][0], before);
        for c in &self.cells {
            let d = f(c[1])?;
            if d < best { (at, best) = (c[1], d); }
            heap.push(left(c[0], c[1], before, d, c[2]));
            before = d;
        }
        let mut halved = 0;
        let mut width = 1.0_f64;
        while let Some(p) = heap.peek() {
            if p.least >= best - gap || halved >= most { break; }
            let Some(p) = heap.pop() else { break };
            let t = 0.5 * (p.a + p.b);
            let d = f(t)?;
            halved += 1;
            if d < best { (at, best, width) = (t, d, p.b - p.a); }
            heap.push(left(p.a, t, p.da, d, p.speed));
            heap.push(left(t, p.b, d, p.db, p.speed));
        }
        let least = heap.peek().map_or(best, |p| p.least.min(best));
        // The point found is one of the pieces' ends: walked to the bottom beside it, by thirds.
        for reach in [width, 1e-2 * width, 1e-4 * width] {
            let (mut a, mut b) = ((at - reach).max(0.0), (at + reach).min(1.0));
            for _ in 0..100 {
                let (x, y) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
                let (dx, dy) = (f(x)?, f(y)?);
                if dx < best { (at, best) = (x, dx); }
                if dy < best { (at, best) = (y, dy); }
                if dx <= dy { b = y; } else { a = x; }
                if b - a <= 1e-16 { break; }
            }
        }
        Ok(Found { distance: best, least: least.min(best), halved })
    }
}
