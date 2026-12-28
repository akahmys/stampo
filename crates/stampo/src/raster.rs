//! Rasterizing a signed distance into a narrow band on a brodo grid (ARCHITECTURE.md §5.1,
//! ADR-0016).

use brodo::grid::Grid;
use brodo::tree::Coord;
use rayon::iter::{IntoParallelIterator, ParallelIterator};
use stampo_param::NodeId;

use crate::error::EvalError;
use crate::grid::layers::{LEAF_EDGE, of_regions, region_origin, sampled};
use crate::settings::Settings;
use crate::vector::SQRT_3;

/// The distance from a leaf-sized region's centre to its farthest sample, in voxels:
/// 3.5 voxels along each axis.
const REACH_VOXELS: f64 = 3.5 * SQRT_3;

/// A box with its edges along the axes: a shape's own, or, grown by the band, the one
/// outside which its distance is at least the band's half-width.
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

    /// The box of its eight corners mapped by `map`.
    pub(crate) fn mapped(self, map: impl Fn([f64; 3]) -> [f64; 3]) -> Self {
        let mut out = Self { lo: [f64::INFINITY; 3], hi: [f64::NEG_INFINITY; 3] };
        let ends = [self.lo, self.hi];
        for corner in 0..8_usize {
            let p = map([0, 1, 2].map(|a| ends[corner >> a & 1][a]));
            out = out.hull(Self { lo: p, hi: p });
        }
        out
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
/// the reach to its farthest sample scaled by `lipschitz` (ADR-0016, ADR-0028).
pub(crate) fn rasterize<F>(
    node: NodeId,
    bounds: &Bounds,
    settings: &Settings,
    (phi, lipschitz): (F, f64),
) -> Result<Grid<f32>, EvalError>
where
    F: Fn([f64; 3]) -> Result<f64, EvalError> + Sync,
{
    let band = settings.band_width();
    // Each region's centre is evaluated in parallel and classed in the regions' order, so that
    // the grid and the first error are those of a walk of them in turn.
    let centres: Vec<_> = regions(node, bounds, settings)?
        .into_par_iter()
        .map(|origin| Ok((origin, phi(region_centre(settings, origin))?)))
        .collect();
    let mut grid = classed(centres.into_iter(), lipschitz, settings)?;
    grid.par_update_leaves(|t, n, out| -> Result<(), EvalError> {
        for (v, value) in t.leaf_voxels(n)?.zip(out.iter_mut()) {
            *value = sampled(phi(settings.centre(v))?, band)?;
        }
        Ok(())
    })?;
    Ok(grid)
}

/// The leaves and tiles of a field changing at most `lipschitz` times as fast as the
/// distance, by its value at each region's centre in `centres`: a leaf, its values not yet
/// set, where the band may reach the region, a tile inside where it lies past it, nothing
/// outside (ADR-0016, ADR-0028).
pub(crate) fn classed(
    centres: impl Iterator<Item = Result<(Coord, f64), EvalError>>,
    lipschitz: f64,
    settings: &Settings,
) -> Result<Grid<f32>, EvalError> {
    let band = settings.band_width();
    let limit = band + lipschitz * REACH_VOXELS * settings.voxel_size();
    let (mut leaves, mut tiles) = (Vec::new(), Vec::new());
    for centre in centres {
        let (origin, d) = centre?;
        if d <= -limit {
            tiles.push(origin);
        } else if d < limit {
            leaves.push(origin);
        }
    }
    Ok(of_regions(&leaves, &tiles, band)?)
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

#[cfg(test)]
mod tests {
    use stampo_param::{Cylinder, Graph, Node, Unit};

    use super::{Bounds, rasterize};
    use crate::{EvalError, Settings};

    /// A field failing at every region's centre past x = 0 gives the first such region's
    /// error, in the regions' order, x fastest and z slowest, at any thread count (CODING.md
    /// Rule 22), though that region's is made to come last.
    #[test]
    fn the_first_region_s_error_is_returned_at_any_thread_count()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut graph = Graph::new(Unit::Millimetre);
        let node = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
        let bounds = Bounds { lo: [-31.5; 3], hi: [31.5; 3] };
        let settings = Settings::new(1.0, 3)?;
        // The lowest region past x = 0 has its centre at (4, −28, −28).
        let field = |p: [f64; 3]| {
            if p[0] < 0.0 {
                return Ok(0.0);
            }
            #[expect(clippy::cast_possible_truncation, reason = "a centre is a whole number")]
            let at = p.map(|c| c as i32);
            if at == [4, -28, -28] {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(EvalError::NoNormal { node, at, axis: 0 })
        };
        for threads in [1, 2, 8] {
            let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build()?;
            let made = pool.install(|| rasterize(node, &bounds, &settings, (field, 1.0)));
            let Err(EvalError::NoNormal { at, .. }) = made else {
                return Err("no such error".into());
            };
            assert_eq!(at, [4, -28, -28], "{threads} threads");
        }
        Ok(())
    }
}
