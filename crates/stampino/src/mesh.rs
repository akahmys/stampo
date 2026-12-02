//! An SDF's zero set as a closed triangle mesh, by surface nets (ARCHITECTURE.md §5.1),
//! made by the grid operations' `mesh` (ADR-0053).

use crate::Sdf;
use crate::error::EvalError;
use crate::grid::mesh::grid_mesh;

pub use crate::grid::mesh::Mesh;

/// The zero set of `sdf` as a closed triangle mesh, in its metadata's world coordinates.
///
/// # Errors
///
/// brodo's errors from reading the grid; [`EvalError::MeshTooLarge`] if the vertices
/// outgrow `u32` indices or a cell lies past brodo's coordinates.
pub fn surface_nets(sdf: &Sdf) -> Result<Mesh, EvalError> {
    Ok(grid_mesh(&sdf.grid, &sdf.meta.transform)?)
}
