//! Binary STL (ARCHITECTURE.md §5.1): an 80-byte header, the triangle count as a
//! little-endian `u32`, then 50 bytes a triangle: its unit normal, its three vertices as
//! little-endian `f32` triples, and an attribute count of zero. Vertices run
//! counter-clockwise seen from outside. STL carries no unit: coordinates are in the
//! evaluation's (ADR-0019). Written by the grid operations' `stl` (ADR-0053).

use crate::error::EvalError;
use crate::mesh::Mesh;

/// `mesh` as binary STL.
///
/// # Errors
///
/// [`EvalError::MeshTooLarge`] if it has more triangles than a `u32` counts, or a triangle
/// names a vertex it does not hold.
pub fn write_stl(mesh: &Mesh) -> Result<Vec<u8>, EvalError> {
    Ok(crate::grid::stl::write_stl(mesh)?)
}
