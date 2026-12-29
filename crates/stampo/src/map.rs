//! The conformal map of meridional coordinates (ARCHITECTURE.md §4.1): a point (m′, θ) goes
//! to the meridian's point at m′, in the (ρ, z) half-plane, turned by θ about z, where
//! dm′ = dm/ρ, m the meridian's length from its start.
//!
//! On the surface the meridian sweeps, ds² = dm² + ρ²dθ² = ρ²(dm′² + dθ²): the map scales
//! both directions alike, so it keeps angles.
//!
//! m′ is integrated span by span, by Gauss–Legendre quadrature of `ORDER` points, each
//! interval halved until its halves agree with it, within a part of its even piece's own m′ or
//! what their rounding can hold, and no step of the curve is left unseen beside its knot; it is
//! kept as a piece, over any part of which the rule then holds. The points and weights are found
//! by Newton's method on the Legendre polynomial. m′ ↦ u is solved by Newton's method kept in a
//! bracket, bisecting where a step would leave it, at the Chebyshev nodes of each piece, once;
//! between them it is the Chebyshev interpolant through them, evaluated by Clenshaw's recurrence,
//! and a piece whose interpolant is off between them, where the meridian all but stands still, is
//! halved. All are iterative and bounded (CODING.md Rules 15, 16).
//!
//! Each span is read in Bernstein form, each half of it by its parameter from its own knot, its
//! points from the control point nearest to the axis, and each tolerance is a part of the map's own numbers, so that
//! neither the work nor the rounding grows with the distance from the axis, of the knots from
//! zero, or of the weights from each other, which run a span in a small part of its parameter
//! beside an end.

use stampo_param::Curve;
use stampo_param::internal::{MOST_ROWS, Spline, bezier};

use crate::curve;
use crate::error::EvalError;

/// The points of each Gauss–Legendre rule.
const ORDER: usize = 8;
/// An interval is kept when its halves' sum is within this part of its even piece's m′ of it.
const TOLERANCE: f64 = 1e-14;
/// The most intervals the integral over one even piece looks at.
const MAX_INTERVALS: u32 = 1 << 10;
/// The most steps of the inversion.
const MAX_STEPS: u32 = 200;
/// The pieces each half of a span is cut into, evenly, before any is halved, so that an
/// integral or an inversion starts at most one piece away.
const PIECES: u32 = 16;
/// The Chebyshev nodes of each piece's interpolant of m′ ↦ u, so its degree plus one.
const NODES: usize = 16;
/// A piece is kept when its interpolant's m′ is within this part of the map's length of the
/// one asked, past what the parameter's rounding moves it and what its integral may be off.
const INVERSE_TOLERANCE: f64 = 1e-14;
/// The most pieces one interval of the integral is halved into, those halved again counted.
const MAX_HALVED: u32 = 1 << 8;
/// The roundings of a parameter, from its half span's own knot, allowed for.
const ROUNDINGS: f64 = 8.0 * f64::EPSILON;

/// Half a span of the meridian, read from its own end: a first half as the curve runs, a second
/// one backwards.
#[derive(Debug, Clone)]
struct Half {
    /// Its first and last parameter, one of them a knot, `origin`, the other the span's middle.
    first: f64,
    last: f64,
    origin: f64,
    /// The span's length.
    length: f64,
    /// The span's Bézier points the way it is read, less `nearest`, |z| of that and 1, each times
    /// its weight.
    rows: Vec<[f64; 4]>,
    /// The ρ of the control point nearest to the axis: no other lies less far, so that ρ is a sum
    /// of numbers not below zero, and rounds by a part of itself.
    nearest: f64,
}

/// What a half span holds at a parameter.
struct At {
    /// The curve's weight.
    weight: f64,
    /// dm′ by the parameter.
    rate: f64,
    /// How far the rate's rounding may take it.
    rounding: f64,
}

impl Half {
    /// The halves of the span of `curve` from knot `k`, where `k + 1` lies past it.
    fn both(curve: &Curve, k: usize) -> Option<[Self; 2]> {
        let (first, last) = (*curve.knots().get(k)?, *curve.knots().get(k + 1)?);
        let from = k.checked_sub(usize::try_from(curve.degree()).ok()?)?;
        let points = curve.points().get(from..=k)?;
        let [nearest, z] = *points.iter().min_by(|[a, _], [b, _]| a.total_cmp(b))?;
        let row = |at: usize| {
            let ([rho, y], w) = (*curve.points().get(at)?, *curve.weights().get(at)?);
            Some([w * (rho - nearest), w * (y - z), w * (y - z).abs(), w])
        };
        let (degree, count) = (curve.degree(), curve.points().len());
        let spline = Spline { degree, knots: curve.knots(), count, row };
        let rows = bezier(&spline, k, [first, last])?;
        let backwards = rows.iter().rev().copied().collect();
        let length = last - first;
        let middle = first + 0.5 * length;
        Some([
            Self { first, last: middle, origin: first, length, rows, nearest },
            Self { first: middle, last, origin: last, length, rows: backwards, nearest },
        ])
    }

    /// The span at the parameter `t` past `origin`, below zero in a second half.
    ///
    /// By de Casteljau's algorithm to its last level but one, the two rows' points A and B, of
    /// weights a and b, give w = (1 − α)a + α·b, w·ρ likewise, and C′ = p·a·b·(B − A)/(w²·h), h
    /// the span's length: its p blends round it by a part of A and B, taken from the point nearest
    /// to the axis. Read backwards the rate is the same.
    fn at(&self, t: f64) -> Option<At> {
        let p = self.rows.len().checked_sub(1)?;
        let (degree, h) = (p as f64, self.length);
        let alpha = t.abs() / h;
        let mut d = [[0.0; 4]; MOST_ROWS];
        d.get_mut(..=p)?.copy_from_slice(&self.rows);
        for level in (1..p).rev() {
            for j in 0..=level {
                let b = *d.get(j + 1)?;
                for (x, y) in d.get_mut(j)?.iter_mut().zip(b) {
                    *x = (1.0 - alpha) * *x + alpha * y;
                }
            }
        }
        let ([ax, ay, az, a], [bx, by, bz, b]) = (*d.first()?, *d.get(1)?);
        let [x, w] = [(ax, bx), (a, b)].map(|(a, b)| (1.0 - alpha) * a + alpha * b);
        let scale = degree / h * (a / w) * (b / w) / (self.nearest + x / w);
        Some(At {
            weight: w,
            rate: scale * (bx / b - ax / a).hypot(by / b - ay / a),
            rounding: scale * ((ax + az) / a + (bx + bz) / b) * degree * f64::EPSILON,
        })
    }

    /// Whether the curve makes no step nearer to `origin` than `t`.
    ///
    /// Its weight is a polynomial whose Bernstein coefficients are all above zero, each one's term over the first's growing with t, by t's own rate at least: where the first's
    /// makes half of the weight, it makes more of it nearer, and the curve leaves its start by no
    /// more than t's rate. Where it does not, weights far apart can have run the curve from point
    /// to point beside `origin`, in steps narrower than any rule's points lie apart. A step in ρ
    /// alone is no such: ρ goes on by a power of t past it, seen at the rule's points.
    fn no_step_before(&self, t: f64) -> Option<bool> {
        let (start, here) = (self.at(0.0)?.weight, self.at(t)?.weight);
        let power = i32::try_from(self.rows.len()).ok()?.checked_sub(1)?;
        Some(2.0 * (1.0 - t.abs() / self.length).powi(power) * start >= here)
    }
}

/// A piece of a half span.
#[derive(Debug, Clone, Copy)]
struct Piece {
    /// Its half span's place.
    half: usize,
    /// Its first and last parameter, past its half span's `origin`.
    from: f64,
    to: f64,
    /// m′ at them.
    start: f64,
    end: f64,
    /// How far off its m′ may be.
    within: f64,
}

impl Piece {
    /// The farthest of its parameters from its half span's `origin`.
    const fn farthest(&self) -> f64 {
        self.from.abs().max(self.to.abs())
    }
}

/// A meridian ready for the map: its spans' pieces, each with m′ at its start.
#[derive(Debug, Clone)]
pub struct Meridional<'a> {
    curve: &'a Curve,
    rule: [(f64, f64); ORDER],
    /// The halves of the spans of positive length, in order.
    halves: Vec<Half>,
    /// The pieces of the spans of positive length, in order.
    pieces: Vec<Piece>,
    /// Each piece's Chebyshev coefficients of m′ ↦ u over its range of m′.
    inverse: Vec<[f64; NODES]>,
    length: f64,
}

impl<'a> Meridional<'a> {
    /// The map about `curve`, read as (ρ, z), every point's ρ above zero as a graph checks
    /// its control points' to be.
    ///
    /// # Errors
    ///
    /// [`EvalError::InvalidCurve`] as [`curve::point`]; [`EvalError::NotConverged`] if a span's
    /// integral does not settle within its intervals, or its inverse within its pieces.
    pub fn new(curve: &'a Curve) -> Result<Self, EvalError> {
        let mut map = Self {
            curve,
            rule: gauss_legendre(),
            halves: Vec::new(),
            pieces: Vec::new(),
            inverse: Vec::new(),
            length: 0.0,
        };
        let ends = curve.knots().iter().zip(curve.knots().iter().skip(1));
        for (k, _) in ends.enumerate().filter(|(_, (a, b))| b > a) {
            map.halves.extend(Half::both(curve, k).ok_or(EvalError::InvalidCurve)?);
        }
        let mut settled = Vec::new();
        let ends = map.halves.iter().map(|h| [h.first - h.origin, h.last - h.origin]);
        for (half, [from, to]) in ends.enumerate() {
            let step = (to - from) / f64::from(PIECES);
            let at = |k: u32| if k == PIECES { to } else { from + step * f64::from(k) };
            for k in 0..PIECES {
                map.length = map.settle(half, [at(k), at(k + 1)], &mut settled)?;
            }
        }
        for piece in settled {
            map.invert(piece)?;
        }
        Ok(map)
    }

    /// Adds to `settled` the intervals of a half span's `from` to `to`, in order, each halved
    /// until its halves agree with it, within `TOLERANCE` of the whole's m′ or their rounding, and
    /// one beside the half span's knot holds no step ([`Half::no_step_before`]); m′ at `to`. Any
    /// other lies between a parameter and its double, where a step is as wide as the parameter
    /// over the degree.
    fn settle(
        &self,
        half: usize,
        [from, to]: [f64; 2],
        settled: &mut Vec<Piece>,
    ) -> Result<f64, EvalError> {
        let place = self.halves.get(half).ok_or(EvalError::InvalidCurve)?;
        let mut start = self.length;
        // The largest m′ of an interval yet, no more than the whole's.
        let mut seen = 0.0_f64;
        let mut stack = vec![(from, to, self.rule(place, from, to)?.0)];
        let mut intervals = 0;
        while let Some((from, to, whole)) = stack.pop() {
            intervals += 1;
            let mid = 0.5 * (from + to);
            if intervals > MAX_INTERVALS || mid <= from || mid >= to {
                return Err(EvalError::NotConverged { steps: intervals });
            }
            let (left, right) = (self.rule(place, from, mid)?, self.rule(place, mid, to)?);
            let halves = left.0 + right.0;
            seen = seen.max(halves);
            let within = (TOLERANCE * seen).max(left.1 + right.1);
            let beside = if from == 0.0 { to } else { from };
            let no_step = from != 0.0 && to != 0.0
                || place.no_step_before(beside).ok_or(EvalError::InvalidCurve)?;
            if (halves - whole).abs() <= within && no_step {
                let end = start + halves;
                settled.push(Piece { half, from, to, start, end, within });
                start = end;
            } else {
                stack.push((mid, to, right.0));
                stack.push((from, mid, left.0));
            }
        }
        Ok(start)
    }

    /// Keeps `piece` with its interpolant, halved until each part's is within
    /// `INVERSE_TOLERANCE`, or its parameters have no number between them.
    fn invert(&mut self, piece: Piece) -> Result<(), EvalError> {
        let mut stack = vec![piece];
        let mut looked = 0;
        while let Some(piece) = stack.pop() {
            looked += 1;
            if looked > MAX_HALVED {
                return Err(EvalError::NotConverged { steps: MAX_HALVED });
            }
            let coefficients = self.interpolant(&piece)?;
            let mid = 0.5 * (piece.from + piece.to);
            if mid <= piece.from || mid >= piece.to || self.fits(&coefficients, &piece)? {
                self.pieces.push(piece);
                self.inverse.push(coefficients);
            } else {
                let half = self.reached(&piece, mid)?;
                stack.push(Piece { from: mid, start: half, ..piece });
                stack.push(Piece { to: mid, end: half, ..piece });
            }
        }
        Ok(())
    }

    /// The Chebyshev coefficients of m′ ↦ u over `piece`, through its nodes.
    fn interpolant(&self, piece: &Piece) -> Result<[f64; NODES], EvalError> {
        let (half, mid) = (0.5 * (piece.end - piece.start), 0.5 * (piece.start + piece.end));
        let angle = |j: usize, k: usize| {
            std::f64::consts::PI * (k as f64) * (j as f64 + 0.5) / NODES as f64
        };
        let mut values = [0.0; NODES];
        for (j, value) in values.iter_mut().enumerate() {
            *value = self.solve(mid + half * angle(j, 1).cos(), piece)?;
        }
        let mut coefficients = [0.0; NODES];
        for (k, c) in coefficients.iter_mut().enumerate() {
            let sum: f64 = values.iter().enumerate().map(|(j, v)| v * angle(j, k).cos()).sum();
            *c = 2.0 * sum / NODES as f64;
        }
        Ok(coefficients)
    }

    /// Whether the interpolant of `piece` gives m′ back at its ends and midway between its
    /// nodes, where it is the farthest off.
    fn fits(&self, coefficients: &[f64; NODES], piece: &Piece) -> Result<bool, EvalError> {
        let (half, mid) = (0.5 * (piece.end - piece.start), 0.5 * (piece.start + piece.end));
        for k in 0..=NODES {
            let x = (std::f64::consts::PI * k as f64 / NODES as f64).cos();
            let u = clenshaw(coefficients, x).clamp(piece.from, piece.to);
            let off = (self.reached(piece, u)? - (mid + half * x)).abs();
            let rounding = ROUNDINGS * piece.farthest() * self.rate_past(piece.half, u)?;
            if off > INVERSE_TOLERANCE * self.length + rounding + piece.within {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The meridian, in (ρ, z).
    #[must_use]
    pub const fn meridian(&self) -> &'a Curve {
        self.curve
    }

    /// m′ at the meridian's end.
    #[must_use]
    pub const fn length(&self) -> f64 {
        self.length
    }

    /// m′ at parameter `u`, clamped to the meridian's.
    ///
    /// # Errors
    ///
    /// Those of [`Meridional::new`].
    pub fn coordinate(&self, u: f64) -> Result<f64, EvalError> {
        let (half, place) = self.half(u)?;
        let t = u - place.origin;
        let after = self.pieces.partition_point(|p| p.half < half || p.half == half && p.from <= t);
        let piece = self.pieces.get(after.saturating_sub(1)).ok_or(EvalError::InvalidCurve)?;
        self.reached(piece, t.clamp(piece.from, piece.to))
    }

    /// The parameter at which m′ is `m`, clamped to the meridian's: the interpolant of its
    /// piece, within the piece's parameters.
    ///
    /// # Errors
    ///
    /// [`EvalError::InvalidCurve`] if the map holds no piece.
    pub fn parameter(&self, m: f64) -> Result<f64, EvalError> {
        let m = m.clamp(0.0, self.length);
        let place = self.pieces.partition_point(|piece| piece.start <= m).saturating_sub(1);
        let piece = self.pieces.get(place).ok_or(EvalError::InvalidCurve)?;
        let coefficients = self.inverse.get(place).ok_or(EvalError::InvalidCurve)?;
        let (m0, m1) = (piece.start, piece.end);
        if m1 <= m0 {
            return self.knot_parameter(piece, piece.from);
        }
        let x = ((2.0 * m - m0 - m1) / (m1 - m0)).clamp(-1.0, 1.0);
        self.knot_parameter(piece, clenshaw(coefficients, x).clamp(piece.from, piece.to))
    }

    /// The meridian's parameter at `t` past the `origin` of `piece`'s half span, within it.
    fn knot_parameter(&self, piece: &Piece, t: f64) -> Result<f64, EvalError> {
        let half = self.halves.get(piece.half).ok_or(EvalError::InvalidCurve)?;
        Ok((half.origin + t).clamp(half.first, half.last))
    }

    /// The half span after `u`, clamped to the meridian's parameters, and its place.
    fn half(&self, u: f64) -> Result<(usize, &Half), EvalError> {
        let place = self.halves.partition_point(|half| half.first <= u).saturating_sub(1);
        self.halves.get(place).map(|half| (place, half)).ok_or(EvalError::InvalidCurve)
    }

    /// The parameter in `piece` at which m′ is `m`, solved by Newton's method kept in a bracket.
    fn solve(&self, m: f64, piece: &Piece) -> Result<f64, EvalError> {
        let Piece { from: a, to: b, start: m0, end: m1, within, .. } = *piece;
        let (mut lo, mut hi) = (a, b);
        let mut u = if m1 > m0 { a + (b - a) * (m - m0) / (m1 - m0) } else { a };
        for _ in 0..MAX_STEPS {
            let g = self.reached(piece, u)? - m;
            if g.abs() <= within.max(f64::EPSILON * m1) {
                return Ok(u);
            }
            if g > 0.0 {
                hi = u;
            } else {
                lo = u;
            }
            let slope = self.rate_past(piece.half, u)?;
            let step = u - g / slope;
            let next = if slope > 0.0 && lo < step && step < hi { step } else { 0.5 * (lo + hi) };
            if (next - u).abs() <= f64::EPSILON * piece.farthest() {
                return Ok(next);
            }
            u = next;
        }
        Err(EvalError::NotConverged { steps: MAX_STEPS })
    }

    /// The point (m′, θ) maps to: the meridian's point at m′, (ρ, z), turned by `theta`
    /// about z, (ρ cos θ, ρ sin θ, z).
    ///
    /// # Errors
    ///
    /// Those of [`Meridional::parameter`].
    pub fn point(&self, m: f64, theta: f64) -> Result<[f64; 3], EvalError> {
        let [rho, z]: [f64; 2] = curve::point(self.curve, self.parameter(m)?)?;
        let (sin, cos) = theta.sin_cos();
        Ok([rho * cos, rho * sin, z])
    }

    /// dm′/du = |C′(u)|/ρ(u), at the meridian's parameter `u`.
    ///
    /// # Errors
    ///
    /// [`EvalError::InvalidCurve`] as [`curve::point`].
    pub fn rate(&self, u: f64) -> Result<f64, EvalError> {
        let (place, half) = self.half(u)?;
        self.rate_past(place, u - half.origin)
    }

    /// dm′ by the parameter at `t` past the `origin` of the half span at `place`.
    fn rate_past(&self, place: usize, t: f64) -> Result<f64, EvalError> {
        let at = self.halves.get(place).and_then(|half| half.at(t));
        at.map(|at| at.rate).ok_or(EvalError::InvalidCurve)
    }

    /// m′ at the parameter `t` of `piece`: the rule holds over the whole piece, so over the part
    /// of it before `t`, whose halves are taken.
    fn reached(&self, piece: &Piece, t: f64) -> Result<f64, EvalError> {
        if t <= piece.from {
            return Ok(piece.start);
        }
        let half = self.halves.get(piece.half).ok_or(EvalError::InvalidCurve)?;
        let mid = 0.5 * (piece.from + t);
        Ok(piece.start + (self.rule(half, piece.from, mid)?.0 + self.rule(half, mid, t)?.0))
    }

    /// ∫ dm′ over `span` from `a` to `b` by the Gauss–Legendre rule, and how far the rates' rounding
    /// may take it.
    fn rule(&self, span: &Half, a: f64, b: f64) -> Result<(f64, f64), EvalError> {
        let (half, centre) = (0.5 * (b - a), 0.5 * (a + b));
        let (mut sum, mut rounding) = (0.0, 0.0);
        for (x, w) in self.rule {
            let at = span.at(centre + half * x).ok_or(EvalError::InvalidCurve)?;
            sum += w * at.rate;
            rounding += w * at.rounding;
        }
        Ok((half * sum, half * rounding))
    }
}

/// c₀/2 + Σ c_k·T_k(x) by Clenshaw's recurrence: b_k = c_k + 2x·b_{k+1} − b_{k+2} from the
/// last k down to 1, then the sum is c₀/2 + x·b₁ − b₂.
fn clenshaw(coefficients: &[f64; NODES], x: f64) -> f64 {
    let (mut b1, mut b2) = (0.0, 0.0);
    for c in coefficients.iter().skip(1).rev() {
        (b1, b2) = (c + 2.0 * x * b1 - b2, b1);
    }
    let first = coefficients.first().copied().unwrap_or(0.0);
    0.5 * first + x * b1 - b2
}

/// The `ORDER` points and weights of Gauss–Legendre quadrature on [−1, 1]: each point a root
/// of the Legendre polynomial Pₙ, found by Newton's method from cos(π(i + ¾)/(n + ½)); its
/// weight 2/((1 − x²)·Pₙ′(x)²).
fn gauss_legendre() -> [(f64, f64); ORDER] {
    let n = ORDER as f64;
    let mut out = [(0.0, 0.0); ORDER];
    for (i, slot) in out.iter_mut().enumerate() {
        let mut x = (std::f64::consts::PI * (i as f64 + 0.75) / (n + 0.5)).cos();
        let mut derivative = 1.0;
        for _ in 0..100 {
            // P₀ = 1, P₁ = x, (k + 1)·Pₖ₊₁ = (2k + 1)·x·Pₖ − k·Pₖ₋₁.
            let (mut p0, mut p1) = (1.0, x);
            for k in 1..ORDER {
                let k = k as f64;
                (p0, p1) = (p1, ((2.0 * k + 1.0) * x * p1 - k * p0) / (k + 1.0));
            }
            derivative = n * (x * p1 - p0) / (x * x - 1.0);
            let step = p1 / derivative;
            x -= step;
            if step.abs() <= f64::EPSILON {
                break;
            }
        }
        *slot = (x, 2.0 / ((1.0 - x * x) * derivative * derivative));
    }
    out
}
