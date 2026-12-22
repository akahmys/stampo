//! Rasterizing a signed distance into a narrow band on a brodo grid (ARCHITECTURE.md §5.1,
//! ADR-0016).

use brodo::grid::Grid;
use brodo::tree::Coord;
use stampo_param::NodeId;

use crate::error::EvalError;
use crate::grid::layers::{
    Edit, LEAF_EDGE, Layers, Tag, region_origin, sampled, set_tiles, to_f32,
};
use crate::settings::Settings;
use crate::vector::SQRT_3;

/// The distance from a leaf-sized region's centre to its farthest sample, in voxels:
/// 3.5 voxels along each axis.
const REACH_VOXELS: f64 = 3.5 * SQRT_3;

/// A box in world coordinates outside which the distance is at least the band's
/// half-width: the node's own bounding box, grown by it.
#[derive(Clone, Copy)]
pub(crate) struct Bounds {
    /// The lower corner.
    pub(crate) lo: [f64; 3],
    /// The upper corner.
    pub(crate) hi: [f64; 3],
}

impl Bounds {
    /// The box holding both.
    pub(crate) fn hull(self, other: Self) -> Self {
        Self {
            lo: [0, 1, 2].map(|a| self.lo[a].min(other.lo[a])),
            hi: [0, 1, 2].map(|a| self.hi[a].max(other.hi[a])),
        }
    }

    /// The box both hold, empty where they do not meet.
    pub(crate) fn meet(self, other: Self) -> Self {
        Self {
            lo: [0, 1, 2].map(|a| self.lo[a].max(other.lo[a])),
            hi: [0, 1, 2].map(|a| self.hi[a].min(other.hi[a])),
        }
    }

    /// The box grown outwards by `margin` along every axis.
    pub(crate) fn grown(self, margin: f64) -> Self {
        Self { lo: self.lo.map(|c| c - margin), hi: self.hi.map(|c| c + margin) }
    }

    /// Whether `p` lies in the box, its faces included.
    pub(crate) fn holds(&self, p: [f64; 3]) -> bool {
        (0..3).all(|a| self.lo[a] <= p[a] && p[a] <= self.hi[a])
    }
}

/// Rasterizes `phi`, the field of `node`, changing at most `lipschitz` times as fast as
/// the distance, into a narrow band: each leaf-sized region that holds a voxel centre in
/// `bounds` is a leaf, a tile inside, or left to the background, by `phi` at its centre and
/// the reach to its farthest sample scaled by `lipschitz` (ADR-0016, ADR-0028). Its
/// sources, if `tag` keeps them, are its number throughout the leaves and tiles.
pub(crate) fn rasterize<F>(
    node: NodeId,
    bounds: &Bounds,
    settings: &Settings,
    (phi, lipschitz): (F, f64),
    tag: Tag,
) -> Result<Layers, EvalError>
where
    F: Fn([f64; 3]) -> Result<f64, EvalError> + Sync,
{
    let band = settings.band_width();
    let centres = regions(node, bounds, settings)?
        .into_iter()
        .map(|origin| Ok((origin, phi(region_centre(settings, origin))?)));
    let mut layers = classed(centres, lipschitz, settings, tag)?;
    layers.sdf.par_update_leaves(|t, n, out| -> Result<(), EvalError> {
        for (v, value) in t.leaf_voxels(n)?.zip(out.iter_mut()) {
            *value = sampled(phi(settings.centre(v))?, band)?;
        }
        Ok(())
    })?;
    Ok(layers)
}

/// The leaves and tiles of a field changing at most `lipschitz` times as fast as the
/// distance, by its value at each region's centre in `centres`: a leaf, its values not yet
/// set, where the band may reach the region, a tile inside where it lies past it, nothing
/// outside (ADR-0016, ADR-0028). Its sources, if `tag` keeps them, are its number.
pub(crate) fn classed(
    centres: impl Iterator<Item = Result<(Coord, f64), EvalError>>,
    lipschitz: f64,
    settings: &Settings,
    tag: Tag,
) -> Result<Layers, EvalError> {
    let band = settings.band_width();
    let limit = band + lipschitz * REACH_VOXELS * settings.voxel_size();
    let (mut leaves, mut tiles) = (Vec::new(), Vec::new());
    for centre in centres {
        let (origin, d) = centre?;
        if d <= -limit {
            tiles.push(Edit::AddTile(origin));
        } else if d < limit {
            leaves.push(Edit::Activate(origin));
        }
    }
    leaves.append(&mut tiles);
    let mut layers = Layers::new(to_f32(band), tag.is_some())?;
    layers.edit(&leaves)?;
    let inside = to_f32(-band);
    set_tiles(&mut layers.sdf, |_, _| Ok(inside))?;
    if let (Some(sources), Some(number)) = (&mut layers.sources, tag) {
        fill(sources, number)?;
    }
    Ok(layers)
}

/// Every leaf voxel and tile of `grid` set to `value`.
pub(crate) fn fill(grid: &mut Grid<u32>, value: u32) -> Result<(), EvalError> {
    grid.par_update_leaves(|_, _, out| -> Result<(), EvalError> {
        out.fill(value);
        Ok(())
    })?;
    Ok(set_tiles(grid, |_, _| Ok(value))?)
}

/// The centre of the leaf-sized region at `origin`, in world coordinates: the mean of its
/// voxels' centres, (origin + 4)·h, 4 being half a leaf's edge.
pub(crate) fn region_centre(settings: &Settings, origin: Coord) -> [f64; 3] {
    origin.map(|o| (f64::from(o) + LEAF_EDGE as f64 / 2.0) * settings.voxel_size())
}

/// How many leaf-sized regions hold a voxel centre in `bounds`: what rasterizing `bounds`
/// considers, counted without allocating; at most `u64::MAX`.
pub(crate) fn region_count(
    node: NodeId,
    bounds: &Bounds,
    settings: &Settings,
) -> Result<u64, EvalError> {
    let axes = region_ranges(node, bounds, settings)?;
    Ok(axes.iter().fold(1_u64, |n, (lo, hi)| {
        let along = u64::try_from(hi - lo + 1).unwrap_or(0);
        n.saturating_mul(along)
    }))
}

/// The origins of the leaf-sized regions holding a voxel centre in `bounds`, z slowest.
fn regions(node: NodeId, bounds: &Bounds, settings: &Settings) -> Result<Vec<Coord>, EvalError> {
    let [(x0, x1), (y0, y1), (z0, z1)] = region_ranges(node, bounds, settings)?;
    let mut origins = Vec::new();
    for z in z0..=z1 {
        for y in y0..=y1 {
            for x in x0..=x1 {
                origins.push([x, y, z].map(|r| r * LEAF_EDGE));
            }
        }
    }
    origins.into_iter().map(|o| origin(node, o)).collect()
}

/// Along each axis, the first and last region holding a voxel centre in `bounds`, in
/// leaf-sized steps; the last before the first where none does.
fn region_ranges(
    node: NodeId,
    bounds: &Bounds,
    settings: &Settings,
) -> Result<[(i64, i64); 3], EvalError> {
    let mut axes = [(0, -1); 3];
    for (axis, (lo, hi)) in axes.iter_mut().zip(bounds.lo.into_iter().zip(bounds.hi)) {
        // Voxel i's centre is (i + ½)·h: the first and last whose centre lies in [lo, hi].
        let h = settings.voxel_size();
        let first = index(node, (lo / h - 0.5).ceil())?;
        let last = index(node, (hi / h - 0.5).floor())?;
        *axis = (first.div_euclid(LEAF_EDGE), last.div_euclid(LEAF_EDGE));
    }
    Ok(axes)
}

/// A voxel index, if `value` is one brodo can hold.
fn index(node: NodeId, value: f64) -> Result<i64, EvalError> {
    if value >= f64::from(i32::MIN) && value <= f64::from(i32::MAX) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "an integral value checked to lie in the i32 range"
        )]
        Ok(value as i64)
    } else {
        Err(EvalError::OutOfRange { node })
    }
}

/// A region's origin, if all of its voxels lie in brodo's coordinates.
fn origin(node: NodeId, o: [i64; 3]) -> Result<Coord, EvalError> {
    region_origin(o).ok_or(EvalError::OutOfRange { node })
}
