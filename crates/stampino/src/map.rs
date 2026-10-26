//! The conformal map of meridional coordinates (ARCHITECTURE.md §4.1): a point (m′, θ) goes
//! to the meridian's point at m′, in the (ρ, z) half-plane, turned by θ about z, where
//! dm′ = dm/ρ, m the meridian's length from its start.
//!
//! On the surface the meridian sweeps, ds² = dm² + ρ²dθ² = ρ²(dm′² + dθ²): the map scales
//! both directions alike, so it keeps angles.
//!
//! m′ is integrated span by span, by Gauss–Legendre quadrature of `ORDER` points, each
//! interval halved until its halves agree with it; the points and weights are found by
//! Newton's method on the Legendre polynomial. m′ ↦ u is solved by Newton's method kept in
//! a bracket, bisecting where a step would leave it, at the Chebyshev nodes of each piece,
//! once; between them it is the Chebyshev interpolant through them, evaluated by Clenshaw's
//! recurrence. All are iterative and bounded (CODING.md Rules 15, 16).

use stampino_param::Curve;

use crate::curve::{self, Side};
use crate::error::EvalError;

/// The points of each Gauss–Legendre rule.
const ORDER: usize = 8;
/// An interval is kept when its halves' sum is within this of it, relatively.
const TOLERANCE: f64 = 1e-14;
/// The most intervals one integral looks at.
const MAX_INTERVALS: u32 = 1 << 14;
/// The most steps of the inversion.
const MAX_STEPS: u32 = 200;
/// The pieces each span is cut into, evenly, so that an integral or an inversion starts at
/// most one piece away.
const PIECES: u32 = 32;
/// The Chebyshev nodes of each piece's interpolant of m′ ↦ u, so its degree plus one.
const NODES: usize = 16;

/// A meridian ready for the map: its spans' pieces, each with m′ at its start.
#[derive(Debug, Clone)]
pub struct Meridional<'a> {
    curve: &'a Curve,
    rule: [(f64, f64); ORDER],
    /// Each piece of a span of positive length, in order: its first and last parameter, and
    /// m′ at its first.
    spans: Vec<(f64, f64, f64)>,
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
    /// integral does not settle within its intervals.
    pub fn new(curve: &'a Curve) -> Result<Self, EvalError> {
        let mut map = Self {
            curve,
            rule: gauss_legendre(),
            spans: Vec::new(),
            inverse: Vec::new(),
            length: 0.0,
        };
        let mut m = 0.0;
        for pair in curve.knots().windows(2) {
            if let [a, b] = *pair
                && b > a
            {
                let step = (b - a) / f64::from(PIECES);
                for k in 0..PIECES {
                    let lo = a + step * f64::from(k);
                    let hi = if k + 1 == PIECES { b } else { lo + step };
                    map.spans.push((lo, hi, m));
                    m += map.integral(lo, hi)?;
                }
            }
        }
        map.length = m;
        for place in 0..map.spans.len() {
            let (m0, m1) = map.range(place)?;
            let (half, mid) = (0.5 * (m1 - m0), 0.5 * (m0 + m1));
            let angle = |j: usize, k: usize| {
                std::f64::consts::PI * (k as f64) * (j as f64 + 0.5) / NODES as f64
            };
            let mut values = [0.0; NODES];
            for (j, value) in values.iter_mut().enumerate() {
                *value = map.solve(mid + half * angle(j, 1).cos())?;
            }
            let mut coefficients = [0.0; NODES];
            for (k, c) in coefficients.iter_mut().enumerate() {
                let sum: f64 = values.iter().enumerate().map(|(j, v)| v * angle(j, k).cos()).sum();
                *c = 2.0 * sum / NODES as f64;
            }
            map.inverse.push(coefficients);
        }
        Ok(map)
    }

    /// The range of m′ the piece at `place` covers.
    fn range(&self, place: usize) -> Result<(f64, f64), EvalError> {
        let (_, _, m0) = *self.spans.get(place).ok_or(EvalError::InvalidCurve)?;
        let m1 = self.spans.get(place + 1).map_or(self.length, |(_, _, start)| *start);
        Ok((m0, m1))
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
        let (a, b, m) = self.piece(self.spans.partition_point(|(a, _, _)| *a <= u))?;
        Ok(m + self.integral(a, u.clamp(a, b))?)
    }

    /// The parameter at which m′ is `m`, clamped to the meridian's: the interpolant of its
    /// piece, within the piece's parameters.
    ///
    /// # Errors
    ///
    /// [`EvalError::InvalidCurve`] if the map holds no piece.
    pub fn parameter(&self, m: f64) -> Result<f64, EvalError> {
        let m = m.clamp(0.0, self.length);
        let place = self.spans.partition_point(|(_, _, start)| *start <= m).saturating_sub(1);
        let (a, b, _) = *self.spans.get(place).ok_or(EvalError::InvalidCurve)?;
        let coefficients = self.inverse.get(place).ok_or(EvalError::InvalidCurve)?;
        let (m0, m1) = self.range(place)?;
        if m1 <= m0 {
            return Ok(a);
        }
        let x = ((2.0 * m - m0 - m1) / (m1 - m0)).clamp(-1.0, 1.0);
        // Clenshaw, for c₀/2 + Σ c_k·T_k(x): b_k = c_k + 2x·b_{k+1} − b_{k+2} from the last
        // k down to 1, then the sum is c₀/2 + x·b₁ − b₂.
        let (mut b1, mut b2) = (0.0, 0.0);
        for c in coefficients.iter().skip(1).rev() {
            (b1, b2) = (c + 2.0 * x * b1 - b2, b1);
        }
        let first = coefficients.first().copied().unwrap_or(0.0);
        Ok((0.5 * first + x * b1 - b2).clamp(a, b))
    }

    /// The parameter at which m′ is `m`, solved by Newton's method kept in a bracket.
    fn solve(&self, m: f64) -> Result<f64, EvalError> {
        let m = m.clamp(0.0, self.length);
        let after = self.spans.partition_point(|(_, _, start)| *start <= m);
        let (a, b, m0) = self.piece(after)?;
        let m1 = self.spans.get(after).map_or(self.length, |(_, _, start)| *start);
        let (mut lo, mut hi) = (a, b);
        let mut u = if m1 > m0 { a + (b - a) * (m - m0) / (m1 - m0) } else { a };
        for _ in 0..MAX_STEPS {
            let g = m0 + self.integral(a, u)? - m;
            if g.abs() <= f64::EPSILON * m.abs().max(1.0) {
                return Ok(u);
            }
            if g > 0.0 {
                hi = u;
            } else {
                lo = u;
            }
            let slope = self.rate(u)?;
            let step = u - g / slope;
            let next = if slope > 0.0 && lo < step && step < hi { step } else { 0.5 * (lo + hi) };
            if (next - u).abs() <= f64::EPSILON * u.abs().max(1.0) {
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

    /// The last span `keep` holds, or the first.
    fn piece(&self, after: usize) -> Result<(f64, f64, f64), EvalError> {
        let first = self.spans.first().copied().ok_or(EvalError::InvalidCurve)?;
        Ok(after.checked_sub(1).and_then(|k| self.spans.get(k)).copied().unwrap_or(first))
    }

    /// dm′/du = |C′(u)|/ρ(u), at the meridian's parameter `u`.
    ///
    /// # Errors
    ///
    /// [`EvalError::InvalidCurve`] as [`curve::point`].
    pub fn rate(&self, u: f64) -> Result<f64, EvalError> {
        let [drho, dz]: [f64; 2] = curve::tangent(self.curve, u, Side::After)?;
        let [rho, _]: [f64; 2] = curve::point(self.curve, u)?;
        Ok(drho.hypot(dz) / rho)
    }

    /// ∫ dm′ from `a` to `b`, within one span.
    fn integral(&self, a: f64, b: f64) -> Result<f64, EvalError> {
        if b <= a {
            return Ok(0.0);
        }
        let mut total = 0.0;
        let mut stack = vec![(a, b, self.rule(a, b)?)];
        let mut intervals = 0;
        while let Some((lo, hi, whole)) = stack.pop() {
            intervals += 1;
            if intervals > MAX_INTERVALS {
                return Err(EvalError::NotConverged { steps: MAX_INTERVALS });
            }
            let mid = 0.5 * (lo + hi);
            let (left, right) = (self.rule(lo, mid)?, self.rule(mid, hi)?);
            let halves = left + right;
            let settled = (halves - whole).abs() <= TOLERANCE * halves.abs();
            if settled || mid <= lo || mid >= hi {
                total += halves;
            } else {
                stack.push((mid, hi, right));
                stack.push((lo, mid, left));
            }
        }
        Ok(total)
    }

    /// The Gauss–Legendre rule's integral from `a` to `b`.
    fn rule(&self, a: f64, b: f64) -> Result<f64, EvalError> {
        let (half, centre) = (0.5 * (b - a), 0.5 * (a + b));
        let mut sum = 0.0;
        for (x, w) in self.rule {
            sum += w * self.rate(centre + half * x)?;
        }
        Ok(half * sum)
    }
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
