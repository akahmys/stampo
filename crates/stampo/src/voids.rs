//! Closed voids (trapped interior air cavities) of a solid's SDF, found by 6-connected
//! component labelling, by `pentola::voids` (ARCHITECTURE.md §5.1, ADR-0048, ADR-0060).

use crate::Sdf;
use crate::error::EvalError;
use crate::grid::OpError;

/// A closed void inside a solid: an enclosed air region (`φ ≥ 0`) not reachable from the
/// unbounded exterior across voxel faces (6-connectivity, ADR-0048).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Void {
    /// Number of voxels in the void (leaf voxels and enclosed background).
    pub voxels: u64,
    /// Approximate volume in the SDF's unit cubed (`voxels · h³`; boundary error ±½h).
    pub volume: f64,
    /// World-space axis-aligned bounding box `[min, max]` of the void's voxels.
    pub bounds: [[f64; 3]; 2],
    /// A world-space point guaranteed to lie inside the void (the centre of its first voxel).
    pub point: [f64; 3],
}

/// Finds every closed void in `sdf` (ARCHITECTURE.md §5.1, ADR-0048).
///
/// Labels all air regions (`φ ≥ 0`, unallocated background included) under 6-connectivity
/// and returns every component that does not reach the unbounded exterior, ordered
/// deterministically by component number.
///
/// Features thinner than one voxel `h` (a pin-hole drain or a sub-voxel cavity) are not
/// resolved at that voxel size.
///
/// # Errors
///
/// [`EvalError::Analysis`], [`EvalError::Tree`], and [`EvalError::Field`] if the grid is
/// refused a label or a read; [`EvalError::SdfRefused`], [`EvalError::Meta`] and
/// [`EvalError::NotFinite`] for an `sdf` changed since it was evaluated, so that it is no
/// SDF on one voxel size.
pub fn closed_voids(sdf: &Sdf) -> Result<Vec<Void>, EvalError> {
    let found = pentola::voids::voids(&sdf.level_set()?).map_err(OpError::from)?;
    let ours = |v: pentola::voids::Void| Void {
        voxels: v.voxels,
        volume: v.volume,
        bounds: v.bounds,
        point: v.point,
    };
    Ok(found.into_iter().map(ours).collect())
}
