//! Cubic B-spline interpolation through points at uniform parameters (of degree n − 1 for
//! n below four), its knots by averaging, solved densely: the global interpolation textbooks state (Piegl and Tiller,
//! The NURBS Book, §9.2.1). truck has none.

use truck_modeling::{BSplineCurve, BSplineSurface, KnotVec, Point3};

const DEGREE: usize = 3;

/// The degree for `n` points.
fn degree(n: usize) -> usize {
    DEGREE.min(n - 1)
}

/// The clamped knots for `n` points at parameters i/(n − 1), by averaging.
pub fn knots(n: usize) -> Vec<f64> {
    let p = degree(n);
    let u: Vec<f64> = (0..n).map(|i| i as f64 / (n - 1) as f64).collect();
    let mut k = vec![0.0; p + 1];
    for j in 1..n - p {
        k.push(u[j..j + p].iter().sum::<f64>() / p as f64);
    }
    k.extend(vec![1.0; p + 1]);
    k
}

/// The B-spline basis function `i` of degree `p` on `knots` at `u`, Cox–de Boor; at u = 1
/// the last function is 1.
fn basis(knots: &[f64], i: usize, p: usize, u: f64) -> f64 {
    if p == 0 {
        let last = u >= 1.0 && knots[i + 1] >= 1.0 && knots[i] < 1.0;
        return if (knots[i] <= u && u < knots[i + 1]) || last { 1.0 } else { 0.0 };
    }
    let left = if knots[i + p] > knots[i] {
        (u - knots[i]) / (knots[i + p] - knots[i]) * basis(knots, i, p - 1, u)
    } else {
        0.0
    };
    let right = if knots[i + p + 1] > knots[i + 1] {
        (knots[i + p + 1] - u) / (knots[i + p + 1] - knots[i + 1]) * basis(knots, i + 1, p - 1, u)
    } else {
        0.0
    };
    left + right
}

/// The control points of the spline interpolating `points`, each a vector of `dim` numbers.
pub fn control(points: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = points.len();
    let k = knots(n);
    let mut a: Vec<Vec<f64>> = (0..n)
        .map(|r| (0..n).map(|c| basis(&k, c, degree(n), r as f64 / (n - 1) as f64)).collect())
        .collect();
    let mut b: Vec<Vec<f64>> = points.to_vec();
    // Gaussian elimination with partial pivoting.
    for col in 0..n {
        let pivot = (col..n).max_by(|x, y| a[*x][col].abs().total_cmp(&a[*y][col].abs())).unwrap();
        a.swap(col, pivot);
        b.swap(col, pivot);
        let top = a[col].clone();
        for row in col + 1..n {
            let f = a[row][col] / top[col];
            for (x, y) in a[row][col..].iter_mut().zip(&top[col..]) {
                *x -= f * y;
            }
            for d in 0..b[row].len() {
                b[row][d] -= f * b[col][d];
            }
        }
    }
    for row in (0..n).rev() {
        for c in row + 1..n {
            for d in 0..b[row].len() {
                b[row][d] -= a[row][c] * b[c][d];
            }
        }
        for d in 0..b[row].len() {
            b[row][d] /= a[row][row];
        }
    }
    b
}

fn to_point(v: &[f64]) -> Point3 {
    Point3::new(v[0], v[1], v[2])
}

/// The spline through `points`.
pub fn curve(points: &[Point3]) -> BSplineCurve<Point3> {
    let rows: Vec<Vec<f64>> = points.iter().map(|p| vec![p.x, p.y, p.z]).collect();
    let c = control(&rows);
    BSplineCurve::new(KnotVec::from(knots(points.len())), c.iter().map(|v| to_point(v)).collect())
}

/// The tensor-product spline through `grid[i][j]`, i along u, j along v: each row interpolated
/// along v, then each column of the rows' controls along u, so that its boundaries are the
/// curves through the grid's boundary rows and columns.
pub fn surface(grid: &[Vec<Point3>]) -> BSplineSurface<Point3> {
    let along_v: Vec<Vec<Vec<f64>>> = grid
        .iter()
        .map(|row| control(&row.iter().map(|p| vec![p.x, p.y, p.z]).collect::<Vec<_>>()))
        .collect();
    let (nu, nv) = (grid.len(), grid[0].len());
    let mut controls = vec![vec![Point3::new(0.0, 0.0, 0.0); nv]; nu];
    for j in 0..nv {
        let column: Vec<Vec<f64>> = (0..nu).map(|i| along_v[i][j].clone()).collect();
        for (i, c) in control(&column).iter().enumerate() {
            controls[i][j] = to_point(c);
        }
    }
    BSplineSurface::new((KnotVec::from(knots(nu)), KnotVec::from(knots(nv))), controls)
}
