//! Cubic B-spline interpolation through points at uniform parameters, of degree n − 1 for n
//! below four points, its knots by averaging, solved densely by Gauss–Jordan elimination:
//! the global interpolation textbooks state. truck fits none.

use truck_modeling::{BSplineCurve, BSplineSurface, KnotVec, Point3};

/// The degree of a spline through four points or more.
const DEGREE: usize = 3;

/// A pivot smaller than this leaves the system unsolved.
const SINGULAR: f64 = 1e-12;

/// The degree for `n` points.
fn degree(n: usize) -> usize {
    DEGREE.min(n.saturating_sub(1))
}

/// A count as a float: counts of points are far below 2³², which f64 holds exactly.
fn float(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// The parameter of point `i` of `n`, i/(n − 1).
pub(crate) fn parameter(i: usize, n: usize) -> f64 {
    float(i) / float(n.saturating_sub(1))
}

/// The clamped knots for `n` points at parameters i/(n − 1), each inner knot the average of
/// `degree` parameters in turn.
fn knots(n: usize) -> Vec<f64> {
    let p = degree(n);
    let u: Vec<f64> = (0..n).map(|i| parameter(i, n)).collect();
    let mut k = vec![0.0; p + 1];
    let width = float(p);
    k.extend(u.windows(p).skip(1).take(n - p - 1).map(|w| w.iter().sum::<f64>() / width));
    k.extend(vec![1.0; p + 1]);
    k
}

/// The values at `u` of the `n` basis functions of degree `p` on `knots`, by Cox–de Boor's
/// recurrence raised one degree at a time; at u = 1 the last function is 1.
fn basis(knots: &[f64], p: usize, u: f64) -> Vec<f64> {
    // The knots are clamped at 1, so one span alone has a < 1 ≤ b: the last that is not empty.
    let mut values: Vec<f64> = knots
        .windows(2)
        .map(|span| {
            let (a, b) =
                (span.first().copied().unwrap_or(0.0), span.last().copied().unwrap_or(0.0));
            let inside = (a <= u && u < b) || (u >= 1.0 && b >= 1.0 && a < 1.0);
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

/// The control points of the spline interpolating `points`, or none if its system is
/// singular.
fn control(points: &[[f64; 3]]) -> Option<Vec<[f64; 3]>> {
    let n = points.len();
    let k = knots(n);
    let mut rows: Vec<(Vec<f64>, [f64; 3])> = points
        .iter()
        .enumerate()
        .map(|(i, p)| (basis(&k, degree(n), parameter(i, n)), *p))
        .collect();
    for col in 0..n {
        let pivot = (col..n).max_by(|x, y| {
            let at =
                |r: &usize| rows.get(*r).and_then(|(a, _)| a.get(col)).map_or(0.0, |v| v.abs());
            at(x).total_cmp(&at(y))
        })?;
        rows.swap(col, pivot);
        let (before, rest) = rows.split_at_mut(col);
        let ((top, rhs), after) = rest.split_first_mut()?;
        let lead = top.get(col).copied()?;
        if lead.is_nan() || lead.abs() <= SINGULAR {
            return None;
        }
        top.iter_mut().for_each(|x| *x /= lead);
        rhs.iter_mut().for_each(|x| *x /= lead);
        for (row, b) in before.iter_mut().chain(after.iter_mut()) {
            let f = row.get(col).copied()?;
            row.iter_mut().zip(top.iter()).for_each(|(x, y)| *x -= f * y);
            b.iter_mut().zip(rhs.iter()).for_each(|(x, y)| *x -= f * y);
        }
    }
    let out: Vec<[f64; 3]> = rows.into_iter().map(|(_, b)| b).collect();
    out.iter().all(|p| p.iter().all(|c| c.is_finite())).then_some(out)
}

fn point3([x, y, z]: [f64; 3]) -> Point3 {
    Point3::new(x, y, z)
}

fn array(p: Point3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

/// The spline through `points`, or none if they have no unique one.
pub(crate) fn curve(points: &[Point3]) -> Option<BSplineCurve<Point3>> {
    let c = control(&points.iter().copied().map(array).collect::<Vec<_>>())?;
    BSplineCurve::try_new(KnotVec::from(knots(points.len())), c.into_iter().map(point3).collect())
        .ok()
}

/// The tensor-product spline through `grid[i][j]`, i along u, j along v: each row
/// interpolated along v, then each column of the rows' controls along u, so that its
/// boundaries are the curves through the grid's boundary rows and columns.
pub(crate) fn surface(grid: &[Vec<Point3>]) -> Option<BSplineSurface<Point3>> {
    let along_v: Vec<Vec<[f64; 3]>> = grid
        .iter()
        .map(|row| control(&row.iter().copied().map(array).collect::<Vec<_>>()))
        .collect::<Option<_>>()?;
    let (nu, nv) = (grid.len(), grid.first()?.len());
    let mut columns = Vec::with_capacity(nv);
    for j in 0..nv {
        let column: Vec<[f64; 3]> =
            along_v.iter().map(|row| row.get(j).copied()).collect::<Option<_>>()?;
        columns.push(control(&column)?);
    }
    let controls: Vec<Vec<Point3>> = (0..nu)
        .map(|i| columns.iter().map(|c| c.get(i).copied().map(point3)).collect::<Option<_>>())
        .collect::<Option<_>>()?;
    BSplineSurface::try_new((KnotVec::from(knots(nu)), KnotVec::from(knots(nv))), controls).ok()
}

#[cfg(test)]
mod tests {
    use super::{basis, curve, knots};
    use truck_modeling::{ParametricCurve, Point3};

    /// The basis functions sum to one across the domain, the partition of unity.
    #[test]
    fn the_basis_sums_to_one() {
        for n in [2, 3, 4, 5, 9] {
            let k = knots(n);
            for step in 0..=20 {
                let u = f64::from(step) / 20.0;
                let sum: f64 = basis(&k, super::degree(n), u).iter().sum();
                assert!((sum - 1.0).abs() < 1e-12, "n {n}, u {u}: {sum}");
            }
        }
    }

    /// The curve passes through its points, at i/(n − 1).
    #[test]
    fn the_curve_interpolates() {
        let points: Vec<Point3> =
            (0..7).map(f64::from).map(|x| Point3::new(x, x.sin(), x * x)).collect();
        let c = curve(&points).expect("the system is regular");
        for (i, p) in points.iter().enumerate() {
            let q = c.subs(f64::from(u32::try_from(i).unwrap()) / 6.0);
            assert!((q.x - p.x).abs() + (q.y - p.y).abs() + (q.z - p.z).abs() < 1e-9, "{i}");
        }
    }
}
