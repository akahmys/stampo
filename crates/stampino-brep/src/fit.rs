//! Cubic B-spline interpolation through points at uniform parameters, of degree n − 1 for n
//! below four points, its knots by averaging, solved densely by Gauss–Jordan elimination:
//! the global interpolation textbooks state. truck fits none. The matrix depends on the
//! number of points alone, so its elimination is recorded once for each number and replayed
//! on each set of points.

use std::collections::BTreeMap;

use stampino_param::NodeId;
use truck_modeling::{
    BSplineCurve, BSplineSurface, Curve, Edge, Face, KnotVec, Point3, Surface, Vertex, Wire,
};

use crate::error::BrepError;

/// The degree of a spline through four points or more.
const DEGREE: usize = 3;

/// A pivot smaller than this leaves the system unsolved.
const SINGULAR: f64 = 1e-12;

/// The degree for `n` points.
pub(crate) fn degree(n: usize) -> usize {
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

/// One column of the elimination: the row swapped into it, its leading value, and the
/// factor of each other row, in order, as eliminating the matrix found them.
struct Column {
    pivot: usize,
    lead: f64,
    factors: Vec<f64>,
}

/// Gauss–Jordan elimination of the interpolation's matrix for `n` points, with partial
/// pivoting, recorded column by column, or none if the matrix is singular.
fn eliminate(n: usize) -> Option<Vec<Column>> {
    let k = knots(n);
    let mut rows: Vec<Vec<f64>> = (0..n).map(|i| basis(&k, degree(n), parameter(i, n))).collect();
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

/// A tensor-product spline's knots along u and v, and its control points, `[i][j]`.
pub(crate) type Net = ([Vec<f64>; 2], Vec<Vec<[f64; 3]>>);

/// The eliminations made so far, by the number of points, each made once.
#[derive(Default)]
pub(crate) struct Fits {
    eliminations: BTreeMap<usize, Option<Vec<Column>>>,
}

fn point3([x, y, z]: [f64; 3]) -> Point3 {
    Point3::new(x, y, z)
}

fn array(p: Point3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

impl Fits {
    /// The control points of the spline interpolating `points`, or none if its system is
    /// singular: the elimination for their number replayed on them, the same operations in
    /// the same order as eliminating the matrix with them beside it, so the same bits.
    fn control(&mut self, points: &[[f64; 3]]) -> Option<Vec<[f64; 3]>> {
        let n = points.len();
        let columns = self.eliminations.entry(n).or_insert_with(|| eliminate(n)).as_ref()?;
        let mut out = points.to_vec();
        for (col, column) in columns.iter().enumerate() {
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

    /// The spline through `points`, or none if they have no unique one.
    pub(crate) fn curve(&mut self, points: &[Point3]) -> Option<BSplineCurve<Point3>> {
        let c = self.control(&points.iter().copied().map(array).collect::<Vec<_>>())?;
        let knots = KnotVec::from(knots(points.len()));
        BSplineCurve::try_new(knots, c.into_iter().map(point3).collect()).ok()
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
        Some(([knots(nu), knots(nv)], controls))
    }

    /// [`Fits::net`] as truck's surface.
    pub(crate) fn surface(&mut self, grid: &[Vec<Point3>]) -> Option<BSplineSurface<Point3>> {
        let grid: Vec<Vec<[f64; 3]>> =
            grid.iter().map(|row| row.iter().copied().map(array).collect()).collect();
        let ([u, v], controls) = self.net(&grid)?;
        let controls = controls.into_iter().map(|r| r.into_iter().map(point3).collect()).collect();
        BSplineSurface::try_new((KnotVec::from(u), KnotVec::from(v)), controls).ok()
    }

    /// The edge of `node` from `front` to `back` along the spline through `points`, which
    /// run from the one's point to the other's.
    pub(crate) fn edge(
        &mut self,
        node: NodeId,
        front: &Vertex,
        back: &Vertex,
        points: &[Point3],
    ) -> Result<Edge, BrepError> {
        let spline = self.curve(points).ok_or(BrepError::Fit { node })?;
        Edge::try_new(front, back, Curve::BSplineCurve(spline))
            .map_err(|e| BrepError::Topology { node, source: e.into() })
    }

    /// The face of `node` on the spline through `grid`, bounded by `wire`: v = 0, u = 1,
    /// v = 1 backwards and u = 0 backwards, each edge the spline through the grid's boundary
    /// row or column, as the surface's own boundaries are.
    pub(crate) fn face(
        &mut self,
        node: NodeId,
        wire: Wire,
        grid: &[Vec<Point3>],
    ) -> Result<Face, BrepError> {
        let surface = self.surface(grid).ok_or(BrepError::Fit { node })?;
        Face::try_new(vec![wire], Surface::BSplineSurface(surface))
            .map_err(|e| BrepError::Topology { node, source: e.into() })
    }
}

#[cfg(test)]
mod tests {
    use super::{Fits, SINGULAR, basis, degree, knots, parameter};
    use truck_modeling::{ParametricCurve, Point3};

    /// The control points by Gauss–Jordan elimination of the matrix with `points` beside
    /// it, each time: what replaying the recorded elimination must give, bit for bit.
    fn eliminated_with(points: &[[f64; 3]]) -> Option<Vec<[f64; 3]>> {
        let n = points.len();
        let k = knots(n);
        let mut rows: Vec<(Vec<f64>, [f64; 3])> = points
            .iter()
            .enumerate()
            .map(|(i, p)| (basis(&k, degree(n), parameter(i, n)), *p))
            .collect();
        for col in 0..n {
            let pivot = (col..n).max_by(|x, y| {
                let at = |r: &usize| rows[*r].0[col].abs();
                at(x).total_cmp(&at(y))
            })?;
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
        Some(rows.into_iter().map(|(_, b)| b).collect())
    }

    /// Replaying the elimination recorded for a number of points gives the bits eliminating
    /// with the points beside it does, for 2 to 130 points of a sequence of its own, each
    /// number replayed on a second set of points too.
    #[test]
    fn a_replayed_elimination_gives_the_same_bits() {
        let mut fits = Fits::default();
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            f64::from(u32::try_from(state >> 40).unwrap_or(0)) / 1000.0 - 8000.0
        };
        for n in (2..=130).chain(2..=130) {
            let points: Vec<[f64; 3]> = (0..n).map(|_| [next(), next(), next()]).collect();
            let bits = |c: Option<Vec<[f64; 3]>>| {
                c.map(|c| c.iter().flat_map(|p| p.map(f64::to_bits)).collect::<Vec<_>>())
            };
            let expected = bits(eliminated_with(&points));
            assert!(expected.is_some(), "{n} points: singular");
            assert_eq!(bits(fits.control(&points)), expected, "{n} points");
        }
    }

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
        let c = Fits::default().curve(&points).expect("the system is regular");
        for (i, p) in points.iter().enumerate() {
            let q = c.subs(f64::from(u32::try_from(i).unwrap()) / 6.0);
            assert!((q.x - p.x).abs() + (q.y - p.y).abs() + (q.z - p.z).abs() < 1e-9, "{i}");
        }
    }
}
