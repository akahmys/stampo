//! Offsets, closings and openings of an SDF (ARCHITECTURE.md §5.1, ADR-0032).
//!
//! An offset by r moves the zero set r outwards, or inwards for r below zero: the result's
//! value at a voxel is the distance to the zero set less r, clamped to the band. Within the
//! band the distance is φ as evaluated. Past it, where the result's band reaches, it is the
//! distance to the zero set's surface-nets mesh, signed by φ: the regions within reach of a
//! leaf are made leaves first, the background's outwards and the tiles' inwards. Leaves left
//! holding no voxel within the band are then made tiles or left to the background.
//!
//! An offset's values are the distance to the input's zero set less r: the result's own
//! distance only where no surfaces joined or parted. A closing is an offset by r and one
//! back, an opening by −r and back, the second offset taking every value from the first's
//! mesh (ADR-0032).

use std::collections::{BTreeMap, BTreeSet};

use brodo::topology::{Location, Topology};
use brodo::tree::Coord;
use stampino_param::Requirement;

use crate::Sdf;
use crate::error::EvalError;
use crate::layers::{Edit, LEAF_EDGE, apply, region_origin, to_f32};
use crate::mesh::{Mesh, surface_nets, world};

/// The metadata key of the graph's hash, which an offset's result no longer has.
const GRAPH_HASH: &str = "stampino.graph_hash";

/// `sdf` offset by `distance`, in its unit: outwards when positive, inwards when negative.
///
/// The result has no graph hash in its metadata, since it is no graph's evaluation, and no
/// Hermite data. `max_regions` bounds the leaf-sized regions the offset adds.
///
/// # Errors
///
/// [`EvalError::InvalidSetting`] if `distance` is not finite;
/// [`EvalError::OffsetOverBudget`] if the offset would add more than `max_regions` regions,
/// or its reach passes brodo's coordinates; brodo's errors from reading and editing the grid.
pub fn offset(sdf: &Sdf, distance: f64, max_regions: u64) -> Result<Sdf, EvalError> {
    shift(sdf, distance, max_regions, Band::Kept)
}

/// Where an offset's values come from within the input's band.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Band {
    /// φ as evaluated, a distance to its zero set.
    Kept,
    /// The distance to the zero set's mesh, as past the band: φ is an offset's, the distance
    /// to the zero set before it less r, not to its own where the offset joined or parted
    /// surfaces.
    Redistanced,
}

fn shift(sdf: &Sdf, distance: f64, max_regions: u64, within: Band) -> Result<Sdf, EvalError> {
    if !distance.is_finite() {
        return Err(EvalError::InvalidSetting {
            setting: "distance",
            requirement: Requirement::Finite,
        });
    }
    let h = sdf.meta.transform[0][0];
    let band = f64::from(sdf.grid.field().background());
    let reach = distance.abs() + band;
    let edits = grown(sdf.grid.topology(), reach, h, distance > 0.0, max_regions)?;
    let mesh = surface_nets(sdf)?;
    let nearest = Nearest::new(mesh, LEAF_EDGE as f64 * h);
    let mut grid = sdf.grid.clone();
    grid.edit(|e| apply(e, &edits))?;
    let original = &sdf.grid;
    let meta = &sdf.meta;
    grid.par_update_leaves(|t, n, out| -> Result<(), EvalError> {
        for (v, value) in t.leaf_voxels(n)?.zip(out.iter_mut()) {
            let before = f64::from(original.value_at(v)?);
            let d = if within == Band::Kept && before.abs() < band {
                before
            } else {
                let unsigned = nearest.distance(world(meta, v.map(f64::from)), reach);
                if before < 0.0 { -unsigned } else { unsigned }
            };
            *value = to_f32((d - distance).clamp(-band, band));
        }
        Ok(())
    })?;
    prune(&mut grid, band)?;
    let mut meta = sdf.meta.clone();
    meta.extra.remove(GRAPH_HASH);
    Ok(Sdf { grid, meta, hermite: None })
}

/// `sdf` closed by `radius`: offset outwards by it and back, filling what is concave and
/// narrower than twice the radius.
///
/// # Errors
///
/// [`EvalError::InvalidSetting`] if `radius` is not finite and positive; those of [`offset`].
pub fn closing(sdf: &Sdf, radius: f64, max_regions: u64) -> Result<Sdf, EvalError> {
    positive(radius)?;
    shift(&offset(sdf, radius, max_regions)?, -radius, max_regions, Band::Redistanced)
}

/// `sdf` opened by `radius`: offset inwards by it and back, removing what is thinner than
/// twice the radius.
///
/// # Errors
///
/// Those of [`closing`].
pub fn opening(sdf: &Sdf, radius: f64, max_regions: u64) -> Result<Sdf, EvalError> {
    positive(radius)?;
    shift(&offset(sdf, -radius, max_regions)?, radius, max_regions, Band::Redistanced)
}

fn positive(radius: f64) -> Result<(), EvalError> {
    let invalid = |requirement| EvalError::InvalidSetting { setting: "radius", requirement };
    if !radius.is_finite() {
        return Err(invalid(Requirement::Finite));
    }
    if radius <= 0.0 {
        return Err(invalid(Requirement::Positive));
    }
    Ok(())
}

/// The edits that make a leaf of every region within `reach` of a leaf: of the background's
/// when `outwards`, of the tiles' otherwise.
fn grown(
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
    let mut see = |o: Coord| {
        for a in 0..3 {
            lo[a] = lo[a].min(i64::from(o[a]));
            hi[a] = hi[a].max(i64::from(o[a]));
        }
    };
    for n in t.leaf_numbers() {
        see(t.leaf_origin(n)?);
    }
    for n in t.tile_numbers() {
        see(t.tile(n)?.1);
    }
    Ok((0..3).map(|a| (hi[a] - lo[a]).max(0) / LEAF_EDGE).max().unwrap_or(0))
}

/// Every leaf holding no voxel within the band made a tile inside, or left to the
/// background outside.
fn prune(grid: &mut brodo::grid::Grid<f32>, band: f64) -> Result<(), EvalError> {
    let t = grid.topology();
    let (mut edits, mut tiles) = (Vec::new(), Vec::new());
    for n in t.leaf_numbers() {
        let values = grid.field().leaf(t, n)?;
        if values.iter().any(|v| f64::from(*v).abs() < band) {
            continue;
        }
        let o = t.leaf_origin(n)?;
        let inside = values.iter().all(|v| *v < 0.0);
        let outside = values.iter().all(|v| *v > 0.0);
        if inside {
            edits.push(Edit::Deactivate(o));
            tiles.push(o);
        } else if outside {
            edits.push(Edit::Deactivate(o));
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
    /// The search is exact whatever the cubes' side: a triangle in a ring of cubes not yet
    /// searched lies farther than the rings searched reach, so the side sets only how fast.
    pub(crate) fn nearest(&self, p: [f64; 3], cap: f64) -> (f64, Option<[f64; 3]>) {
        let mut foot = None;
        let home = p.map(|x| bin(x, self.cell));
        let mut best = cap * cap;
        let rings = (cap / self.cell).ceil() + 1.0;
        let mut ring = 0_i64;
        while (ring as f64) <= rings {
            for z in -ring..=ring {
                for y in -ring..=ring {
                    for x in -ring..=ring {
                        if x.abs().max(y.abs()).max(z.abs()) != ring {
                            continue;
                        }
                        let Some(ts) = self.bins.get(&[home[0] + x, home[1] + y, home[2] + z])
                        else {
                            continue;
                        };
                        for &t in ts {
                            let [a, b, c] = self.mesh.triangles[t as usize]
                                .map(|i| self.mesh.vertices[i as usize]);
                            let (squared, q) = triangle(p, a, b, c);
                            if squared < best {
                                best = squared;
                                foot = Some(q);
                            }
                        }
                    }
                }
            }
            // A triangle in a ring further out lies at least `ring` cells away.
            if best.sqrt() <= ring as f64 * self.cell {
                break;
            }
            ring += 1;
        }
        (best.sqrt(), foot)
    }
}

/// The cube of side `cell` holding `x`, along one axis.
fn bin(x: f64, cell: f64) -> i64 {
    #[expect(clippy::cast_possible_truncation, reason = "a mesh's coordinates lie in brodo's grid")]
    let b = (x / cell).floor() as i64;
    b
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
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
        let q = [0, 1, 2].map(|k| b[k] + w * (c[k] - b[k]));
        let d = sub(p, q);
        return (dot(d, d), q);
    }
    let denom = 1.0 / (va + vb + vc);
    at(vb * denom, vc * denom)
}
