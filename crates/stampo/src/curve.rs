//! Points of a plane NURBS curve (ARCHITECTURE.md §4.1), generic over the scalar (§4.5),
//! and the point of a curve nearest a given one (§5.1).
//!
//! De Boor's algorithm on homogeneous points, (w·x, w·y, w): on the span holding the
//! parameter, the degree's affine blends of the control points it reaches, then the
//! division by the weight. Iterative, with no recursion (CODING.md Rule 15).
//!
//! The nearest point: each span sampled evenly, the best sample bracketed by its
//! neighbours, the bracket narrowed by golden-section search on the squared distance, in
//! at most the search's steps (CODING.md Rule 16). No derivative is needed.

use stampo_param::Curve;

use crate::error::EvalError;
use crate::scalar::Scalar;

/// The point of `curve` at parameter `u`, clamped to its first and last knot.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] if the curve's degree, knots, points and weights do not fit
/// together, as one a graph has checked always does.
pub fn point<T: Scalar>(curve: &Curve, u: f64) -> Result<[T; 2], EvalError> {
    point_into(curve, u, &mut Vec::new())
}

/// [`point`], its homogeneous blends kept in `d`, so that a search reuses one buffer.
fn point_into<T: Scalar>(curve: &Curve, u: f64, d: &mut Vec<[T; 3]>) -> Result<[T; 2], EvalError> {
    let row = |at: usize| {
        let [x, y] = *curve.points().get(at)?;
        let w = *curve.weights().get(at)?;
        Some([w * x, w * y, w])
    };
    let [x, y, w] = de_boor(curve.degree(), curve.knots(), curve.points().len(), row, u, d)?;
    Ok([x / w, y / w])
}

/// De Boor's algorithm on the `count` homogeneous control rows `row` gives, of `degree` on
/// `knots`, at `u` clamped to the domain: the blended row, not yet divided by its weight.
/// A curve's rows are (w·x, w·y, w); a law's, (w·v, 0, w).
pub(crate) fn de_boor<T: Scalar>(
    degree: u32,
    knots: &[f64],
    count: usize,
    row: impl Fn(usize) -> Option<[f64; 3]>,
    u: f64,
    d: &mut Vec<[T; 3]>,
) -> Result<[T; 3], EvalError> {
    let knot = |i: usize| knots.get(i).copied().ok_or(EvalError::InvalidCurve);
    let p = usize::try_from(degree).map_err(|_| EvalError::InvalidCurve)?;
    let n = count.checked_sub(1).ok_or(EvalError::InvalidCurve)?;
    if n < p {
        return Err(EvalError::InvalidCurve);
    }
    let u = u.clamp(knot(p)?, knot(n + 1)?.max(knot(p)?));
    // The span: the last k in p..=n with knots[k] ≤ u and knots[k] < knots[k + 1].
    let mut k = p;
    for j in p..=n {
        if knot(j)? <= u && knot(j)? < knot(j + 1)? {
            k = j;
        }
    }
    d.clear();
    for j in 0..=p {
        let r = row(j + k - p).ok_or(EvalError::InvalidCurve)?;
        d.push(r.map(T::from_f64));
    }
    for r in 1..=p {
        for j in (r..=p).rev() {
            let (lo, hi) = (knot(j + k - p)?, knot(j + 1 + k - r)?);
            let alpha = T::from_f64((u - lo) / (hi - lo));
            let one_less = T::from_f64(1.0) - alpha;
            let a = *d.get(j - 1).ok_or(EvalError::InvalidCurve)?;
            let b = *d.get(j).ok_or(EvalError::InvalidCurve)?;
            *d.get_mut(j).ok_or(EvalError::InvalidCurve)? =
                [0, 1, 2].map(|c| one_less * a[c] + alpha * b[c]);
        }
    }
    d.get(p).copied().ok_or(EvalError::InvalidCurve)
}

/// How the nearest point is searched for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Search {
    /// Samples a knot span, evenly, its ends included.
    pub samples_per_span: u32,
    /// The most steps of the golden-section search.
    pub max_steps: u32,
    /// The bracket's width at which the search stops, in the parameter.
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
/// is still wider than the search's tolerance after its steps.
pub fn nearest(curve: &Curve, p: [f64; 2], search: &Search) -> Result<Nearest, EvalError> {
    // One buffer for every point the search takes, lent to each in turn.
    let buffer = std::cell::Cell::new(Vec::new());
    let squared = |u: f64| -> Result<f64, EvalError> {
        let mut d = buffer.take();
        let at: Result<[f64; 2], EvalError> = point_into(curve, u, &mut d);
        buffer.set(d);
        let [x, y] = at?;
        Ok((x - p[0]).powi(2) + (y - p[1]).powi(2))
    };
    let (samples, spans) = samples(curve, search, &squared)?;
    let (mut best, mut at) = (f64::INFINITY, 0.0);
    for (lo, hi) in brackets(&samples, &spans) {
        let v = golden(&squared, lo, hi, search)?;
        let e = squared(v)?;
        if e < best {
            (best, at) = (e, v);
        }
    }
    Ok(Nearest { u: at, point: point(curve, at)?, distance: best.sqrt() })
}

/// Samples, (parameter, squared distance) in the parameter's order, and each span's first
/// and last, by their places.
type Samples = (Vec<(f64, f64)>, Vec<(usize, usize)>);

/// The brackets that hold the minima the samples show: each sample no farther than its
/// neighbours, between them, across a span's end or a closed curve's seam alike; and each
/// span's end no farther than its neighbour within the span, between the two, since at a
/// corner a minimum inside one span can lie past samples that only fall.
fn brackets(samples: &[(f64, f64)], spans: &[(usize, usize)]) -> Vec<(f64, f64)> {
    let mut out = std::collections::BTreeSet::new();
    let mut add = |lo: f64, hi: f64| {
        out.insert((lo.to_bits(), hi.to_bits()));
    };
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
    out.into_iter().map(|(lo, hi)| (f64::from_bits(lo), f64::from_bits(hi))).collect()
}

/// The squared distance at each knot span's evenly spaced samples, their ends included, in
/// the order of the parameter, a span's start shared with the last span's end; and each
/// span's first and last sample, by their places.
fn samples(
    curve: &Curve,
    search: &Search,
    squared: &impl Fn(f64) -> Result<f64, EvalError>,
) -> Result<Samples, EvalError> {
    let per_span = search.samples_per_span.max(1);
    let (mut out, mut spans) = (Vec::new(), Vec::new());
    for pair in curve.knots().windows(2) {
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

/// The turn of a closed curve: +1 if anticlockwise, −1 if clockwise, by the sign of the
/// area its samples enclose.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] as [`point`].
pub fn orientation(curve: &Curve) -> Result<f64, EvalError> {
    let mut points = Vec::new();
    for (u, _) in samples(curve, &Search::DEFAULT, &|_| Ok(0.0))?.0 {
        points.push(point::<f64>(curve, u)?);
    }
    let area: f64 = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|([x0, y0], [x1, y1])| x0 * y1 - x1 * y0)
        .sum();
    Ok(if area < 0.0 { -1.0 } else { 1.0 })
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
    let near = nearest(curve, p, search)?;
    if near.distance <= 0.0 {
        return Ok(0.0);
    }
    let knots = curve.knots();
    let (first, last) =
        (knots.first().copied().unwrap_or(0.0), knots.last().copied().unwrap_or(0.0));
    let period = last - first;
    let delta = 1e-7 * period;
    // A closed curve's parameter wraps at its seam.
    let wrap = |u: f64| {
        if u < first {
            u + period
        } else if u > last {
            u - period
        } else {
            u
        }
    };
    let [cx, cy] = near.point;
    let [bx, by]: [f64; 2] = point(curve, wrap(near.u - delta))?;
    let [ax, ay]: [f64; 2] = point(curve, wrap(near.u + delta))?;
    let normal = |tx: f64, ty: f64| {
        let length = tx.hypot(ty);
        if length > 0.0 { [ty / length, -tx / length] } else { [0.0, 0.0] }
    };
    let (n_in, n_out) = (normal(cx - bx, cy - by), normal(ax - cx, ay - cy));
    let side = (n_in[0] + n_out[0]) * (p[0] - cx) + (n_in[1] + n_out[1]) * (p[1] - cy);
    Ok(if turn * side > 0.0 { near.distance } else { -near.distance })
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
        if b - a <= search.tolerance {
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
    if b - a <= search.tolerance {
        Ok(0.5 * (a + b))
    } else {
        Err(EvalError::NotConverged { steps: search.max_steps })
    }
}

#[cfg(test)]
mod tests {
    use stampo_param::Curve;

    use super::point;

    /// A point's distance from where it should be: the rounding of a few operations.
    const TOLERANCE: f64 = 1e-12;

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
