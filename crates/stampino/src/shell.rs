//! Shells: a solid hollowed to a closed wall (ADR-0036).
//!
//! Outside the solid the wall's value is the solid's own φ. Inside it is max(d, −d − t), d
//! the signed distance to the solid's zero set as meshed by `surface_nets`, within the band
//! as past it, and t the thickness: the solid's surface and its inward offset by t, each a
//! distance where the solid's φ is not one inside, a union's seams, a blend, a thickening.
//! Outside, the mesh cuts a convex edge, and φ is kept. The regions within
//! t and the band of the solid's leaves are made leaves, as an inward offset's are; the
//! solid's tiles farther in are the cavity, left to the background; a leaf holding no
//! voxel within the band is made a tile or left to the background.

use std::collections::{BTreeMap, BTreeSet};

use brodo::grid::Grid;
use brodo::topology::Location;

use crate::Sdf;
use crate::error::EvalError;
use crate::layers::{Edit, LEAF_EDGE, Layers, Sources, Tag, to_f32};
use crate::mesh::{surface_nets, world};
use crate::offset::{Nearest, grown};
use crate::settings::Settings;

/// `solid` hollowed to a wall `thickness` thick, in world units. Where the inner surface
/// decides a voxel, d below −t/2, its source is `tag`'s number, if kept; elsewhere the
/// solid's.
///
/// # Errors
///
/// [`EvalError::OffsetOverBudget`] if the inner surface would make more regions leaves
/// than the settings allow; those of [`crate::surface_nets`]; brodo's errors from editing
/// and reading the grids.
pub(crate) fn hollow(
    solid: Layers,
    thickness: f64,
    settings: &Settings,
    tag: Tag,
) -> Result<Layers, EvalError> {
    let Layers { sdf: grid, sources } = solid;
    let sdf = Sdf { grid, meta: settings.meta(BTreeMap::new())?, hermite: None };
    let band = settings.band_width();
    let reach = thickness + band;
    let mut edits =
        grown(sdf.grid.topology(), reach, settings.voxel_size(), false, settings.max_regions())?;
    let split: BTreeSet<_> =
        edits.iter().filter_map(|e| if let Edit::Split(o) = e { Some(*o) } else { None }).collect();
    let t = sdf.grid.topology();
    for n in t.tile_numbers() {
        let o = t.tile(n)?.1;
        if !split.contains(&o) {
            // A tile is split to its leaf, which is then removed, as a difference does.
            edits.push(Edit::Split(o));
            edits.push(Edit::Deactivate(o));
        }
    }
    let nearest = Nearest::new(surface_nets(&sdf)?, LEAF_EDGE as f64 * settings.voxel_size());
    let solid = &sdf.grid;
    let signed = |v: [i32; 3]| -> Result<f64, EvalError> {
        let unsigned = nearest.distance(world(&sdf.meta, v.map(f64::from)), reach);
        Ok(if solid.value_at(v)? < 0.0 { -unsigned } else { unsigned })
    };
    let mut out = Layers { sdf: solid.clone(), sources: sources.clone() };
    out.edit(&edits)?;
    out.sdf.par_update_leaves(|t, n, values| -> Result<(), EvalError> {
        for (v, value) in t.leaf_voxels(n)?.zip(values.iter_mut()) {
            let phi = f64::from(solid.value_at(v)?);
            let wall = if phi >= 0.0 {
                phi
            } else {
                let d = signed(v)?;
                d.max(-d - thickness)
            };
            *value = to_f32(wall.clamp(-band, band));
        }
        Ok(())
    })?;
    let inner = |v| -> Result<bool, EvalError> { Ok(signed(v)? < -0.5 * thickness) };
    if let (Sources::On(numbers), Sources::On(kept), Tag::On(number)) =
        (&mut out.sources, &sources, tag)
    {
        numbers.par_update_leaves(|t, n, values| -> Result<(), EvalError> {
            for (v, value) in t.leaf_voxels(n)?.zip(values.iter_mut()) {
                *value = if inner(v)? { number } else { kept.value_at(v)? };
            }
            Ok(())
        })?;
    }
    prune(&mut out, band, &inner, tag)?;
    Ok(out)
}

/// Every leaf holding no voxel within the band made a tile inside, the wall's, or left to
/// the background outside; a tile's source is the inner surface's where it decides the
/// tile's first voxel.
fn prune(
    layers: &mut Layers,
    band: f64,
    inner: &dyn Fn([i32; 3]) -> Result<bool, EvalError>,
    tag: Tag,
) -> Result<(), EvalError> {
    let grid = &layers.sdf;
    let t = grid.topology();
    let (mut edits, mut tiles) = (Vec::new(), Vec::new());
    for n in t.leaf_numbers() {
        let values = grid.field().leaf(t, n)?;
        if values.iter().any(|v| f64::from(*v).abs() < band) {
            continue;
        }
        let o = t.leaf_origin(n)?;
        if values.iter().all(|v| *v < 0.0) {
            edits.push(Edit::Deactivate(o));
            tiles.push(o);
        } else if values.iter().all(|v| *v > 0.0) {
            edits.push(Edit::Deactivate(o));
        }
    }
    edits.extend(tiles.iter().map(|o| Edit::AddTile(*o)));
    let kept: Option<Grid<u32>> = match &layers.sources {
        Sources::On(s) => Some((**s).clone()),
        Sources::Off => None,
    };
    layers.edit(&edits)?;
    let inside = to_f32(-band);
    for o in tiles {
        if let Location::Tile(n, _) = layers.sdf.topology().locate(o) {
            layers.sdf.set_tile(n, inside)?;
        }
        if let (Sources::On(s), Some(kept), Tag::On(number)) = (&mut layers.sources, &kept, tag)
            && let Location::Tile(n, _) = s.topology().locate(o)
        {
            let source = if inner(o)? { number } else { kept.value_at(o)? };
            s.set_tile(n, source)?;
        }
    }
    Ok(())
}
