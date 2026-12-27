//! De Boor's algorithm on homogeneous control rows (ARCHITECTURE.md §4.1), shared by a graph's
//! check of a profile's curve and by the evaluation of curves and laws in `stampo`: on the span
//! holding the parameter, the degree's affine blends of the rows it reaches. Iterative, with no
//! recursion (CODING.md Rule 15), its rows on the stack.

use core::ops::{Add, Mul, Sub};

use crate::curve::MAX_DEGREE;

/// The most rows de Boor's algorithm blends, a checked curve's or law's order at most: its
/// rows are held on the stack, so that a point allocates nothing.
pub const MOST_ROWS: usize = MAX_DEGREE as usize + 1;

/// De Boor's rows, each homogeneous: room for [`MOST_ROWS`], the degree's order used.
pub type Rows<T, const N: usize> = [[T; N]; MOST_ROWS];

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
#[derive(Debug, Clone, Copy)]
pub struct Spline<'a, R> {
    /// The degree.
    pub degree: u32,
    /// The knots, in order.
    pub knots: &'a [f64],
    /// How many rows there are.
    pub count: usize,
    /// The row at a place.
    pub row: R,
}

/// De Boor's blends of `spline` at `u` clamped to the domain, to the level `levels`, kept in
/// `d`, each number taken into `T` by `lift`, on the span `side` takes: the span's place and
/// the clamped `u`.
///
/// None where the spline's parts do not fit together: an index out of range is found by `?`
/// on an `Option`, so that no error is made, and dropped, at each read.
pub fn blended<T, const N: usize>(
    spline: &Spline<'_, impl Fn(usize) -> Option<[f64; N]>>,
    u: f64,
    side: Side,
    levels: u32,
    d: &mut Rows<T, N>,
    lift: impl Fn(f64) -> T,
) -> Option<(usize, f64)>
where
    T: Copy + Add<Output = T> + Sub<Output = T> + Mul<Output = T>,
{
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
        *d.get_mut(j)? = r.map(&lift);
    }
    for r in 1..=levels {
        for j in (r..=p).rev() {
            let (lo, hi) = (knot(j + k - p)?, knot(j + 1 + k - r)?);
            let alpha = lift((u - lo) / (hi - lo));
            let one_less = lift(1.0) - alpha;
            let a = *d.get(j - 1)?;
            let b = *d.get(j)?;
            *d.get_mut(j)? = core::array::from_fn(|c| match (a.get(c), b.get(c)) {
                (Some(a), Some(b)) => one_less * *a + alpha * *b,
                _ => alpha,
            });
        }
    }
    Some((k, u))
}
