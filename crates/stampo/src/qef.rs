//! Redistancing a graph's SDF, and meshing an SDF, by its Hermite-QEF surface
//! (ARCHITECTURE.md §5.1, ADR-0045, ADR-0049), made by the grid operations'
//! `offset` and `qef` (ADR-0053).

use pentola::sdf::Sdf as LevelSet;
use stampo_param::{Graph, NodeId};

use crate::error::EvalError;
use crate::grid::mesh::Mesh;
use crate::grid::qef::repaired_mesh;
use crate::grid::{OpError, offset};
use crate::{Sdf, Settings, evaluate};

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
    let sdf = evaluate(graph, root, &settings.ensure_hermite())?;
    let hermite = sdf.hermite.as_ref().ok_or(EvalError::MeshTooLarge)?;
    let solid = LevelSet::from_parts(sdf.grid, sdf.meta).map_err(OpError::from)?;
    let (grid, meta) = offset::shift(solid, hermite, 0.0, &settings.lattice())?.0.into_parts();
    Ok(Sdf { grid, meta, hermite: if keep_hermite { sdf.hermite } else { None } })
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
    let (hermite, h) = sdf.hermite_at_voxel()?;
    Ok(repaired_mesh(hermite, h)?)
}
