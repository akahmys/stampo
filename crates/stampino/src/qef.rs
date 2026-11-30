//! Hermite-derived Dual Contouring (QEF) surface reconstruction and Euclidean redistancing
//! (ARCHITECTURE.md §5.1, ADR-0045).
//!
//! Given `Sdf::hermite` (crossings and unit normals on voxel-corner edges `v · h`), each dual
//! cell `[c, c + 1]³` solves the 3×3 quadratic error function about its crossings' mass point
//! by Jacobi eigendecomposition with eigenvalue threshold `EIGEN_THRESHOLD` (singular value
//! `0.1 · σ_max`, Ju et al. 2002). Vertices with RMS plane residual at most `RELAXED_RMS` are
//! kept up to `RELAXED_LIMIT` past the unit cell so rotated sharp corners stay accurate;
//! others are clamped to `[0, 1]³`.

use std::collections::BTreeMap;

use brodo::accessor::ValueAccessor;
use brodo::hermite::Hermite;
use brodo::tree::Axis;
use stampino_param::{Graph, NodeId};

use crate::error::EvalError;
use crate::layers::{LEAF_EDGE, sampled};
use crate::mesh::{Mesh, world};
use crate::offset::{Nearest, prune};
use crate::repair::repair_mesh;
use crate::vector::dot;
use crate::{Sdf, Settings, evaluate};

/// Eigenvalue threshold relative to the largest eigenvalue (`0.1²`, singular value `0.1`).
const EIGEN_THRESHOLD: f64 = 1e-2;
/// How far past the unit cell `[0, 1]³` a low-residual QEF vertex may sit.
const RELAXED_LIMIT: f64 = 0.5;
/// Maximum RMS plane residual (in cell units) to accept a vertex outside `[0, 1]³`.
const RELAXED_RMS: f64 = 1e-3;
/// Maximum Jacobi sweeps for the 3×3 symmetric eigensolver.
const JACOBI_SWEEPS: usize = 30;
/// Off-diagonal stopping tolerance for Jacobi sweeps.
const JACOBI_TOL: f64 = 1e-15;

type Sample = ([f64; 3], [f64; 3]);
type Quad = [[i32; 3]; 4];
type CellSamples = BTreeMap<[i32; 3], Vec<Sample>>;

/// Re-evaluates `root` of `graph` into a narrow-band Euclidean SDF via its Hermite-QEF
/// surface (ARCHITECTURE.md §5.1, ADR-0045).
///
/// Unlike [`evaluate`], whose CSG `min`/`max` field is shallower than Euclidean distance near
/// union seams and difference rims, every voxel value here is the distance to the solid's
/// Hermite-QEF boundary surface, signed by φ and clamped to the band.
///
/// Error is bounded by the voxel spacing `h`: `f32` rounding on resolved axis-aligned flat
/// edges, O(h²) on smooth curved surfaces, and O(h) on rotated sub-cell corners and features
/// thinner than `h`.
///
/// # Errors
///
/// Those of [`evaluate`] (with Hermite data enabled), [`EvalError::MeshTooLarge`] if the QEF
/// mesh overflows `u32` vertex indices or `i32` cell coordinates, and brodo's grid errors.
pub fn redistance(graph: &Graph, root: NodeId, settings: &Settings) -> Result<Sdf, EvalError> {
    let keep_hermite = settings.hermite_steps().is_some();
    let eval_settings = settings.ensure_hermite();
    let sdf = evaluate(graph, root, &eval_settings)?;
    let hermite = sdf.hermite.as_ref().ok_or(EvalError::MeshTooLarge)?;
    let h = settings.voxel_size();
    let band = settings.band_width();
    let reach = band + h;
    let mesh = dc_mesh(hermite, h)?;
    let nearest = Nearest::new(mesh, LEAF_EDGE as f64 * h);
    let mut grid = sdf.grid.clone();
    let original = &sdf.grid;
    let meta = &sdf.meta;
    grid.par_update_leaves(|t, n, out| -> Result<(), EvalError> {
        let mut at = ValueAccessor::new(original.topology(), original.field())?;
        for (v, value) in t.leaf_voxels(n)?.zip(out.iter_mut()) {
            let before = f64::from(at.get(v));
            let unsigned = nearest.distance(world(&meta.transform, v.map(f64::from)), reach);
            let d = if before < 0.0 { -unsigned } else { unsigned };
            *value = sampled(d, band)?;
        }
        Ok(())
    })?;
    prune(&mut grid, band)?;
    Ok(Sdf { grid, meta: sdf.meta, hermite: if keep_hermite { sdf.hermite } else { None } })
}

/// Builds a closed, sharp-feature-preserving Dual Contouring (QEF) triangle mesh from
/// `sdf`'s Hermite data (ARCHITECTURE.md §5.1, ADR-0049).
///
/// Each dual cell solves the 3×3 QEF about its crossings' mass point, splits each quad along
/// the diagonal with better normal alignment, and locally relaxes any vertex belonging to a
/// degenerate or self-intersecting triangle toward its cell's mass point.
///
/// # Errors
///
/// [`EvalError::NoHermite`] if `sdf` holds no Hermite data; [`EvalError::MeshTooLarge`] if
/// vertices overflow `u32` or a cell overflows `i32`; brodo's errors from reading Hermite
/// data.
pub fn dual_contouring(sdf: &Sdf) -> Result<Mesh, EvalError> {
    let hermite = sdf.hermite.as_ref().ok_or(EvalError::NoHermite)?;
    let h = sdf.meta.transform[0][0];
    let (cell_samples, raw_quads) = collect_crossings(hermite)?;
    let mut indices: BTreeMap<[i32; 3], u32> = BTreeMap::new();
    let mut vertices = Vec::with_capacity(cell_samples.len());
    let mut mass = Vec::with_capacity(cell_samples.len());
    for (cell, samples) in &cell_samples {
        let idx = u32::try_from(vertices.len()).map_err(|_| EvalError::MeshTooLarge)?;
        indices.insert(*cell, idx);
        let (m, u) = solve_qef_with_mass(*cell, samples);
        let to_w = |p: [f64; 3]| {
            [
                (f64::from(cell[0]) + p[0]) * h,
                (f64::from(cell[1]) + p[1]) * h,
                (f64::from(cell[2]) + p[2]) * h,
            ]
        };
        mass.push(to_w(m));
        vertices.push(to_w(u));
    }
    let mut quads = Vec::with_capacity(raw_quads.len());
    for q in raw_quads {
        quads.push([
            *indices.get(&q[0]).ok_or(EvalError::MeshTooLarge)?,
            *indices.get(&q[1]).ok_or(EvalError::MeshTooLarge)?,
            *indices.get(&q[2]).ok_or(EvalError::MeshTooLarge)?,
            *indices.get(&q[3]).ok_or(EvalError::MeshTooLarge)?,
        ]);
    }
    Ok(repair_mesh(vertices, &mass, &quads, h))
}

/// Builds a sharp-feature-preserving Dual Contouring triangle mesh from `hermite` at voxel
/// spacing `h` (ADR-0045).
pub(crate) fn dc_mesh(hermite: &Hermite, h: f64) -> Result<Mesh, EvalError> {
    let (cell_samples, quads) = collect_crossings(hermite)?;
    let mut indices: BTreeMap<[i32; 3], u32> = BTreeMap::new();
    let mut vertices = Vec::with_capacity(cell_samples.len());
    for (cell, samples) in &cell_samples {
        let idx = u32::try_from(vertices.len()).map_err(|_| EvalError::MeshTooLarge)?;
        indices.insert(*cell, idx);
        let u = solve_qef(*cell, samples);
        vertices.push([
            (f64::from(cell[0]) + u[0]) * h,
            (f64::from(cell[1]) + u[1]) * h,
            (f64::from(cell[2]) + u[2]) * h,
        ]);
    }
    let mut triangles = Vec::with_capacity(quads.len().saturating_mul(2));
    for quad in quads {
        let [i0, i1, i2, i3] = [
            *indices.get(&quad[0]).ok_or(EvalError::MeshTooLarge)?,
            *indices.get(&quad[1]).ok_or(EvalError::MeshTooLarge)?,
            *indices.get(&quad[2]).ok_or(EvalError::MeshTooLarge)?,
            *indices.get(&quad[3]).ok_or(EvalError::MeshTooLarge)?,
        ];
        triangles.push([i0, i1, i2]);
        triangles.push([i0, i2, i3]);
    }
    Ok(Mesh { vertices, triangles })
}

/// Collects every Hermite crossing into its four incident dual cells and emits its quad.
fn collect_crossings(hermite: &Hermite) -> Result<(CellSamples, Vec<Quad>), EvalError> {
    let t = hermite.topology();
    let mut cell_samples: CellSamples = BTreeMap::new();
    let mut quads = Vec::new();
    for n in t.leaf_numbers() {
        let signs = hermite.signs().leaf(t, n)?;
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                let Some(c) = hermite.crossings().get(n, a, i) else {
                    continue;
                };
                let mut pos = [f64::from(v[0]), f64::from(v[1]), f64::from(v[2])];
                pos[axis] += f64::from(c.fraction);
                let normal = c.normal.map(f64::from);
                let quad = edge_quad(v, axis, signs[i] == 1)?;
                for cell in quad {
                    cell_samples.entry(cell).or_default().push((pos, normal));
                }
                quads.push(quad);
            }
        }
    }
    Ok((cell_samples, quads))
}

/// The four dual cells around edge `(v, axis)`, ordered counter-clockwise seen from outside.
fn edge_quad(v: [i32; 3], axis: usize, inside: bool) -> Result<Quad, EvalError> {
    let x1 = v[0].checked_sub(1).ok_or(EvalError::MeshTooLarge)?;
    let y1 = v[1].checked_sub(1).ok_or(EvalError::MeshTooLarge)?;
    let z1 = v[2].checked_sub(1).ok_or(EvalError::MeshTooLarge)?;
    let mut quad = match axis {
        0 => [[v[0], y1, z1], [v[0], v[1], z1], [v[0], v[1], v[2]], [v[0], y1, v[2]]],
        1 => [[x1, v[1], z1], [x1, v[1], v[2]], [v[0], v[1], v[2]], [v[0], v[1], z1]],
        _ => [[x1, y1, v[2]], [v[0], y1, v[2]], [v[0], v[1], v[2]], [x1, v[1], v[2]]],
    };
    if !inside {
        quad.reverse();
    }
    Ok(quad)
}

/// Solves the 3×3 QEF for `cell` in unit-cell coordinates `[0, 1]³`.
fn solve_qef(cell: [i32; 3], samples: &[Sample]) -> [f64; 3] {
    solve_qef_with_mass(cell, samples).1
}

/// Solves the 3×3 QEF for `cell`, returning `(mass_point, qef_vertex)` in unit-cell coordinates.
fn solve_qef_with_mass(cell: [i32; 3], samples: &[Sample]) -> ([f64; 3], [f64; 3]) {
    let c0 = [f64::from(cell[0]), f64::from(cell[1]), f64::from(cell[2])];
    let mass = mass_point(c0, samples);
    let (a_mat, b_vec) = normal_equations(c0, mass, samples);
    let (evals, evecs) = jacobi_eigen_3x3(a_mat);
    let max_eval = evals[0].max(evals[1]).max(evals[2]);
    let threshold = EIGEN_THRESHOLD * max_eval;
    let mut x = [0.0; 3];
    if max_eval > 0.0 {
        for j in 0..3 {
            if evals[j] > threshold {
                let v = [evecs[0][j], evecs[1][j], evecs[2][j]];
                let coeff = dot(v, b_vec) / evals[j];
                for r in 0..3 {
                    x[r] += coeff * v[r];
                }
            }
        }
    }
    let u = [mass[0] + x[0], mass[1] + x[1], mass[2] + x[2]];
    let lo = -RELAXED_LIMIT;
    let hi = 1.0 + RELAXED_LIMIT;
    let placed = if u.iter().all(|&v| (lo..=hi).contains(&v))
        && rms_residual(c0, u, samples) <= RELAXED_RMS
    {
        u
    } else {
        u.map(|v| v.clamp(0.0, 1.0))
    };
    (mass, placed)
}

/// The mean of `samples`' positions in local cell coordinates relative to `c0`.
fn mass_point(c0: [f64; 3], samples: &[Sample]) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for &(pos, _) in samples {
        for a in 0..3 {
            sum[a] += pos[a] - c0[a];
        }
    }
    let k = samples.len() as f64;
    if k > 0.0 { sum.map(|v| v / k) } else { [0.5; 3] }
}

/// Builds the shifted normal equations `A x = b` about `mass` for `samples`.
fn normal_equations(c0: [f64; 3], mass: [f64; 3], samples: &[Sample]) -> ([[f64; 3]; 3], [f64; 3]) {
    let mut a_mat = [[0.0; 3]; 3];
    let mut b_vec = [0.0; 3];
    for &(pos, n) in samples {
        let du = [pos[0] - c0[0] - mass[0], pos[1] - c0[1] - mass[1], pos[2] - c0[2] - mass[2]];
        let d = dot(n, du);
        for r in 0..3 {
            b_vec[r] += d * n[r];
            for col in 0..3 {
                a_mat[r][col] += n[r] * n[col];
            }
        }
    }
    (a_mat, b_vec)
}

/// RMS plane residual of `u` (in local cell coordinates) across `samples`.
fn rms_residual(c0: [f64; 3], u: [f64; 3], samples: &[Sample]) -> f64 {
    let mut sq = 0.0;
    for &(pos, n) in samples {
        let diff = [u[0] - (pos[0] - c0[0]), u[1] - (pos[1] - c0[1]), u[2] - (pos[2] - c0[2])];
        let r = dot(n, diff);
        sq += r * r;
    }
    let k = samples.len() as f64;
    if k > 0.0 { (sq / k).sqrt() } else { 0.0 }
}

/// Jacobi eigendecomposition of a 3×3 symmetric matrix; column `j` of `v` is eigenvector `j`.
fn jacobi_eigen_3x3(mut a: [[f64; 3]; 3]) -> ([f64; 3], [[f64; 3]; 3]) {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..JACOBI_SWEEPS {
        let (mut p, mut q, mut max_off) = (0, 1, a[0][1].abs());
        for (i, j) in [(0, 2), (1, 2)] {
            if a[i][j].abs() > max_off {
                (p, q, max_off) = (i, j, a[i][j].abs());
            }
        }
        if max_off < JACOBI_TOL {
            break;
        }
        jacobi_rotate(&mut a, &mut v, p, q);
    }
    ([a[0][0], a[1][1], a[2][2]], v)
}

/// Applies one Jacobi rotation zeroing `a[p][q]`.
fn jacobi_rotate(a: &mut [[f64; 3]; 3], v: &mut [[f64; 3]; 3], p: usize, q: usize) {
    let (app, aqq, apq) = (a[p][p], a[q][q], a[p][q]);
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
            let (arp, arq) = (a[r][p], a[r][q]);
            a[r][p] = c * arp - s * arq;
            a[p][r] = a[r][p];
            a[r][q] = s * arp + c * arq;
            a[q][r] = a[r][q];
        }
        let (vrp, vrq) = (v[r][p], v[r][q]);
        v[r][p] = c * vrp - s * vrq;
        v[r][q] = s * vrp + c * vrq;
    }
}
