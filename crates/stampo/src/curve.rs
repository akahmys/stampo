//! Points of a plane NURBS curve and its derivative (ARCHITECTURE.md §4.1), generic over
//! the scalar (§4.5), and the point of a curve nearest a given one (§5.1).
//!
//! De Boor's algorithm on homogeneous points, (w·x, w·y, w), as `stampo-param`'s `bspline`
//! blends them, then the division by the weight.
//!
//! The nearest point is `piece.rs`'s; that of what is no polynomial's quotient, a path on a map
//! or a ruled surface, `along.rs`'s.

pub use stampo_param::internal::Side;
use stampo_param::internal::{MOST_ROWS, Rows, bezier, blended};
use stampo_param::{Curve, Curve3d, Graph, Kind, Node, NodeId};

use crate::error::EvalError;
use crate::piece::{FARTHEST, Pieces};
use crate::region::{Region, Spans};
use crate::scalar::{Scalar, Sens};

pub(crate) use stampo_param::internal::Spline;

/// The roundings of a curve's points within which two of a span's Bézier points are one.
const ROUNDINGS: f64 = 64.0;

/// The point of `curve` at parameter `u`, clamped to its first and last knot.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] if the curve's degree, knots, points and weights do not fit
/// together, as one a graph has checked always does.
pub fn point(curve: &Curve, u: f64) -> Result<[f64; 2], EvalError> {
    let [x, y, w]: [f64; 3] = de_boor(&curve.rows(), u)?;
    Ok([x / w, y / w])
}

/// The point of a 3D `curve` at parameter `u`, clamped to its first and last knot.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] if the curve's degree, knots, points and weights do not fit
/// together, as one a graph has checked always does.
pub fn point_3d(curve: &Curve3d, u: f64) -> Result<[f64; 3], EvalError> {
    let [x, y, z, w]: [f64; 4] = de_boor(&rows_3d(curve), u)?;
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
pub fn tangent(curve: &Curve, u: f64, side: Side) -> Result<[f64; 2], EvalError> {
    derivative(&curve.rows(), u, side)
}

/// The derivative of a 3D `curve` by its parameter at `u`, clamped to its first and last
/// knot, one-sided as [`tangent`] is.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] as [`point_3d`].
pub fn tangent_3d(curve: &Curve3d, u: f64, side: Side) -> Result<[f64; 3], EvalError> {
    derivative(&rows_3d(curve), u, side)
}

/// The derivative by its parameter of the curve whose homogeneous rows are `spline`'s, as
/// [`tangent`] gives a plane one's.
fn derivative<T: Scalar, const N: usize, const D: usize>(
    spline: &Spline<'_, impl Fn(usize) -> Option<[f64; N]>>,
    u: f64,
    side: Side,
) -> Result<[T; D], EvalError> {
    let d = &mut rows_of::<T, N>();
    let (k, u) = blend(spline, u, side, spline.degree.saturating_sub(1), d)?;
    last_level(spline, (k, d), |lo, hi| T::from_f64((u - lo) / (hi - lo)))
}

/// The speed under which a curve whose coordinates are at most `far` stands still over a span
/// `width` long, its points over it one but for their rounding.
pub(crate) fn standing(far: &[f64], width: f64) -> f64 {
    ROUNDINGS * f64::EPSILON * far.iter().fold(0.0_f64, |m, c| m.max(c.abs())) / width
}

/// The way of `curve` at its knot `u`, one-sided, of no set length: its derivative, or where that
/// is zero, its control points repeated there, the way to the first of the span's Bézier points
/// apart from the one at `u`, which is its derivative's limit. Zero for a span that is a point.
pub(crate) fn way(curve: &Curve, u: f64, side: Side) -> Result<[f64; 2], EvalError> {
    way_of(&curve.rows(), u, side, tangent(curve, u, side)?)
}

/// [`way`] of a curve in space.
pub(crate) fn way_3d(curve: &Curve3d, u: f64, side: Side) -> Result<[f64; 3], EvalError> {
    way_of(&rows_3d(curve), u, side, tangent_3d(curve, u, side)?)
}

fn way_of<const N: usize, const D: usize>(
    spline: &Spline<'_, impl Fn(usize) -> Option<[f64; N]>>,
    u: f64,
    side: Side,
    rate: [f64; D],
) -> Result<[f64; D], EvalError> {
    let d = &mut rows_of::<f64, N>();
    let (k, u) = blend(spline, u, side, 0, d)?;
    let knot = |i: usize| spline.knots.get(i).copied().ok_or(EvalError::InvalidCurve);
    let ends = [knot(k)?, knot(k + 1)?];
    let long = |v: &[f64; D]| v.iter().fold(0.0_f64, |m, c| m.max(c.abs()));
    let point = |r: &[f64; N]| core::array::from_fn::<f64, D, _>(|c| r[c] / r[N - 1]);
    let held = usize::try_from(spline.degree).map_err(|_| EvalError::InvalidCurve)? + 1;
    let far: Vec<f64> = d.iter().take(held).map(|r| long(&point(r))).collect();
    // Nearer than the points' own rounding, two are one.
    let one = standing(&far, 1.0);
    if (ends[0] < u && u < ends[1]) || long(&rate) > standing(&far, ends[1] - ends[0]) {
        return Ok(rate);
    }
    let rows = bezier(spline, k, ends).ok_or(EvalError::InvalidCurve)?;
    let mut points: Vec<[f64; D]> = rows.iter().map(point).collect();
    let back = side == Side::Before && u >= ends[1];
    if back {
        points.reverse();
    }
    let from = *points.first().ok_or(EvalError::InvalidCurve)?;
    let steps = points.iter().map(|q| core::array::from_fn(|c| q[c] - from[c]));
    let step = steps.into_iter().find(|v| long(v) > one).unwrap_or([0.0; D]);
    Ok(if back { step.map(|c| -c) } else { step })
}

/// [`derivative`] at a parameter carrying its tangent, `uv` its value (ADR-0055).
fn derivative_at<T: Scalar, const N: usize, const D: usize>(
    spline: &Spline<'_, impl Fn(usize) -> Option<[f64; N]>>,
    u: T,
    uv: f64,
    side: Side,
) -> Result<[T; D], EvalError> {
    let d = &mut rows_of::<T, N>();
    let (k, u) = blended_at(spline, u, uv, side, spline.degree.saturating_sub(1), d)
        .ok_or(EvalError::InvalidCurve)?;
    last_level(spline, (k, d), |lo, hi| (u - T::from_f64(lo)) / T::from_f64(hi - lo))
}

/// The curve's derivative from its rows `d` on the span from knot `k`, blended to the level
/// before the degree's: A′ by those rows' difference, A by their last blend, at `fraction` of
/// the span between its knots, then (A′ − w′·C)/w, the weight each row's last number.
fn last_level<T: Scalar, const N: usize, const D: usize>(
    spline: &Spline<'_, impl Fn(usize) -> Option<[f64; N]>>,
    (k, d): (usize, &Rows<T, N>),
    fraction: impl Fn(f64, f64) -> T,
) -> Result<[T; D], EvalError> {
    let knot = |i: usize| spline.knots.get(i).copied().ok_or(EvalError::InvalidCurve);
    let p = usize::try_from(spline.degree).map_err(|_| EvalError::InvalidCurve)?;
    let (lo, hi) = (knot(k)?, knot(k + 1)?);
    let (a, b) =
        (*d.get(p - 1).ok_or(EvalError::InvalidCurve)?, *d.get(p).ok_or(EvalError::InvalidCurve)?);
    let alpha = fraction(lo, hi);
    let scale = T::from_f64(f64::from(spline.degree) / (hi - lo));
    let row = |c: usize| (T::from_f64(1.0) - alpha) * a[c] + alpha * b[c];
    let rate = |c: usize| scale * (b[c] - a[c]);
    let (w, dw) = (row(N - 1), rate(N - 1));
    Ok(core::array::from_fn(|c| (rate(c) - dw * (row(c) / w)) / w))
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
    derivative_at(&rows_3d(curve), u, uv, side)
}

/// A plane curve's derivative by its parameter at `u` carrying its tangent, one-sided, as
/// [`tangent_3d_at`] (ADR-0055).
pub(crate) fn tangent_at<T: Scalar>(
    curve: &Curve,
    u: T,
    uv: f64,
    side: Side,
) -> Result<[T; 2], EvalError> {
    derivative_at(&curve.rows(), u, uv, side)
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

/// Refuses `points` with a coordinate past [`FARTHEST`], or none, whose distances' squares may
/// pass the largest float.
pub(crate) fn within_reach<'a, const D: usize>(
    points: impl IntoIterator<Item = &'a [f64; D]>,
) -> Result<(), EvalError> {
    if points.into_iter().flatten().all(|c| c.abs() <= FARTHEST) {
        Ok(())
    } else {
        Err(EvalError::NotFinite)
    }
}

/// The point of `curve` nearest `p`, the first of equal ones, none missed: on each knot span the
/// sign of the distance's slope is a polynomial's, whose coefficients bound the number of its
/// zeros (ADR-0012). A length below 10⁻¹⁵⁰ may be taken for zero.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] as [`point`]; [`EvalError::NotFinite`] for a coordinate past
/// 10¹⁵⁰, whose square may be.
pub fn nearest(curve: &Curve, p: [f64; 2]) -> Result<Nearest, EvalError> {
    within_reach(curve.points().iter().chain([&p]))?;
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
/// Those of [`nearest`].
pub fn nearest_3d(curve: &Curve3d, p: [f64; 3]) -> Result<Nearest3d, EvalError> {
    within_reach(curve.points().iter().chain([&p]))?;
    let squared = |u: f64| -> Result<f64, EvalError> {
        let [x, y, z]: [f64; 3] = point_3d(curve, u)?;
        Ok((x - p[0]).powi(2) + (y - p[1]).powi(2) + (z - p[2]).powi(2))
    };
    let (at, best) = Pieces::of_3d(curve).ok_or(EvalError::InvalidCurve)?.nearest(p, squared)?;
    Ok(Nearest3d { u: at, point: point_3d(curve, at)?, distance: best.sqrt() })
}

/// The turn of the closed curve `curve`: +1 if anticlockwise, −1 if clockwise, by the sign of
/// the area its [`Curve::outline`] encloses. One crossing itself, which a graph refuses as a
/// profile, has none that means anything.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] as [`point`].
#[doc(hidden)]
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
/// Its size is the distance to the nearest point, its sign by the even-odd rule: inside where a
/// ray from `p` crosses the curve an odd number of times.
///
/// # Errors
///
/// Those of [`nearest`].
#[doc(hidden)]
pub fn signed_distance(curve: &Curve, p: [f64; 2], turn: f64) -> Result<f64, EvalError> {
    Spans::new(curve, turn, false)?.distance(p)
}

/// How near two parameters about `u` are one: 10⁻¹⁰, or two ulps of `u` where those are wider,
/// however far from zero the knots lie (ADR-0012, amended 2026-11-22).
pub(crate) fn tolerance_at(u: f64) -> f64 {
    1e-10_f64.max(2.0 * ulp(u))
}

/// The spacing of `f64`s above `|u|`.
fn ulp(u: f64) -> f64 {
    let u = u.abs();
    f64::from_bits(u.to_bits().saturating_add(1)) - u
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
        assert_eq!(point(&unfit, 0.5), Err(crate::EvalError::InvalidCurve));
    }
}
