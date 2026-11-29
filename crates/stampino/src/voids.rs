//! Closed voids (trapped interior air cavities) of a solid's SDF, found by 6-connected
//! component labelling (`brodo::analysis::label`, ARCHITECTURE.md §5.1, ADR-0048).

use std::collections::BTreeMap;

use brodo::analysis::{Connectivity, Label, Labels, label};
use brodo::topology::{Location, Topology};
use brodo::tree::Coord;

use crate::Sdf;
use crate::error::EvalError;
use crate::layers::LEAF_EDGE;
use crate::mesh::world;

/// A closed void inside a solid: an enclosed air region (`φ ≥ 0`) not reachable from the
/// unbounded exterior across voxel faces (6-connectivity, ADR-0048).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Void {
    /// Number of voxels in the void (leaf voxels, tiles, and enclosed background blocks).
    pub voxels: u64,
    /// Approximate volume in the SDF's unit cubed (`voxels · h³`; boundary error ±½h).
    pub volume: f64,
    /// World-space axis-aligned bounding box `[min, max]` of the void's voxels.
    pub bounds: [[f64; 3]; 2],
    /// A world-space point guaranteed to lie inside the void (the centre of its first voxel).
    pub point: [f64; 3],
}

/// Running voxel statistics for one interior air component.
struct Accum {
    voxels: u64,
    lo: Coord,
    hi: Coord,
    first: Coord,
}

impl Accum {
    fn add_box(&mut self, lo: Coord, hi: Coord, count: u64) {
        self.voxels += count;
        for a in 0..3 {
            self.lo[a] = self.lo[a].min(lo[a]);
            self.hi[a] = self.hi[a].max(hi[a]);
        }
    }
}

/// Finds every closed void in `sdf` (ARCHITECTURE.md §5.1, ADR-0048).
///
/// Labels all air regions (`φ ≥ 0`, including tiles and unallocated background) under
/// 6-connectivity via `brodo::analysis::label` and returns every component that does not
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
    let t = sdf.grid.topology();
    let f = sdf.grid.field();
    let labels = label(t, f, |v| v >= 0.0, Connectivity::Six)?;
    let mut voids: BTreeMap<u32, Accum> = BTreeMap::new();
    collect_leaves(t, &labels, &mut voids)?;
    collect_tiles(t, &labels, &mut voids)?;
    collect_enclosed_background(t, &labels, &mut voids)?;
    let voxel_vol = voxel_volume(&sdf.meta.transform);
    let mut out = Vec::with_capacity(voids.len());
    for acc in voids.into_values() {
        let a = world(&sdf.meta.transform, acc.lo.map(|i| f64::from(i) - 0.5));
        let b = world(&sdf.meta.transform, acc.hi.map(|i| f64::from(i) + 0.5));
        let lo = [0, 1, 2].map(|i| a[i].min(b[i]));
        let hi = [0, 1, 2].map(|i| a[i].max(b[i]));
        out.push(Void {
            voxels: acc.voxels,
            volume: acc.voxels as f64 * voxel_vol,
            bounds: [lo, hi],
            point: world(&sdf.meta.transform, acc.first.map(f64::from)),
        });
    }
    Ok(out)
}

fn voxel_volume(a: &[[f64; 4]; 3]) -> f64 {
    let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
    det.abs()
}

fn record(voids: &mut BTreeMap<u32, Accum>, id: u32, lo: Coord, hi: Coord, count: u64) {
    voids.entry(id).and_modify(|acc| acc.add_box(lo, hi, count)).or_insert(Accum {
        voxels: count,
        lo,
        hi,
        first: lo,
    });
}

fn collect_leaves(
    t: &Topology,
    labels: &Labels,
    voids: &mut BTreeMap<u32, Accum>,
) -> Result<(), EvalError> {
    for n in t.leaf_numbers() {
        let leaf = labels.leaf(t, n)?;
        for (v, lbl) in t.leaf_voxels(n)?.zip(leaf) {
            if let Label::Component(id) = lbl
                && !labels.reaches_outside(lbl)
            {
                record(voids, id, v, v, 1);
            }
        }
    }
    Ok(())
}

fn collect_tiles(
    t: &Topology,
    labels: &Labels,
    voids: &mut BTreeMap<u32, Accum>,
) -> Result<(), EvalError> {
    for n in t.tile_numbers() {
        let lbl = labels.tile(t, n)?;
        if let Label::Component(id) = lbl
            && !labels.reaches_outside(lbl)
        {
            let (level, lo) = t.tile(n)?;
            let edge = level.edge();
            let hi = lo.map(|c| c.saturating_add(edge - 1));
            let e = u64::try_from(edge).map_err(|_| EvalError::MeshTooLarge)?;
            record(voids, id, lo, hi, e * e * e);
        }
    }
    Ok(())
}

/// Adds unallocated background `LEAF_EDGE³` blocks lying strictly inside each void's
/// bounding box whose brodo label belongs to that void.
fn collect_enclosed_background(
    t: &Topology,
    labels: &Labels,
    voids: &mut BTreeMap<u32, Accum>,
) -> Result<(), EvalError> {
    let step = i32::try_from(LEAF_EDGE).map_err(|_| EvalError::MeshTooLarge)?;
    let block_voxels = u64::try_from(LEAF_EDGE).map_err(|_| EvalError::MeshTooLarge)?.pow(3);
    for (&id, acc) in voids.iter_mut() {
        let target = Label::Component(id);
        let lo = acc.lo.map(|c| c.div_euclid(step) * step);
        let hi = acc.hi.map(|c| c.div_euclid(step) * step);
        let mut z = lo[2];
        while z <= hi[2] {
            let mut y = lo[1];
            while y <= hi[1] {
                let mut x = lo[0];
                while x <= hi[0] {
                    let origin = [x, y, z];
                    if matches!(t.locate(origin), Location::Background)
                        && labels.label_at(t, origin)? == target
                    {
                        acc.voxels += block_voxels;
                    }
                    x = match x.checked_add(step) {
                        Some(next) => next,
                        None => break,
                    };
                }
                y = match y.checked_add(step) {
                    Some(next) => next,
                    None => break,
                };
            }
            z = match z.checked_add(step) {
                Some(next) => next,
                None => break,
            };
        }
    }
    Ok(())
}
