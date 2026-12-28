//! The curves and the points asked, each family named by the property it is chosen for.

/// A generator of numbers, the same on every run.
pub struct Random(u64);
impl Random {
    pub fn new(seed: u64) -> Self { Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1) }
    pub fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as f64 / (1_u64 << 31) as f64
    }
    pub fn from(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.unit() }
}

/// A curve of `D` coordinates.
#[derive(Clone)]
pub struct Shape<const D: usize> { pub degree: usize, pub knots: Vec<f64>, pub points: Vec<[f64; D]>, pub weights: Vec<f64> }

pub fn clamped(degree: usize, inner: &[f64]) -> Vec<f64> {
    let mut k = vec![0.0; degree + 1]; k.extend(inner); k.extend(vec![1.0; degree + 1]); k
}
fn even(degree: usize, spans: usize) -> Vec<f64> { clamped(degree, &(1..spans).map(|i| i as f64 / spans as f64).collect::<Vec<_>>()) }

/// The families.
pub const FAMILIES: [&str; 8] = ["open", "closed", "uneven", "cusp", "short", "loose", "symmetric", "many"];

/// One curve of a family: `open`, points anywhere; `closed`, about a centre, not crossing
/// itself; `uneven`, points at distances from 0.001 to 10 of one another, so that the curve
/// runs at speeds a thousand times apart; `cusp`, a run of one point repeated or doubled back;
/// `short`, spans down to a millionth; `loose`, knots not clamped at its ends; `symmetric`,
/// its own image in the y axis, asked on that axis, where two points are as near; `many`,
/// 300 points.
pub fn curve<const D: usize>(family: &str, degree: usize, weight: f64, r: &mut Random) -> Shape<D> {
    let spans = if degree >= 12 { 1 } else { 5 };
    let mut n = degree + spans;
    let mut knots = even(degree, spans);
    if family == "many" { n = 300; knots = even(degree, n - degree); }
    let mut points: Vec<[f64; D]> = (0..n).map(|_| [(); D].map(|()| r.from(-5.0, 5.0))).collect();
    let mut weights: Vec<f64> = (0..n).map(|_| weight.powf(2.0 * r.unit() - 1.0)).collect();
    match family {
        "closed" | "many" => {
            for (k, p) in points.iter_mut().enumerate() { let a = std::f64::consts::TAU * k as f64 / (n - 1) as f64; let q = r.from(1.0, 6.0); p[0] = q * a.cos() + 0.03; p[1] = q * a.sin() + 0.07; }
            points[n - 1] = points[0]; weights[n - 1] = weights[0];
        }
        "uneven" => for k in 1..n { let step = 10_f64.powf(r.from(-3.0, 1.0)); let before = points[k - 1]; points[k] = [0; D].map(|_| r.from(-1.0, 1.0) * step); for c in 0..D { points[k][c] += before[c]; } },
        "cusp" => { let k = 1 + (r.unit() * (n - 3) as f64) as usize; if r.unit() < 0.5 { points[k + 1] = points[k]; } else if degree <= n - 1 { let a = points[k - 1]; points[k + 1] = a; } }
        "short" => { let mut u = 0.0; let mut inner = Vec::new(); for _ in 1..spans { u += 10_f64.powf(r.from(-6.0, -0.7)); inner.push(u); } knots = clamped(degree, &inner); }
        "loose" => { let mut u = 0.0; knots = (0..n + degree + 1).map(|_| { u += r.from(0.1, 1.0); u }).collect(); }
        "symmetric" => { for k in 0..n / 2 { let mut p = points[k]; p[0] = -p[0]; points[n - 1 - k] = p; weights[n - 1 - k] = weights[k]; } if n % 2 == 1 { points[n / 2][0] = 0.0; } }
        _ => {}
    }
    Shape { degree, knots, points, weights }
}

/// `s`, whose spans each have all their knots, at a degree higher by `more`: its rows times 1.
pub fn raised(s: &Shape<2>, more: usize) -> Shape<2> {
    let (p, n) = (s.degree, s.degree + more);
    let choose = |n: usize, k: usize| (0..k).fold(1.0, |c, i| c * (n - i) as f64 / (i + 1) as f64);
    let (mut points, mut weights) = (vec![s.points[0]], vec![s.weights[0]]);
    for first in (0..s.points.len() - 1).step_by(p) {
        for k in 1..=n {
            let mut row = [0.0; 3];
            for i in 0..=p {
                if i <= k && k - i <= more {
                    let (c, w, q) = (choose(p, i) * choose(more, k - i) / choose(n, k), s.weights[first + i], s.points[first + i]);
                    for (x, y) in row.iter_mut().zip([w * q[0], w * q[1], w]) { *x += c * y; }
                }
            }
            points.push([row[0] / row[2], row[1] / row[2]]); weights.push(row[2]);
        }
    }
    let mut knots = vec![0.0; n + 1];
    for k in [0.25, 0.5, 0.75] { knots.extend(vec![k; n]); }
    knots.extend(vec![1.0; n + 1]);
    Shape { degree: n, knots, points, weights }
}

/// A circle of four quadratic quarters, weights 1 and √2/2, off the lattice.
pub fn circle(centre: [f64; 2], r: f64) -> Shape<2> {
    let h = 0.5_f64.sqrt();
    let at = [[1., 0.], [1., 1.], [0., 1.], [-1., 1.], [-1., 0.], [-1., -1.], [0., -1.], [1., -1.], [1., 0.]];
    Shape { degree: 2, knots: vec![0., 0., 0., 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1., 1., 1.],
        points: at.map(|p| [centre[0] + r * p[0], centre[1] + r * p[1]]).to_vec(), weights: vec![1., h, 1., h, 1., h, 1., h, 1.] }
}
