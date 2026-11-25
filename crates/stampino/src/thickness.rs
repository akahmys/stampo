//! The minimum wall thickness check (ARCHITECTURE.md §5.1): a wall is thinner than `t`
//! where the depth on its medial axis is under `t`/2.
//!
//! An inside voxel is on the medial axis, discretely, where its depth −φ is at least that
//! of each of its 26 neighbours. A ball's opening would also remove the region around every
//! convex edge, however thick the shape; the depth on the medial axis rises away from such
//! an edge, so no voxel there is a local maximum. Only leaf voxels are looked at: a tile
//! lies at least the band deep, and the check takes no thickness past twice the band.

use crate::Sdf;
use crate::error::EvalError;
use crate::mesh::{step, world};

/// The centres, in world coordinates, of the voxels on the medial axis of walls thinner than
/// `min_thickness`, in the order of the grid's leaves.
///
/// Inside a union, φ is the smaller of its operands', shallower than the true depth, so a
/// seam may be reported where the true wall is thick: the report errs towards too much.
///
/// # Errors
///
/// [`EvalError::InvalidSetting`] if `min_thickness` is not finite and positive;
/// [`EvalError::ThicknessPastBand`] if it is more than twice the band's half-width, past
/// which the SDF's values are clamped; brodo's errors from reading the grid.
pub fn thin_walls(sdf: &Sdf, min_thickness: f64) -> Result<Vec<[f64; 3]>, EvalError> {
    let invalid = |requirement| EvalError::InvalidSetting { setting: "min_thickness", requirement };
    if !min_thickness.is_finite() {
        return Err(invalid(stampino_param::Requirement::Finite));
    }
    if min_thickness <= 0.0 {
        return Err(invalid(stampino_param::Requirement::Positive));
    }
    let half = 0.5 * min_thickness;
    if half > f64::from(sdf.grid.field().background()) {
        return Err(EvalError::ThicknessPastBand);
    }
    let depth = |v| sdf.grid.value_at(v).map(|value| -f64::from(value));
    let t = sdf.grid.topology();
    let mut thin = Vec::new();
    for n in t.leaf_numbers() {
        for v in t.leaf_voxels(n)? {
            let d = depth(v)?;
            if d <= 0.0 || d >= half {
                continue;
            }
            let mut deepest = true;
            for offset in NEIGHBOURS {
                deepest &= depth(step(v, offset)?)? <= d;
            }
            if deepest {
                thin.push(world(&sdf.meta.transform, v.map(f64::from)));
            }
        }
    }
    Ok(thin)
}

/// The offsets of a voxel's 26 neighbours.
const NEIGHBOURS: [[i32; 3]; 26] = {
    let mut out = [[0; 3]; 26];
    let mut k = 0;
    let mut i = 0;
    while i < 27 {
        let o = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1];
        if !(o[0] == 0 && o[1] == 0 && o[2] == 0) {
            out[k] = o;
            k += 1;
        }
        i += 1;
    }
    out
};
