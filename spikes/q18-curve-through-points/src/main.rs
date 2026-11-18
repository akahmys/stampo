//! Q18: how is a curve through given points made, its parameters by which rule? Global cubic
//! B-spline interpolation, its knots by averaging the parameters, solved densely by
//! Gauss–Jordan elimination with partial pivoting: `crates/stampino-brep/src/fit.rs`
//! generalised from uniform parameters to given ones. Each curve is evaluated by stampino's
//! own `curve::point`, `curve::tangent` and `law::value`.

use std::f64::consts::PI;
use std::time::Instant;

use stampino::curve::{Side, point, tangent};
use stampino_param::{Curve, Law};

/// The degree for `n` points: cubic, or n − 1 below four.
fn degree(n: usize) -> usize {
    3.min(n - 1)
}

/// The clamped knots for parameters `u`, each inner knot the average of `p` parameters in
/// turn, as fit.rs makes them.
fn knots(u: &[f64], p: usize) -> Vec<f64> {
    let n = u.len();
    let mut k = vec![u[0]; p + 1];
    k.extend(u.windows(p).skip(1).take(n - p - 1).map(|w| w.iter().sum::<f64>() / p as f64));
    k.extend(vec![u[n - 1]; p + 1]);
    k
}

/// The values at `u` of the basis functions of degree `p` on `knots`, by Cox–de Boor's
/// recurrence; at the domain's end the last function is 1.
fn basis(knots: &[f64], p: usize, u: f64) -> Vec<f64> {
    let end = knots[knots.len() - 1];
    let mut values: Vec<f64> = knots
        .windows(2)
        .map(|s| {
            let (a, b) = (s[0], s[1]);
            if (a <= u && u < b) || (u >= end && b >= end && a < end) { 1.0 } else { 0.0 }
        })
        .collect();
    for d in 1..=p {
        values = values
            .windows(2)
            .zip(knots.windows(d + 2))
            .map(|(n, k)| {
                let left = if k[d] > k[0] { (u - k[0]) / (k[d] - k[0]) * n[0] } else { 0.0 };
                let right =
                    if k[d + 1] > k[1] { (k[d + 1] - u) / (k[d + 1] - k[1]) * n[1] } else { 0.0 };
                left + right
            })
            .collect();
    }
    values
}

/// What an elimination found: the smallest leading value, and how many rows were swapped.
#[derive(Clone, Copy)]
struct Stats {
    smallest_lead: f64,
    swaps: usize,
}

/// Solves the interpolation's system for `rhs`, of D columns, by Gauss–Jordan elimination,
/// with partial pivoting or without, or none if a leading value is 1e-12 or smaller.
fn solve<const D: usize>(u: &[f64], rhs: &[[f64; D]], pivoting: bool) -> Option<(Vec<[f64; D]>, Stats)> {
    let n = u.len();
    let p = degree(n);
    let k = knots(u, p);
    let mut rows: Vec<(Vec<f64>, [f64; D])> =
        u.iter().zip(rhs).map(|(&t, &b)| (basis(&k, p, t), b)).collect();
    let mut stats = Stats { smallest_lead: f64::INFINITY, swaps: 0 };
    for col in 0..n {
        let pivot = if pivoting {
            (col..n).max_by(|x, y| rows[*x].0[col].abs().total_cmp(&rows[*y].0[col].abs()))?
        } else {
            col
        };
        if pivot != col {
            stats.swaps += 1;
        }
        rows.swap(col, pivot);
        let (before, rest) = rows.split_at_mut(col);
        let ((top, b), after) = rest.split_first_mut()?;
        let lead = top[col];
        stats.smallest_lead = stats.smallest_lead.min(lead.abs());
        if lead.is_nan() || lead.abs() <= 1e-12 {
            return None;
        }
        top.iter_mut().for_each(|x| *x /= lead);
        b.iter_mut().for_each(|x| *x /= lead);
        for (row, c) in before.iter_mut().chain(after.iter_mut()) {
            let f = row[col];
            row.iter_mut().zip(top.iter()).for_each(|(x, y)| *x -= f * y);
            c.iter_mut().zip(b.iter()).for_each(|(x, y)| *x -= f * y);
        }
    }
    Some((rows.into_iter().map(|(_, b)| b).collect(), stats))
}

/// A rule for the parameters of points along a plane curve.
#[derive(Clone, Copy)]
enum Rule {
    Uniform,
    Chord,
    Centripetal,
}

impl Rule {
    const ALL: [Rule; 3] = [Rule::Uniform, Rule::Chord, Rule::Centripetal];

    fn name(self) -> &'static str {
        match self {
            Rule::Uniform => "uniform",
            Rule::Chord => "chord",
            Rule::Centripetal => "centripetal",
        }
    }

    /// The parameters of `points`, from 0 to 1: each step 1, the chord's length, or its
    /// square root, summed and divided by the total.
    fn parameters(self, points: &[[f64; 2]]) -> Vec<f64> {
        let steps: Vec<f64> = points
            .windows(2)
            .map(|w| {
                let d = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                match self {
                    Rule::Uniform => 1.0,
                    Rule::Chord => d,
                    Rule::Centripetal => d.sqrt(),
                }
            })
            .collect();
        let total: f64 = steps.iter().sum();
        let mut u = vec![0.0];
        let mut sum = 0.0;
        for s in &steps {
            sum += s;
            u.push(sum / total);
        }
        *u.last_mut().unwrap() = 1.0;
        u
    }
}

/// A spacing: the n − 1 steps between n points, before they are scaled to the range.
#[derive(Clone, Copy)]
enum Spacing {
    Even,
    /// 1, 4, 1, 4, …: the ratio of neighbours 4 at every step.
    Alternating,
    /// From 1 to 4 evenly.
    Ramp,
    /// 1 over the first half, 10 over the second: past A3's ratio.
    Cluster,
}

impl Spacing {
    const ALL: [Spacing; 4] = [Spacing::Even, Spacing::Alternating, Spacing::Ramp, Spacing::Cluster];

    fn name(self) -> &'static str {
        match self {
            Spacing::Even => "even",
            Spacing::Alternating => "alt 1:4",
            Spacing::Ramp => "ramp 1..4",
            Spacing::Cluster => "cluster 1|10",
        }
    }

    /// `n` positions from `a` to `b`.
    fn positions(self, n: usize, a: f64, b: f64) -> Vec<f64> {
        let m = n - 1;
        let steps: Vec<f64> = (0..m)
            .map(|k| match self {
                Spacing::Even => 1.0,
                Spacing::Alternating => {
                    if k % 2 == 0 { 1.0 } else { 4.0 }
                }
                Spacing::Ramp => 1.0 + 3.0 * k as f64 / (m.max(2) - 1) as f64,
                Spacing::Cluster => {
                    if k < m / 2 { 1.0 } else { 10.0 }
                }
            })
            .collect();
        let total: f64 = steps.iter().sum();
        let mut x = vec![a];
        let mut sum = 0.0;
        for s in &steps {
            sum += s;
            x.push(a + (b - a) * sum / total);
        }
        *x.last_mut().unwrap() = b;
        x
    }

    /// The largest ratio of neighbouring steps among `x`.
    fn ratio(x: &[f64]) -> f64 {
        let steps: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
        steps.windows(2).map(|w| (w[1] / w[0]).max(w[0] / w[1])).fold(1.0, f64::max)
    }
}

/// The plane curve through `points` at parameters `u`, or none if singular.
fn curve_through(points: &[[f64; 2]], u: &[f64]) -> Option<Curve> {
    let (controls, _) = solve(u, points, true)?;
    let n = points.len();
    Some(Curve::new(degree(n) as u32, knots(u, degree(n)), controls, vec![1.0; n]))
}

/// What a curve does against a reference.
struct Measured {
    /// The largest distance at a given point, over the points' extent.
    at_points: f64,
    /// The largest distance of the curve from the reference over 20 000 samples.
    deviation: f64,
    /// How many times the turn of the tangent changes sign along those samples.
    sign_changes: usize,
}

const SAMPLES: usize = 20_000;

/// The distance from `q` to the graph of `f` over [−1.5, 1.5]: its squared distance sampled
/// at 601 abscissae, the least bracketed by its neighbours and narrowed by golden-section
/// search to 1e-15 of the range.
fn graph_distance(q: [f64; 2], f: impl Fn(f64) -> f64) -> f64 {
    let g = |x: f64| (x - q[0]).powi(2) + (f(x) - q[1]).powi(2);
    let at = |k: usize| -1.5 + 3.0 * k as f64 / 600.0;
    let best = (0..=600).min_by(|a, b| g(at(*a)).total_cmp(&g(at(*b)))).unwrap();
    let (mut a, mut b) = (at(best.saturating_sub(1)), at((best + 1).min(600)));
    let r = (5f64.sqrt() - 1.0) / 2.0;
    while b - a > 1e-15 * 3.0 {
        let (c, d) = (b - r * (b - a), a + r * (b - a));
        if g(c) < g(d) { b = d } else { a = c }
    }
    g(0.5 * (a + b)).sqrt()
}

fn measure(c: &Curve, points: &[[f64; 2]], u: &[f64], distance: impl Fn([f64; 2]) -> f64) -> Measured {
    let lo = points.iter().fold([f64::MAX; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
    let hi = points.iter().fold([f64::MIN; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
    let extent = (hi[0] - lo[0]).hypot(hi[1] - lo[1]);
    let at_points = points
        .iter()
        .zip(u)
        .map(|(p, &t)| {
            let q = point::<f64>(c, t).unwrap();
            (q[0] - p[0]).hypot(q[1] - p[1]) / extent
        })
        .fold(0.0, f64::max);
    let mut deviation: f64 = 0.0;
    let mut last: Option<[f64; 2]> = None;
    let mut last_sign = 0i8;
    let mut sign_changes = 0;
    for s in 0..=SAMPLES {
        let t = s as f64 / SAMPLES as f64;
        deviation = deviation.max(distance(point::<f64>(c, t).unwrap()).abs());
        let d = tangent::<f64>(c, t, Side::After).unwrap();
        if let Some(e) = last {
            let cross = e[0] * d[1] - e[1] * d[0];
            let scale = e[0].hypot(e[1]) * d[0].hypot(d[1]);
            if cross.abs() > 1e-12 * scale {
                let sign = if cross > 0.0 { 1 } else { -1 };
                if last_sign != 0 && sign != last_sign {
                    sign_changes += 1;
                }
                last_sign = sign;
            }
        }
        last = Some(d);
    }
    Measured { at_points, deviation, sign_changes }
}

/// A verbatim copy of fit.rs's knots, basis and elimination (crates/stampino-brep/src/fit.rs
/// at the spike's commit), for checking that the generalisation keeps its bits.
mod fit_copy {
    fn float(count: usize) -> f64 {
        f64::from(u32::try_from(count).unwrap_or(u32::MAX))
    }
    pub fn degree(n: usize) -> usize {
        3usize.min(n.saturating_sub(1))
    }
    pub fn parameter(i: usize, n: usize) -> f64 {
        float(i) / float(n.saturating_sub(1))
    }
    pub fn knots(n: usize) -> Vec<f64> {
        let p = degree(n);
        let u: Vec<f64> = (0..n).map(|i| parameter(i, n)).collect();
        let mut k = vec![0.0; p + 1];
        let width = float(p);
        k.extend(u.windows(p).skip(1).take(n - p - 1).map(|w| w.iter().sum::<f64>() / width));
        k.extend(vec![1.0; p + 1]);
        k
    }
}

fn main() {
    println!("Q18: a curve through given points\n");

    // The comparisons' own error, on curves whose answer is exact (PLANNING.md §5 item 13).
    let circle = Curve::circle([0.0, 0.0], 1.0);
    let floor = (0..=SAMPLES)
        .map(|s| {
            let q = point::<f64>(&circle, s as f64 / SAMPLES as f64).unwrap();
            (q[0].hypot(q[1]) - 1.0).abs()
        })
        .fold(0.0, f64::max);
    println!("E0 the comparison on Curve::circle, exact: largest | |P| - 1 | {floor:.3e}");
    let linear = Law::linear(1.0, 3.0);
    let floor_law = (0..=1000)
        .map(|s| {
            let t = s as f64 / 1000.0;
            (stampino::law::value::<f64>(&linear, t).unwrap() - (1.0 + 2.0 * t)).abs()
        })
        .fold(0.0, f64::max);
    println!("E0 the comparison on Law::linear(1, 3), exact: largest error {floor_law:.3e}\n");

    // F1: the generalisation, given fit.rs's parameters i/(n − 1), gives fit.rs's knots and
    // so its matrix; its parameters by a rule's sums do not, bit for bit.
    let mut same = 0;
    let mut differ_sum = 0;
    for n in 2..=130 {
        let u: Vec<f64> = (0..n).map(|i| fit_copy::parameter(i, n)).collect();
        if knots(&u, degree(n)).iter().map(|k| k.to_bits()).eq(fit_copy::knots(n).iter().map(|k| k.to_bits()))
            && degree(n) == fit_copy::degree(n)
        {
            same += 1;
        }
        let even: Vec<[f64; 2]> = (0..n).map(|i| [i as f64, 0.0]).collect();
        let summed = Rule::Uniform.parameters(&even);
        if summed.iter().zip(&u).any(|(a, b)| a.to_bits() != b.to_bits()) {
            differ_sum += 1;
        }
    }
    println!("F1 knots from i/(n-1), 2 to 130 points: {same} of 129 the bits of fit.rs's");
    println!("F1 uniform parameters as summed steps differ from i/(n-1) in bits for {differ_sum} of 129\n");

    // A3 and past it: points on the unit circle's arc of 270°.
    println!("C circle arc 0..270 deg, radius 1: at points / deviation from the circle / sign changes");
    for spacing in Spacing::ALL {
        for n in [9, 17, 33] {
            let angles = spacing.positions(n, 0.0, 1.5 * PI);
            let ratio = Spacing::ratio(&angles);
            let points: Vec<[f64; 2]> = angles.iter().map(|a| [a.cos(), a.sin()]).collect();
            let mut line = format!("  {:<13} n {n:>2} ratio {ratio:>5.2}:", spacing.name());
            for rule in Rule::ALL {
                let u = rule.parameters(&points);
                match curve_through(&points, &u) {
                    Some(c) => {
                        let m = measure(&c, &points, &u, |q| q[0].hypot(q[1]) - 1.0);
                        line += &format!(
                            "  {} {:.1e} / {:.3e} / {}",
                            rule.name(),
                            m.at_points,
                            m.deviation,
                            m.sign_changes
                        );
                    }
                    None => line += &format!("  {} singular", rule.name()),
                }
            }
            println!("{line}");
        }
    }

    // A cubic's graph as a plane curve: y = x³ − x on [−1.5, 1.5], one inflection.
    println!("\nP cubic graph y = x^3 - x, x in [-1.5, 1.5] (one inflection): at points / deviation from the graph / sign changes");
    let f = |x: f64| x * x * x - x;
    for spacing in Spacing::ALL {
        for n in [9, 17, 33] {
            let xs = spacing.positions(n, -1.5, 1.5);
            let points: Vec<[f64; 2]> = xs.iter().map(|&x| [x, f(x)]).collect();
            let mut line = format!("  {:<13} n {n:>2}:", spacing.name());
            for rule in Rule::ALL {
                let u = rule.parameters(&points);
                match curve_through(&points, &u) {
                    Some(c) => {
                        let m = measure(&c, &points, &u, |q| graph_distance(q, f));
                        line += &format!(
                            "  {} {:.1e} / {:.3e} / {}",
                            rule.name(),
                            m.at_points,
                            m.deviation,
                            m.sign_changes
                        );
                    }
                    None => line += &format!("  {} singular", rule.name()),
                }
            }
            println!("{line}");
        }
    }

    // A2: a law through a cubic's values at its abscissae, the abscissae its parameters.
    println!("\nL law through p(x) = x^3 - 2x^2 + 0.5x + 1 at x in [-1, 2]: largest error over 1001 samples / max |p|, at points");
    let poly = |x: f64| ((x - 2.0) * x + 0.5) * x + 1.0;
    for spacing in Spacing::ALL {
        let mut line = format!("  {:<13}", spacing.name());
        for n in [4, 5, 9, 17, 33] {
            let xs = spacing.positions(n, -1.0, 2.0);
            let values: Vec<[f64; 1]> = xs.iter().map(|&x| [poly(x)]).collect();
            let (c, _) = solve(&xs, &values, true).expect("regular");
            let p = degree(n);
            let law = Law::new(p as u32, knots(&xs, p), c.iter().map(|v| v[0]).collect(), vec![1.0; n]);
            let samples: Vec<f64> = (0..=1000).map(|s| -1.0 + 3.0 * s as f64 / 1000.0).collect();
            let top = samples.iter().map(|&x| poly(x).abs()).fold(0.0, f64::max);
            let err = samples
                .iter()
                .map(|&x| (stampino::law::value::<f64>(&law, x).unwrap() - poly(x)).abs())
                .fold(0.0, f64::max)
                / top;
            let at = xs
                .iter()
                .map(|&x| (stampino::law::value::<f64>(&law, x).unwrap() - poly(x)).abs())
                .fold(0.0, f64::max)
                / top;
            line += &format!("  n {n}: {err:.2e}, {at:.2e}");
        }
        println!("{line}");
    }

    // S: is the system ever singular, and does pivoting change anything? Every n from 2 to
    // 256, parameters of neighbouring steps in a ratio up to R drawn by a sequence of its own.
    println!("\nS systems for n = 2..256, steps between 1 and R: drawn log-uniformly, alternating, or held then raised");
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = || {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    for r in [1.0f64, 4.0, 10.0, 100.0, 1e3, 1e4, 1e6] {
        let (mut singular, mut smallest, mut swaps, mut moved) = (0, f64::INFINITY, 0usize, 0.0f64);
        let mut skipped = 0;
        let mut worst_ratio: f64 = 1.0;
        for n in 2..=256 {
            // Each step drawn on its own between 1 and R, log-uniformly; every third n
            // alternates 1 and R instead, and every third after it holds 1 then R.
            let steps: Vec<f64> = (0..n - 1)
                .map(|k| match n % 3 {
                    0 => r.powf(next()),
                    1 => if k % 2 == 0 { 1.0 } else { r },
                    _ => if k < (n - 1) / 2 { 1.0 } else { r },
                })
                .collect();
            let total: f64 = steps.iter().sum();
            let mut u = vec![0.0];
            let mut sum = 0.0;
            for s in &steps {
                sum += s;
                u.push(sum / total);
            }
            *u.last_mut().unwrap() = 1.0;
            if u.windows(2).any(|w| w[1] <= w[0]) {
                skipped += 1;
                continue;
            }
            worst_ratio = worst_ratio.max(Spacing::ratio(&u));
            let rhs: Vec<[f64; 2]> = (0..n).map(|_| [next() * 2.0 - 1.0, next() * 2.0 - 1.0]).collect();
            match (solve(&u, &rhs, true), solve(&u, &rhs, false)) {
                (Some((a, s)), plain) => {
                    smallest = smallest.min(s.smallest_lead);
                    swaps += s.swaps;
                    if let Some((b, _)) = plain {
                        let d = a
                            .iter()
                            .zip(&b)
                            .map(|(x, y)| (x[0] - y[0]).abs().max((x[1] - y[1]).abs()))
                            .fold(0.0, f64::max);
                        moved = moved.max(d);
                    } else {
                        moved = f64::INFINITY;
                    }
                }
                (None, _) => singular += 1,
            }
        }
        println!(
            "  R {r:>7.0e}: {skipped} of 255 left out, two parameters equal; singular {singular} of the rest; smallest leading value {smallest:.3e}; rows swapped {swaps}; largest change without pivoting {moved:.3e}; largest ratio drawn {worst_ratio:.2e}"
        );
    }

    // T: the elimination's time at 256 points, the reader's limit on control points.
    let n = 256;
    let u: Vec<f64> = Spacing::Ramp.positions(n, 0.0, 1.0);
    let rhs: Vec<[f64; 2]> = (0..n).map(|i| [i as f64, (i as f64).sin()]).collect();
    let mut best = f64::INFINITY;
    for _ in 0..20 {
        let start = Instant::now();
        let solved = solve(&u, &rhs, true);
        best = best.min(start.elapsed().as_secs_f64());
        assert!(solved.is_some());
    }
    println!("\nT one solve at 256 points, the best of 20: {:.3} ms", best * 1e3);
}
