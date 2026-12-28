//! Splines through grids of points at uniform parameters, i/(n − 1), each row and column by
//! `stampo_param`'s interpolation (ADR-0037), its elimination made once for each number
//! of points and replayed on each set of them.

use std::collections::BTreeMap;

use stampo_param::internal::Interpolation;

/// The degree for `n` points.
pub(crate) fn degree(n: usize) -> usize {
    stampo_param::internal::degree(n)
}

/// A count as a float: counts of points are far below 2³², which f64 holds exactly.
fn float(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// The parameter of point `i` of `n`, i/(n − 1).
pub(crate) fn parameter(i: usize, n: usize) -> f64 {
    float(i) / float(n.saturating_sub(1))
}

/// The parameters of `count` points along a piece from `t0` to `t1`, at i/(n − 1) of the
/// way, its ends at `t0`'s and `t1`'s own bits, which the pieces beside share.
pub(crate) fn along(t0: f64, t1: f64, count: usize) -> impl Iterator<Item = f64> {
    (0..count).map(move |i| match i {
        0 => t0,
        _ if i + 1 == count => t1,
        _ => t0 + (t1 - t0) * parameter(i, count),
    })
}

/// A tensor-product spline's knots along u and v, and its control points, `[i][j]`.
pub(crate) type Net = ([Vec<f64>; 2], Vec<Vec<[f64; 3]>>);

/// The interpolations made so far, by the number of points, each at i/(n − 1), each made
/// once: none for a number whose system is singular or refused.
#[derive(Default)]
pub(crate) struct Fits {
    interpolations: BTreeMap<usize, Option<Interpolation>>,
}

impl Fits {
    /// The interpolation for `n` points at i/(n − 1), made the first time it is asked for.
    fn interpolation(&mut self, n: usize) -> Option<&Interpolation> {
        self.interpolations
            .entry(n)
            .or_insert_with(|| {
                let u: Vec<f64> = (0..n).map(|i| parameter(i, n)).collect();
                Interpolation::new(&u).ok()
            })
            .as_ref()
    }

    /// The control points of the spline interpolating `points`, or none if its system is
    /// singular: the elimination for their number replayed on them.
    fn control(&mut self, points: &[[f64; 3]]) -> Option<Vec<[f64; 3]>> {
        self.interpolation(points.len())?.solve(points)
    }

    /// The tensor-product spline through `grid[i][j]`, i along u, j along v: its knots
    /// along u and v, and its control points, `[i][j]`. Each row is interpolated along v,
    /// then each column of the rows' controls along u, so that its boundaries are the curves
    /// through the grid's boundary rows and columns.
    pub(crate) fn net(&mut self, grid: &[Vec<[f64; 3]>]) -> Option<Net> {
        let along_v: Vec<Vec<[f64; 3]>> =
            grid.iter().map(|row| self.control(row)).collect::<Option<_>>()?;
        let (nu, nv) = (grid.len(), grid.first()?.len());
        let mut columns = Vec::with_capacity(nv);
        for j in 0..nv {
            let column: Vec<[f64; 3]> =
                along_v.iter().map(|row| row.get(j).copied()).collect::<Option<_>>()?;
            columns.push(self.control(&column)?);
        }
        let controls: Vec<Vec<[f64; 3]>> = (0..nu)
            .map(|i| columns.iter().map(|c| c.get(i).copied()).collect::<Option<_>>())
            .collect::<Option<_>>()?;
        let knots_u = self.interpolation(nu)?.knots().to_vec();
        let knots_v = self.interpolation(nv)?.knots().to_vec();
        Some(([knots_u, knots_v], controls))
    }
}

#[cfg(test)]
mod tests {
    use super::{Fits, degree};
    use arris::geom::NurbsCurve;
    use arris::math::Point3;

    /// The curve passes through its points, at i/(n − 1), evaluated by arris.
    #[test]
    fn the_curve_interpolates() {
        let points: Vec<[f64; 3]> = (0..7).map(f64::from).map(|x| [x, x.sin(), x * x]).collect();
        let mut fits = Fits::default();
        let c = fits.control(&points).expect("the system is regular");
        let knots = fits.interpolation(7).expect("the system is regular").knots().to_vec();
        let c = c.into_iter().map(|[x, y, z]| Point3::new(x, y, z)).collect();
        let c = NurbsCurve::new(degree(7), knots, c, vec![1.0; 7]).unwrap();
        for (i, &[x, y, z]) in points.iter().enumerate() {
            let q = c.eval(f64::from(u32::try_from(i).unwrap()) / 6.0).point;
            let p = Point3::new(x, y, z);
            assert!((q.x - p.x).abs() + (q.y - p.y).abs() + (q.z - p.z).abs() < 1e-9, "{i}");
        }
    }
}
