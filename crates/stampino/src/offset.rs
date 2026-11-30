//! Offsets, openings and closings of a solid via its Hermite-QEF surface
//! (ARCHITECTURE.md §5.1, ADR-0032, ADR-0045).
//!
//! `Offset(S, r)` evaluates `d_QEF(S) - r` clamped to the band, where `d_QEF(S)` is the
//! signed Euclidean distance to the operand's Hermite-QEF Dual Contouring mesh (`qef::dc_mesh`),
//! signed by the operand's φ. `Opening(S, r)` and `Closing(S, r)` compose two offsets with
//! fresh Hermite-QEF reconstruction in between.

use std::collections::{BTreeMap, BTreeSet};

use brodo::accessor::ValueAccessor;
use brodo::hermite::Hermite;
use brodo::topology::{Location, Topology};

use crate::error::EvalError;
use crate::layers::{
    Edit, Fate, LEAF_EDGE, Layers, Tag, apply, fate, origins, region_origin, sampled, to_f32,
};
use crate::mesh::{Mesh, world};
use crate::qef;
use crate::scalar::{Dual, EPSILON, Probe, Scalar};
use crate::settings::Settings;
use crate::vector::{along, dot, sub};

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
    settings: &Settings,
    tag: Tag,
) -> Result<(Layers, Shifted), EvalError> {
    shift_inner(solid, hermite, distance, settings, tag, false)
}

/// Redistances a non-exact-distance `Blend` operand via its Hermite-QEF surface (ADR-0035, Q31).
pub(crate) fn shift_blend(
    solid: Layers,
    hermite: &Hermite,
    settings: &Settings,
) -> Result<(Layers, Shifted), EvalError> {
    shift_inner(solid, hermite, 0.0, settings, None, true)
}

fn shift_inner(
    solid: Layers,
    hermite: &Hermite,
    distance: f64,
    settings: &Settings,
    tag: Tag,
    for_blend: bool,
) -> Result<(Layers, Shifted), EvalError> {
    let Layers { sdf: grid, sources } = solid;
    let transform = settings.voxel_to_world();
    let h = settings.voxel_size();
    let band = settings.band_width();
    let reach = distance.abs() + band;
    let edits = if distance == 0.0 {
        Vec::new()
    } else {
        grown(grid.topology(), reach, h, distance > 0.0, settings.max_regions())?
    };
    let mesh = qef::dc_mesh(hermite, h)?;
    let nearest = Nearest::new(mesh, LEAF_EDGE as f64 * h);
    let shifted = Shifted { nearest, reach, distance, for_blend };
    let original = &grid;
    let mut out = Layers { sdf: original.clone(), sources };
    out.edit(&edits)?;
    out.sdf.par_update_leaves(|t, n, values| -> Result<(), EvalError> {
        let mut at = ValueAccessor::new(original.topology(), original.field())?;
        for (v, value) in t.leaf_voxels(n)?.zip(values.iter_mut()) {
            let before = f64::from(at.get(v));
            let val = shifted.value(before, world(&transform, v.map(f64::from)));
            *value = sampled(val, band)?;
        }
        Ok(())
    })?;
    if let (Some(numbers), Some(number)) = (&mut out.sources, tag) {
        numbers.par_update_leaves(|_, _, values| -> Result<(), EvalError> {
            values.fill(number);
            Ok(())
        })?;
    }
    prune_layers(&mut out, band, tag)?;
    Ok((out, shifted))
}

/// Every leaf holding no voxel within the band made a tile inside or left to the background,
/// keeping `sources` on the same topology.
fn prune_layers(layers: &mut Layers, band: f64, tag: Tag) -> Result<(), EvalError> {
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
) -> Result<Vec<Edit>, EvalError> {
    let over = |regions| EvalError::OffsetOverBudget { regions, most: max_regions };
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
fn extent(t: &Topology) -> Result<i64, EvalError> {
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

/// Every leaf holding no voxel within the band made a tile inside, or left to the
/// background outside.
pub(crate) fn prune(grid: &mut brodo::grid::Grid<f32>, band: f64) -> Result<(), EvalError> {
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
    let adds: Vec<Edit> = tiles.iter().map(|o| Edit::AddTile(*o)).collect();
    edits.extend(adds);
    grid.edit(|e| apply(e, &edits))?;
    let inside = to_f32(-band);
    for o in tiles {
        if let Location::Tile(n, _) = grid.topology().locate(o) {
            grid.set_tile(n, inside)?;
        }
    }
    Ok(())
}

/// The nearest triangle of a mesh, its triangles binned in cubes.
pub(crate) struct Nearest {
    mesh: Mesh,
    cell: f64,
    bins: BTreeMap<[i64; 3], Vec<u32>>,
}

impl Nearest {
    pub(crate) fn new(mesh: Mesh, cell: f64) -> Self {
        let mut bins: BTreeMap<[i64; 3], Vec<u32>> = BTreeMap::new();
        for (t, tri) in (0_u32..).zip(&mesh.triangles) {
            let p = tri.map(|i| mesh.vertices[i as usize]);
            let lo: [i64; 3] = [0, 1, 2].map(|a| bin(p[0][a].min(p[1][a]).min(p[2][a]), cell));
            let hi: [i64; 3] = [0, 1, 2].map(|a| bin(p[0][a].max(p[1][a]).max(p[2][a]), cell));
            for z in lo[2]..=hi[2] {
                for y in lo[1]..=hi[1] {
                    for x in lo[0]..=hi[0] {
                        bins.entry([x, y, z]).or_default().push(t);
                    }
                }
            }
        }
        Self { mesh, cell, bins }
    }

    /// The distance from `p` to the nearest triangle, or `cap` if none lies nearer.
    pub(crate) fn distance(&self, p: [f64; 3], cap: f64) -> f64 {
        self.nearest(p, cap).0
    }

    /// The distance from `p` to the nearest triangle and that triangle's point nearest
    /// `p`, or `cap` and none if no triangle lies nearer.
    ///
    /// The search is exact whatever the cubes' side: it walks rings of cubes outwards, skips
    /// a cube or a triangle whose box lies no nearer than the best, and ends when the outside
    /// of the cubes searched lies no nearer, so the side sets only how fast (ADR-0032).
    pub(crate) fn nearest(&self, p: [f64; 3], cap: f64) -> (f64, Option<[f64; 3]>) {
        let mut foot = None;
        let home = p.map(|x| bin(x, self.cell));
        let mut best = cap * cap;
        let rings = (cap / self.cell).ceil() + 1.0;
        let mut ring = 0_i64;
        while (ring as f64) <= rings {
            for z in -ring..=ring {
                for y in -ring..=ring {
                    // Within the ring's faces in z and y every cube along x, else its ends.
                    let step = if z.abs() == ring || y.abs() == ring { 1 } else { 2 * ring };
                    let mut x = -ring;
                    while x <= ring {
                        let key = [home[0] + x, home[1] + y, home[2] + z];
                        x += step;
                        let lo = key.map(|k| k as f64 * self.cell);
                        let hi = key.map(|k| (k + 1) as f64 * self.cell);
                        if gap(p, lo, hi) >= best {
                            continue;
                        }
                        let Some(ts) = self.bins.get(&key) else {
                            continue;
                        };
                        for &t in ts {
                            let [a, b, c] = self.mesh.triangles[t as usize]
                                .map(|i| self.mesh.vertices[i as usize]);
                            let lo = [0, 1, 2].map(|k| a[k].min(b[k]).min(c[k]));
                            let hi = [0, 1, 2].map(|k| a[k].max(b[k]).max(c[k]));
                            if gap(p, lo, hi) >= best {
                                continue;
                            }
                            let (squared, q) = triangle(p, a, b, c);
                            if squared < best {
                                best = squared;
                                foot = Some(q);
                            }
                        }
                    }
                }
            }
            // A triangle not yet tested lies wholly outside the cubes searched.
            let out = self.inside(p, home, ring);
            if best <= out * out {
                break;
            }
            ring += 1;
        }
        (best.sqrt(), foot)
    }

    /// How far `p` lies inside the outside of the cubes within `ring` of the cube `home`.
    fn inside(&self, p: [f64; 3], home: [i64; 3], ring: i64) -> f64 {
        [0, 1, 2]
            .map(|a| {
                let lo = (home[a] - ring) as f64 * self.cell;
                let hi = (home[a] + ring + 1) as f64 * self.cell;
                (p[a] - lo).min(hi - p[a])
            })
            .into_iter()
            .fold(f64::INFINITY, f64::min)
    }
}

/// The squared distance from `p` to the box from `lo` to `hi`, 0 within it.
fn gap(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> f64 {
    let d = [0, 1, 2].map(|a| (lo[a] - p[a]).max(p[a] - hi[a]).max(0.0));
    dot(d, d)
}

/// The cube of side `cell` holding `x`, along one axis.
fn bin(x: f64, cell: f64) -> i64 {
    #[expect(clippy::cast_possible_truncation, reason = "a mesh's coordinates lie in brodo's grid")]
    let b = (x / cell).floor() as i64;
    b
}

/// The squared distance from `p` to the triangle abc and the triangle's nearest point, by
/// the region of its plane that point lies in: a vertex, an edge or the face.
fn triangle(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> (f64, [f64; 3]) {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let at = |s: f64, t: f64| {
        let q = [0, 1, 2].map(|k| a[k] + s * ab[k] + t * ac[k]);
        let d = sub(p, q);
        (dot(d, d), q)
    };
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return (dot(ap, ap), a);
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return (dot(bp, bp), b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return at(d1 / (d1 - d3), 0.0);
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return (dot(cp, cp), c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return at(0.0, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let q = along(b, sub(c, b), w);
        let d = sub(p, q);
        return (dot(d, d), q);
    }
    let denom = 1.0 / (va + vb + vc);
    at(vb * denom, vc * denom)
}
