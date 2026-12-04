//! Offsets, openings and closings of a solid via its Hermite-QEF surface
//! (ARCHITECTURE.md §5.1, ADR-0032, ADR-0045).
//!
//! `Offset(S, r)` evaluates `d_QEF(S) - r` clamped to the band, where `d_QEF(S)` is the
//! signed Euclidean distance to the operand's Hermite-QEF Dual Contouring mesh (`qef::dc_mesh`),
//! signed by the operand's φ. `Opening(S, r)` and `Closing(S, r)` compose two offsets with
//! fresh Hermite-QEF reconstruction in between.

use std::collections::BTreeSet;

use brodo::accessor::ValueAccessor;
use brodo::hermite::Hermite;
use brodo::topology::{Location, Topology};

use super::layers::{
    Edit, LEAF_EDGE, Layers, Tag, origins, pruning, region_origin, sampled, to_f32,
};
use super::mesh::world;
use super::nearest::Nearest;
use super::qef;
use super::scalar::{Dual, EPSILON, Probe, Scalar};
use super::{Lattice, OpError};

/// An offset's operand's Hermite-QEF surface, kept for pointwise evaluation and Hermite data
/// (ADR-0032, ADR-0045).
pub(crate) struct Shifted {
    /// The QEF mesh's nearest point search.
    pub(crate) nearest: Nearest,
    /// Search reach: `|distance| + band`.
    pub(crate) reach: f64,
    /// Signed offset distance in world units (positive outwards, negative inwards).
    pub(crate) distance: f64,
    /// Whether this redistanced surface serves as a `Blend` operand (ADR-0035, Q31).
    pub(crate) for_blend: bool,
}

impl Shifted {
    /// The offset's value `d_QEF(S) - distance` at `p`, from its operand's value `solid`.
    pub(crate) fn value(&self, solid: f64, p: [f64; 3]) -> f64 {
        let unsigned = self.nearest.distance(p, self.reach);
        let d = if solid < 0.0 {
            if unsigned == 0.0 { -f64::from(EPSILON) } else { -unsigned }
        } else {
            unsigned
        };
        d - self.distance
    }

    /// The offset's value and gradient at `p` for Hermite crossings and `decided`.
    /// When `distance == 0.0` for a standalone `Offset`, the surface is the operand's own
    /// (returns `(solid, false)`). For a `Blend` operand (`for_blend`), returns `d_QEF` and
    /// its gradient away from the operand's zero set so the fillet matches the redistanced
    /// grid while keeping `decides = false`.
    pub(crate) fn dual(&self, solid: Dual, p: [f64; 3], probe: &Probe) -> (Dual, bool) {
        if self.distance == 0.0 {
            return (solid, false);
        }
        let (unsigned, foot) = self.nearest.nearest(p, self.reach);
        let d = if solid.value < 0.0 {
            if unsigned == 0.0 { -f64::from(EPSILON) } else { -unsigned }
        } else {
            unsigned
        };
        let value = d - self.distance;
        let Some(q) = foot.filter(|_| unsigned > 0.0) else {
            return (Dual::from_f64(value), true);
        };
        let sign = if solid.value < 0.0 { -1.0 } else { 1.0 };
        let grad = [0, 1, 2].map(|k| sign * (p[k] - q[k]) / unsigned);
        (Dual::new(value, grad, probe), true)
    }
}

/// Offsets `solid` by `distance` (world units) using its Hermite-QEF surface built from
/// `hermite`.
pub(crate) fn shift(
    solid: Layers,
    hermite: &Hermite,
    distance: f64,
    lattice: &Lattice,
    tag: Tag,
) -> Result<(Layers, Shifted), OpError> {
    shift_inner(solid, hermite, distance, lattice, tag, false)
}

/// Redistances a non-exact-distance `Blend` operand via its Hermite-QEF surface (ADR-0035, Q31).
pub(crate) fn shift_blend(
    solid: Layers,
    hermite: &Hermite,
    lattice: &Lattice,
) -> Result<(Layers, Shifted), OpError> {
    shift_inner(solid, hermite, 0.0, lattice, None, true)
}

fn shift_inner(
    solid: Layers,
    hermite: &Hermite,
    distance: f64,
    lattice: &Lattice,
    tag: Tag,
    for_blend: bool,
) -> Result<(Layers, Shifted), OpError> {
    let Layers { sdf: grid, sources } = solid;
    let transform = lattice.voxel_to_world();
    let h = lattice.voxel_size();
    let band = lattice.band_width();
    let reach = distance.abs() + band;
    let edits = if distance == 0.0 {
        Vec::new()
    } else {
        grown(grid.topology(), reach, h, distance > 0.0, lattice.max_regions())?
    };
    let mesh = qef::dc_mesh(hermite, h)?;
    let nearest = Nearest::new(mesh, LEAF_EDGE as f64 * h);
    let shifted = Shifted { nearest, reach, distance, for_blend };
    let original = &grid;
    let mut out = Layers { sdf: original.clone(), sources };
    out.edit(&edits)?;
    out.sdf.par_update_leaves(|t, n, values| -> Result<(), OpError> {
        let mut at = ValueAccessor::new(original.topology(), original.field())?;
        for (v, value) in t.leaf_voxels(n)?.zip(values.iter_mut()) {
            let before = f64::from(at.get(v));
            let val = shifted.value(before, world(&transform, v.map(f64::from)));
            *value = sampled(val, band)?;
        }
        Ok(())
    })?;
    if let (Some(numbers), Some(number)) = (&mut out.sources, tag) {
        numbers.par_update_leaves(|_, _, values| -> Result<(), OpError> {
            values.fill(number);
            Ok(())
        })?;
    }
    prune_layers(&mut out, band, tag)?;
    Ok((out, shifted))
}

/// Every leaf holding no voxel within the band made a tile inside or left to the background,
/// keeping `sources` on the same topology.
fn prune_layers(layers: &mut Layers, band: f64, tag: Tag) -> Result<(), OpError> {
    let (edits, tiles) = pruning(&layers.sdf, band)?;
    layers.edit(&edits)?;
    let inside = to_f32(-band);
    for o in tiles {
        if let Location::Tile(n, _) = layers.sdf.topology().locate(o) {
            layers.sdf.set_tile(n, inside)?;
        }
        if let (Some(s), Some(number)) = (&mut layers.sources, tag)
            && let Location::Tile(n, _) = s.topology().locate(o)
        {
            s.set_tile(n, number)?;
        }
    }
    Ok(())
}

/// The edits that make a leaf of every region within `reach` of a leaf: of the background's
/// when `outwards`, of the tiles' otherwise.
pub(crate) fn grown(
    t: &Topology,
    reach: f64,
    h: f64,
    outwards: bool,
    max_regions: u64,
) -> Result<Vec<Edit>, OpError> {
    let over = |regions| OpError::OffsetOverBudget { regions, most: max_regions };
    // A voxel needing a value lies within `reach` of the zero set, which lies within a voxel
    // of a leaf's voxels: the cells within that many leaf edges, and one more.
    let cells = (reach / h + 1.0) / LEAF_EDGE as f64;
    // `reach` is finite: a finite distance and the band's half-width.
    if cells >= f64::from(i32::MAX) / LEAF_EDGE as f64 {
        return Err(over(u64::MAX));
    }
    #[expect(clippy::cast_possible_truncation, reason = "a positive value checked to fit an i32")]
    let mut k = cells.ceil() as i64;
    if !outwards {
        // Inwards only tiles are made leaves, and none lies past the regions' extent.
        k = k.min(extent(t)?);
    }
    let side = u64::try_from(2 * k + 1).map_err(|_| over(u64::MAX))?;
    let around = side.saturating_pow(3);
    let held = t.leaf_count() as u64 + t.tile_count() as u64;
    if outwards && t.leaf_count() > 0 && around.saturating_sub(held) > max_regions {
        // One leaf's neighbourhood alone holds more regions than are held and allowed.
        return Err(over(around.saturating_sub(held)));
    }
    let mut made = BTreeSet::new();
    for n in t.leaf_numbers() {
        let o = t.leaf_origin(n)?.map(i64::from);
        for z in -k..=k {
            for y in -k..=k {
                for x in -k..=k {
                    let c = [o[0] + x * LEAF_EDGE, o[1] + y * LEAF_EDGE, o[2] + z * LEAF_EDGE];
                    let Some(c) = region_origin(c) else { continue };
                    let wanted = match t.locate(c) {
                        Location::Background => outwards,
                        Location::Tile(..) => !outwards,
                        Location::Leaf(_) => false,
                    };
                    if wanted && made.insert(c) && made.len() as u64 > max_regions {
                        return Err(over(made.len() as u64));
                    }
                }
            }
        }
    }
    Ok(made
        .into_iter()
        .map(|c| if outwards { Edit::Activate(c) } else { Edit::Split(c) })
        .collect())
}

/// The largest extent of the leaves' and tiles' origins along an axis, in leaf edges.
fn extent(t: &Topology) -> Result<i64, OpError> {
    let mut lo = [i64::MAX; 3];
    let mut hi = [i64::MIN; 3];
    for o in origins(t)? {
        for a in 0..3 {
            lo[a] = lo[a].min(i64::from(o[a]));
            hi[a] = hi[a].max(i64::from(o[a]));
        }
    }
    Ok((0..3).map(|a| (hi[a] - lo[a]).max(0) / LEAF_EDGE).max().unwrap_or(0))
}
