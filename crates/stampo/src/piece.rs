//! A NURBS curve's point nearest a given one, none missed (ADR-0012, amended 2026-12-28), by the
//! sign of the distance's slope on each knot span.
//!
//! On a span the curve is A/w, both polynomials, and the squared distance from p changes with
//! the parameter by 2 (A/w − p)·(A′w − Aw′)/w², whose sign is that of the polynomial
//! G = A·H − p·(wH), H = A′w − Aw′. In Bernstein form G has no more zeros inside the span than
//! its coefficients have changes of sign (Descartes' rule): with none the nearest point is an
//! end, with one from falling to rising it is that zero, and with more the span is halved. The
//! halves' changes add to no more than the whole's, so at most half of the coefficients' count
//! of pieces is halved at each level, and a piece is halved until it is a rounding wide.

use stampo_param::internal::{MOST_DEGREE, Spline, bezier, binomials, product};
use stampo_param::{Curve, Curve3d};

/// A polynomial's coefficients, and room for the most there are.
type Row = [f64; MOST_DEGREE + 1];

/// The greatest coordinate of a point or a curve whose distance is searched for: the squares of
/// lengths below it are floats.
pub(crate) const FARTHEST: f64 = 1e150;

/// The most of Newton's steps to a zero; the bracket is halved after them.
const NEWTON: usize = 60;

/// The halvings that take a bracket of the whole span to a rounding of it.
const HALVINGS: usize = 53;

/// A polynomial in Bernstein form, each coefficient beside the sum of the sizes of the terms it
/// is made of, which its rounding is a part of.
#[derive(Debug, Clone)]
struct Poly {
    value: Vec<f64>,
    size: Vec<f64>,
}

impl Poly {
    fn of(value: Vec<f64>) -> Self {
        let size = value.iter().map(|c| c.abs()).collect();
        Self { value, size }
    }

    /// The derivative by the span's own parameter, from 0 to 1.
    fn rate(&self) -> Self {
        let p: f64 = self.value.iter().skip(1).map(|_| 1.0).sum();
        let value = self.value.windows(2).map(|w| p * (w[1] - w[0])).collect();
        Self { value, size: self.size.windows(2).map(|w| p * (w[1] + w[0])).collect() }
    }

    fn times(&self, other: &Self) -> Self {
        let value = product(&self.value, &other.value);
        Self { value, size: product(&self.size, &other.size) }
    }

    /// `self` + `part`·`other`, of one degree.
    fn plus(mut self, part: f64, other: &Self) -> Self {
        for (a, b) in self.value.iter_mut().zip(&other.value) {
            *a += part * b;
        }
        for (a, b) in self.size.iter_mut().zip(&other.size) {
            *a += part.abs() * b;
        }
        self
    }
}

/// The axis-aligned box of control points, its low corner and its high one: a curve lies in
/// its own, its weights being positive. Empty, +∞ to −∞, for none.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hull<const D: usize>(pub(crate) [[f64; D]; 2]);

impl<const D: usize> Hull<D> {
    pub(crate) fn of(points: impl IntoIterator<Item = [f64; D]>) -> Self {
        Self(points.into_iter().fold(
            [[f64::INFINITY; D], [f64::NEG_INFINITY; D]],
            |[lo, hi], q| {
                [
                    core::array::from_fn(|c| lo[c].min(q[c])),
                    core::array::from_fn(|c| hi[c].max(q[c])),
                ]
            },
        ))
    }

    /// The square of the distance from `p` to the box, 0 inside.
    pub(crate) fn squared_from(&self, p: [f64; D]) -> f64 {
        let Self([lo, hi]) = self;
        (0..D).map(|c| (lo[c] - p[c]).max(p[c] - hi[c]).max(0.0).powi(2)).sum()
    }
}

/// A knot span of positive length, ready to be asked for its point nearest any.
#[derive(Debug, Clone)]
pub(crate) struct Piece<const D: usize> {
    knots: [f64; 2],
    /// Its first control point, which the polynomials are about.
    origin: [f64; D],
    /// Its points at its ends.
    ends: [[f64; D]; 2],
    /// Its control points' box.
    hull: Hull<D>,
    /// G for p at the origin, and what each coordinate of p takes off it.
    still: Poly,
    moving: [Poly; D],
}

/// What a slope's coefficients tell of the zeros inside, each past its rounding.
enum Told {
    /// Nothing: every one is within its rounding, and every point as near.
    Lost,
    /// No least distance inside.
    None,
    /// One, where the slope, falling before it, rises.
    One,
    /// More than one zero, or none.
    More,
}

/// The nearest found, and the squared distance by the parameter it is found by.
struct Best<F> {
    squared: F,
    at: f64,
    least: f64,
}

impl<E, F: Fn(f64) -> Result<f64, E>> Best<F> {
    fn look(&mut self, u: f64) -> Result<(), E> {
        let found = (self.squared)(u)?;
        if found < self.least || (found <= self.least && u < self.at) {
            (self.at, self.least) = (u, found);
        }
        Ok(())
    }
}

/// A knot span in Bernstein form: its knots, its first control point, and its rows (w·x, w·y,
/// w·z, w) about it, a plane curve's third zero, the greatest of its control points' weights
/// made 1.
#[derive(Debug, Clone)]
pub(crate) struct Form<const D: usize> {
    knots: [f64; 2],
    pub(crate) origin: [f64; D],
    pub(crate) rows: Vec<[f64; 4]>,
}

impl<const D: usize> Form<D> {
    /// The span, from its knot `k` to the next, of a curve of `degree`; none where the parts do
    /// not fit together.
    pub(crate) fn new(
        (degree, knots): (u32, &[f64]),
        (points, weights): (&[[f64; D]], &[f64]),
        k: usize,
    ) -> Option<Self> {
        let p = usize::try_from(degree).ok()?;
        if 3 * p > MOST_DEGREE {
            return None;
        }
        let ends = [*knots.get(k)?, *knots.get(k + 1)?];
        let held = k.checked_sub(p)?..=k;
        let (own, of_own) = (points.get(held.clone())?, weights.get(held)?);
        let origin = *own.first()?;
        // The weights' scale does not matter: the greatest is made 1.
        let scale = of_own.iter().fold(0.0_f64, |m, w| m.max(*w));
        // Homogeneous about the origin, a plane curve's third coordinate zero.
        let row = |i: usize| -> Option<[f64; 4]> {
            let (q, w) = (points.get(i)?, weights.get(i)? / scale);
            let part = |c: usize| if c < D { w * (q[c] - origin[c]) } else { 0.0 };
            Some([part(0), part(1), part(2), w])
        };
        let rows = bezier(&Spline { degree, knots, count: points.len(), row }, k, ends)?;
        Some(Self { knots: ends, origin, rows })
    }
}

impl<const D: usize> Piece<D> {
    /// The span of `form`, its control points within `hull`; none for a form with no rows.
    pub(crate) fn new(form: &Form<D>, hull: Hull<D>) -> Option<Self> {
        let Form { knots, origin, rows } = form;
        let origin = *origin;
        let part = |c: usize| Poly::of(rows.iter().map(|r| r[c]).collect());
        let w = part(3);
        let still_w = w.rate();
        let turned = |c: usize| part(c).rate().times(&w).plus(-1.0, &part(c).times(&still_w));
        let moving = core::array::from_fn(|c| turned(c).times(&w));
        let still = (1..D)
            .fold(part(0).times(&turned(0)), |sum, c| sum.plus(1.0, &part(c).times(&turned(c))));
        let at = |r: &[f64; 4]| core::array::from_fn(|c| origin[c] + r[c] / r[3]);
        Some(Self {
            knots: *knots,
            origin,
            ends: [at(rows.first()?), at(rows.last()?)],
            hull,
            still,
            moving,
        })
    }

    /// G's coefficients for `p`, and each one's rounding: a few operations of its terms' sizes
    /// at each level of the blends, the products and the halvings.
    fn slope(&self, p: [f64; D]) -> [Row; 2] {
        let mut out = [[0.0; MOST_DEGREE + 1]; 2];
        let [value, size] = &mut out;
        let part = self.still.value.iter().map(|_| f64::EPSILON).sum::<f64>();
        for (k, (g, s)) in self.still.value.iter().zip(&self.still.size).enumerate() {
            (value[k], size[k]) = (*g, *s);
            for ((m, p), o) in self.moving.iter().zip(p).zip(self.origin) {
                value[k] -= (p - o) * m.value[k];
                size[k] += (p - o).abs() * m.size[k];
            }
            size[k] *= part;
        }
        out
    }

    /// The parameter of its point nearest `p`, and the square of its distance, as `squared` gives
    /// it by the parameter.
    ///
    /// # Errors
    ///
    /// Those of `squared`.
    pub(crate) fn nearest<E>(
        &self,
        p: [f64; D],
        squared: impl Fn(f64) -> Result<f64, E>,
    ) -> Result<(f64, f64), E> {
        let ([a, b], n) = (self.knots, self.still.value.len());
        let mut best = Best { least: squared(a)?, at: a, squared };
        best.look(b)?;
        let place = |t: f64| a + t * (b - a);
        // The pieces yet to be told, each by its start and its width in the span.
        let mut left = vec![(self.slope(p), 0.0, 1.0)];
        while let Some(([mut value, mut size], at, width)) = left.pop() {
            match told(&value[..n], &size[..n]) {
                Told::None => {}
                Told::One => best.look(place(at + width * zero(&value[..n])))?,
                Told::More if width > f64::EPSILON => {
                    let half = 0.5 * width;
                    left.push(([halved(&mut value[..n]), halved(&mut size[..n])], at + half, half));
                    left.push(([value, size], at, half));
                    best.look(place(at + half))?;
                }
                Told::Lost | Told::More => best.look(place(at + 0.5 * width))?,
            }
        }
        Ok((best.at, best.least))
    }
}

/// What the coefficients `value` tell, those no greater than `rounding` taken for none.
fn told(value: &[f64], rounding: &[f64]) -> Told {
    let (mut changes, mut last) = (0, 0.0);
    for (g, _) in value.iter().zip(rounding).filter(|(g, e)| g.abs() > **e) {
        changes += usize::from(last * g.signum() < 0.0);
        last = g.signum();
    }
    match changes {
        0 if last == 0.0 => Told::Lost,
        1 if last > 0.0 => Told::One,
        0 | 1 => Told::None,
        _ => Told::More,
    }
}

/// De Casteljau's blends of `row` at its middle: the first half left in it, the second given.
pub(crate) fn halved<const N: usize>(row: &mut [f64]) -> [f64; N] {
    let (n, mut second) = (row.len(), [0.0; N]);
    for r in 0..n {
        second[n - 1 - r] = row[n - 1];
        for j in (r + 1..n).rev() {
            row[j] = 0.5 * (row[j - 1] + row[j]);
        }
    }
    second
}

/// The polynomial `c` and its derivative at `t`, over one positive factor.
fn valued(c: &[f64], t: f64) -> (f64, f64) {
    let n = c.len() - 1;
    let (full, less, s) = (binomials(n), binomials(n - 1), 1.0 - t);
    let (mut value, mut rate) = (0.0, 0.0);
    // Σ C(n, k) c_k tᵏ sⁿ⁻ᵏ over sⁿ, or tⁿ, by powers of a ratio not over 1.
    let up = t > 0.5;
    let (ratio, most) = if up { (s / t, t) } else { (t / s, s) };
    let place = |k: usize, last: usize| if up { k } else { last - k };
    for k in (0..n).map(|k| place(k, n - 1)) {
        rate = rate * ratio + less[k] * (c[k + 1] - c[k]);
    }
    for k in (0..=n).map(|k| place(k, n)) {
        value = value * ratio + full[k] * c[k];
    }
    let degree: f64 = less.iter().map(|_| 1.0).sum();
    (value, rate * degree / most)
}

/// The zero of `c`, which changes sign once, from falling to rising: by Newton's steps kept in a
/// bracket, which is halved where a step does not halve the last, and after [`NEWTON`] steps.
fn zero(c: &[f64]) -> f64 {
    let (mut lo, mut hi, mut before) = (0.0, 1.0, 1.0_f64);
    let first = c[0] / (c[0] - c[c.len() - 1]);
    let mut t = if first > 0.0 && first < 1.0 { first } else { 0.5 };
    for turn in 0..NEWTON + HALVINGS {
        let (value, rate) = valued(c, t);
        if value < 0.0 {
            lo = t;
        } else {
            hi = t;
        }
        let next = t - value / rate;
        let good = next >= lo && next <= hi && (next - t).abs() <= 0.5 * before;
        let next = if good && turn < NEWTON { next } else { 0.5 * (lo + hi) };
        before = (next - t).abs();
        t = next;
        if before <= f64::EPSILON * t {
            break;
        }
    }
    t
}

/// A curve's knot spans of positive length.
#[derive(Debug, Clone)]
pub(crate) struct Pieces<const D: usize>(Vec<Piece<D>>);

impl Pieces<2> {
    /// Those of a plane curve; none where its parts do not fit together.
    pub(crate) fn of(curve: &Curve) -> Option<Self> {
        Self::new((curve.degree(), curve.knots()), (curve.points(), curve.weights()))
    }
}

impl Pieces<3> {
    /// Those of a curve in space; none where its parts do not fit together.
    pub(crate) fn of_3d(curve: &Curve3d) -> Option<Self> {
        Self::new((curve.degree(), curve.knots()), (curve.points(), curve.weights()))
    }
}

impl<const D: usize> Pieces<D> {
    fn new(shape: (u32, &[f64]), net: (&[[f64; D]], &[f64])) -> Option<Self> {
        let first = usize::try_from(shape.0).ok()?;
        let long = |k: &usize| shape.1.get(*k) < shape.1.get(*k + 1);
        let hull = |k: usize| net.0.get(k - first..=k).map(|own| Hull::of(own.iter().copied()));
        let made = |k: usize| Piece::new(&Form::new(shape, net, k)?, hull(k)?);
        let pieces = (first..net.0.len()).filter(long).map(made);
        pieces.collect::<Option<Vec<_>>>().filter(|p| !p.is_empty()).map(Self)
    }

    /// The parameter of the curve's point nearest `p`, the first of equal ones, and the square of
    /// its distance, as `squared` gives it by the parameter: a span is left out where its control
    /// points' box lies farther than the nearest found, the nearest of the spans' ends the first.
    ///
    /// # Errors
    ///
    /// Those of `squared`.
    pub(crate) fn nearest<E>(
        &self,
        p: [f64; D],
        squared: impl Fn(f64) -> Result<f64, E>,
    ) -> Result<(f64, f64), E> {
        let from = |q: &[f64; D]| q.iter().zip(p).map(|(q, p)| (q - p).powi(2)).sum::<f64>();
        let ends = self.0.iter().flat_map(|s| s.knots.into_iter().zip(&s.ends));
        let nearer = |a: (f64, f64), b: (f64, f64)| if b.1 < a.1 { b } else { a };
        let (mut at, _) = ends.map(|(u, q)| (u, from(q))).fold((0.0, f64::INFINITY), nearer);
        // Its distance as the others' is, so that one left out by it is no nearer, however the
        // two are rounded.
        let mut best = squared(at)?;
        for piece in &self.0 {
            if piece.hull.squared_from(p) <= best {
                let (u, e) = piece.nearest(p, &squared)?;
                if e < best || (e <= best && u < at) {
                    (at, best) = (u, e);
                }
            }
        }
        Ok((at, best))
    }
}
