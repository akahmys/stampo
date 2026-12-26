//! The minimum wall thickness check (ARCHITECTURE.md §5.1, ADR-0025, ADR-0045): a wall is
//! thinner than `t` where the Euclidean depth `d_QEF` on its medial axis is under `t`/2.
//!
//! An inside voxel is on the medial axis, discretely, where its Euclidean depth (distance to
//! the solid's Hermite-QEF surface `qef::dc_mesh`) is at least that of each of its 26
//! neighbours. Using `d_QEF` instead of raw φ eliminates union-seam false positives and
//! removes the `2 × band` thickness cap (inside tiles within `t/2 + 2h` of leaves are split
//! on demand and evaluated against the QEF mesh). The wall thickness field takes its medial
//! balls more widely, every voxel with a neighbour across the wall among them, each
//! corrected across it (`thickness`).

use std::collections::{BTreeMap, BTreeSet};

use brodo::accessor::ValueAccessor;
use brodo::grid::Grid;
use brodo::hermite::Hermite;
use brodo::parallel::par_reduce;
use brodo::topology::{LeafNumber, Location, Topology};

use super::layers::{
    Edit, LEAF_EDGE, LEAF_VOXELS, apply, origins, region_origin, set_tiles, steps_within, to_f32,
};
use super::mesh::{step, world};
use super::nearest::Nearest;
use super::vector::{along, dot, sub};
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
/// before allocation), and Euclidean depth `d_QEF` and the unit normal n = (p − q)/d to the
/// nearest point q are evaluated at every inside voxel. A voxel is a medial ball's centre
/// where its depth is at least its 26 neighbours', or where an inside neighbour's normal
/// faces its own (n · n′ < [`ACROSS`]); its radius is corrected across the medial surface
/// over those neighbours, r* = max(d, (d + d′ + (m′ − m) · n)/2), and its centre moved to
/// m + (r* − d) n. Every inside voxel `p` receives the diameter `2r*` of the largest ball
/// within a voxel of reaching it, |p − c| ≤ r* + h (at least `2 · d_QEF(p)`).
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
    let h = lattice.voxel_size();
    let (depths, normals) = full_depth_grid(original, hermite, lattice)?;
    let balls = medial_balls(&Medial { depths: &depths, normals: &normals, transform, h })?;
    let bins = bin_balls(depths.topology(), &balls, h)?;
    stamp_thickness(&depths, &transform, &balls, &bins, h)
}

/// The bound on n · n′ under which two neighbours' nearest points lie on faces facing each
/// other, within 60° of it (`spikes/q43b-thickness-medial`, ADR-0025).
const ACROSS: f64 = -0.5;

struct Ball {
    center: [f64; 3],
    voxel: [i32; 3],
    r: f64,
    /// How far from its voxel it reaches a voxel: its radius, a voxel and its centre's move.
    reach: f64,
}

/// Each inside voxel's unit normal, by its leaf and its place in the leaf; NaN where its
/// nearest point was not found.
struct Normals {
    index: BTreeMap<[i32; 3], usize>,
    leaves: Vec<std::sync::OnceLock<Box<[[f32; 3]; LEAF_VOXELS]>>>,
}

impl Normals {
    fn new(t: &Topology) -> Result<Self, OpError> {
        let mut index = BTreeMap::new();
        for n in t.leaf_numbers() {
            index.insert(t.leaf_origin(n)?, n.get() as usize);
        }
        let leaves = (0..t.leaf_count()).map(|_| std::sync::OnceLock::new()).collect();
        Ok(Self { index, leaves })
    }

    /// Voxel `v`'s leaf origin and its place in the leaf, x fastest.
    fn place(v: [i32; 3]) -> Result<([i32; 3], usize), OpError> {
        let edge = i32::try_from(LEAF_EDGE).map_err(|_| OpError::MeshTooLarge)?;
        let o = v.map(|c| c.div_euclid(edge) * edge);
        let l = [0, 1, 2].map(|a| usize::try_from(v[a] - o[a]).unwrap_or(0));
        let e = usize::try_from(edge).map_err(|_| OpError::MeshTooLarge)?;
        Ok((o, l[0] + e * (l[1] + e * l[2])))
    }

    fn get(&self, v: [i32; 3]) -> Result<Option<[f64; 3]>, OpError> {
        let (o, i) = Self::place(v)?;
        let Some(block) = self.index.get(&o).and_then(|&n| self.leaves.get(n)?.get()) else {
            return Ok(None);
        };
        let n = block[i];
        Ok(if n[0].is_nan() { None } else { Some(n.map(f64::from)) })
    }
}

/// Splits every inside tile of `original` into leaves (bounded by the lattice's most regions) and
/// evaluates Euclidean depth `d_QEF` and the unit normal to its nearest point at every inside
/// voxel.
fn full_depth_grid(
    original: &Grid<f32>,
    hermite: &Hermite,
    lattice: &Lattice,
) -> Result<(Grid<f32>, Normals), OpError> {
    let h = lattice.voxel_size();
    let mut depths = full_leaves(original, lattice)?;
    let reach = leaf_diagonal(depths.topology(), h)?;
    let nearest = Nearest::new(qef::dc_mesh(hermite, h)?)?;
    let normals = Normals::new(depths.topology())?;
    let transform = &lattice.voxel_to_world();
    let orig_t = original.topology();
    depths.par_update_leaves(|t, n, out| -> Result<(), OpError> {
        let mut at = ValueAccessor::new(orig_t, original.field())?;
        let mut block = Box::new([[f32::NAN; 3]; LEAF_VOXELS]);
        for (v, value) in t.leaf_voxels(n)?.zip(out.iter_mut()) {
            *value = 0.0;
            if at.get(v) >= 0.0 {
                continue;
            }
            let p = world(transform, v.map(f64::from));
            let (d, foot) = nearest.nearest(p, reach);
            *value = to_f32(d);
            if let Some(q) = foot
                && d > 0.0
            {
                block[Normals::place(v)?.1] = [0, 1, 2].map(|a| to_f32((p[a] - q[a]) / d));
            }
        }
        // Each leaf is updated once, so its normals are set once.
        let cell = normals.leaves.get(n.get() as usize).ok_or(OpError::MeshTooLarge)?;
        cell.set(block).map_err(|_| OpError::MeshTooLarge)
    })?;
    Ok((depths, normals))
}

/// A grid of `original`'s leaves and of every inside tile split into leaves, counted against
/// the lattice's most regions before allocation.
fn full_leaves(original: &Grid<f32>, lattice: &Lattice) -> Result<Grid<f32>, OpError> {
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

/// The medial balls, sorted by descending radius and then by voxel: each leaf's are found in
/// parallel, then joined in the grid's order, the error of the lowest-numbered leaf that
/// failed returned.
fn medial_balls(medial: &Medial<'_>) -> Result<Vec<Ball>, OpError> {
    let t = medial.depths.topology();
    let each = |n: LeafNumber, _: &[f32; LEAF_VOXELS]| -> Result<Vec<Ball>, OpError> {
        let mut balls = Vec::new();
        for v in t.leaf_voxels(n)? {
            if let Some(ball) = medial.ball_at(v)? {
                balls.push(ball);
            }
        }
        Ok(balls)
    };
    let joined = |a: Result<Vec<Ball>, OpError>, b: Result<Vec<Ball>, OpError>| {
        let mut a = a?;
        a.extend(b?);
        Ok(a)
    };
    let mut balls = par_reduce(t, medial.depths.field(), Ok(Vec::new()), each, joined)??;
    balls.sort_by(|a, b| b.r.total_cmp(&a.r).then_with(|| a.voxel.cmp(&b.voxel)));
    Ok(balls)
}

/// What a medial ball is found from: the depths, the normals, the grid's transform and its
/// voxel size.
struct Medial<'a> {
    depths: &'a Grid<f32>,
    normals: &'a Normals,
    transform: [[f64; 4]; 3],
    h: f64,
}

impl Medial<'_> {
    /// Voxel `v`'s medial ball, if it holds one: inside and deepest among its 26 neighbours,
    /// or with an inside neighbour whose normal faces its own (n · n′ < [`ACROSS`]); its
    /// radius r* = max(d, (d + d′ + (m′ − m) · n)/2) over those neighbours, its centre
    /// m + (r* − d) n.
    fn ball_at(&self, v: [i32; 3]) -> Result<Option<Ball>, OpError> {
        let d = f64::from(self.depths.value_at(v)?);
        if d <= 0.0 {
            return Ok(None);
        }
        let normal = self.normals.get(v)?;
        let m = world(&self.transform, v.map(f64::from));
        let (mut deepest, mut across, mut r) = (true, false, d);
        for offset in NEIGHBOURS {
            let u = step(v, offset)?;
            let d2 = f64::from(self.depths.value_at(u)?);
            deepest &= d2 <= d;
            let Some(n) = normal else { continue };
            let Some(n2) = (if d2 > 0.0 { self.normals.get(u)? } else { None }) else {
                continue;
            };
            if dot(n, n2) >= ACROSS {
                continue;
            }
            across = true;
            let m2 = world(&self.transform, u.map(f64::from));
            r = r.max(0.5 * (d + d2 + dot(sub(m2, m), n)));
        }
        if !(deepest || across) {
            return Ok(None);
        }
        let moved = r - d;
        let center = normal.map_or(m, |n| along(m, n, moved));
        Ok(Some(Ball { center, voxel: v, r, reach: r + self.h + moved }))
    }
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
        let r_vox = ceil_voxels(ball.reach / h);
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
    for origin in steps_within(lo, hi, step_i32) {
        if let Some(&idx) = origin_to_idx.get(&origin) {
            bins[idx].push(bi);
        }
    }
}

/// Stamps `max(2·d_QEF(p), 2r of the largest ball with |p − c| ≤ r + h)` in parallel across
/// leaves with early exit.
fn stamp_thickness(
    depths: &Grid<f32>,
    transform: &[[f64; 4]; 3],
    balls: &[Ball],
    bins: &[Vec<usize>],
    h: f64,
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
                let covers = b.r + h;
                if dx * dx + dy * dy + dz * dz <= covers * covers {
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
    let nearest = Nearest::new(qef::dc_mesh(hermite, h)?)?;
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
        let splits = splits(depths.topology(), reach, h, lattice.max_regions())?;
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

/// The edits that split every tile within `reach` of a leaf, at most `max_regions` of them.
fn splits(t: &Topology, reach: f64, h: f64, max_regions: u64) -> Result<Vec<Edit>, OpError> {
    let over = |regions| OpError::OffsetOverBudget { regions, most: max_regions };
    // A voxel needing a depth lies within `reach` of the zero set, which lies within a voxel
    // of a leaf's voxels: the cells within that many leaf edges, and one more.
    let cells = (reach / h + 1.0) / LEAF_EDGE as f64;
    // `reach` is finite: half a finite thickness and two voxels.
    if cells >= f64::from(i32::MAX) / LEAF_EDGE as f64 {
        return Err(over(u64::MAX));
    }
    #[expect(clippy::cast_possible_truncation, reason = "a positive value checked to fit an i32")]
    let cells = cells.ceil() as i64;
    // No tile lies past the regions' extent.
    let k = cells.min(extent(t)?);
    let mut made = BTreeSet::new();
    for n in t.leaf_numbers() {
        let o = t.leaf_origin(n)?.map(i64::from);
        for z in -k..=k {
            for y in -k..=k {
                for x in -k..=k {
                    let c = [o[0] + x * LEAF_EDGE, o[1] + y * LEAF_EDGE, o[2] + z * LEAF_EDGE];
                    let Some(c) = region_origin(c) else { continue };
                    let tile = matches!(t.locate(c), Location::Tile(..));
                    if tile && made.insert(c) && made.len() as u64 > max_regions {
                        return Err(over(made.len() as u64));
                    }
                }
            }
        }
    }
    Ok(made.into_iter().map(Edit::Split).collect())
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

#[cfg(test)]
mod tests {
    use brodo::grid::Grid;

    use super::splits;
    use crate::grid::OpError;
    use crate::grid::layers::{Edit, apply};

    /// The tiles within the reach of a leaf are split, no more of them than allowed: worked
    /// out by hand on a leaf and four tiles in a row, a reach of 8 voxels and one more
    /// taking in two leaf edges.
    #[test]
    fn the_tiles_within_reach_are_split_up_to_the_most() -> Result<(), Box<dyn std::error::Error>> {
        let mut grid = Grid::new(0.0_f32);
        let mut edits = vec![Edit::Activate([0, 0, 0])];
        edits.extend([8, 16, 24, 32].map(|x| Edit::AddTile([x, 0, 0])));
        grid.edit(|e| apply(e, &edits))?;
        let split = |most| {
            splits(grid.topology(), 4.0, 0.5, most).map(|edits| {
                edits
                    .iter()
                    .map(|e| if let Edit::Split(o) = e { *o } else { [i32::MIN; 3] })
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(split(2)?, [[8, 0, 0], [16, 0, 0]], "the two within reach");
        let refused = split(1);
        assert!(
            matches!(refused, Err(OpError::OffsetOverBudget { regions: 2, most: 1 })),
            "{refused:?}"
        );
        Ok(())
    }
}
