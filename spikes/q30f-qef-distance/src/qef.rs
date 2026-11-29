//! Dual Contouring with QEF from `brodo::hermite::Hermite` (Q30f spike).

use std::collections::BTreeMap;

use brodo::hermite::Hermite;
use brodo::tree::Axis;
use stampino::mesh::Mesh;

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// How a cell's QEF vertex is bounded relative to its unit cell `[0, 1]^3`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum QefMode {
    /// M1: clamp each coordinate to `[0.0, 1.0]`.
    Clamped,
    /// M2: allow `[-0.5, 1.5]^3` when RMS plane residual <= 1e-3, else clamp to `[0.0, 1.0]`.
    Relaxed,
}

/// Build a Dual Contouring triangle mesh from `hermite` at voxel spacing `h`.
///
/// Hermite lattice points sit at voxel corners `v * h` (ARCHITECTURE.md §5.4). Each dual
/// cell `c` spans `[c, c + 1]^3` in corner coordinates.
pub fn dc_mesh(hermite: &Hermite, h: f64, mode: QefMode) -> Result<Mesh, BoxError> {
    let t = hermite.topology();
    let mut cell_samples: BTreeMap<[i32; 3], Vec<([f64; 3], [f64; 3])>> = BTreeMap::new();
    let mut quads: Vec<[[i32; 3]; 4]> = Vec::new();

    for n in t.leaf_numbers() {
        let signs = hermite.signs().leaf(t, n)?;
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                let Some(c) = hermite.crossings().get(n, a, i) else {
                    continue;
                };
                let inside = signs[i] == 1;
                let mut pos = [f64::from(v[0]), f64::from(v[1]), f64::from(v[2])];
                pos[axis] += f64::from(c.fraction);
                let normal = c.normal.map(f64::from);

                let mut quad = match axis {
                    0 => [
                        [v[0], v[1] - 1, v[2] - 1],
                        [v[0], v[1], v[2] - 1],
                        [v[0], v[1], v[2]],
                        [v[0], v[1] - 1, v[2]],
                    ],
                    1 => [
                        [v[0] - 1, v[1], v[2] - 1],
                        [v[0] - 1, v[1], v[2]],
                        [v[0], v[1], v[2]],
                        [v[0], v[1], v[2] - 1],
                    ],
                    _ => [
                        [v[0] - 1, v[1] - 1, v[2]],
                        [v[0], v[1] - 1, v[2]],
                        [v[0], v[1], v[2]],
                        [v[0] - 1, v[1], v[2]],
                    ],
                };
                if !inside {
                    quad.reverse();
                }
                for cell in quad {
                    cell_samples.entry(cell).or_default().push((pos, normal));
                }
                quads.push(quad);
            }
        }
    }

    let mut indices: BTreeMap<[i32; 3], u32> = BTreeMap::new();
    let mut vertices = Vec::with_capacity(cell_samples.len());
    for (cell, samples) in &cell_samples {
        let idx = u32::try_from(vertices.len())?;
        indices.insert(*cell, idx);
        let u = solve_qef(*cell, samples, mode);
        vertices.push([
            (f64::from(cell[0]) + u[0]) * h,
            (f64::from(cell[1]) + u[1]) * h,
            (f64::from(cell[2]) + u[2]) * h,
        ]);
    }

    let mut triangles = Vec::with_capacity(quads.len() * 2);
    for quad in quads {
        let i0 = indices[&quad[0]];
        let i1 = indices[&quad[1]];
        let i2 = indices[&quad[2]];
        let i3 = indices[&quad[3]];
        triangles.push([i0, i1, i2]);
        triangles.push([i0, i2, i3]);
    }
    Ok(Mesh { vertices, triangles })
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn solve_qef(cell: [i32; 3], samples: &[([f64; 3], [f64; 3])], mode: QefMode) -> [f64; 3] {
    let k = samples.len() as f64;
    let c0 = [f64::from(cell[0]), f64::from(cell[1]), f64::from(cell[2])];
    let mut mass = [0.0; 3];
    for &(pos, _) in samples {
        for a in 0..3 {
            mass[a] += pos[a] - c0[a];
        }
    }
    for a in 0..3 {
        mass[a] /= k;
    }

    // Normal equations shifted to mass point: A x = b, where x = u - mass.
    let mut a_mat = [[0.0; 3]; 3];
    let mut b_vec = [0.0; 3];
    for &(pos, n) in samples {
        let du = [pos[0] - c0[0] - mass[0], pos[1] - c0[1] - mass[1], pos[2] - c0[2] - mass[2]];
        let d = dot3(n, du);
        for r in 0..3 {
            b_vec[r] += d * n[r];
            for col in 0..3 {
                a_mat[r][col] += n[r] * n[col];
            }
        }
    }

    let (evals, evecs) = jacobi_eigen_3x3(a_mat);
    let max_eval = evals[0].max(evals[1]).max(evals[2]);
    // Singular value threshold 1e-3 * sigma_max => eigenvalue threshold 1e-6 * lambda_max.
    let threshold = 1e-6 * max_eval;
    let mut x = [0.0; 3];
    if max_eval > 0.0 {
        for j in 0..3 {
            if evals[j] > threshold {
                let v = [evecs[0][j], evecs[1][j], evecs[2][j]];
                let coeff = dot3(v, b_vec) / evals[j];
                for r in 0..3 {
                    x[r] += coeff * v[r];
                }
            }
        }
    }

    let u = [mass[0] + x[0], mass[1] + x[1], mass[2] + x[2]];
    let clamped = u.map(|v| v.clamp(0.0, 1.0));
    match mode {
        QefMode::Clamped => clamped,
        QefMode::Relaxed => {
            let in_relaxed = u.iter().all(|&v| (-0.5..=1.5).contains(&v));
            if !in_relaxed {
                return clamped;
            }
            let mut sq_err = 0.0;
            for &(pos, n) in samples {
                let diff = [
                    u[0] - (pos[0] - c0[0]),
                    u[1] - (pos[1] - c0[1]),
                    u[2] - (pos[2] - c0[2]),
                ];
                let r = dot3(n, diff);
                sq_err += r * r;
            }
            let rms = (sq_err / k).sqrt();
            if rms <= 1e-3 { u } else { clamped }
        }
    }
}

/// Jacobi eigendecomposition of a 3x3 symmetric matrix. Returns `(eigenvalues, V)` where
/// column `j` of `V` is the unit eigenvector for `eigenvalues[j]`.
fn jacobi_eigen_3x3(mut a: [[f64; 3]; 3]) -> ([f64; 3], [[f64; 3]; 3]) {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..30 {
        let mut p = 0;
        let mut q = 1;
        let mut max_off = a[0][1].abs();
        for (i, j) in [(0, 2), (1, 2)] {
            if a[i][j].abs() > max_off {
                max_off = a[i][j].abs();
                p = i;
                q = j;
            }
        }
        if max_off < 1e-15 {
            break;
        }
        let app = a[p][p];
        let aqq = a[q][q];
        let apq = a[p][q];
        let tau = (aqq - app) / (2.0 * apq);
        let t = if tau >= 0.0 {
            1.0 / (tau + (1.0 + tau * tau).sqrt())
        } else {
            -1.0 / (-tau + (1.0 + tau * tau).sqrt())
        };
        let c = 1.0 / (1.0 + t * t).sqrt();
        let s = t * c;

        a[p][p] = app - t * apq;
        a[q][q] = aqq + t * apq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        for r in 0..3 {
            if r != p && r != q {
                let arp = a[r][p];
                let arq = a[r][q];
                a[r][p] = c * arp - s * arq;
                a[p][r] = a[r][p];
                a[r][q] = s * arp + c * arq;
                a[q][r] = a[r][q];
            }
        }
        for r in 0..3 {
            let vrp = v[r][p];
            let vrq = v[r][q];
            v[r][p] = c * vrp - s * vrq;
            v[r][q] = s * vrp + c * vrq;
        }
    }
    ([a[0][0], a[1][1], a[2][2]], v)
}
