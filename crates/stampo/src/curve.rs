//! Points of a plane NURBS curve and its derivative (ARCHITECTURE.md §4.1), generic over
//! the scalar (§4.5), and the point of a curve nearest a given one (§5.1).
//!
//! De Boor's algorithm on homogeneous points, (w·x, w·y, w), as `stampo_param::bspline`
//! blends them, then the division by the weight.
//!
//! The nearest point is `piece.rs`'s. `minimum` is for what is no polynomial's quotient, a
//! path on a map or a ruled surface: each span sampled evenly, the best sample bracketed by its
//! neighbours, the bracket narrowed by golden-section search, in at most the search's steps
//! (CODING.md Rule 16).

pub use stampo_param::bspline::Side;
use stampo_param::bspline::{MOST_ROWS, Rows, blended};
use stampo_param::{Curve, Curve3d, Graph, Kind, Node, NodeId};

use crate::error::EvalError;
use crate::piece::Pieces;
use crate::region::{Region, Spans};
use crate::scalar::{Scalar, Sens};

pub(crate) use stampo_param::bspline::Spline;

/// The point of `curve` at parameter `u`, clamped to its first and last knot.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] if the curve's degree, knots, points and weights do not fit
/// together, as one a graph has checked always does.
pub fn point<T: Scalar>(curve: &Curve, u: f64) -> Result<[T; 2], EvalError> {
    let [x, y, w]: [T; 3] = de_boor(&curve.rows(), u)?;
    Ok([x / w, y / w])
}

/// The point of a 3D `curve` at parameter `u`, clamped to its first and last knot.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] if the curve's degree, knots, points and weights do not fit
/// together, as one a graph has checked always does.
pub fn point_3d<T: Scalar>(curve: &Curve3d, u: f64) -> Result<[T; 3], EvalError> {
    let [x, y, z, w]: [T; 4] = de_boor(&rows_3d(curve), u)?;
    Ok([x / w, y / w, z / w])
}

/// Rows of zero, to be blended into.
fn rows_of<T: Scalar, const N: usize>() -> Rows<T, N> {
    [[T::zero(); N]; MOST_ROWS]
}

/// The derivative of `curve` by its parameter at `u`, clamped to its first and last knot,
/// one-sided: from the span before `u` or the one after it, which differ at a knot where
/// the curve has a corner. Before the first knot and after the last there is no span: the
/// one there is taken.
///
/// The homogeneous curve A = (w·x, w·y, w) is blended to the degree's last level but one,
/// whose two rows give A′ = p·(d₁ − d₀)/(u_{k+1} − u_k) on span k; then
/// C′ = (A′_xy − w′·C)/w.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] as [`point`].
pub fn tangent<T: Scalar>(curve: &Curve, u: f64, side: Side) -> Result<[T; 2], EvalError> {
    let [dx, dy, dw, x, y, w]: [T; 6] = tangent_raw(&curve.rows(), u, side)?;
    Ok([(dx - dw * (x / w)) / w, (dy - dw * (y / w)) / w])
}

/// The derivative of a 3D `curve` by its parameter at `u`, clamped to its first and last
/// knot, one-sided as [`tangent`] is.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] as [`point_3d`].
pub fn tangent_3d<T: Scalar>(curve: &Curve3d, u: f64, side: Side) -> Result<[T; 3], EvalError> {
    let spline = rows_3d(curve);
    let d = &mut rows_of::<T, 4>();
    let (k, u) = blend(&spline, u, side, spline.degree.saturating_sub(1), d)?;
    let knot = |i: usize| curve.knots().get(i).copied().ok_or(EvalError::InvalidCurve);
    let p = usize::try_from(curve.degree()).map_err(|_| EvalError::InvalidCurve)?;
    let (lo, hi) = (knot(k)?, knot(k + 1)?);
    let (a, b) =
        (*d.get(p - 1).ok_or(EvalError::InvalidCurve)?, *d.get(p).ok_or(EvalError::InvalidCurve)?);
    let alpha = T::from_f64((u - lo) / (hi - lo));
    let [x, y, z, w] = [0, 1, 2, 3].map(|c| (T::from_f64(1.0) - alpha) * a[c] + alpha * b[c]);
    let scale = T::from_f64(f64::from(curve.degree()) / (hi - lo));
    let [dx, dy, dz, dw] = [0, 1, 2, 3].map(|c| scale * (b[c] - a[c]));
    Ok([(dx - dw * (x / w)) / w, (dy - dw * (y / w)) / w, (dz - dw * (z / w)) / w])
}

/// Blends a 2D homogeneous spline to level p − 1 and returns `[dx, dy, dw, x, y, w]`.
fn tangent_raw<T: Scalar>(
    spline: &Spline<'_, impl Fn(usize) -> Option<[f64; 3]>>,
    u: f64,
    side: Side,
) -> Result<[T; 6], EvalError> {
    let d = &mut rows_of::<T, 3>();
    let (k, u) = blend(spline, u, side, spline.degree.saturating_sub(1), d)?;
    let knot = |i: usize| spline.knots.get(i).copied().ok_or(EvalError::InvalidCurve);
    let p = usize::try_from(spline.degree).map_err(|_| EvalError::InvalidCurve)?;
    let (lo, hi) = (knot(k)?, knot(k + 1)?);
    let (a, b) =
        (*d.get(p - 1).ok_or(EvalError::InvalidCurve)?, *d.get(p).ok_or(EvalError::InvalidCurve)?);
    let alpha = T::from_f64((u - lo) / (hi - lo));
    let [x, y, w] = [0, 1, 2].map(|c| (T::from_f64(1.0) - alpha) * a[c] + alpha * b[c]);
    let scale = T::from_f64(f64::from(spline.degree) / (hi - lo));
    let [dx, dy, dw] = [0, 1, 2].map(|c| scale * (b[c] - a[c]));
    Ok([dx, dy, dw, x, y, w])
}

/// A 3D curve's homogeneous rows.
fn rows_3d(curve: &Curve3d) -> Spline<'_, impl Fn(usize) -> Option<[f64; 4]> + '_> {
    let row = |at: usize| {
        let [x, y, z] = *curve.points().get(at)?;
        let w = *curve.weights().get(at)?;
        Some([w * x, w * y, w * z, w])
    };
    Spline { degree: curve.degree(), knots: curve.knots(), count: curve.points().len(), row }
}

/// De Boor's algorithm on `spline` at `u` clamped to the domain: the blended row, not yet
/// divided by its weight.
pub(crate) fn de_boor<T: Scalar, const N: usize>(
    spline: &Spline<'_, impl Fn(usize) -> Option<[f64; N]>>,
    u: f64,
) -> Result<[T; N], EvalError> {
    let d = &mut rows_of::<T, N>();
    blend(spline, u, Side::After, spline.degree, d)?;
    match usize::try_from(spline.degree).ok().and_then(|p| d.get(p)) {
        Some(row) => Ok(*row),
        None => Err(EvalError::InvalidCurve),
    }
}

/// De Boor's blends of `spline` at `u` clamped to the domain, to the level `levels`, kept in
/// `d`, on the span `side` takes: the span's place and the clamped `u`.
fn blend<T: Scalar, const N: usize>(
    spline: &Spline<'_, impl Fn(usize) -> Option<[f64; N]>>,
    u: f64,
    side: Side,
    levels: u32,
    d: &mut Rows<T, N>,
) -> Result<(usize, f64), EvalError> {
    // An error is made only where there is one: `ok_or` would make it, and drop it, at
    // every point.
    match blended(spline, u, side, levels, d, T::from_f64) {
        Some(found) => Ok(found),
        None => Err(EvalError::InvalidCurve),
    }
}

/// [`blended`] at a parameter `u` carrying its tangent, `uv` its value (ADR-0055): the
/// span found by the value, each level's fraction taken in `T`, so that the row blended
/// carries the derivative through `u`. Clamped to the domain, a parameter past it carries
/// none.
fn blended_at<T: Scalar, const N: usize>(
    spline: &Spline<'_, impl Fn(usize) -> Option<[f64; N]>>,
    u: T,
    uv: f64,
    side: Side,
    levels: u32,
    d: &mut Rows<T, N>,
) -> Option<(usize, T)> {
    let knot = |i: usize| spline.knots.get(i).copied();
    let p = usize::try_from(spline.degree).ok()?;
    let n = spline.count.checked_sub(1)?;
    let (lo, hi) = (knot(p)?, knot(n + 1)?.max(knot(p)?));
    let clamped = uv.clamp(lo, hi);
    let u = if (lo..=hi).contains(&uv) { u } else { T::from_f64(clamped) };
    let mut scratch = rows_of::<f64, N>();
    let (k, _) = blended(spline, clamped, side, 0, &mut scratch, |v| v)?;
    let levels = usize::try_from(levels).ok()?.min(p);
    for j in 0..=p {
        let r = (spline.row)(j + k - p)?;
        *d.get_mut(j)? = r.map(T::from_f64);
    }
    for r in 1..=levels {
        for j in (r..=p).rev() {
            let (lo, hi) = (knot(j + k - p)?, knot(j + 1 + k - r)?);
            let alpha = (u - T::from_f64(lo)) / T::from_f64(hi - lo);
            let one_less = T::from_f64(1.0) - alpha;
            let a = *d.get(j - 1)?;
            let b = *d.get(j)?;
            *d.get_mut(j)? = core::array::from_fn(|c| one_less * a[c] + alpha * b[c]);
        }
    }
    Some((k, u))
}

/// de Boor's row of `spline` at `u` carrying its tangent, `uv` its value (ADR-0055).
pub(crate) fn de_boor_at<T: Scalar, const N: usize>(
    spline: &Spline<'_, impl Fn(usize) -> Option<[f64; N]>>,
    u: T,
    uv: f64,
) -> Result<[T; N], EvalError> {
    let d = &mut rows_of::<T, N>();
    blended_at(spline, u, uv, Side::After, spline.degree, d).ok_or(EvalError::InvalidCurve)?;
    match usize::try_from(spline.degree).ok().and_then(|p| d.get(p)) {
        Some(row) => Ok(*row),
        None => Err(EvalError::InvalidCurve),
    }
}

/// A 3D curve's point at `u` carrying its tangent, `uv` its value (ADR-0055).
pub(crate) fn point_3d_at<T: Scalar>(curve: &Curve3d, u: T, uv: f64) -> Result<[T; 3], EvalError> {
    let [x, y, z, w]: [T; 4] = de_boor_at(&rows_3d(curve), u, uv)?;
    Ok([x / w, y / w, z / w])
}

/// A 3D curve's derivative by its parameter at `u` carrying its tangent, `uv` its value,
/// one-sided as [`tangent_3d`] is: its own derivative by `u` is the curve's second
/// (ADR-0055).
pub(crate) fn tangent_3d_at<T: Scalar>(
    curve: &Curve3d,
    u: T,
    uv: f64,
    side: Side,
) -> Result<[T; 3], EvalError> {
    let spline = rows_3d(curve);
    let d = &mut rows_of::<T, 4>();
    let (k, u) = blended_at(&spline, u, uv, side, spline.degree.saturating_sub(1), d)
        .ok_or(EvalError::InvalidCurve)?;
    let knot = |i: usize| curve.knots().get(i).copied().ok_or(EvalError::InvalidCurve);
    let p = usize::try_from(curve.degree()).map_err(|_| EvalError::InvalidCurve)?;
    let (lo, hi) = (knot(k)?, knot(k + 1)?);
    let (a, b) =
        (*d.get(p - 1).ok_or(EvalError::InvalidCurve)?, *d.get(p).ok_or(EvalError::InvalidCurve)?);
    let alpha = (u - T::from_f64(lo)) / T::from_f64(hi - lo);
    let [x, y, z, w] = [0, 1, 2, 3].map(|c| (T::from_f64(1.0) - alpha) * a[c] + alpha * b[c]);
    let scale = T::from_f64(f64::from(curve.degree()) / (hi - lo));
    let [dx, dy, dz, dw] = [0, 1, 2, 3].map(|c| scale * (b[c] - a[c]));
    Ok([(dx - dw * (x / w)) / w, (dy - dw * (y / w)) / w, (dz - dw * (z / w)) / w])
}

/// A plane curve's derivative by its parameter at `u` carrying its tangent, one-sided, as
/// [`tangent_3d_at`] (ADR-0055).
pub(crate) fn tangent_at<T: Scalar>(
    curve: &Curve,
    u: T,
    uv: f64,
    side: Side,
) -> Result<[T; 2], EvalError> {
    let spline = curve.rows();
    let d = &mut rows_of::<T, 3>();
    let (k, u) = blended_at(&spline, u, uv, side, spline.degree.saturating_sub(1), d)
        .ok_or(EvalError::InvalidCurve)?;
    let knot = |i: usize| curve.knots().get(i).copied().ok_or(EvalError::InvalidCurve);
    let p = usize::try_from(curve.degree()).map_err(|_| EvalError::InvalidCurve)?;
    let (lo, hi) = (knot(k)?, knot(k + 1)?);
    let (a, b) =
        (*d.get(p - 1).ok_or(EvalError::InvalidCurve)?, *d.get(p).ok_or(EvalError::InvalidCurve)?);
    let alpha = (u - T::from_f64(lo)) / T::from_f64(hi - lo);
    let [x, y, w] = [0, 1, 2].map(|c| (T::from_f64(1.0) - alpha) * a[c] + alpha * b[c]);
    let scale = T::from_f64(f64::from(curve.degree()) / (hi - lo));
    let [dx, dy, dw] = [0, 1, 2].map(|c| scale * (b[c] - a[c]));
    Ok([(dx - dw * (x / w)) / w, (dy - dw * (y / w)) / w])
}

/// The outward normal at the point of `curve` nearest `q` and its parameter: `normal` at `u`,
/// as a search found them on the span between `knots`, taken on by one Newton step on
/// `g(u) = (C(u) − q)·C′(u) = 0`, `g′` taken in `Sens` (ADR-0055); as they were where the step
/// leaves the span or turns the normal more than a little.
pub(crate) fn polished(
    curve: &Curve,
    q: [f64; 2],
    (u, knots): (f64, [f64; 2]),
    normal: [f64; 2],
) -> Result<([f64; 2], f64), EvalError> {
    let [first, last] = knots;
    let side = |u: f64| if u >= last { Side::Before } else { Side::After };
    let seed = Sens { v: u, d: 1.0 };
    let [x, y, w]: [Sens; 3] = de_boor_at(&curve.rows(), seed, u)?;
    let [tx, ty] = tangent_at(curve, seed, u, side(u))?;
    let g = (x / w - Sens { v: q[0], d: 0.0 }) * tx + (y / w - Sens { v: q[1], d: 0.0 }) * ty;
    let on = u - g.v / g.d;
    if !(on.is_finite() && first <= on && on <= last) {
        return Ok((normal, u));
    }
    let [ax, ay]: [f64; 2] = tangent(curve, on, side(on))?;
    let length = ax.hypot(ay);
    if length <= 0.0 {
        return Ok((normal, u));
    }
    let n = [ay / length, -ax / length];
    let along = n[0] * normal[0] + n[1] * normal[1];
    let n = if along < 0.0 { [-n[0], -n[1]] } else { n };
    Ok(if along.abs() >= 0.99 { (n, on) } else { (normal, u) })
}

/// A plane curve's homogeneous point `(w·x, w·y, w)` at `u` (ADR-0055).
pub(crate) fn homogeneous(curve: &Curve, u: f64) -> Result<[f64; 3], EvalError> {
    de_boor(&curve.rows(), u)
}

/// How the nearest point is searched for along a path on a map and a ruled surface, whose
/// distance's slope is no polynomial: one lying between the samples is missed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Search {
    /// Samples a knot span, evenly, its ends included.
    pub samples_per_span: u32,
    /// The most steps of the golden-section search.
    pub max_steps: u32,
    /// The bracket's width at which the search stops, in the parameter, or two ulps of the
    /// parameter where those are wider (ADR-0012, amended 2026-11-22).
    pub tolerance: f64,
}

impl Search {
    /// 16 samples a span, at most 200 steps, a bracket of 10⁻¹⁰ of the parameter: near a
    /// minimum the distance's error is of the second order in it, far below an f32's.
    pub const DEFAULT: Self = Self { samples_per_span: 16, max_steps: 200, tolerance: 1e-10 };
}

/// The point of a curve nearest a given point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nearest {
    /// Its parameter.
    pub u: f64,
    /// The point.
    pub point: [f64; 2],
    /// Its distance from the given point.
    pub distance: f64,
}

/// The point of `curve` nearest `p`, none missed: on each knot span the sign of the distance's
/// slope is a polynomial's, whose coefficients bound the number of its zeros (ADR-0012).
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] as [`point`].
pub fn nearest(curve: &Curve, p: [f64; 2]) -> Result<Nearest, EvalError> {
    let squared = |u: f64| -> Result<f64, EvalError> {
        let [x, y]: [f64; 2] = point(curve, u)?;
        Ok((x - p[0]).powi(2) + (y - p[1]).powi(2))
    };
    let (at, best) = Pieces::of(curve).ok_or(EvalError::InvalidCurve)?.nearest(p, squared)?;
    Ok(Nearest { u: at, point: point(curve, at)?, distance: best.sqrt() })
}

/// The point of a 3D curve nearest a given point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nearest3d {
    /// Its parameter.
    pub u: f64,
    /// The point.
    pub point: [f64; 3],
    /// Its distance from the given point.
    pub distance: f64,
}

/// The point of a 3D `curve` nearest `p`, as [`nearest`] finds it.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] as [`point_3d`].
pub fn nearest_3d(curve: &Curve3d, p: [f64; 3]) -> Result<Nearest3d, EvalError> {
    let squared = |u: f64| -> Result<f64, EvalError> {
        let [x, y, z]: [f64; 3] = point_3d(curve, u)?;
        Ok((x - p[0]).powi(2) + (y - p[1]).powi(2) + (z - p[2]).powi(2))
    };
    let (at, best) = Pieces::of_3d(curve).ok_or(EvalError::InvalidCurve)?.nearest(p, squared)?;
    Ok(Nearest3d { u: at, point: point_3d(curve, at)?, distance: best.sqrt() })
}

/// The least value of `f` over the parameter that `breaks`, in order, divide into spans, and
/// where it is: the spans sampled evenly, each minimum the samples show bracketed and
/// narrowed by golden-section search ([`Search`]).
///
/// # Errors
///
/// Those of `f`; [`EvalError::NotConverged`] if a bracket is still wider than the search's
/// tolerance, or two ulps of the parameter, after its steps.
pub(crate) fn minimum(
    breaks: &[f64],
    search: &Search,
    f: &impl Fn(f64) -> Result<f64, EvalError>,
) -> Result<(f64, f64), EvalError> {
    minimum_by_slope(breaks, search, f, None)
}

/// [`minimum`], each golden-section search's result narrowed further where `slope`, the
/// derivative of `f`, changes sign about it ([`refined`]): near a minimum `f` is flat, so
/// comparing its values places the minimum only within about the square root of a float's
/// precision, where the slope still changes sign (ADR-0020, amended 2026-11-22).
///
/// # Errors
///
/// Those of [`minimum`] and `slope`.
pub(crate) fn minimum_by_slope(
    breaks: &[f64],
    search: &Search,
    f: &impl Fn(f64) -> Result<f64, EvalError>,
    slope: Option<&dyn Fn(f64) -> Result<f64, EvalError>>,
) -> Result<(f64, f64), EvalError> {
    let (samples, spans) = samples(breaks, search, f)?;
    let (mut best, mut at) = (f64::INFINITY, 0.0);
    for (lo, hi) in brackets(&samples, &spans) {
        let mut v = golden(f, lo, hi, search)?;
        let mut e = f(v)?;
        if let Some(slope) = slope {
            let narrowed = refined(v, (lo, hi), slope)?;
            let at_narrowed = f(narrowed)?;
            // Kept only where it is no farther, but for the rounding of a squared distance
            // flat at its least: at a corner the slope need not vanish.
            if at_narrowed <= e + 1e3 * f64::EPSILON * e {
                (v, e) = (narrowed, at_narrowed);
            }
        }
        if e < best {
            (best, at) = (e, v);
        }
    }
    Ok((at, best))
}

/// `v`, the golden-section search's minimum on `[lo, hi]`, narrowed to where `slope`
/// changes sign within a ten-thousandth of the bracket's width of it, by the secant kept
/// within its bracket (the Illinois rule) until the bracket is two ulps wide; `v` itself
/// where the slope does not change sign there.
///
/// # Errors
///
/// Those of `slope`.
fn refined(
    v: f64,
    (lo, hi): (f64, f64),
    slope: &dyn Fn(f64) -> Result<f64, EvalError>,
) -> Result<f64, EvalError> {
    let reach = 1e-4 * (hi - lo);
    let (mut a, mut b) = ((v - reach).max(lo), (v + reach).min(hi));
    let (mut fa, mut fb) = (slope(a)?, slope(b)?);
    if !(fa < 0.0 && fb > 0.0) {
        return Ok(v);
    }
    let mut side = 0_i8;
    for _ in 0..60 {
        if b - a <= 2.0 * ulp(a.abs().max(b.abs())) {
            break;
        }
        let c = (a * fb - b * fa) / (fb - fa);
        let c = if c > a && c < b { c } else { 0.5 * (a + b) };
        let fc = slope(c)?;
        if fc == 0.0 {
            return Ok(c);
        }
        if fc < 0.0 {
            (a, fa) = (c, fc);
            if side == -1 {
                fb /= 2.0;
            }
            side = -1;
        } else {
            (b, fb) = (c, fc);
            if side == 1 {
                fa /= 2.0;
            }
            side = 1;
        }
    }
    Ok(0.5 * (a + b))
}

/// Samples, (parameter, squared distance) in the parameter's order, and each span's first
/// and last, by their places.
type Samples = (Vec<(f64, f64)>, Vec<(usize, usize)>);

/// The brackets that hold the minima the samples show: each sample no farther than its
/// neighbours, between them, across a span's end or a closed curve's seam alike; and each
/// span's end no farther than its neighbour within the span, between the two, since at a
/// corner a minimum inside one span can lie past samples that only fall.
fn brackets(samples: &[(f64, f64)], spans: &[(usize, usize)]) -> Vec<(f64, f64)> {
    // Each bracket once, in the order of its ends' bits, as a set of them would hold it.
    let mut out: Vec<(u64, u64)> = Vec::new();
    let mut add = |lo: f64, hi: f64| out.push((lo.to_bits(), hi.to_bits()));
    for (k, (u, d)) in samples.iter().enumerate() {
        let before = k.checked_sub(1).and_then(|i| samples.get(i)).copied();
        let after = samples.get(k + 1).copied();
        if [before, after].iter().all(|n| n.is_none_or(|(_, e)| *d <= e)) {
            add(before.map_or(*u, |(v, _)| v), after.map_or(*u, |(v, _)| v));
        }
    }
    for (first, last) in spans {
        let at = |i: usize| samples.get(i).copied();
        if let (Some((u0, d0)), Some((u1, d1))) = (at(*first), at(first + 1))
            && d0 <= d1
        {
            add(u0, u1);
        }
        if let (Some((u0, d0)), Some((u1, d1))) = (last.checked_sub(1).and_then(at), at(*last))
            && d1 <= d0
        {
            add(u0, u1);
        }
    }
    out.sort_unstable();
    out.dedup();
    out.into_iter().map(|(lo, hi)| (f64::from_bits(lo), f64::from_bits(hi))).collect()
}

/// The function's value at each span's evenly spaced samples, a span lying between two
/// breaks, its ends included, in the order of the parameter, a span's start shared with the
/// last span's end; and each span's first and last sample, by their places.
fn samples(
    breaks: &[f64],
    search: &Search,
    squared: &impl Fn(f64) -> Result<f64, EvalError>,
) -> Result<Samples, EvalError> {
    let per_span = search.samples_per_span.max(1);
    // Room for every sample and span, so that neither grows while the search samples.
    let spans_at_most = breaks.len().saturating_sub(1);
    let samples_at_most = spans_at_most
        .saturating_mul(usize::try_from(per_span).unwrap_or(usize::MAX))
        .saturating_add(1);
    let (mut out, mut spans) =
        (Vec::with_capacity(samples_at_most), Vec::with_capacity(spans_at_most));
    for pair in breaks.windows(2) {
        let [a, b] = [pair.first().copied().unwrap_or(0.0), pair.last().copied().unwrap_or(0.0)];
        if b <= a {
            continue;
        }
        let step = (b - a) / f64::from(per_span);
        let mut first = out.len();
        for k in 0..=per_span {
            let u = a + step * f64::from(k);
            // A span's start is the last span's end: sampled once.
            if out.last().is_some_and(|(last, _): &(f64, f64)| last.to_bits() == u.to_bits()) {
                first = out.len() - 1;
                continue;
            }
            out.push((u, squared(u)?));
        }
        spans.push((first, out.len() - 1));
    }
    Ok((out, spans))
}

/// The turn of the closed curve `curve`: +1 if anticlockwise, −1 if clockwise, by the sign of
/// the area its [`Curve::outline`] encloses. One crossing itself, which a graph refuses as a
/// profile, has none that means anything.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] as [`point`].
pub fn orientation(curve: &Curve) -> Result<f64, EvalError> {
    Ok(crate::sdf::turn(&curve.outline().ok_or(EvalError::InvalidCurve)?))
}

/// The curve node `id` of `graph`.
///
/// # Errors
///
/// [`EvalError::WrongKind`] if `id` is not a curve.
pub(crate) fn of(graph: &Graph, id: NodeId) -> Result<&Curve, EvalError> {
    let Node::Curve(curve) = graph.get(id)? else {
        return Err(EvalError::WrongKind { node: id, expected: Kind::Curve });
    };
    Ok(curve)
}

/// The signed distance from `p` to the region a closed curve bounds, negative inside, for a
/// curve of `turn` ([`orientation`]).
///
/// Its size is the distance to the nearest point. Its sign is the side of `p` against the
/// sum of the unit normals of the curve's one-sided tangents at that point, a pseudo-normal
/// that is right at a corner as on a smooth arc; the normal of a tangent is its right-hand
/// side, the outside of an anticlockwise curve.
///
/// # Errors
///
/// Those of [`nearest`].
pub fn signed_distance(curve: &Curve, p: [f64; 2], turn: f64) -> Result<f64, EvalError> {
    Spans::new(curve, turn, false)?.distance(p)
}

/// The search's tolerance at the parameter `u`: its own, or two ulps of `u` where those are
/// wider, so that a bracket an ulp wide stops the search however far from zero the knots lie
/// (ADR-0012, amended 2026-11-22).
pub(crate) fn tolerance_at(search: &Search, u: f64) -> f64 {
    search.tolerance.max(2.0 * ulp(u))
}

/// The spacing of `f64`s above `|u|`.
fn ulp(u: f64) -> f64 {
    let u = u.abs();
    f64::from_bits(u.to_bits().saturating_add(1)) - u
}

/// The minimum of `f` on `[lo, hi]` by golden-section search.
fn golden(
    f: &impl Fn(f64) -> Result<f64, EvalError>,
    lo: f64,
    hi: f64,
    search: &Search,
) -> Result<f64, EvalError> {
    let ratio = (5.0_f64.sqrt() - 1.0) / 2.0;
    let (mut a, mut b) = (lo, hi);
    let (mut c, mut d) = (b - ratio * (b - a), a + ratio * (b - a));
    let (mut fc, mut fd) = (f(c)?, f(d)?);
    for _ in 0..search.max_steps {
        if b - a <= tolerance_at(search, a.abs().max(b.abs())) {
            return Ok(0.5 * (a + b));
        }
        if fc <= fd {
            (b, d, fd) = (d, c, fc);
            c = b - ratio * (b - a);
            fc = f(c)?;
        } else {
            (a, c, fc) = (c, d, fd);
            d = a + ratio * (b - a);
            fd = f(d)?;
        }
    }
    if b - a <= tolerance_at(search, a.abs().max(b.abs())) {
        Ok(0.5 * (a + b))
    } else {
        Err(EvalError::NotConverged { steps: search.max_steps })
    }
}

#[cfg(test)]
mod tests {
    use stampo_param::Curve;

    use super::{Side, blend, point, rows_of};

    /// A point's distance from where it should be: the rounding of a few operations.
    const TOLERANCE: f64 = 1e-12;

    /// The span de Boor's blends take, found by walking every knot, as before the halving
    /// (ADR-0024, M3's review): the last span of positive length starting no later than
    /// `u` (`After`), or the first ending no earlier (`Before`).
    fn walked(knots: &[f64], p: usize, n: usize, u: f64, side: Side) -> usize {
        let mut k = p;
        for j in p..=n {
            if knots[j] < knots[j + 1] {
                match side {
                    Side::After if knots[j] <= u => k = j,
                    Side::Before if u <= knots[j + 1] => return j,
                    Side::After | Side::Before => {}
                }
            }
        }
        k
    }

    /// The halved span is the walked one, at every knot, between knots and past the ends,
    /// on either side, for curves of knots repeated inside, at its ends, and not at all: a
    /// span one off blends another span's points, a point elsewhere on the curve.
    #[test]
    fn a_span_found_by_halving_is_the_one_walked_to() -> Result<(), crate::EvalError> {
        let curves = [
            Curve::circle([0.0, 0.0], 1.0),
            Curve::polyline((0..40).map(|k| [f64::from(k), f64::from(k % 3)]).collect()),
            Curve::new(
                3,
                vec![0.0, 0.0, 0.0, 0.0, 0.5, 0.5, 0.5, 1.0, 2.0, 2.0, 2.0, 2.0],
                vec![[0.0, 0.0]; 8],
                vec![1.0; 8],
            ),
            // Knots repeated past the degree, as a reader lets through: the domain's last
            // span, its first and its whole of no length.
            Curve::new(1, vec![0.0, 0.0, 1.0, 2.0, 2.0, 2.0], vec![[0.0; 2]; 4], vec![1.0; 4]),
            Curve::new(1, vec![0.0, 0.0, 0.0, 1.0, 2.0, 2.0], vec![[0.0; 2]; 4], vec![1.0; 4]),
            Curve::new(1, vec![0.0, 1.0, 1.0, 2.0], vec![[0.0; 2]; 2], vec![1.0; 2]),
        ];
        let mut checked = 0;
        for curve in &curves {
            let knots = curve.knots();
            let p = usize::try_from(curve.degree()).unwrap_or(0);
            let n = curve.points().len() - 1;
            let mut us: Vec<f64> = knots.to_vec();
            us.extend(knots.windows(2).map(|w| 0.5 * (w[0] + w[1])));
            us.extend([knots[0] - 1.0, knots[knots.len() - 1] + 1.0]);
            for u in us {
                for side in [Side::After, Side::Before] {
                    let clamped = u.clamp(knots[p], knots[n + 1]);
                    let (k, _) = blend::<f64, 3>(&curve.rows(), u, side, 0, &mut rows_of())?;
                    assert_eq!(k, walked(knots, p, n, clamped, side), "u {u}, {side:?}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 200, "{checked} spans checked");
        Ok(())
    }

    #[test]
    fn a_circle_s_points_lie_on_it() -> Result<(), crate::EvalError> {
        let (centre, radius) = ([2.0, -1.0], 3.7);
        let circle = Curve::circle(centre, radius);
        for k in 0..=1000 {
            let [x, y]: [f64; 2] = point(&circle, f64::from(k) / 1000.0)?;
            let off = (x - centre[0]).hypot(y - centre[1]) - radius;
            assert!(off.abs() < TOLERANCE, "u = {k}/1000: {off}");
        }
        let ends: [[f64; 2]; 2] = [point(&circle, 0.0)?, point(&circle, 1.0)?];
        for [x, y] in ends {
            assert!((x - 5.7).abs() < TOLERANCE && (y + 1.0).abs() < TOLERANCE, "{x}, {y}");
        }
        let [x, y]: [f64; 2] = point(&circle, 0.25)?;
        assert!((x - 2.0).abs() < TOLERANCE && (y - 2.7).abs() < TOLERANCE, "a quarter: {x}, {y}");
        Ok(())
    }

    #[test]
    fn a_polyline_passes_through_its_points_and_straight_between() -> Result<(), crate::EvalError> {
        let corners = vec![[0.0, 0.0], [4.0, 0.0], [4.0, 3.0]];
        let line = Curve::polyline(corners.clone());
        for (k, corner) in corners.iter().enumerate() {
            let u = f64::from(u32::try_from(k).unwrap_or(0));
            let at: [f64; 2] = point(&line, u)?;
            assert!((at[0] - corner[0]).hypot(at[1] - corner[1]) < TOLERANCE, "{at:?}");
        }
        let half: [f64; 2] = point(&line, 1.5)?;
        assert!((half[0] - 4.0).hypot(half[1] - 1.5) < TOLERANCE, "{half:?}");
        Ok(())
    }

    #[test]
    fn a_curve_whose_parts_do_not_fit_is_refused() {
        let unfit = Curve::new(2, vec![0.0, 1.0], vec![[0.0, 0.0]], vec![1.0]);
        assert_eq!(point::<f64>(&unfit, 0.5), Err(crate::EvalError::InvalidCurve));
    }
}
