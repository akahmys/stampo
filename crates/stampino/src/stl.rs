//! Binary STL (ARCHITECTURE.md §5.1): an 80-byte header, the triangle count as a
//! little-endian `u32`, then 50 bytes a triangle: its unit normal, its three vertices as
//! little-endian `f32` triples, and an attribute count of zero. Vertices run
//! counter-clockwise seen from outside. STL carries no unit: coordinates are in the
//! evaluation's (ADR-0019).

use crate::error::EvalError;
use crate::mesh::Mesh;
use crate::scalar::Scalar;

/// The header's text, padded with zeros to 80 bytes. It must not begin with `solid`, which
/// marks ASCII STL; it holds no date or path, so the same mesh gives the same bytes.
const HEADER: &[u8] = b"binary STL written by stampino";

/// The bytes of one triangle's record.
const RECORD: usize = 50;

/// `mesh` as binary STL.
///
/// # Errors
///
/// [`EvalError::MeshTooLarge`] if it has more triangles than a `u32` counts, or a triangle
/// names a vertex it does not hold.
pub fn write_stl(mesh: &Mesh) -> Result<Vec<u8>, EvalError> {
    let count = u32::try_from(mesh.triangles.len()).map_err(|_| EvalError::MeshTooLarge)?;
    let mut out = Vec::with_capacity(84 + RECORD * mesh.triangles.len());
    let mut header = [0_u8; 80];
    for (h, c) in header.iter_mut().zip(HEADER) {
        *h = *c;
    }
    out.extend_from_slice(&header);
    out.extend_from_slice(&count.to_le_bytes());
    for triangle in &mesh.triangles {
        let mut corners = [[0.0; 3]; 3];
        for (corner, index) in corners.iter_mut().zip(triangle) {
            let index = usize::try_from(*index).map_err(|_| EvalError::MeshTooLarge)?;
            *corner = *mesh.vertices.get(index).ok_or(EvalError::MeshTooLarge)?;
        }
        let [a, b, c] = corners;
        for value in normal(a, b, c).into_iter().chain(a).chain(b).chain(c) {
            out.extend_from_slice(&<f32 as Scalar>::from_f64(value).to_le_bytes());
        }
        out.extend_from_slice(&0_u16.to_le_bytes());
    }
    Ok(out)
}

/// The unit normal of the triangle `a`, `b`, `c` by the right-hand rule; zero if it has no
/// area.
fn normal(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let (u, v) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if length > 0.0 { n.map(|x| x / length) } else { [0.0; 3] }
}
