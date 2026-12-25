//! Closed voids (trapped interior air cavities) of a solid's SDF, found by 6-connected
//! component labelling (`pentola::analysis::label`, ARCHITECTURE.md §5.1, ADR-0048), by the
//! grid operations' `voids` (ADR-0053).

use crate::Sdf;
use crate::error::EvalError;
use crate::grid::voids::voids;

pub use crate::grid::voids::Void;

/// Finds every closed void in `sdf` (ARCHITECTURE.md §5.1, ADR-0048).
///
/// Labels all air regions (`φ ≥ 0`, including tiles and unallocated background) under
/// 6-connectivity via `pentola::analysis::label` and returns every component that does not
/// reach the unbounded exterior, ordered deterministically by component number.
///
/// Features thinner than one voxel `h` (a pin-hole drain or a sub-voxel cavity) are not
/// resolved at that voxel size.
///
/// # Errors
///
/// [`EvalError::Analysis`], [`EvalError::Tree`], and [`EvalError::Field`] if brodo refuses
/// to label or read the grid.
pub fn closed_voids(sdf: &Sdf) -> Result<Vec<Void>, EvalError> {
    Ok(voids(&sdf.grid, &sdf.meta.transform)?)
}
