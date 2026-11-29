//! The minimum wall thickness check (ARCHITECTURE.md §5.1, ADR-0025, ADR-0045): a wall is
//! thinner than `t` where the Euclidean depth `d_QEF` on its medial axis is under `t`/2.
//!
//! An inside voxel is on the medial axis, discretely, where its Euclidean depth (distance to
//! the solid's Hermite-QEF surface `qef::dc_mesh`) is at least that of each of its 26
//! neighbours. Using `d_QEF` instead of raw φ eliminates union-seam false positives and
//! removes the `2 × band` thickness cap (inside tiles within `t/2 + 2h` of leaves are split
//! on demand and evaluated against the QEF mesh).

use brodo::accessor::ValueAccessor;
use brodo::grid::Grid;
use stampino_param::{Graph, NodeId, Requirement};

use crate::error::EvalError;
use crate::layers::{Edit, LEAF_EDGE, apply, set_tiles, to_f32};
use crate::mesh::{step, world};
use crate::offset::{Nearest, grown};
use crate::settings::Settings;
use crate::{Sdf, evaluate, qef};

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
    let eval_settings = if settings.hermite_steps().is_some() {
        *settings
    } else {
        (*settings).with_hermite(Settings::DEFAULT_HERMITE_STEPS)?
    };
    let sdf = evaluate(graph, root, &eval_settings)?;
    let half = 0.5 * min_thickness;
    let depths = depth_grid(&sdf, settings, half)?;
    medial_thin(&depths, &sdf.meta.transform, half)
}

/// Builds a depth grid (`> 0` inside, `0` outside, `reach` on unsplit deep tiles) from
/// `sdf`'s Hermite-QEF surface, splitting inside tiles within `half + 2h` of leaves.
fn depth_grid(sdf: &Sdf, settings: &Settings, half: f64) -> Result<Grid<f32>, EvalError> {
    let hermite = sdf.hermite.as_ref().ok_or(EvalError::MeshTooLarge)?;
    let h = settings.voxel_size();
    let band = settings.band_width();
    let reach = half + 2.0 * h;
    let nearest = Nearest::new(qef::dc_mesh(hermite, h)?, LEAF_EDGE as f64 * h);
    let mut depths = Grid::new(0.0_f32);
    let original = &sdf.grid;
    let mut edits = Vec::new();
    for n in original.topology().leaf_numbers() {
        edits.push(Edit::Activate(original.topology().leaf_origin(n)?));
    }
    for n in original.topology().tile_numbers() {
        edits.push(Edit::AddTile(original.topology().tile(n)?.1));
    }
    depths.edit(|e| apply(e, &edits))?;
    if reach > band {
        let splits = grown(depths.topology(), reach, h, false, settings.max_regions())?;
        depths.edit(|e| apply(e, &splits))?;
    }
    let deep_tile = to_f32(reach);
    set_tiles(&mut depths, |_, _| Ok(deep_tile))?;
    let transform = &sdf.meta.transform;
    depths.par_update_leaves(|t, n, out| -> Result<(), EvalError> {
        let mut at = ValueAccessor::new(original.topology(), original.field())?;
        for (v, value) in t.leaf_voxels(n)?.zip(out.iter_mut()) {
            *value = if at.get(v) < 0.0 {
                to_f32(nearest.distance(world(transform, v.map(f64::from)), reach))
            } else {
                0.0
            };
        }
        Ok(())
    })?;
    Ok(depths)
}

/// Collects leaf voxels on the discrete medial axis whose depth lies in `(0, half)`.
fn medial_thin(
    depths: &Grid<f32>,
    transform: &[[f64; 4]; 3],
    half: f64,
) -> Result<Vec<[f64; 3]>, EvalError> {
    let t = depths.topology();
    let mut thin = Vec::new();
    for n in t.leaf_numbers() {
        for v in t.leaf_voxels(n)? {
            let d = f64::from(depths.value_at(v)?);
            if d <= 0.0 || d >= half {
                continue;
            }
            let mut deepest = true;
            for offset in NEIGHBOURS {
                deepest &= f64::from(depths.value_at(step(v, offset)?)?) <= d;
            }
            if deepest {
                thin.push(world(transform, v.map(f64::from)));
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
