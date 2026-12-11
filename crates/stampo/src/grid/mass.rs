//! A solid's mass properties from its grid (ARCHITECTURE.md §5.1, ADR-0047): its volume,
//! its centroid and its inertia tensor about the centroid, at unit density, and its surface
//! area.
//!
//! Each voxel counts the share clamp(½ − φ/h, 0, 1) of its cube, the share a plane at φ from
//! its centre leaves inside; a tile inside counts whole. The moments are summed in voxel
//! coordinates about the first region's origin, in the grid's order, then carried to the
//! world by the grid's transform.

use brodo::grid::Grid;
use brodo::hermite::Hermite;

use super::OpError;
use super::qef::dc_mesh;

/// A matrix of three rows.
pub type Matrix3 = [[f64; 3]; 3];

/// A solid's mass properties at unit density: multiply the volume and the inertia by the
/// density for its mass and its inertia.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MassProperties {
    /// The volume, in the SDF's unit cubed.
    pub volume: f64,
    /// The centre of mass, in world coordinates.
    pub centroid: [f64; 3],
    /// The inertia tensor about the centroid, ∫ (|r|² I − r rᵀ) dV: the moments of inertia
    /// on its diagonal, the products negated off it.
    pub inertia: Matrix3,
}

/// Moments in voxel coordinates: the weight, its first moment and its second about `origin`.
struct Sums {
    origin: [f64; 3],
    weight: f64,
    first: [f64; 3],
    second: Matrix3,
}

impl Sums {
    /// Adds a cube of `edge` voxels centred at `centre`, weighted by `w`.
    fn add(&mut self, centre: [f64; 3], edge: f64, w: f64) {
        let volume = w * edge * edge * edge;
        let d = [0, 1, 2].map(|a| centre[a] - self.origin[a]);
        self.weight += volume;
        for i in 0..3 {
            self.first[i] += volume * d[i];
            for j in 0..3 {
                self.second[i][j] += volume * d[i] * d[j];
            }
            self.second[i][i] += volume * edge * edge / 12.0;
        }
    }
}

/// The voxel's share inside, a plane at `phi` from its centre: clamp(½ − φ/h, 0, 1).
fn share(phi: f64, h: f64) -> f64 {
    (0.5 - phi / h).clamp(0.0, 1.0)
}

/// The mass properties of the solid `grid` holds, at unit density, `a` taking voxel indices
/// to world coordinates as `GridMeta::transform` does (ADR-0047).
///
/// # Errors
///
/// [`OpError::NoVolume`] if the grid holds nothing inside; brodo's errors from reading the
/// grid. The background, outside, counts nothing: evaluation sets it past the band.
pub(crate) fn properties(grid: &Grid<f32>, a: [[f64; 4]; 3]) -> Result<MassProperties, OpError> {
    let field = grid.field();
    let linear: Matrix3 = [0, 1, 2].map(|i| [a[i][0], a[i][1], a[i][2]]);
    let det = determinant(&linear);
    let h = det.abs().cbrt();
    let t = grid.topology();
    // About the first leaf's origin, so that the sums stay near the solid.
    let first = t.leaf_numbers().next().map(|n| t.leaf_origin(n)).transpose()?;
    let origin = first.unwrap_or([0; 3]).map(f64::from);
    let mut sums = Sums { origin, weight: 0.0, first: [0.0; 3], second: [[0.0; 3]; 3] };
    for n in t.leaf_numbers() {
        for (v, value) in t.leaf_voxels(n)?.zip(field.leaf(t, n)?) {
            let w = share(f64::from(*value), h);
            if w > 0.0 {
                sums.add(v.map(|i| f64::from(i) + 0.5), 1.0, w);
            }
        }
    }
    for n in t.tile_numbers() {
        let (level, o) = t.tile(n)?;
        let w = share(f64::from(field.tile(t, n)?), h);
        if w > 0.0 {
            let e = f64::from(level.edge());
            sums.add(o.map(|i| f64::from(i) + 0.5 * e), e, w);
        }
    }
    if sums.weight <= 0.0 {
        return Err(OpError::NoVolume);
    }
    Ok(to_world(&sums, &a, &linear, det))
}

/// The surface area of the Hermite-QEF Dual Contouring mesh `hermite` makes, `a` taking
/// voxel indices to world coordinates, in the world's unit squared (ADR-0045, ADR-0047).
///
/// # Errors
///
/// [`OpError::NoVolume`] if the QEF mesh has no triangles, [`OpError::MeshTooLarge`] if the
/// mesh overflows `u32` vertex indices or `i32` cell coordinates, and brodo's errors from
/// reading the Hermite grid.
pub(crate) fn area(hermite: &Hermite, a: &[[f64; 4]; 3]) -> Result<f64, OpError> {
    let h = voxel_volume(a).cbrt();
    let mesh = dc_mesh(hermite, h)?;
    if mesh.triangles.is_empty() {
        return Err(OpError::NoVolume);
    }
    let mut area = 0.0;
    for tri in &mesh.triangles {
        let [p, q, r] = tri.map(|i| mesh.vertices[i as usize]);
        let e1 = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let e2 = [r[0] - p[0], r[1] - p[1], r[2] - p[2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        area += 0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    }
    Ok(area)
}

/// The moments in voxel coordinates carried to the world by x = A u + t.
fn to_world(sums: &Sums, a: &[[f64; 4]; 3], linear: &Matrix3, det: f64) -> MassProperties {
    let w = sums.weight;
    let mean = [0, 1, 2].map(|i| sums.first[i] / w);
    // About the centroid, in voxel coordinates.
    let mut c = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            c[i][j] = sums.second[i][j] - w * mean[i] * mean[j];
        }
    }
    let u = [0, 1, 2].map(|i| sums.origin[i] + mean[i]);
    let centroid = [0, 1, 2].map(|i| (0..3).map(|k| linear[i][k] * u[k]).sum::<f64>() + a[i][3]);
    let scale = det.abs();
    // A C Aᵀ |det A|, the covariance in the world.
    let mut world = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let mut s = 0.0;
            for k in 0..3 {
                for l in 0..3 {
                    s += linear[i][k] * c[k][l] * linear[j][l];
                }
            }
            world[i][j] = s * scale;
        }
    }
    let trace = world[0][0] + world[1][1] + world[2][2];
    let mut inertia = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            inertia[i][j] = if i == j { trace } else { 0.0 } - world[i][j];
        }
    }
    MassProperties { volume: w * scale, centroid, inertia }
}

fn determinant(m: &Matrix3) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

/// The world-space volume of one voxel under an SDF's grid transform (`|det A|`).
pub(crate) fn voxel_volume(a: &[[f64; 4]; 3]) -> f64 {
    let linear: Matrix3 = [0, 1, 2].map(|i| [a[i][0], a[i][1], a[i][2]]);
    determinant(&linear).abs()
}

#[cfg(test)]
mod tests {
    use super::Sums;

    /// A cube of edge e about its own centre holds ∫ x² dV = e⁵/12 on each axis and nothing
    /// off it, by integrating x² over [−e/2, e/2] times e² for the other two: a tile of eight
    /// voxels, 341.33…, against 0 if the cube's own part were left out.
    #[test]
    fn a_cube_s_second_moment_is_its_own() {
        let e = 8.0_f64;
        let mut sums =
            Sums { origin: [3.0, -2.0, 5.0], weight: 0.0, first: [0.0; 3], second: [[0.0; 3]; 3] };
        sums.add([3.0, -2.0, 5.0], e, 1.0);
        let want = e.powi(5) / 12.0;
        for i in 0..3 {
            for j in 0..3 {
                let w = if i == j { want } else { 0.0 };
                assert!(
                    (sums.second[i][j] - w).abs() <= 1e-12 * want,
                    "the second moment's ({i}, {j}): {}",
                    sums.second[i][j]
                );
            }
        }
        assert!((sums.weight - e.powi(3)).abs() <= 1e-12 * e.powi(3), "the volume {}", sums.weight);
    }
}
