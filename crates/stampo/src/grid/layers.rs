//! What the grid operations share of a grid's leaf-sized regions: their edits, the values of
//! their tiles, and which become leaves, tiles or the background in a band.

use brodo::error::TreeError;
use brodo::grid::Grid;
use brodo::topology::{Location, Topology, TopologyEditor};
use brodo::tree::{Coord, TileLevel};

use super::OpError;
use super::scalar::Scalar;

pub(crate) use brodo::field::LEAF_VOXELS;

/// A leaf's edge, in voxels: brodo's `TileLevel::Lower.edge()`, which is no `const`.
pub(crate) const LEAF_EDGE: i64 = 8;

/// A leaf-sized region's origin, if all of its voxels lie in brodo's coordinates.
pub(crate) fn region_origin(o: [i64; 3]) -> Option<Coord> {
    let mut out = [0; 3];
    for (c, o) in out.iter_mut().zip(o) {
        *c = i32::try_from(o)
            .ok()
            .filter(|c| i64::from(*c) + LEAF_EDGE - 1 <= i64::from(i32::MAX))?;
    }
    Some(out)
}

/// Each tile of `grid` set to what `value` gives from its origin and its value.
pub(crate) fn set_tiles(
    grid: &mut Grid<f32>,
    value: impl Fn(Coord, f32) -> Result<f32, OpError>,
) -> Result<(), OpError> {
    let tiles: Vec<_> = grid.topology().tile_numbers().collect();
    for n in tiles {
        let (_, o) = grid.topology().tile(n)?;
        let new = value(o, grid.field().tile(grid.topology(), n)?)?;
        grid.set_tile(n, new)?;
    }
    Ok(())
}

/// The origins of a topology's leaves, then of its tiles, each in its numbering's order.
pub(crate) fn origins(t: &Topology) -> Result<Vec<Coord>, OpError> {
    let mut out: Vec<Coord> = Vec::with_capacity(t.leaf_count() + t.tile_count());
    for n in t.leaf_numbers() {
        out.push(t.leaf_origin(n)?);
    }
    for n in t.tile_numbers() {
        out.push(t.tile(n)?.1);
    }
    Ok(out)
}

/// The points from `lo` to `hi`, `step` apart along each axis, z slowest and x fastest; an
/// axis stops past `hi` or where its next point would pass `i32`'s range. `step` is positive.
pub(crate) fn steps_within(lo: Coord, hi: Coord, step: i32) -> impl Iterator<Item = Coord> {
    let axis = move |a: usize| {
        std::iter::successors(lo.get(a).copied(), move |c: &i32| c.checked_add(step))
            .take_while(move |c| hi.get(a).is_some_and(|h| c <= h))
    };
    axis(2).flat_map(move |z| axis(1).flat_map(move |y| axis(0).map(move |x| [x, y, z])))
}

/// A value as the grid's `f32`.
pub(crate) fn to_f32(value: f64) -> f32 {
    <f32 as Scalar>::from_f64(value)
}

/// A field's value at a voxel as the grid's `f32`, at most `band` either way; refused if not
/// finite, which a clamp would keep and the grid hold as no distance (ADR-0016, amended
/// 2026-11-10).
pub(crate) fn sampled(value: f64, band: f64) -> Result<f32, OpError> {
    if !value.is_finite() {
        return Err(OpError::NotFinite);
    }
    Ok(to_f32(value.clamp(-band, band)))
}

/// What becomes of a leaf narrowed to a band: kept where any of its values is `within` it;
/// otherwise made a tile inside where all are below zero, left to the background where all
/// are above, and kept where they hold both signs.
pub(crate) enum Fate {
    Leaf,
    Tile,
    Background,
}

/// The fate of a leaf of `values` narrowed to the band `within` tells.
pub(crate) fn fate(values: &[f32; LEAF_VOXELS], within: impl Fn(f32) -> bool) -> Fate {
    if values.iter().any(|v| within(*v)) {
        Fate::Leaf
    } else if values.iter().all(|v| *v < 0.0) {
        Fate::Tile
    } else if values.iter().all(|v| *v > 0.0) {
        Fate::Background
    } else {
        Fate::Leaf
    }
}

/// The edits narrowing `grid` to `band`: each leaf holding no voxel within it deactivated,
/// then each of those inside added back as a tile; and those tiles' origins, in the leaves'
/// order.
pub(crate) fn pruning(grid: &Grid<f32>, band: f64) -> Result<(Vec<Edit>, Vec<Coord>), OpError> {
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
    Ok((edits, tiles))
}

/// One edit of a topology.
#[derive(Clone, Copy)]
pub(crate) enum Edit {
    /// A leaf where there was the background.
    Activate(Coord),
    /// A tile split down to the leaf holding the voxel.
    Split(Coord),
    /// A leaf-sized tile where there was the background.
    AddTile(Coord),
    /// The leaf holding the voxel removed, the background left.
    Deactivate(Coord),
}

/// Applies `edits` in order.
pub(crate) fn apply(e: &mut TopologyEditor<'_>, edits: &[Edit]) -> Result<(), TreeError> {
    edits.iter().try_for_each(|edit| match *edit {
        Edit::Activate(o) => e.activate(o).map(|_| ()),
        Edit::Split(o) => e.split_tile(o),
        Edit::AddTile(o) => e.add_tile(TileLevel::Lower, o),
        Edit::Deactivate(o) => e.deactivate(o).map(|_| ()),
    })
}

/// A grid whose background is `band`, of the leaves at `leaves`, their values not yet set,
/// and the leaf-sized tiles at `tiles`, inside at the band's lower value.
pub(crate) fn of_regions(
    leaves: &[Coord],
    tiles: &[Coord],
    band: f64,
) -> Result<Grid<f32>, OpError> {
    let mut edits: Vec<Edit> = leaves.iter().copied().map(Edit::Activate).collect();
    edits.extend(tiles.iter().copied().map(Edit::AddTile));
    let mut grid = Grid::new(to_f32(band));
    grid.edit(|e| apply(e, &edits))?;
    let inside = to_f32(-band);
    set_tiles(&mut grid, |_, _| Ok(inside))?;
    Ok(grid)
}

/// Every leaf holding no voxel within the band made a tile inside, or left to the
/// background outside.
pub(crate) fn prune(grid: &mut Grid<f32>, band: f64) -> Result<(), OpError> {
    let (edits, tiles) = pruning(grid, band)?;
    grid.edit(|e| apply(e, &edits))?;
    let inside = to_f32(-band);
    for o in tiles {
        if let Location::Tile(n, _) = grid.topology().locate(o) {
            grid.set_tile(n, inside)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use brodo::grid::Grid;
    use brodo::tree::TileLevel;

    use super::{Edit, LEAF_EDGE, LEAF_VOXELS, apply, region_origin, sampled, set_tiles};
    use crate::grid::OpError;

    type BoxError = Box<dyn std::error::Error + Send + Sync>;

    /// A leaf's edge is brodo's, and its voxels its cube.
    #[test]
    fn a_leaf_s_edge_is_brodo_s() {
        assert_eq!(LEAF_EDGE, i64::from(TileLevel::Lower.edge()), "brodo's lower tile's edge");
        assert_eq!(usize::try_from(LEAF_EDGE.pow(3)).ok(), Some(LEAF_VOXELS), "the cube");
    }

    /// A region is held only if its last voxel is: i32::MAX − 7 is the last origin along
    /// an axis.
    #[test]
    fn a_region_is_held_only_to_brodo_s_last_voxel() {
        let last = i64::from(i32::MAX) - 7;
        let held = region_origin([last, 0, -8]);
        assert_eq!(held, Some([i32::MAX - 7, 0, -8]), "the last origin");
        assert_eq!(region_origin([0, last + 1, 0]), None, "one past the last");
        assert_eq!(region_origin([0, 0, i64::from(i32::MIN) - 8]), None, "below the first");
    }

    /// Each tile is given what its origin and value give, the leaves left: worked out by
    /// hand on three tiles beside a leaf.
    #[test]
    fn each_tile_is_set_from_its_origin_and_value() -> Result<(), BoxError> {
        let mut grid = Grid::new(1.0_f32);
        let tiles = [[0, 0, 0], [8, 0, 0], [0, 16, -8]];
        let mut edits: Vec<Edit> = tiles.iter().map(|o| Edit::AddTile(*o)).collect();
        edits.push(Edit::Activate([16, 0, 0]));
        grid.edit(|e| apply(e, &edits))?;
        set_tiles(&mut grid, |_, _| Ok(-2.0))?;
        let sum = |o: [i32; 3]| f32::from(u8::try_from(o[0] + o[1] - o[2]).unwrap_or(u8::MAX));
        set_tiles(&mut grid, |o, v| Ok(v + 0.5 * sum(o)))?;
        let got = tiles.map(|o| grid.value_at(o).ok().map(f32::to_bits));
        let want = [-2.0_f32, 2.0, 10.0].map(|v| Some(v.to_bits()));
        assert_eq!(got, want, "−2 + (x + y − z)/2");
        assert_eq!(grid.value_at([16, 0, 0])?.to_bits(), 1.0_f32.to_bits(), "the leaf is left");
        Ok(())
    }

    /// A value not finite is refused, NaN and either infinity; a finite one is clamped to
    /// the band, its sign kept at zero.
    #[test]
    fn a_value_not_finite_is_refused() {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(matches!(sampled(value, 3.0), Err(OpError::NotFinite)), "{value}");
        }
        let got = [5.0, -5.0, 1.25, -0.0].map(|v| sampled(v, 3.0).map(f32::to_bits).ok());
        assert_eq!(got, [3.0_f32, -3.0, 1.25, -0.0].map(|v| Some(v.to_bits())));
    }
}
