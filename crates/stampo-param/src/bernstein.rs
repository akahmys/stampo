//! Polynomials in Bernstein form (ARCHITECTURE.md §4.1): the polynomial a spline is on one of
//! its knot spans, and the product of two. Such a polynomial lies between its least and largest
//! coefficients, and has no more zeros inside than they have changes of sign.

use std::sync::OnceLock;

use crate::bspline::Spline;
use crate::curve::MAX_DEGREE;

/// The most degree a polynomial's binomials are held for: three times a checked curve's, the
/// degree of the slope of its distance from a point.
pub const MOST_DEGREE: usize = 3 * MAX_DEGREE as usize;

/// The binomial coefficients C(n, k), k from 0 to `n`; none past [`MOST_DEGREE`].
#[must_use]
pub fn binomials(n: usize) -> &'static [f64] {
    static ROWS: OnceLock<Vec<Vec<f64>>> = OnceLock::new();
    let rows = ROWS.get_or_init(|| {
        let next = |last: &Vec<f64>| {
            let (left, right) = (core::iter::once(&0.0).chain(last), last.iter().chain([&0.0]));
            Some(left.zip(right).map(|(a, b)| a + b).collect())
        };
        core::iter::successors(Some(vec![1.0]), next).take(MOST_DEGREE + 1).collect()
    });
    rows.get(n).map_or(&[], Vec::as_slice)
}

/// The product of two polynomials in Bernstein form, of degrees adding to [`MOST_DEGREE`] at
/// most.
#[must_use]
pub fn product(a: &[f64], b: &[f64]) -> Vec<f64> {
    let (p, q) = (a.len().saturating_sub(1), b.len().saturating_sub(1));
    let (of_a, of_b, of_both) = (binomials(p), binomials(q), binomials(p + q));
    let mut out = vec![0.0; p + q + 1];
    for (i, (x, c)) in a.iter().zip(of_a).enumerate() {
        let sums = out.iter_mut().zip(of_both).skip(i);
        for ((sum, whole), (y, d)) in sums.zip(b.iter().zip(of_b)) {
            *sum += c * d / whole * x * y;
        }
    }
    out
}

/// The coefficients, from `from` to `to`, of the polynomial `spline` is on the span from its
/// knot `k` to the next, of positive length: each the span's blossom at `from` taken p − r
/// times and `to` r times (Ramshaw's blossoming). None where the spline's parts do not fit
/// together.
pub fn bezier<const N: usize>(
    spline: &Spline<'_, impl Fn(usize) -> Option<[f64; N]>>,
    k: usize,
    [from, to]: [f64; 2],
) -> Option<Vec<[f64; N]>> {
    let p = usize::try_from(spline.degree).ok()?;
    let rows: Vec<_> = (k.checked_sub(p)?..=k).map(&spline.row).collect::<Option<_>>()?;
    let blossom = |r| blossom(spline.knots, k, &rows, |level| if level <= r { to } else { from });
    (0..=p).map(blossom).collect()
}

/// De Boor's algorithm on the span `k` of `knots`, its control rows `rows`, level l taking the
/// argument `at(l)`.
fn blossom<const N: usize>(
    knots: &[f64],
    k: usize,
    rows: &[[f64; N]],
    at: impl Fn(usize) -> f64,
) -> Option<[f64; N]> {
    let p = rows.len().checked_sub(1)?;
    let knot = |i: usize| knots.get(i).copied();
    let mut d = rows.to_vec();
    for level in 1..=p {
        let u = at(level);
        for j in (level..=p).rev() {
            let (left, right) = (knot(j + k - p)?, knot(j + 1 + k - level)?);
            let alpha = (u - left) / (right - left);
            let (a, b) = (*d.get(j - 1)?, *d.get(j)?);
            let mut blend = a;
            for (x, y) in blend.iter_mut().zip(b) {
                *x = (1.0 - alpha) * *x + alpha * y;
            }
            *d.get_mut(j)? = blend;
        }
    }
    d.get(p).copied()
}
