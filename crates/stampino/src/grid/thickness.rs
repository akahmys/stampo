//! The minimum wall thickness check (ARCHITECTURE.md §5.1, ADR-0025, ADR-0045): a wall is
//! thinner than `t` where the Euclidean depth `d_QEF` on its medial axis is under `t`/2.
//!
//! An inside voxel is on the medial axis, discretely, where its Euclidean depth (distance to
//! the solid's Hermite-QEF surface `qef::dc_mesh`) is at least that of each of its 26
//! neighbours. Using `d_QEF` instead of raw φ eliminates union-seam false positives and
//! removes the `2 × band` thickness cap (inside tiles within `t/2 + 2h` of leaves are split
//! on demand and evaluated against the QEF mesh).

use std::collections::BTreeMap;

use brodo::accessor::ValueAccessor;
use brodo::grid::Grid;
use brodo::hermite::Hermite;
use brodo::topology::Topology;

use super::layers::{Edit, LEAF_EDGE, apply, set_tiles, to_f32};
use super::mesh::{step, world};
use super::offset::{Nearest, grown};
use super::{Lattice, OpError, qef};

/// The centres, in world coordinates, of the voxels on the medial axis of walls of
/// `original` thinner than twice `half`, in the order of the grid's leaves, its depth from
/// the Hermite-QEF surface `hermite` makes (ADR-0025, ADR-0045).
///
/// # Errors
///
/// [`OpError::OffsetOverBudget`] if splitting inside tiles to reach `half` exceeds the
/// lattice's most regions; [`OpError::MeshTooLarge`]; brodo's errors from reading and
/// editing the grid.
pub(crate) fn thin_medial(
    original: &Grid<f32>,
    hermite: &Hermite,
    lattice: &Lattice,
    half: f64,
) -> Result<Vec<[f64; 3]>, OpError> {
    let depths = depth_grid(original, hermite, lattice, half)?;
    medial_thin(&depths, &lattice.voxel_to_world(), half)
}

/// The local wall thickness of `original` at every inside voxel, from the Hermite-QEF
/// surface `hermite` makes, and `0` outside (ADR-0025, ADR-0045).
///
/// Every inside tile is split into leaves (counted against the lattice's most regions
/// before allocation), Euclidean depth `d_QEF` is evaluated from the surface, discrete
/// medial balls `(m, r = d_QEF(m))` are extracted, and every inside voxel `p` receives the
/// diameter `2r` of the largest medial ball containing `p` (at least `2 · d_QEF(p)`).
///
/// # Errors
///
/// [`OpError::OffsetOverBudget`] if splitting all inside tiles exceeds the lattice's most
/// regions; [`OpError::MeshTooLarge`]; brodo's errors from reading and editing the grid.
pub(crate) fn thickness(
    original: &Grid<f32>,
    hermite: &Hermite,
    lattice: &Lattice,
) -> Result<Grid<f32>, OpError> {
    let transform = lattice.voxel_to_world();
    let depths = full_depth_grid(original, hermite, lattice)?;
    let balls = medial_balls(&depths, &transform)?;
    let bins = bin_balls(depths.topology(), &balls, lattice.voxel_size())?;
    stamp_thickness(&depths, &transform, &balls, &bins)
}

struct Ball {
    center: [f64; 3],
    voxel: [i32; 3],
    r: f64,
}

/// Splits every inside tile of `original` into leaves (bounded by the lattice's most regions) and
/// evaluates Euclidean depth `d_QEF` at every inside voxel.
fn full_depth_grid(
    original: &Grid<f32>,
    hermite: &Hermite,
    lattice: &Lattice,
) -> Result<Grid<f32>, OpError> {
    let h = lattice.voxel_size();
    let orig_t = original.topology();
    let step_i32 = i32::try_from(LEAF_EDGE).map_err(|_| OpError::MeshTooLarge)?;
    let mut edits = Vec::new();
    for n in orig_t.leaf_numbers() {
        edits.push(Edit::Activate(orig_t.leaf_origin(n)?));
    }
    let mut total = u64::try_from(edits.len()).map_err(|_| OpError::MeshTooLarge)?;
    for n in orig_t.tile_numbers() {
        if original.field().tile(orig_t, n)? >= 0.0 {
            continue;
        }
        let (level, o) = orig_t.tile(n)?;
        let count_axis = level.edge() / step_i32;
        let per_tile = u64::try_from(count_axis).map_err(|_| OpError::MeshTooLarge)?.pow(3);
        total = total.saturating_add(per_tile);
        if total > lattice.max_regions() {
            return Err(OpError::OffsetOverBudget { regions: total, most: lattice.max_regions() });
        }
        push_tile_leaves(&mut edits, o, count_axis, step_i32)?;
    }
    let mut depths = Grid::new(0.0_f32);
    depths.edit(|e| apply(e, &edits))?;
    let reach = leaf_diagonal(depths.topology(), h)?;
    let nearest = Nearest::new(qef::dc_mesh(hermite, h)?, LEAF_EDGE as f64 * h);
    let transform = &lattice.voxel_to_world();
    depths.par_update_leaves(|t, n, out| -> Result<(), OpError> {
        let mut at = ValueAccessor::new(orig_t, original.field())?;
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

fn push_tile_leaves(
    edits: &mut Vec<Edit>,
    origin: [i32; 3],
    count: i32,
    step_i32: i32,
) -> Result<(), OpError> {
    for dz in 0..count {
        for dy in 0..count {
            for dx in 0..count {
                let off = [dx * step_i32, dy * step_i32, dz * step_i32];
                edits.push(Edit::Activate(step(origin, off)?));
            }
        }
    }
    Ok(())
}

fn leaf_diagonal(t: &Topology, h: f64) -> Result<f64, OpError> {
    let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
    for n in t.leaf_numbers() {
        let o = t.leaf_origin(n)?;
        for a in 0..3 {
            lo[a] = lo[a].min(o[a]);
            hi[a] = hi[a].max(o[a]);
        }
    }
    if lo[0] > hi[0] {
        return Ok(h);
    }
    let edge = LEAF_EDGE as f64;
    let d = [0, 1, 2].map(|a| (f64::from(hi[a]) - f64::from(lo[a]) + edge) * h);
    Ok((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() + 2.0 * h)
}

/// Extracts all discrete medial-axis balls `(center, r = d_QEF)` sorted by descending `r`.
fn medial_balls(depths: &Grid<f32>, transform: &[[f64; 4]; 3]) -> Result<Vec<Ball>, OpError> {
    let t = depths.topology();
    let mut balls = Vec::new();
    for n in t.leaf_numbers() {
        for v in t.leaf_voxels(n)? {
            let d = f64::from(depths.value_at(v)?);
            if d <= 0.0 {
                continue;
            }
            let mut deepest = true;
            for offset in NEIGHBOURS {
                deepest &= f64::from(depths.value_at(step(v, offset)?)?) <= d;
            }
            if deepest {
                balls.push(Ball { center: world(transform, v.map(f64::from)), voxel: v, r: d });
            }
        }
    }
    balls.sort_by(|a, b| b.r.total_cmp(&a.r).then_with(|| a.voxel.cmp(&b.voxel)));
    Ok(balls)
}

/// Bins `balls` (already sorted by descending `r`) into every active leaf their bounding box
/// overlaps.
fn bin_balls(t: &Topology, balls: &[Ball], h: f64) -> Result<Vec<Vec<usize>>, OpError> {
    let step_i32 = i32::try_from(LEAF_EDGE).map_err(|_| OpError::MeshTooLarge)?;
    let mut origin_to_idx = BTreeMap::new();
    let (mut min_o, mut max_o) = ([i32::MAX; 3], [i32::MIN; 3]);
    for n in t.leaf_numbers() {
        let o = t.leaf_origin(n)?;
        origin_to_idx.insert(o, n.get() as usize);
        for a in 0..3 {
            min_o[a] = min_o[a].min(o[a]);
            max_o[a] = max_o[a].max(o[a]);
        }
    }
    let mut bins = vec![Vec::new(); t.leaf_count()];
    if origin_to_idx.is_empty() {
        return Ok(bins);
    }
    for (bi, ball) in balls.iter().enumerate() {
        let r_vox = ceil_voxels(ball.r / h);
        let lo = [0, 1, 2].map(|a| {
            (ball.voxel[a].saturating_sub(r_vox).div_euclid(step_i32) * step_i32).max(min_o[a])
        });
        let hi = [0, 1, 2].map(|a| {
            (ball.voxel[a].saturating_add(r_vox).div_euclid(step_i32) * step_i32).min(max_o[a])
        });
        add_ball_to_bins(&origin_to_idx, &mut bins, bi, lo, hi, step_i32);
    }
    Ok(bins)
}

fn ceil_voxels(x: f64) -> i32 {
    if !x.is_finite() || x <= 0.0 {
        return 1;
    }
    let target = x.ceil() + 1.0;
    let (mut lo, mut hi) = (1_i32, i32::MAX / 2);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if f64::from(mid) < target {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

fn add_ball_to_bins(
    origin_to_idx: &BTreeMap<[i32; 3], usize>,
    bins: &mut [Vec<usize>],
    bi: usize,
    lo: [i32; 3],
    hi: [i32; 3],
    step_i32: i32,
) {
    let mut z = lo[2];
    while z <= hi[2] {
        let mut y = lo[1];
        while y <= hi[1] {
            let mut x = lo[0];
            while x <= hi[0] {
                if let Some(&idx) = origin_to_idx.get(&[x, y, z]) {
                    bins[idx].push(bi);
                }
                x = match x.checked_add(step_i32) {
                    Some(next) => next,
                    None => break,
                };
            }
            y = match y.checked_add(step_i32) {
                Some(next) => next,
                None => break,
            };
        }
        z = match z.checked_add(step_i32) {
            Some(next) => next,
            None => break,
        };
    }
}

/// Stamps `max(2·d_QEF(p), max_{covering ball} 2·r)` in parallel across leaves with early exit.
fn stamp_thickness(
    depths: &Grid<f32>,
    transform: &[[f64; 4]; 3],
    balls: &[Ball],
    bins: &[Vec<usize>],
) -> Result<Grid<f32>, OpError> {
    let mut grid = depths.clone();
    grid.par_update_leaves(|t, n, out| -> Result<(), OpError> {
        let candidates = &bins[n.get() as usize];
        for (v, value) in t.leaf_voxels(n)?.zip(out.iter_mut()) {
            let d = f64::from(*value);
            if d <= 0.0 {
                continue;
            }
            let p = world(transform, v.map(f64::from));
            let mut best = 2.0 * d;
            for &bi in candidates {
                let b = &balls[bi];
                if 2.0 * b.r <= best {
                    break;
                }
                let dx = p[0] - b.center[0];
                let dy = p[1] - b.center[1];
                let dz = p[2] - b.center[2];
                if dx * dx + dy * dy + dz * dz <= b.r * b.r {
                    best = 2.0 * b.r;
                    break;
                }
            }
            *value = to_f32(best);
        }
        Ok(())
    })?;
    Ok(grid)
}

/// Builds a depth grid (`> 0` inside, `0` outside, `reach` on unsplit deep tiles) from
/// `original`'s Hermite-QEF surface, splitting inside tiles within `half + 2h` of leaves.
fn depth_grid(
    original: &Grid<f32>,
    hermite: &Hermite,
    lattice: &Lattice,
    half: f64,
) -> Result<Grid<f32>, OpError> {
    let h = lattice.voxel_size();
    let band = lattice.band_width();
    let reach = half + 2.0 * h;
    let nearest = Nearest::new(qef::dc_mesh(hermite, h)?, LEAF_EDGE as f64 * h);
    let mut depths = Grid::new(0.0_f32);
    let mut edits = Vec::new();
    for n in original.topology().leaf_numbers() {
        edits.push(Edit::Activate(original.topology().leaf_origin(n)?));
    }
    for n in original.topology().tile_numbers() {
        edits.push(Edit::AddTile(original.topology().tile(n)?.1));
    }
    depths.edit(|e| apply(e, &edits))?;
    if reach > band {
        let splits = grown(depths.topology(), reach, h, false, lattice.max_regions())?;
        depths.edit(|e| apply(e, &splits))?;
    }
    let deep_tile = to_f32(reach);
    set_tiles(&mut depths, |_, _| Ok(deep_tile))?;
    let transform = &lattice.voxel_to_world();
    depths.par_update_leaves(|t, n, out| -> Result<(), OpError> {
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
) -> Result<Vec<[f64; 3]>, OpError> {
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
