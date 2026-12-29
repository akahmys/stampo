//! The conformal map of meridional coordinates (ARCHITECTURE.md §4.1): a point (m′, θ) goes
//! to the meridian's point at m′, in the (ρ, z) half-plane, turned by θ about z, where
//! dm′ = dm/ρ, m the meridian's length from its start.
//!
//! On the surface the meridian sweeps, ds² = dm² + ρ²dθ² = ρ²(dm′² + dθ²): the map scales
//! both directions alike, so it keeps angles.
//!
//! m′ is integrated span by span, by Gauss–Legendre quadrature of `ORDER` points, each
//! interval halved until its halves agree with it, within a part of its piece's own m′ that
//! the parameter's rounding can hold; the points and weights are found by Newton's method on
//! the Legendre polynomial. m′ ↦ u is solved by Newton's method kept in a bracket, bisecting
//! where a step would leave it, at the Chebyshev nodes of each piece, once; between them it
//! is the Chebyshev interpolant through them, evaluated by Clenshaw's recurrence, and a piece
//! whose interpolant is off between them, where the meridian all but stands still, is halved.
//! All are iterative and bounded (CODING.md Rules 15, 16).

use stampo_param::Curve;

use crate::curve::{self, Side};
use crate::error::EvalError;

/// The points of each Gauss–Legendre rule.
const ORDER: usize = 8;
/// An interval is kept when its halves' sum is within this of it, relatively, or within this
/// part of its piece's m′.
const TOLERANCE: f64 = 1e-14;
/// The most intervals one integral looks at.
const MAX_INTERVALS: u32 = 1 << 14;
/// The most steps of the inversion.
const MAX_STEPS: u32 = 200;
/// The pieces each span is cut into, evenly, before any is halved, so that an integral or an
/// inversion starts at most one piece away.
const PIECES: u32 = 32;
/// The Chebyshev nodes of each piece's interpolant of m′ ↦ u, so its degree plus one.
const NODES: usize = 16;
/// A piece is kept when its interpolant's m′ is within this part of the map's length of the
/// one asked, past what the parameter's rounding moves it.
const INVERSE_TOLERANCE: f64 = 1e-14;
/// The most pieces one even piece is halved into, those halved again counted.
const MAX_HALVED: u32 = 1 << 10;
/// The roundings of the parameter allowed for: de Boor's algorithm takes it from the knots.
const ROUNDINGS: f64 = 8.0 * f64::EPSILON;

/// A piece of a span.
#[derive(Debug, Clone, Copy)]
struct Piece {
    /// Its first and last parameter.
    from: f64,
    to: f64,
    /// m′ at them.
    start: f64,
    end: f64,
    /// The most an interval of an integral over it may be off.
    within: f64,
}

/// A meridian ready for the map: its spans' pieces, each with m′ at its start.
#[derive(Debug, Clone)]
pub struct Meridional<'a> {
    curve: &'a Curve,
    rule: [(f64, f64); ORDER],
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
            pieces: Vec::new(),
            inverse: Vec::new(),
            length: 0.0,
        };
        let mut even = Vec::new();
        for pair in curve.knots().windows(2) {
            if let [a, b] = *pair
                && b > a
            {
                let part = TOLERANCE.max(ROUNDINGS * a.abs().max(b.abs()) / (b - a));
                let step = (b - a) / f64::from(PIECES);
                for k in 0..PIECES {
                    let from = a + step * f64::from(k);
                    let to = if k + 1 == PIECES { b } else { from + step };
                    let value = map.integral([from, to], Within::Part(part))?;
                    let (start, end) = (map.length, map.length + value);
                    even.push(Piece { from, to, start, end, within: part * value });
                    map.length = end;
                }
            }
        }
        for piece in even {
            map.invert(piece)?;
        }
        Ok(map)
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
                let half =
                    piece.start + self.integral([piece.from, mid], Within::Most(piece.within))?;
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
        let widest = piece.from.abs().max(piece.to.abs());
        for k in 0..=NODES {
            let x = (std::f64::consts::PI * k as f64 / NODES as f64).cos();
            let u = clenshaw(coefficients, x).clamp(piece.from, piece.to);
            let got = piece.start + self.integral([piece.from, u], Within::Most(piece.within))?;
            let rounding = ROUNDINGS * widest * self.rate(u)?;
            if (got - (mid + half * x)).abs() > INVERSE_TOLERANCE * self.length + rounding {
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
        let after = self.pieces.partition_point(|piece| piece.from <= u);
        let piece = self.pieces.get(after.saturating_sub(1)).ok_or(EvalError::InvalidCurve)?;
        let to = u.clamp(piece.from, piece.to);
        Ok(piece.start + self.integral([piece.from, to], Within::Most(piece.within))?)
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
            return Ok(piece.from);
        }
        let x = ((2.0 * m - m0 - m1) / (m1 - m0)).clamp(-1.0, 1.0);
        Ok(clenshaw(coefficients, x).clamp(piece.from, piece.to))
    }

    /// The parameter in `piece` at which m′ is `m`, solved by Newton's method kept in a bracket.
    fn solve(&self, m: f64, piece: &Piece) -> Result<f64, EvalError> {
        let m = m.clamp(0.0, self.length);
        let Piece { from: a, to: b, start: m0, end: m1, within } = *piece;
        let (mut lo, mut hi) = (a, b);
        let mut u = if m1 > m0 { a + (b - a) * (m - m0) / (m1 - m0) } else { a };
        for _ in 0..MAX_STEPS {
            let g = m0 + self.integral([a, u], Within::Most(within))? - m;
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

    /// ∫ dm′ from `a` to `b`, within one span, each interval off by `within` at most where that
    /// is more than `TOLERANCE` of it.
    fn integral(&self, [a, b]: [f64; 2], within: Within) -> Result<f64, EvalError> {
        if b <= a {
            return Ok(0.0);
        }
        let mut total = 0.0;
        // The largest value of an interval yet, no more than the whole's.
        let mut seen = 0.0_f64;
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
            seen = seen.max(halves);
            let most = match within {
                Within::Part(part) => part * seen,
                Within::Most(most) => most,
            };
            let settled = (halves - whole).abs() <= most.max(TOLERANCE * halves);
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

/// How far off an interval of an integral may be.
#[derive(Debug, Clone, Copy)]
enum Within {
    /// A part of the whole integral, as far as it is known.
    Part(f64),
    /// This much.
    Most(f64),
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
