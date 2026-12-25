//! A solid's surface area from its Hermite data (ARCHITECTURE.md §5.1, ADR-0047).

use brodo::hermite::Hermite;

use super::OpError;
use super::qef::dc_mesh;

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

fn determinant(m: &[[f64; 3]; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

/// The world-space volume of one voxel under an SDF's grid transform (`|det A|`).
fn voxel_volume(a: &[[f64; 4]; 3]) -> f64 {
    determinant(&[0, 1, 2].map(|i| [a[i][0], a[i][1], a[i][2]])).abs()
}
