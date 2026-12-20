//! Beam lattices cut by a solid (ARCHITECTURE.md §5.1, ADR-0059).
//!
//! A lattice's value at p is the least, over its struts, of the distance from p to the
//! strut's segment, less the radius at p's z: each strut a capsule. The radius is a law
//! along z whose slope is bounded by its control values, so the field changes at most
//! 1 + that bound times as fast as the distance.
//!
//! Its struts are found once a leaf-sized region of the body's: those of the cells meeting
//! the box of the reach about the region's centre, kept within the reach. The reach is the
//! band, the region's whole cube's farthest point scaled by the field's slope, and the
//! largest radius, so that every strut that could bring a point of the region within the
//! band is listed. A region with no strut in reach is valued at the reach.

use std::collections::BTreeMap;

use brodo::tree::Coord;
use stampo_param::{GraphError, LatticeCell, Law, NodeId};

use crate::error::EvalError;
use crate::grid::csg;
use crate::grid::layers::{self, Edit, Layers, Tag, sampled, set_tiles, to_f32};
use crate::law;
use crate::raster::{REACH_VOXELS, region_centre};
use crate::settings::Settings;
use crate::vector::{SQRT_3, dot, length, sub};

/// A strut: its segment's two ends.
type Strut = ([f64; 3], [f64; 3]);

/// The struts a region of the budget stands for: a leaf's values take 2 KiB, a strut 48
/// bytes, so a region for every 32 struts listed counts the lists at least as the leaves.
pub(crate) const STRUTS_A_REGION: u64 = 32;

/// A lattice's parameters, as its graph's values came to.
pub(crate) struct Beams<'g> {
    /// The unit cell.
    pub(crate) cell: LatticeCell,
    /// A cell's edge.
    pub(crate) size: f64,
    /// The radius along z.
    pub(crate) radius: &'g Law,
    /// How many times as fast as the distance the field changes at most: 1 and the bound
    /// on the law's slope.
    pub(crate) lipschitz: f64,
}

impl Beams<'_> {
    /// The struts of the cell whose corner is the origin.
    fn local(&self) -> Vec<Strut> {
        let a = self.size;
        match self.cell {
            LatticeCell::SimpleCubic => {
                vec![
                    ([0.0; 3], [a, 0.0, 0.0]),
                    ([0.0; 3], [0.0, a, 0.0]),
                    ([0.0; 3], [0.0, 0.0, a]),
                ]
            }
            LatticeCell::BodyCentred => {
                let centre = [0.5 * a; 3];
                let corner = |i: u8| [1, 2, 4].map(|bit| if i & bit == 0 { 0.0 } else { a });
                (0..8).map(|i| (corner(i), centre)).collect()
            }
        }
    }

    /// How far from a region's centre a strut is listed: the band, the region's whole
    /// cube's farthest point, 4√3 voxels, scaled by the field's slope, and the largest
    /// radius (ADR-0059).
    fn reach(&self, settings: &Settings) -> f64 {
        let h = settings.voxel_size();
        settings.band_width() + self.lipschitz * 4.0 * SQRT_3 * h + self.largest_radius()
    }

    /// The most struts a region's list considers, before any is made: those of the cells
    /// meeting the box of the reach about its centre, at most ⌊2·reach / size⌋ + 3 along
    /// each axis; at most `u64::MAX`.
    pub(crate) fn most_listed(&self, settings: &Settings) -> u64 {
        let along = (2.0 * self.reach(settings) / self.size).floor() + 3.0;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a positive whole number, saturating past u64"
        )]
        let along = along.min(1.0e19) as u64;
        let struts = match self.cell {
            LatticeCell::SimpleCubic => 3,
            LatticeCell::BodyCentred => 8,
        };
        along.saturating_mul(along).saturating_mul(along).saturating_mul(struts)
    }

    /// The largest radius: the law's largest control value, which its values do not pass,
    /// its weights being one.
    fn largest_radius(&self) -> f64 {
        self.radius.values().iter().copied().fold(0.0, f64::max)
    }

    /// The radius at `z`, the law clamped to its first and last knot.
    fn radius_at(&self, z: f64) -> Result<f64, EvalError> {
        law::value(self.radius, z)
    }

    /// The struts of the cells meeting the box from `lo` to `hi` whose own boxes meet it, a
    /// cell's struts lying within it.
    fn struts_in(&self, (lo, hi): ([f64; 3], [f64; 3]), local: &[Strut]) -> Vec<Strut> {
        let a = self.size;
        let cells: [(i64, i64); 3] =
            std::array::from_fn(|i| (cell_index(lo[i] / a - 1.0), cell_index(hi[i] / a)));
        let mut out = Vec::new();
        for z in cells[2].0..=cells[2].1 {
            for y in cells[1].0..=cells[1].1 {
                for x in cells[0].0..=cells[0].1 {
                    let corner = [x, y, z].map(|k| k as f64 * a);
                    for (p, q) in local {
                        let strut = (add(*p, corner), add(*q, corner));
                        if (0..3).all(|i| {
                            strut.0[i].min(strut.1[i]) <= hi[i]
                                && strut.0[i].max(strut.1[i]) >= lo[i]
                        }) {
                            out.push(strut);
                        }
                    }
                }
            }
        }
        out
    }

    /// The value at `p` from `struts`, `far` where there are none.
    fn beam_value(&self, p: [f64; 3], struts: &[Strut], far: f64) -> Result<f64, EvalError> {
        if struts.is_empty() {
            return Ok(far);
        }
        let nearest = struts.iter().map(|s| segment_distance(p, s)).fold(f64::INFINITY, f64::min);
        Ok(nearest - self.radius_at(p[2])?)
    }
}

/// The cell holding the coordinate `x`, in cells, within `i64`'s range.
fn cell_index(x: f64) -> i64 {
    #[expect(clippy::cast_possible_truncation, reason = "an integral value within i64")]
    let cell = x.floor().clamp(-1.0e15, 1.0e15) as i64;
    cell
}

fn add([ax, ay, az]: [f64; 3], [bx, by, bz]: [f64; 3]) -> [f64; 3] {
    [ax + bx, ay + by, az + bz]
}

/// The distance from `p` to the segment from `a` to `b`.
fn segment_distance(p: [f64; 3], (a, b): &Strut) -> f64 {
    let (ab, ap) = (sub(*b, *a), sub(p, *a));
    let t = (dot(ap, ab) / dot(ab, ab)).clamp(0.0, 1.0);
    length(sub(ap, ab.map(|c| c * t)))
}

/// `body` cut to the lattice `beams`: at every voxel of its leaves and tiles the larger of
/// its value and the lattice's. The lattice is valued at `body`'s leaf-sized regions alone,
/// each region's struts listed once (ADR-0059), and classed as [`crate::raster`] classes a
/// shape's; its source, if `tag` keeps it, is its number throughout its leaves and tiles.
///
/// # Errors
///
/// Those of the law's values; brodo's errors from editing and reading the grids;
/// [`GraphError::UnknownNode`] for `node` were a leaf to lie at none of `body`'s regions,
/// which no input reaches, the lattice's leaves being made at them.
pub(crate) fn cut(
    node: NodeId,
    body: Layers,
    beams: &Beams<'_>,
    settings: &Settings,
    tag: Tag,
) -> Result<Layers, EvalError> {
    let origins = layers::origins(body.sdf.topology())?;
    let (band, h) = (settings.band_width(), settings.voxel_size());
    let limit = band + beams.lipschitz * REACH_VOXELS * h;
    let reach = beams.reach(settings);
    let local = beams.local();
    let mut lists: Vec<Vec<Strut>> = Vec::with_capacity(origins.len());
    let (mut leaves, mut tiles) = (Vec::new(), Vec::new());
    for origin in &origins {
        let c = region_centre(settings, *origin);
        let mut list = beams.struts_in((c.map(|x| x - reach), c.map(|x| x + reach)), &local);
        list.retain(|s| segment_distance(c, s) <= reach);
        list.shrink_to_fit();
        let d = beams.beam_value(c, &list, reach)?;
        if d <= -limit {
            tiles.push(Edit::AddTile(*origin));
        } else if d < limit {
            leaves.push(Edit::Activate(*origin));
        }
        lists.push(list);
    }
    let index: BTreeMap<Coord, usize> = origins.iter().enumerate().map(|(i, o)| (*o, i)).collect();
    leaves.append(&mut tiles);
    let mut lattice = Layers::new(to_f32(band), tag.is_some())?;
    lattice.edit(&leaves)?;
    if let (Some(sources), Some(number)) = (&mut lattice.sources, tag) {
        sources.par_update_leaves(|_, _, out| -> Result<(), EvalError> {
            out.fill(number);
            Ok(())
        })?;
        set_tiles(sources, |_, _| Ok(number))?;
    }
    lattice.sdf.par_update_leaves(|t, n, out| -> Result<(), EvalError> {
        let list = index
            .get(&t.leaf_origin(n)?)
            .and_then(|i| lists.get(*i))
            .ok_or(GraphError::UnknownNode(node))?;
        for (v, value) in t.leaf_voxels(n)?.zip(out.iter_mut()) {
            *value = sampled(beams.beam_value(settings.centre(v), list, reach)?, band)?;
        }
        Ok(())
    })?;
    let inside = to_f32(-band);
    set_tiles(&mut lattice.sdf, |_, _| Ok(inside))?;
    Ok(csg::join(csg::Boolean::Intersection, body, &lattice)?)
}
