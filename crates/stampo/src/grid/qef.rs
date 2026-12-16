//! Hermite-derived Dual Contouring (QEF) surface reconstruction and Euclidean redistancing
//! (ARCHITECTURE.md §5.1, ADR-0045).
//!
//! Given Hermite data (crossings and unit normals on voxel-corner edges `v · h`), each dual
//! cell `[c, c + 1]³` solves the 3×3 quadratic error function about its crossings' mass point
//! by Jacobi eigendecomposition with eigenvalue threshold `EIGEN_THRESHOLD` (singular value
//! `0.1 · σ_max`, Ju et al. 2002). Vertices with RMS plane residual at most `RELAXED_RMS` are
//! kept up to `RELAXED_LIMIT` past the unit cell so rotated sharp corners stay accurate;
//! others are clamped to `[0, 1]³`.

use std::collections::BTreeMap;

use brodo::accessor::ValueAccessor;
use brodo::grid::Grid;
use brodo::hermite::Hermite;
use brodo::tree::Axis;

use super::layers::{LEAF_EDGE, prune, sampled};
use super::mesh::{Mesh, world};
use super::nearest::Nearest;
use super::repair::repair_mesh;
use super::vector::{cross, dot, length, sub};
use super::{Lattice, OpError};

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

/// `grid` redistanced via its Hermite-QEF surface built from `hermite` (ARCHITECTURE.md
/// §5.1, ADR-0045): every leaf voxel's value the distance to that surface, signed by
/// `grid`'s φ and clamped to the band, and a leaf holding no voxel within the band made a
/// tile or left to the background.
///
/// Error is bounded by the voxel spacing `h`: `f32` rounding on resolved axis-aligned flat
/// edges, O(h²) on smooth curved surfaces, and O(h) on rotated sub-cell corners and features
/// thinner than `h`.
///
/// # Errors
///
/// [`OpError::MeshTooLarge`] if the QEF mesh overflows `u32` vertex indices or `i32` cell
/// coordinates, and brodo's grid errors.
pub(crate) fn redistanced(
    original: &Grid<f32>,
    hermite: &Hermite,
    lattice: &Lattice,
) -> Result<Grid<f32>, OpError> {
    let h = lattice.voxel_size();
    let band = lattice.band_width();
    let transform = lattice.voxel_to_world();
    let reach = band + h;
    let mesh = dc_mesh(hermite, h)?;
    let nearest = Nearest::new(mesh, LEAF_EDGE as f64 * h);
    let mut grid = original.clone();
    grid.par_update_leaves(|t, n, out| -> Result<(), OpError> {
        let mut at = ValueAccessor::new(original.topology(), original.field())?;
        for (v, value) in t.leaf_voxels(n)?.zip(out.iter_mut()) {
            let before = f64::from(at.get(v));
            let unsigned = nearest.distance(world(&transform, v.map(f64::from)), reach);
            let d = if before < 0.0 { -unsigned } else { unsigned };
            *value = sampled(d, band)?;
        }
        Ok(())
    })?;
    prune(&mut grid, band)?;
    Ok(grid)
}

/// A closed, sharp-feature-preserving Dual Contouring (QEF) triangle mesh from `hermite` at
/// voxel spacing `h` (ARCHITECTURE.md §5.1, ADR-0049).
///
/// Each dual cell solves the 3×3 QEF about its crossings' mass point, splits each quad along
/// the diagonal with better normal alignment, and locally relaxes any vertex belonging to a
/// degenerate or self-intersecting triangle toward its cell's mass point.
///
/// # Errors
///
/// [`OpError::MeshTooLarge`] if vertices overflow `u32` or a cell overflows `i32`; brodo's
/// errors from reading Hermite data.
pub(crate) fn repaired_mesh(hermite: &Hermite, h: f64) -> Result<Mesh, OpError> {
    let Cells { vertices, mass, quads, .. } = cells(hermite, h)?;
    Ok(repair_mesh(vertices, &mass, &quads, h))
}

/// Builds a sharp-feature-preserving Dual Contouring triangle mesh from `hermite` at voxel
/// spacing `h` (ADR-0045), each quad split on its diagonal from its first corner.
pub(crate) fn dc_mesh(hermite: &Hermite, h: f64) -> Result<Mesh, OpError> {
    let Cells { vertices, quads, .. } = cells(hermite, h)?;
    Ok(Mesh { vertices, triangles: split(&quads) })
}

/// Each quad's two triangles, split on its diagonal from its first corner: quad `k`'s are
/// triangles `2k` and `2k + 1`.
fn split(quads: &[[u32; 4]]) -> Vec<[u32; 3]> {
    let mut triangles = Vec::with_capacity(quads.len().saturating_mul(2));
    for &[i0, i1, i2, i3] in quads {
        triangles.push([i0, i1, i2]);
        triangles.push([i0, i2, i3]);
    }
    triangles
}

/// A piece of a solid's surface whose slope is measured (ADR-0056): a Hermite crossing's
/// place and normal, and the area of its quad in the Dual Contouring mesh the surface area
/// sums (`qef::dc_mesh`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Facet {
    /// Where the surface crosses a voxel edge, in world coordinates.
    pub point: [f64; 3],
    /// The surface's outward unit normal there, the field's gradient, as Hermite data holds it.
    pub normal: [f64; 3],
    /// The area of the crossing's quad: its two triangles split from its first corner.
    pub area: f64,
}

/// Each Hermite crossing of `hermite` as a [`Facet`] at voxel spacing `h`, in Hermite data's
/// order (ADR-0056): the areas are [`dc_mesh`]'s triangles, two to a crossing.
///
/// # Errors
///
/// Those of [`dc_mesh`].
pub(crate) fn facets(hermite: &Hermite, h: f64) -> Result<Vec<Facet>, OpError> {
    Ok(facets_and_mesh(hermite, h)?.0)
}

/// [`facets`] and [`dc_mesh`] from one pass over the dual cells: facet `k`'s quad is the
/// mesh's triangles `2k` and `2k + 1` (ADR-0057).
///
/// # Errors
///
/// Those of [`dc_mesh`].
pub(crate) fn facets_and_mesh(hermite: &Hermite, h: f64) -> Result<(Vec<Facet>, Mesh), OpError> {
    let Cells { vertices, quads, crossings, .. } = cells(hermite, h)?;
    let corner = |i: u32| vertices.get(i as usize).copied().ok_or(OpError::MeshTooLarge);
    let mut out = Vec::with_capacity(quads.len());
    for (&[i0, i1, i2, i3], (pos, normal)) in quads.iter().zip(crossings) {
        let (a, b, c, d) = (corner(i0)?, corner(i1)?, corner(i2)?, corner(i3)?);
        let area =
            0.5 * length(cross(sub(b, a), sub(c, a))) + 0.5 * length(cross(sub(c, a), sub(d, a)));
        out.push(Facet { point: pos.map(|x| x * h), normal, area });
    }
    let triangles = split(&quads);
    Ok((out, Mesh { vertices, triangles }))
}

/// The dual cells of Hermite data, in world coordinates at voxel spacing `h`: each cell's
/// QEF vertex and its crossings' mass point, in the cells' order, and each crossing's quad
/// by its cells' vertices, with the crossing's place in voxel coordinates and its normal.
struct Cells {
    vertices: Vec<[f64; 3]>,
    mass: Vec<[f64; 3]>,
    quads: Vec<[u32; 4]>,
    crossings: Vec<Sample>,
}

/// The dual cells of `hermite` at voxel spacing `h`, as both meshers take them.
///
/// # Errors
///
/// [`OpError::MeshTooLarge`] if the vertices overflow `u32`, a cell overflows `i32`, or a
/// quad's cell holds no crossing; brodo's errors from reading Hermite data.
fn cells(hermite: &Hermite, h: f64) -> Result<Cells, OpError> {
    let (cell_samples, raw_quads, crossings) = collect_crossings(hermite)?;
    let mut indices: BTreeMap<[i32; 3], u32> = BTreeMap::new();
    let mut vertices = Vec::with_capacity(cell_samples.len());
    let mut mass = Vec::with_capacity(cell_samples.len());
    for (cell, samples) in &cell_samples {
        let idx = u32::try_from(vertices.len()).map_err(|_| OpError::MeshTooLarge)?;
        indices.insert(*cell, idx);
        let (m, u) = solve_qef(*cell, samples);
        let world = |p: [f64; 3]| {
            [
                (f64::from(cell[0]) + p[0]) * h,
                (f64::from(cell[1]) + p[1]) * h,
                (f64::from(cell[2]) + p[2]) * h,
            ]
        };
        mass.push(world(m));
        vertices.push(world(u));
    }
    let mut quads = Vec::with_capacity(raw_quads.len());
    for q in raw_quads {
        let index = |cell: &[i32; 3]| indices.get(cell).copied().ok_or(OpError::MeshTooLarge);
        quads.push([index(&q[0])?, index(&q[1])?, index(&q[2])?, index(&q[3])?]);
    }
    Ok(Cells { vertices, mass, quads, crossings })
}

/// Collects every Hermite crossing into its four incident dual cells and emits its quad, and
/// the crossing itself in the quads' order.
fn collect_crossings(hermite: &Hermite) -> Result<(CellSamples, Vec<Quad>, Vec<Sample>), OpError> {
    let t = hermite.topology();
    let mut cell_samples: CellSamples = BTreeMap::new();
    let mut quads = Vec::new();
    let mut crossings = Vec::new();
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
                crossings.push((pos, normal));
            }
        }
    }
    Ok((cell_samples, quads, crossings))
}

/// The four dual cells around edge `(v, axis)`, ordered counter-clockwise seen from outside.
fn edge_quad(v: [i32; 3], axis: usize, inside: bool) -> Result<Quad, OpError> {
    let x1 = v[0].checked_sub(1).ok_or(OpError::MeshTooLarge)?;
    let y1 = v[1].checked_sub(1).ok_or(OpError::MeshTooLarge)?;
    let z1 = v[2].checked_sub(1).ok_or(OpError::MeshTooLarge)?;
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

/// Solves the 3×3 QEF for `cell`, returning `(mass_point, qef_vertex)` in unit-cell
/// coordinates `[0, 1]³`.
fn solve_qef(cell: [i32; 3], samples: &[Sample]) -> ([f64; 3], [f64; 3]) {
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
