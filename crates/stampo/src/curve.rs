//! Points of a plane NURBS curve (ARCHITECTURE.md §4.1), generic over the scalar (§4.5).
//!
//! De Boor's algorithm on homogeneous points, (w·x, w·y, w): on the span holding the
//! parameter, the degree's affine blends of the control points it reaches, then the
//! division by the weight. Iterative, with no recursion (CODING.md Rule 15).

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
    let knots = curve.knots();
    let knot = |i: usize| knots.get(i).copied().ok_or(EvalError::InvalidCurve);
    let p = usize::try_from(curve.degree()).map_err(|_| EvalError::InvalidCurve)?;
    let n = curve.points().len().checked_sub(1).ok_or(EvalError::InvalidCurve)?;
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
    let mut d = Vec::with_capacity(p + 1);
    for j in 0..=p {
        let at = j + k - p;
        let [x, y] = *curve.points().get(at).ok_or(EvalError::InvalidCurve)?;
        let w = *curve.weights().get(at).ok_or(EvalError::InvalidCurve)?;
        d.push([T::from_f64(w * x), T::from_f64(w * y), T::from_f64(w)]);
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
    let [x, y, w] = *d.get(p).ok_or(EvalError::InvalidCurve)?;
    Ok([x / w, y / w])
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
