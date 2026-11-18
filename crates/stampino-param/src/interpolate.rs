//! Cubic B-spline interpolation through points at given parameters, of degree n − 1 for n
//! below four points, its knots by averaging the parameters, solved densely by Gauss–Jordan
//! elimination with partial pivoting: the global interpolation textbooks state (ADR-0037).
//! The matrix depends on the parameters alone, so its elimination is recorded once and
//! replayed on each set of points.

use crate::error::InterpolationError;

/// The most points interpolated: as many control points as a curve read by default may
/// hold, the elimination's cost growing as their cube (ADR-0037).
pub const MAX_POINTS: usize = 256;

/// The degree of a spline through four points or more.
const DEGREE: usize = 3;

/// A pivot this small or smaller leaves the system unsolved.
const SINGULAR: f64 = 1e-12;

/// The degree for `count` points: cubic, or `count` − 1 below four.
#[must_use]
pub fn degree(count: usize) -> usize {
    DEGREE.min(count.saturating_sub(1))
}

/// A count as a float: counts of parameters are far below 2³², which f64 holds exactly.
fn float(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// The clamped knots for the parameters `u`, each inner knot the average of `degree`
/// parameters in turn.
fn knots(u: &[f64], degree: usize) -> Vec<f64> {
    let (first, last) = (u.first().copied().unwrap_or(0.0), u.last().copied().unwrap_or(0.0));
    let inner = u.len().saturating_sub(degree + 1);
    let mut k = vec![first; degree + 1];
    let width = float(degree);
    k.extend(u.windows(degree).skip(1).take(inner).map(|w| w.iter().sum::<f64>() / width));
    k.extend(vec![last; degree + 1]);
    k
}

/// The values at `u` of the basis functions of degree `p` on `knots`, by Cox–de Boor's
/// recurrence raised one degree at a time; at the last knot the last function is 1.
fn basis(knots: &[f64], p: usize, u: f64) -> Vec<f64> {
    let end = knots.last().copied().unwrap_or(0.0);
    // The knots are clamped at the end, so one span alone has a < end ≤ b: the last that is
    // not empty.
    let mut values: Vec<f64> = knots
        .windows(2)
        .map(|span| {
            let (a, b) =
                (span.first().copied().unwrap_or(0.0), span.last().copied().unwrap_or(0.0));
            let inside = (a <= u && u < b) || (u >= end && b >= end && a < end);
            if inside { 1.0 } else { 0.0 }
        })
        .collect();
    for d in 1..=p {
        let raised = values
            .windows(2)
            .zip(knots.windows(d + 2))
            .map(|(n, k)| {
                let (n0, n1) =
                    (n.first().copied().unwrap_or(0.0), n.last().copied().unwrap_or(0.0));
                let at = |j: usize| k.get(j).copied().unwrap_or(0.0);
                let (k0, k1, kd, kd1) = (at(0), at(1), at(d), at(d + 1));
                let left = if kd > k0 { (u - k0) / (kd - k0) * n0 } else { 0.0 };
                let right = if kd1 > k1 { (kd1 - u) / (kd1 - k1) * n1 } else { 0.0 };
                left + right
            })
            .collect();
        values = raised;
    }
    values
}

/// One column of the elimination: the row swapped into it, its leading value, and the
/// factor of each other row, in order, as eliminating the matrix found them.
struct Column {
    pivot: usize,
    lead: f64,
    factors: Vec<f64>,
}

/// Gauss–Jordan elimination of the interpolation's matrix at the parameters `u`, with
/// partial pivoting, recorded column by column, or none if the matrix is singular.
fn eliminate(u: &[f64], knots: &[f64], degree: usize) -> Option<Vec<Column>> {
    let n = u.len();
    let mut rows: Vec<Vec<f64>> = u.iter().map(|&t| basis(knots, degree, t)).collect();
    let mut columns = Vec::with_capacity(n);
    for col in 0..n {
        let pivot = (col..n).max_by(|x, y| {
            let at = |r: &usize| rows.get(*r).and_then(|a| a.get(col)).map_or(0.0, |v| v.abs());
            at(x).total_cmp(&at(y))
        })?;
        rows.swap(col, pivot);
        let (before, rest) = rows.split_at_mut(col);
        let (top, after) = rest.split_first_mut()?;
        let lead = top.get(col).copied()?;
        if lead.is_nan() || lead.abs() <= SINGULAR {
            return None;
        }
        top.iter_mut().for_each(|x| *x /= lead);
        let mut factors = Vec::with_capacity(n - 1);
        for row in before.iter_mut().chain(after.iter_mut()) {
            let f = row.get(col).copied()?;
            row.iter_mut().zip(top.iter()).for_each(|(x, y)| *x -= f * y);
            factors.push(f);
        }
        columns.push(Column { pivot, lead, factors });
    }
    Some(columns)
}

/// The interpolation at a set of parameters: its degree, its knots, and its matrix's
/// elimination, recorded to be replayed on each set of points (ADR-0037).
pub struct Interpolation {
    degree: usize,
    knots: Vec<f64>,
    columns: Vec<Column>,
}

impl Interpolation {
    /// The interpolation at `parameters`, from 2 to [`MAX_POINTS`] of them, finite, each
    /// above the one before it.
    ///
    /// # Errors
    ///
    /// [`InterpolationError`] for too few or too many parameters, one not finite or not
    /// above the one before it, knots past the largest float, or a singular system.
    pub fn new(parameters: &[f64]) -> Result<Self, InterpolationError> {
        let count = parameters.len();
        if count < 2 {
            return Err(InterpolationError::TooFewPoints { count, minimum: 2 });
        }
        if count > MAX_POINTS {
            return Err(InterpolationError::TooManyPoints { count, most: MAX_POINTS });
        }
        if let Some(index) = parameters.iter().position(|u| !u.is_finite()) {
            return Err(InterpolationError::NotFinite { index });
        }
        if let Some(index) = parameters.windows(2).position(|w| w.last() <= w.first()) {
            return Err(InterpolationError::NotIncreasing { index: index + 1 });
        }
        let degree = degree(count);
        let knots = knots(parameters, degree);
        if !knots.iter().all(|k| k.is_finite()) {
            return Err(InterpolationError::Overflow);
        }
        let columns = eliminate(parameters, &knots, degree).ok_or(InterpolationError::Singular)?;
        Ok(Self { degree, knots, columns })
    }

    /// The degree.
    #[must_use]
    pub const fn degree(&self) -> usize {
        self.degree
    }

    /// The knots, clamped at the first parameter and the last.
    #[must_use]
    pub fn knots(&self) -> &[f64] {
        &self.knots
    }

    /// The control points of the spline through `points`, one for each parameter, or none
    /// if their number is not the parameters' or a control point is not finite: the
    /// elimination replayed on them, the same operations in the same order as eliminating
    /// the matrix with them beside it, so the same bits.
    #[must_use]
    pub fn solve<const D: usize>(&self, points: &[[f64; D]]) -> Option<Vec<[f64; D]>> {
        if points.len() != self.columns.len() {
            return None;
        }
        let mut out = points.to_vec();
        for (col, column) in self.columns.iter().enumerate() {
            out.swap(col, column.pivot);
            let (before, rest) = out.split_at_mut(col);
            let (rhs, after) = rest.split_first_mut()?;
            rhs.iter_mut().for_each(|x| *x /= column.lead);
            for (b, f) in before.iter_mut().chain(after.iter_mut()).zip(&column.factors) {
                b.iter_mut().zip(rhs.iter()).for_each(|(x, y)| *x -= f * y);
            }
        }
        out.iter().all(|p| p.iter().all(|c| c.is_finite())).then_some(out)
    }
}

/// A spline through points, as `Curve::through` and `Law::through` make one: its degree,
/// its knots, its control points and their weights, each 1.
pub(crate) struct Spline<const D: usize> {
    pub(crate) degree: u32,
    pub(crate) knots: Vec<f64>,
    pub(crate) controls: Vec<[f64; D]>,
    pub(crate) weights: Vec<f64>,
}

/// The spline through `points` at `parameters`, its weights 1.
///
/// # Errors
///
/// [`InterpolationError`] as [`Interpolation::new`] refuses the parameters, or
/// [`InterpolationError::Overflow`] where a control point is not finite.
pub(crate) fn spline<const D: usize>(
    parameters: &[f64],
    points: &[[f64; D]],
) -> Result<Spline<D>, InterpolationError> {
    let interpolation = Interpolation::new(parameters)?;
    let controls = interpolation.solve(points).ok_or(InterpolationError::Overflow)?;
    let Interpolation { degree, knots, .. } = interpolation;
    let degree = u32::try_from(degree).unwrap_or(u32::MAX);
    Ok(Spline { degree, knots, weights: vec![1.0; controls.len()], controls })
}

#[cfg(test)]
mod tests {
    use super::{Interpolation, MAX_POINTS, SINGULAR, basis, degree, float, knots};
    use crate::error::InterpolationError;

    /// The parameters i/(n − 1), as `stampino-brep`'s `fit.rs` takes them.
    fn uniform(n: usize) -> Vec<f64> {
        (0..n).map(|i| float(i) / float(n - 1)).collect()
    }

    /// `n` parameters from 0 to 1 whose steps alternate 1 and 4.
    fn alternating(n: usize) -> Vec<f64> {
        from_steps((0..n - 1).map(|k| if k % 2 == 0 { 1.0 } else { 4.0 }).collect())
    }

    /// `n` parameters from 0 to 1 whose steps are 1 over the first half and 4 over the
    /// rest, which swap rows in elimination from four points (measured 2026-11-19), where
    /// alternating steps swap none.
    fn held(n: usize) -> Vec<f64> {
        let m = n - 1;
        from_steps((0..m).map(|k| if k < m / 2 { 1.0 } else { 4.0 }).collect())
    }

    /// The parameters from 0 to 1 that `steps` make, summed and divided by their total.
    fn from_steps(steps: Vec<f64>) -> Vec<f64> {
        let total: f64 = steps.iter().sum();
        let mut u = vec![0.0];
        let mut sum = 0.0;
        for s in &steps {
            sum += s;
            u.push(sum / total);
        }
        u
    }

    /// The control points by Gauss–Jordan elimination of the matrix with `points` beside
    /// it, each time, and how many rows it swapped: what replaying the recorded elimination
    /// must give, bit for bit.
    fn eliminated_with(u: &[f64], points: &[[f64; 3]]) -> Option<(Vec<[f64; 3]>, usize)> {
        let n = points.len();
        let k = knots(u, degree(n));
        let mut rows: Vec<(Vec<f64>, [f64; 3])> =
            u.iter().zip(points).map(|(&t, p)| (basis(&k, degree(n), t), *p)).collect();
        let mut swaps = 0;
        for col in 0..n {
            let pivot = (col..n).max_by(|x, y| {
                let at = |r: &usize| rows[*r].0[col].abs();
                at(x).total_cmp(&at(y))
            })?;
            swaps += usize::from(pivot != col);
            rows.swap(col, pivot);
            let (before, rest) = rows.split_at_mut(col);
            let ((top, rhs), after) = rest.split_first_mut()?;
            let lead = top[col];
            if lead.is_nan() || lead.abs() <= SINGULAR {
                return None;
            }
            top.iter_mut().for_each(|x| *x /= lead);
            rhs.iter_mut().for_each(|x| *x /= lead);
            for (row, b) in before.iter_mut().chain(after.iter_mut()) {
                let f = row[col];
                row.iter_mut().zip(top.iter()).for_each(|(x, y)| *x -= f * y);
                b.iter_mut().zip(rhs.iter()).for_each(|(x, y)| *x -= f * y);
            }
        }
        Some((rows.into_iter().map(|(_, b)| b).collect(), swaps))
    }

    /// Replaying the elimination recorded for a set of parameters gives the bits eliminating
    /// with the points beside it does, for 2 to 130 points at uniform parameters and at
    /// parameters whose steps are 1 then 4, each replayed on a second set of points too.
    /// The uneven ones swap rows, so pivoting is exercised.
    #[test]
    fn a_replayed_elimination_gives_the_same_bits() {
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            f64::from(u32::try_from(state >> 40).unwrap_or(0)) / 1000.0 - 8000.0
        };
        let mut swapped = 0;
        for n in 2..=130 {
            for u in [uniform(n), held(n)] {
                let steps: Vec<f64> = u.windows(2).map(|w| w[1] - w[0]).collect();
                let ratio =
                    steps.windows(2).map(|w| (w[1] / w[0]).max(w[0] / w[1])).fold(1.0, f64::max);
                let interpolation = Interpolation::new(&u).expect("regular");
                for _ in 0..2 {
                    let points: Vec<[f64; 3]> = (0..n).map(|_| [next(), next(), next()]).collect();
                    let bits = |c: &[[f64; 3]]| {
                        c.iter().flat_map(|p| p.map(f64::to_bits)).collect::<Vec<_>>()
                    };
                    let (expected, swaps) = eliminated_with(&u, &points).expect("regular");
                    if ratio >= 4.0 - 1e-12 {
                        swapped += swaps;
                    }
                    let replayed = interpolation.solve(&points).expect("finite");
                    assert_eq!(bits(&replayed), bits(&expected), "{n} points");
                }
            }
        }
        assert!(swapped > 0, "the uneven parameters swap no rows");
    }

    /// The basis functions sum to one across a domain of uneven knots, its last knot
    /// included, the partition of unity.
    #[test]
    fn the_basis_sums_to_one() {
        for n in [2, 3, 4, 5, 9] {
            let u: Vec<f64> = alternating(n).iter().map(|t| 2.0 + 3.0 * t).collect();
            let k = knots(&u, degree(n));
            for step in 0..=20 {
                let t = 2.0 + 3.0 * f64::from(step) / 20.0;
                let sum: f64 = basis(&k, degree(n), t).iter().sum();
                assert!((sum - 1.0).abs() < 1e-12, "n {n}, t {t}: {sum}");
            }
        }
    }

    /// The spline passes through its points at uneven parameters, evaluated by its basis.
    #[test]
    fn the_spline_interpolates() {
        let u = alternating(7);
        let points: Vec<[f64; 3]> = (0..7).map(f64::from).map(|x| [x, x.sin(), x * x]).collect();
        let interpolation = Interpolation::new(&u).expect("regular");
        let c = interpolation.solve(&points).expect("finite");
        for (t, p) in u.iter().zip(&points) {
            let b = basis(interpolation.knots(), interpolation.degree(), *t);
            let q = (0..3).map(|d| b.iter().zip(&c).map(|(w, c)| w * c[d]).sum::<f64>());
            let gap = q.zip(p).map(|(q, p)| (q - p).abs()).fold(0.0, f64::max);
            assert!(gap < 1e-12, "at {t}: {gap}");
        }
    }

    /// The knots are the parameters' averages: written out for five uneven parameters, and
    /// the bits of `fit.rs`'s own at i/(n − 1) for 2 to 130.
    #[test]
    fn the_knots_average_the_parameters() {
        let u = [0.0, 1.0, 3.0, 7.0, 15.0];
        let k = Interpolation::new(&u).expect("regular").knots().to_vec();
        assert_eq!(k, [0.0, 0.0, 0.0, 0.0, 11.0 / 3.0, 15.0, 15.0, 15.0, 15.0]);
        for n in 2..=130 {
            let p = degree(n);
            let mut expected = vec![0.0; p + 1];
            let u = uniform(n);
            let width = float(p);
            expected.extend(
                u.windows(p).skip(1).take(n - p - 1).map(|w| w.iter().sum::<f64>() / width),
            );
            expected.extend(vec![1.0; p + 1]);
            let bits = |k: &[f64]| k.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            let found = Interpolation::new(&u).expect("regular");
            assert_eq!(bits(found.knots()), bits(&expected), "{n} points");
        }
    }

    /// Each refusal, by its own input.
    #[test]
    fn the_parameters_are_checked() {
        let refused = |u: &[f64]| Interpolation::new(u).err();
        assert_eq!(
            refused(&[0.0]),
            Some(InterpolationError::TooFewPoints { count: 1, minimum: 2 })
        );
        let many = uniform(MAX_POINTS + 1);
        assert_eq!(
            refused(&many),
            Some(InterpolationError::TooManyPoints { count: MAX_POINTS + 1, most: MAX_POINTS })
        );
        assert!(Interpolation::new(&uniform(MAX_POINTS)).is_ok());
        assert_eq!(
            refused(&[0.0, f64::NAN, 2.0]),
            Some(InterpolationError::NotFinite { index: 1 })
        );
        assert_eq!(
            refused(&[0.0, 1.0, 1.0, 2.0]),
            Some(InterpolationError::NotIncreasing { index: 2 })
        );
        // A step of 10⁻¹³ between steps of 1: a leading value of about 1.16e-13 (measured
        // 2026-11-19), below 10⁻¹².
        assert_eq!(refused(&[0.0, 1.0, 1.0 + 1e-13, 2.0, 3.0]), Some(InterpolationError::Singular));
    }

    /// Parameters near the largest float, finite and increasing, whose knots' sums pass it,
    /// are refused as an overflow, not as a singular system (ADR-0024, M4a's review).
    #[test]
    fn knots_past_the_largest_float_are_an_overflow() {
        let u = [1.0e308, 1.2e308, 1.4e308, 1.6e308, 1.7e308];
        assert!(u.windows(3).map(|w| w.iter().sum::<f64>()).any(f64::is_infinite));
        assert_eq!(Interpolation::new(&u).err(), Some(InterpolationError::Overflow));
    }
}
