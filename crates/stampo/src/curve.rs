//! Points of a plane NURBS curve and its derivative (ARCHITECTURE.md §4.1), generic over
//! the scalar (§4.5), and the point of a curve nearest a given one (§5.1).
//!
//! De Boor's algorithm on homogeneous points, (w·x, w·y, w): on the span holding the
//! parameter, the degree's affine blends of the control points it reaches, then the
//! division by the weight. Iterative, with no recursion (CODING.md Rule 15).
//!
//! The nearest point: each span sampled evenly, the best sample bracketed by its
//! neighbours, the bracket narrowed by golden-section search on the squared distance, in
//! at most the search's steps (CODING.md Rule 16). No derivative is needed.

use stampo_param::{Curve, Curve3d, Graph, Kind, MAX_DEGREE, Node, NodeId, crosses};

use crate::error::EvalError;
use crate::scalar::Scalar;

/// The point of `curve` at parameter `u`, clamped to its first and last knot.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] if the curve's degree, knots, points and weights do not fit
/// together, as one a graph has checked always does.
pub fn point<T: Scalar>(curve: &Curve, u: f64) -> Result<[T; 2], EvalError> {
    let [x, y, w]: [T; 3] = de_boor(&rows(curve), u)?;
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

/// The most rows de Boor's algorithm blends, a checked curve's or law's order at most: its
/// rows are held on the stack, so that a point allocates nothing.
const MOST_ROWS: usize = MAX_DEGREE as usize + 1;

/// De Boor's rows, each homogeneous: room for [`MOST_ROWS`], the degree's order used.
type Rows<T, const N: usize> = [[T; N]; MOST_ROWS];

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
    let [dx, dy, dw, x, y, w]: [T; 6] = tangent_raw(&rows(curve), u, side)?;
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

/// Which side of a parameter a one-sided derivative is taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// From the span that ends at or after the parameter, coming to it.
    Before,
    /// From the span that starts at or before the parameter, leaving it.
    After,
}

/// A spline as de Boor's algorithm takes it: its degree, its knots, and its `count`
/// homogeneous control rows, as `row` gives them. A curve's rows are (w·x, w·y, w); a
/// law's, (w·v, 0, w).
pub(crate) struct Spline<'a, R> {
    pub(crate) degree: u32,
    pub(crate) knots: &'a [f64],
    pub(crate) count: usize,
    pub(crate) row: R,
}

/// A curve's homogeneous rows.
fn rows(curve: &Curve) -> Spline<'_, impl Fn(usize) -> Option<[f64; 3]> + '_> {
    let row = |at: usize| {
        let [x, y] = *curve.points().get(at)?;
        let w = *curve.weights().get(at)?;
        Some([w * x, w * y, w])
    };
    Spline { degree: curve.degree(), knots: curve.knots(), count: curve.points().len(), row }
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
    match blended(spline, u, side, levels, d) {
        Some(found) => Ok(found),
        None => Err(EvalError::InvalidCurve),
    }
}

/// [`blend`], none where the spline's parts do not fit together: an index out of range is
/// found by `?` on an `Option`, so that no error is made, and dropped, at each read.
fn blended<T: Scalar, const N: usize>(
    spline: &Spline<'_, impl Fn(usize) -> Option<[f64; N]>>,
    u: f64,
    side: Side,
    levels: u32,
    d: &mut Rows<T, N>,
) -> Option<(usize, f64)> {
    let knot = |i: usize| spline.knots.get(i).copied();
    let p = usize::try_from(spline.degree).ok()?;
    let levels = usize::try_from(levels).ok()?.min(p);
    let n = spline.count.checked_sub(1)?;
    if n < p {
        return None;
    }
    let u = u.clamp(knot(p)?, knot(n + 1)?.max(knot(p)?));
    // After: the last span k in p..=n, knots[k] < knots[k + 1], with knots[k] ≤ u. Before:
    // the first with u ≤ knots[k + 1]. Found by halving the knots, which never decrease,
    // never by walking them, a law having up to 100 000 (ADR-0043): the last knot no greater
    // than u begins it, or at the domain's end the last below the end; the first no less
    // ends it, or at the domain's start the first above the start.
    let ends = spline.knots.get(p..=n + 1)?;
    let (start, end) = (knot(p)?, knot(n + 1)?);
    let at = match side {
        Side::After if u < end => ends.partition_point(|k| *k <= u).checked_sub(1),
        Side::After => ends.partition_point(|k| *k < end).checked_sub(1),
        Side::Before if u > start => ends.partition_point(|k| *k < u).checked_sub(1),
        Side::Before => ends.partition_point(|k| *k <= start).checked_sub(1),
    };
    // A domain of no length has no such span, and takes its first.
    let k = p + at.filter(|j| *j <= n - p).unwrap_or(0);
    for j in 0..=p {
        let r = (spline.row)(j + k - p)?;
        *d.get_mut(j)? = r.map(T::from_f64);
    }
    for r in 1..=levels {
        for j in (r..=p).rev() {
            let (lo, hi) = (knot(j + k - p)?, knot(j + 1 + k - r)?);
            let alpha = T::from_f64((u - lo) / (hi - lo));
            let one_less = T::from_f64(1.0) - alpha;
            let a = *d.get(j - 1)?;
            let b = *d.get(j)?;
            *d.get_mut(j)? = core::array::from_fn(|c| one_less * a[c] + alpha * b[c]);
        }
    }
    Some((k, u))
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
    let (k, _) = blended(spline, clamped, side, 0, &mut scratch)?;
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
fn tangent_at<T: Scalar>(curve: &Curve, u: T, uv: f64, side: Side) -> Result<[T; 2], EvalError> {
    let spline = rows(curve);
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

/// The outward normal at `foot`, a closed curve's point nearest `q`, polished by one Newton
/// step on `g(u) = (C(u) − q)·C′(u) = 0`, `g′` taken in `Sens` (ADR-0055); the foot's own
/// normal and parameter where the step leaves the domain or turns the normal more than a
/// little (a corner).
pub(crate) fn polished_normal(
    curve: &Curve,
    q: [f64; 2],
    foot: &Foot,
) -> Result<([f64; 2], f64), EvalError> {
    let own = (foot.normal, foot.u);
    let u = crate::scalar::Sens { v: foot.u, d: 1.0 };
    let [x, y, w]: [crate::scalar::Sens; 3] = de_boor_at(&rows(curve), u, foot.u)?;
    let [tx, ty] = tangent_at(curve, u, foot.u, Side::After)?;
    let (cx, cy) = (x / w, y / w);
    let g = (cx - crate::scalar::Sens { v: q[0], d: 0.0 }) * tx
        + (cy - crate::scalar::Sens { v: q[1], d: 0.0 }) * ty;
    let knots = curve.knots();
    let (first, last) =
        (knots.first().copied().unwrap_or(0.0), knots.last().copied().unwrap_or(0.0));
    let u1 = foot.u - g.v / g.d;
    if !(u1.is_finite() && first <= u1 && u1 <= last) {
        return Ok(own);
    }
    let [ax, ay]: [f64; 2] = tangent(curve, u1, Side::After)?;
    let length = ax.hypot(ay);
    if length <= 0.0 {
        return Ok(own);
    }
    let n = [ay / length, -ax / length];
    let along = n[0] * foot.normal[0] + n[1] * foot.normal[1];
    let n = if along < 0.0 { [-n[0], -n[1]] } else { n };
    Ok(if along.abs() >= 0.99 { (n, u1) } else { own })
}

/// A plane curve's homogeneous point `(w·x, w·y, w)` at `u` (ADR-0055).
pub(crate) fn homogeneous(curve: &Curve, u: f64) -> Result<[f64; 3], EvalError> {
    de_boor(&rows(curve), u)
}

/// How the nearest point is searched for.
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

/// The point of `curve` nearest `p`, by `search`.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] as [`point`]; [`EvalError::NotConverged`] if the bracket
/// is still wider than the search's tolerance, or two ulps of the parameter, after its steps.
pub fn nearest(curve: &Curve, p: [f64; 2], search: &Search) -> Result<Nearest, EvalError> {
    let squared = |u: f64| -> Result<f64, EvalError> {
        let [x, y]: [f64; 2] = point(curve, u)?;
        Ok((x - p[0]).powi(2) + (y - p[1]).powi(2))
    };
    let (at, best) = minimum(curve.knots(), search, &squared)?;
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

/// The point of a 3D `curve` nearest `p`, by `search`.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] as [`point_3d`]; [`EvalError::NotConverged`] if the bracket
/// is still wider than the search's tolerance, or two ulps of the parameter, after its steps.
pub fn nearest_3d(curve: &Curve3d, p: [f64; 3], search: &Search) -> Result<Nearest3d, EvalError> {
    let squared = |u: f64| -> Result<f64, EvalError> {
        let [x, y, z]: [f64; 3] = point_3d(curve, u)?;
        Ok((x - p[0]).powi(2) + (y - p[1]).powi(2) + (z - p[2]).powi(2))
    };
    let (at, best) = minimum(curve.knots(), search, &squared)?;
    Ok(Nearest3d { u: at, point: point_3d(curve, at)?, distance: best.sqrt() })
}

/// The least value of `f` over the parameter that `breaks`, in order, divide into spans, and
/// where it is: the spans sampled evenly, each minimum the samples show bracketed and
/// narrowed by golden-section search ([`Search`]).
///
/// # Errors
///
/// Those of `f`; [`EvalError::NotConverged`] as [`nearest`].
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
/// Those of `f` and `slope`; [`EvalError::NotConverged`] as [`nearest`].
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

/// The turn of the closed curve `curve`, of the node `node`: +1 if anticlockwise, −1 if
/// clockwise, by the sign of the area its samples enclose.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] as [`point`], and [`EvalError::Crossing`] if the polygon
/// through its samples, a repeated point taken once, crosses itself.
pub fn orientation(node: NodeId, curve: &Curve) -> Result<f64, EvalError> {
    let mut points = Vec::new();
    for (u, _) in samples(curve.knots(), &Search::DEFAULT, &|_| Ok(0.0))?.0 {
        points.push(point::<f64>(curve, u)?);
    }
    let mut polygon = points.clone();
    polygon.dedup();
    if polygon.len() > 1 && polygon.first() == polygon.last() {
        polygon.pop();
    }
    if crosses(&polygon) {
        return Err(EvalError::Crossing { node });
    }
    Ok(crate::sdf::turn(&points))
}

/// The curve node `id` of `graph`, a profile's operand, and its turn ([`orientation`]).
///
/// # Errors
///
/// [`EvalError::WrongKind`] if `id` is no curve; those of [`orientation`].
pub(crate) fn profile_curve(graph: &Graph, id: NodeId) -> Result<(&Curve, f64), EvalError> {
    let Node::Curve(curve) = graph.get(id)? else {
        return Err(EvalError::WrongKind { node: id, expected: Kind::Curve });
    };
    Ok((curve, orientation(id, curve)?))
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
pub fn signed_distance(
    curve: &Curve,
    p: [f64; 2],
    turn: f64,
    search: &Search,
) -> Result<f64, EvalError> {
    Ok(outward(curve, p, turn, search)?.distance)
}

/// A closed curve's point nearest a given one, as [`signed_distance`] finds it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Foot {
    /// The signed distance, negative inside.
    pub(crate) distance: f64,
    /// The outward unit normal there: the pseudo-normal made a unit, so at a corner the sum
    /// of its two sides' normals (ADR-0020).
    pub(crate) normal: [f64; 2],
    /// The knot span of positive length holding it, from 0 in the knots' order ([`span`]).
    pub(crate) span: usize,
    /// Its parameter on the curve.
    pub(crate) u: f64,
}

/// The point of a closed curve of `turn` nearest `p`: its signed distance, as
/// [`signed_distance`] gives it, its outward normal and its span.
///
/// # Errors
///
/// Those of [`nearest`].
pub(crate) fn outward(
    curve: &Curve,
    p: [f64; 2],
    turn: f64,
    search: &Search,
) -> Result<Foot, EvalError> {
    let near = nearest(curve, p, search)?;
    let knots = curve.knots();
    let (first, last) =
        (knots.first().copied().unwrap_or(0.0), knots.last().copied().unwrap_or(0.0));
    // At a corner the nearest point is the knot, which the search finds only within its
    // tolerance, on either side: a knot that close, and no farther from `p`, is taken, so
    // that the two tangents are the corner's two.
    let mut u = near.u;
    for k in knots.iter().copied().filter(|k| (k - near.u).abs() <= search.tolerance) {
        let [x, y]: [f64; 2] = point(curve, k)?;
        if (x - p[0]).hypot(y - p[1]) <= near.distance {
            u = k;
        }
    }
    // A closed curve's parameter wraps at its seam: coming to its first point is coming to
    // its last, leaving its last is leaving its first.
    let before = if u <= first { last } else { u };
    let after = if u >= last { first } else { u };
    let [cx, cy]: [f64; 2] = point(curve, u)?;
    let normal = |[tx, ty]: [f64; 2]| {
        let length = tx.hypot(ty);
        if length > 0.0 { [ty / length, -tx / length] } else { [0.0, 0.0] }
    };
    let n_in = normal(tangent(curve, before, Side::Before)?);
    let n_out = normal(tangent(curve, after, Side::After)?);
    let (sx, sy) = (n_in[0] + n_out[0], n_in[1] + n_out[1]);
    let side = sx * (p[0] - cx) + sy * (p[1] - cy);
    let distance = match near.distance {
        d if d <= 0.0 => 0.0,
        d if turn * side > 0.0 => d,
        d => -d,
    };
    let length = sx.hypot(sy);
    let normal = if length > 0.0 {
        [turn * sx / length, turn * sy / length]
    } else {
        [turn * n_out[0], turn * n_out[1]]
    };
    Ok(Foot { distance, normal, span: span(knots, u), u })
}

/// The point of a closed curve of `turn` nearest `p` among its spans off the axis of a turn,
/// `on_axis` saying of each span of positive length whether it lies on the axis, sweeping
/// nothing (ADR-0012, amended 2026-11-09): [`outward`]'s for a curve with no span on the
/// axis; else the nearest point of the spans off it, its sign the whole curve's, its normal
/// its own span's, from the side off the axis at a pole, where [`outward`]'s pseudo-normal
/// would take the run along the axis for a side. A point on the axis that the whole curve
/// passes through lies on the run, inside, where [`outward`] gives a distance of zero no
/// sign (ADR-0012, amended 2026-11-12).
///
/// # Errors
///
/// Those of [`outward`].
pub(crate) fn outward_off_axis(
    curve: &Curve,
    p: [f64; 2],
    turn: f64,
    search: &Search,
    on_axis: &[bool],
) -> Result<Foot, EvalError> {
    let whole = outward(curve, p, turn, search)?;
    if !on_axis.contains(&true) {
        return Ok(whole);
    }
    let knots = curve.knots();
    let positive: Vec<(f64, f64)> = knots
        .windows(2)
        .filter_map(|w| Some((*w.first()?, *w.last()?)))
        .filter(|(a, b)| a < b)
        .collect();
    // Within a span on the axis, or at a knot between two, the seam at its first knot: a pole,
    // where a span on the axis meets one off it, is a point of the spans off it. The search
    // landed on a knot where an ulp of the parameter neared its tolerance (ADR-0012, amended
    // 2026-11-12); since the tolerance takes two ulps where wider, no shift of the knots
    // measured lands it on one (amended 2026-11-22). It never lands on the last from within a
    // span on the axis, whose inside is infinite and narrows toward its start.
    // Found by halving, not by walking the spans: the search calls it at every sample.
    let count = positive.len();
    let axis = |k: usize| on_axis.get(k) == Some(&true);
    let on = |u: f64| {
        let k = positive.partition_point(|(_, b)| *b <= u);
        positive.get(k).is_some_and(|(a, _)| {
            if *a < u { axis(k) } else { axis(k) && axis((k + count - 1) % count.max(1)) }
        })
    };
    let squared = |u: f64| -> Result<f64, EvalError> {
        if on(u) {
            return Ok(f64::INFINITY);
        }
        let [x, y]: [f64; 2] = point(curve, u)?;
        Ok((x - p[0]).powi(2) + (y - p[1]).powi(2))
    };
    let (u, best) = minimum(knots, search, &squared)?;
    let before = |k: usize| (k + count - 1) % count.max(1);
    let (last, mut k) = (knots.last().copied().unwrap_or(u), span(knots, u));
    // A pole is where a span on the axis meets one off it: the tangent there is the span
    // off it's, coming to the pole or leaving it; coming to the first knot is coming to the
    // last, a closed curve's seam.
    let (at, side) = if on_axis.get(k) == Some(&true) {
        let came = if k == 0 { last } else { u };
        k = before(k);
        (came, Side::Before)
    } else {
        (u, Side::After)
    };
    let [tx, ty]: [f64; 2] = tangent(curve, at, side)?;
    let length = tx.hypot(ty);
    let normal =
        if length > 0.0 { [turn * ty / length, -turn * tx / length] } else { whole.normal };
    let size = best.sqrt();
    // ρ is never below zero: at most zero is on the axis.
    let on_the_run = whole.distance <= 0.0 && p[0] <= 0.0;
    let distance = if whole.distance < 0.0 || on_the_run { -size } else { size };
    Ok(Foot { distance, normal, span: k, u })
}

/// The number of the knot span of positive length holding `u`, from 0 in the knots' order:
/// at a knot, the span starting there; at the last knot, a closed curve's seam, the first.
pub(crate) fn span(knots: &[f64], u: f64) -> usize {
    let mut k = 0;
    for pair in knots.windows(2) {
        let [a, b] = [pair.first().copied().unwrap_or(0.0), pair.last().copied().unwrap_or(0.0)];
        if b <= a {
            continue;
        }
        if u < b {
            return k;
        }
        k += 1;
    }
    0
}

/// How many knot spans of positive length `curve` has.
pub(crate) fn spans(curve: &Curve) -> usize {
    curve.knots().windows(2).filter(|pair| pair.first() < pair.last()).count()
}

/// The search's tolerance at the parameter `u`: its own, or two ulps of `u` where those are
/// wider, so that a bracket an ulp wide stops the search however far from zero the knots lie
/// (ADR-0012, amended 2026-11-22).
fn tolerance_at(search: &Search, u: f64) -> f64 {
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

    use super::{Side, blend, point, rows, rows_of};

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
                    let (k, _) = blend::<f64, 3>(&rows(curve), u, side, 0, &mut rows_of())?;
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
