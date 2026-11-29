//! Shells: a solid hollowed to a closed wall (ADR-0036, ADR-0045).
//!
//! The wall's value is max(d, −d − t), d the signed Euclidean distance to the solid's
//! Hermite-QEF surface (`qef::dc_mesh`, signed by the solid's φ), and t the thickness: the
//! solid's surface and its inward offset by t, accurate across union seams, blends,
//! thickenings and sharp edges. Within [`SOLID_LAYER`] of t inside the solid's surface, φ is
//! kept so that a sub-voxel wall does not jump to the inner surface (Q26). The regions within
//! t and the band of the solid's leaves are made leaves, as an inward offset's are; the
//! solid's tiles farther in are the cavity, left to the background; a leaf holding no
//! voxel within the band is made a tile or left to the background.

use std::collections::{BTreeMap, BTreeSet};

use brodo::accessor::ValueAccessor;
use brodo::grid::Grid;
use brodo::hermite::Hermite;
use brodo::topology::{Location, Topology};

use crate::error::EvalError;
use crate::layers::{Edit, Fate, LEAF_EDGE, LEAF_VOXELS, Layers, Tag, fate, sampled, to_f32};
use crate::mesh::world;
use crate::offset::{Nearest, grown};
use crate::qef;
use crate::scalar::{Dual, EPSILON, Probe, Scalar};
use crate::settings::Settings;

/// `solid` hollowed to a wall `thickness` thick, in world units, from its Hermite-QEF surface
/// built out of `hermite`. Where the inner surface decides a voxel, d below −t/2, its source
/// is `tag`'s number, if kept; elsewhere the solid's.
///
/// # Errors
///
/// [`EvalError::OffsetOverBudget`] if the inner surface would make more regions leaves
/// than the settings allow; those of [`crate::qef::dc_mesh`]; brodo's errors from editing
/// and reading the grids.
pub(crate) fn hollow(
    solid: Layers,
    hermite: &Hermite,
    thickness: f64,
    settings: &Settings,
    tag: Tag,
) -> Result<(Layers, Hollow), EvalError> {
    let Layers { sdf: grid, sources } = solid;
    let transform = settings.voxel_to_world();
    let band = settings.band_width();
    let reach = thickness + band;
    let edits = cavity(grid.topology(), reach, settings)?;
    let nearest = Nearest::new(
        qef::dc_mesh(hermite, settings.voxel_size())?,
        LEAF_EDGE as f64 * settings.voxel_size(),
    );
    let hollow = Hollow { nearest, reach, thickness };
    let solid = &grid;
    // The wall at the corner of voxel `v`, from the solid's value there, `phi`.
    let wall =
        |phi: f32, v: [i32; 3]| hollow.wall(f64::from(phi), world(&transform, v.map(f64::from)));
    let mut out = Layers { sdf: solid.clone(), sources: sources.clone() };
    out.edit(&edits)?;
    // Each leaf's voxels the inner surface decides, by its origin, found as its values are,
    // so that the sources need no second search.
    let inners = std::sync::Mutex::new(BTreeMap::new());
    out.sdf.par_update_leaves(|t, n, values| -> Result<(), EvalError> {
        let mut by_inner = [false; LEAF_VOXELS];
        let mut at = ValueAccessor::new(solid.topology(), solid.field())?;
        for ((v, value), inner) in t.leaf_voxels(n)?.zip(values.iter_mut()).zip(&mut by_inner) {
            let (wall, by_inner) = wall(at.get(v), v);
            *inner = by_inner;
            *value = sampled(wall, band)?;
        }
        let mut held = inners.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        held.insert(t.leaf_origin(n)?, by_inner);
        Ok(())
    })?;
    let inners = inners.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner);
    let inner = |v| -> Result<bool, EvalError> { Ok(wall(solid.value_at(v)?, v).1) };
    if let (Some(numbers), Some(kept), Some(number)) = (&mut out.sources, &sources, tag) {
        numbers.par_update_leaves(|t, n, values| -> Result<(), EvalError> {
            let by_inner = inners.get(&t.leaf_origin(n)?).ok_or(EvalError::SourcesApart)?;
            let mut at = ValueAccessor::new(kept.topology(), kept.field())?;
            for ((v, value), inner) in t.leaf_voxels(n)?.zip(values.iter_mut()).zip(by_inner) {
                *value = if *inner { number } else { at.get(v) };
            }
            Ok(())
        })?;
    }
    prune(&mut out, band, &inner, tag)?;
    Ok((out, hollow))
}

/// The edits that make the wall's regions leaves, those within `reach` of the solid's
/// leaves, and leave its tiles farther in, the cavity, to the background.
fn cavity(t: &Topology, reach: f64, settings: &Settings) -> Result<Vec<Edit>, EvalError> {
    let mut edits = grown(t, reach, settings.voxel_size(), false, settings.max_regions())?;
    let split: BTreeSet<_> =
        edits.iter().filter_map(|e| if let Edit::Split(o) = e { Some(*o) } else { None }).collect();
    for n in t.tile_numbers() {
        let o = t.tile(n)?.1;
        if !split.contains(&o) {
            // A tile is split to its leaf, which is then removed, as a difference does.
            edits.push(Edit::Split(o));
            edits.push(Edit::Deactivate(o));
        }
    }
    Ok(edits)
}

/// A shell's solid's surface as meshed, kept for its field at any point (ADR-0036).
pub(crate) struct Hollow {
    /// The mesh's nearest point.
    pub(crate) nearest: Nearest,
    /// How far the search reaches: the thickness and the band.
    pub(crate) reach: f64,
    /// The wall's thickness, in world units.
    pub(crate) thickness: f64,
}

/// The layer inside a solid's surface, as a part of a shell's thickness, where the shell
/// takes the solid's φ, not the mesh's distance: where the mesh lies more than t/2 inside
/// the surface, the wall would jump there from φ to −d − t, its crossings settling on the
/// jump with the inner surface's normal, against the edge or a right angle off. A
/// thousandth of t gave every crossing of Q26's sheets and Q25's thin blade and scroll its
/// solid's normal and changed no wall's value farther in; half of t failed a union's seam,
/// where φ is shallower than the depth (2026-11-23, `spikes/q26-sheet-shell-normal`,
/// ADR-0036).
const SOLID_LAYER: f64 = 1e-3;

/// Where a point lies in a shell, which decides its value: [`Hollow::side`].
enum Side {
    /// Within [`SOLID_LAYER`] of t inside the solid's surface: the shell is the solid.
    Solid,
    /// Outside the solid, or inside with d ≥ −t/2: nearer the outer surface.
    Outer(f64),
    /// Deeper, d below −t/2: nearer the inner surface. The distance to the mesh, and the
    /// mesh's nearest point, if any lies within the search's reach.
    Inner(f64, Option<[f64; 3]>),
}

impl Hollow {
    /// Where `p` lies in the shell, `solid` the solid's φ there.
    fn side(&self, solid: f64, p: [f64; 3]) -> Side {
        if solid < 0.0 && solid >= -SOLID_LAYER * self.thickness {
            return Side::Solid;
        }
        let (distance, foot) = self.nearest.nearest(p, self.reach);
        if solid >= 0.0 {
            return Side::Outer(distance);
        }
        let d = if distance == 0.0 { -f64::from(EPSILON) } else { -distance };
        if d >= -0.5 * self.thickness { Side::Outer(d) } else { Side::Inner(distance, foot) }
    }

    /// The shell's value at `p` from its solid's there, `solid`, as the grid takes it: the
    /// solid's on its [`Side::Solid`], max(d, −d − t) deeper; and whether the inner surface
    /// decides it, on its [`Side::Inner`].
    pub(crate) fn wall(&self, solid: f64, p: [f64; 3]) -> (f64, bool) {
        let (d, inner) = match self.side(solid, p) {
            Side::Solid => return (solid, false),
            Side::Outer(d) => (d, false),
            Side::Inner(distance, _) => (-distance, true),
        };
        (d.max(-d - self.thickness), inner)
    }

    /// The term deciding the shell at `p`, for a crossing's normal and group: the solid's
    /// own, value and gradient, on its [`Side::Solid`] and [`Side::Outer`], the outer
    /// surface being the solid's; the inner surface's, −d − t, its gradient the direction
    /// from the mesh's nearest point, on its [`Side::Inner`]. [`Hollow::wall`] gives the
    /// value crossings are found by.
    pub(crate) fn dual(
        &self,
        solid: Dual,
        p: [f64; 3],
        probe: &Probe,
    ) -> Result<(Dual, bool), EvalError> {
        let Side::Inner(distance, foot) = self.side(solid.value, p) else {
            return Ok((solid, false));
        };
        let value = distance - self.thickness;
        let Some(q) = foot.filter(|_| distance > 0.0) else {
            return Ok((Dual::from_f64(value), true));
        };
        let away = [0, 1, 2].map(|k| (p[k] - q[k]) / distance);
        Ok((Dual::new(value, away, probe), true))
    }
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
        let o = t.leaf_origin(n)?;
        match fate(grid.field().leaf(t, n)?, |v| f64::from(v).abs() < band) {
            Fate::Leaf => {}
            Fate::Tile => {
                edits.push(Edit::Deactivate(o));
                tiles.push(o);
            }
            Fate::Background => edits.push(Edit::Deactivate(o)),
        }
    }
    edits.extend(tiles.iter().map(|o| Edit::AddTile(*o)));
    // The sources before the edits, read only where a tile takes the solid's.
    let kept: Option<Grid<u32>> =
        if let (Some(s), Some(_)) = (&layers.sources, tag) { Some((**s).clone()) } else { None };
    layers.edit(&edits)?;
    let inside = to_f32(-band);
    for o in tiles {
        if let Location::Tile(n, _) = layers.sdf.topology().locate(o) {
            layers.sdf.set_tile(n, inside)?;
        }
        if let (Some(s), Some(kept), Some(number)) = (&mut layers.sources, &kept, tag)
            && let Location::Tile(n, _) = s.topology().locate(o)
        {
            let source = if inner(o)? { number } else { kept.value_at(o)? };
            s.set_tile(n, source)?;
        }
    }
    Ok(())
}
