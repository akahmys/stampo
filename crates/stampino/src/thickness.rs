//! The minimum wall thickness check (ARCHITECTURE.md §5.1, ADR-0025, ADR-0045): a wall is
//! thinner than `t` where the Euclidean depth `d_QEF` on its medial axis is under `t`/2.
//!
//! An inside voxel is on the medial axis, discretely, where its Euclidean depth (distance to
//! the solid's Hermite-QEF surface `qef::dc_mesh`) is at least that of each of its 26
//! neighbours. Using `d_QEF` instead of raw φ eliminates union-seam false positives and
//! removes the `2 × band` thickness cap (inside tiles within `t/2 + 2h` of leaves are split
//! on demand and evaluated against the QEF mesh). Measured by the grid operations'
//! `thickness` (ADR-0053).

use brodo::grid::Grid;
use brodo::meta::GridMeta;
use stampino_param::{Graph, NodeId, Requirement};

use crate::error::EvalError;
use crate::grid::thickness::{thickness, thin_medial};
use crate::settings::Settings;
use crate::{Sdf, evaluate};

/// A solid's local wall thickness field (ARCHITECTURE.md §5.1, ADR-0025, ADR-0045): at every
/// inside voxel, the diameter of the largest inscribed sphere covering it (`2 · d_QEF` of the
/// largest covering medial ball, at least `2 · d_QEF(p)`), and `0` outside.
#[derive(Debug, Clone)]
pub struct ThicknessField {
    /// The sparse grid of wall thickness values in the SDF's unit (`0` outside).
    pub grid: Grid<f32>,
    /// The grid's metadata (voxel size, transform, unit), matching [`Sdf::meta`].
    pub meta: GridMeta,
}

/// The centres, in world coordinates, of the voxels on the medial axis of walls thinner than
/// `min_thickness`, in the order of the grid's leaves (ADR-0025, ADR-0045).
///
/// Depth is measured from the solid's Hermite-QEF surface (`qef::dc_mesh`), so union seams
/// are not falsely reported and `min_thickness` is not capped at twice the band.
///
/// # Errors
///
/// [`EvalError::InvalidSetting`] if `min_thickness` is not finite and positive;
/// [`EvalError::OffsetOverBudget`] if splitting inside tiles to reach `min_thickness / 2`
/// exceeds `settings.max_regions()`; those of [`evaluate`] and [`EvalError::MeshTooLarge`]; brodo's
/// errors from reading and editing the grid.
pub fn thin_walls(
    graph: &Graph,
    root: NodeId,
    settings: &Settings,
    min_thickness: f64,
) -> Result<Vec<[f64; 3]>, EvalError> {
    let invalid = |requirement| EvalError::InvalidSetting { setting: "min_thickness", requirement };
    if !min_thickness.is_finite() {
        return Err(invalid(Requirement::Finite));
    }
    if min_thickness <= 0.0 {
        return Err(invalid(Requirement::Positive));
    }
    let sdf = evaluate(graph, root, &settings.ensure_hermite())?;
    let hermite = sdf.hermite.as_ref().ok_or(EvalError::MeshTooLarge)?;
    Ok(thin_medial(&sdf.grid, hermite, &settings.lattice(), 0.5 * min_thickness)?)
}

/// Computes the local wall thickness field of `root` in `graph` at `settings`
/// (ARCHITECTURE.md §5.1, ADR-0025, ADR-0045), with no `2 × band` cap.
///
/// Every inside tile is split into leaves (counted against `settings.max_regions()` before
/// allocation), Euclidean depth `d_QEF` is evaluated from the solid's Hermite-QEF surface
/// (`qef::dc_mesh`), discrete medial balls `(m, r = d_QEF(m))` are extracted, and every inside
/// voxel `p` receives the diameter `2r` of the largest medial ball containing `p` (at least
/// `2 · d_QEF(p)`). Outside voxels hold `0`.
///
/// # Errors
///
/// [`EvalError::OffsetOverBudget`] if splitting all inside tiles exceeds
/// `settings.max_regions()`; those of [`evaluate`] and [`EvalError::MeshTooLarge`]; brodo's
/// errors from reading and editing the grid.
pub fn thickness_field(
    graph: &Graph,
    root: NodeId,
    settings: &Settings,
) -> Result<ThicknessField, EvalError> {
    let sdf: Sdf = evaluate(graph, root, &settings.ensure_hermite())?;
    let hermite = sdf.hermite.as_ref().ok_or(EvalError::MeshTooLarge)?;
    let grid = thickness(&sdf.grid, hermite, &settings.lattice())?;
    Ok(ThicknessField { grid, meta: sdf.meta })
}
