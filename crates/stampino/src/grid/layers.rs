//! The grids an evaluation builds (ARCHITECTURE.md §5.2): the SDF and, when asked, its
//! sources, on one topology.
//!
//! brodo's `Grid` holds one field, so the sources are a grid of their own; it is made on
//! the SDF's topology (`Grid::from_parts`), and each edit is committed once and its remap
//! given to both (`Grid::replace`), so that the two hold one topology, leaf for leaf. A
//! leaf's origin is still checked wherever one grid's leaf is matched with the other's.

use std::sync::Arc;

use brodo::error::TreeError;
use brodo::field::{Field, Value, uniform};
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
pub(crate) fn set_tiles<T: Value>(
    grid: &mut Grid<T>,
    value: impl Fn(Coord, T) -> Result<T, OpError>,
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

/// The number a shape rasterized records as its source, from 1 (0 is beyond the band), or
/// none where no sources are kept.
pub(crate) type Tag = Option<u32>;

/// The sources of an evaluation, where they are kept: at each voxel the number of the
/// shape that decides it, 0 beyond the band.
pub(crate) type Sources = Option<Box<Grid<u32>>>;

/// The SDF and its sources.
#[derive(Clone)]
pub(crate) struct Layers {
    /// The SDF.
    pub(crate) sdf: Grid<f32>,
    /// Its sources, edited as it is.
    pub(crate) sources: Sources,
}

impl Layers {
    /// Empty grids: the SDF's background `background`, and, where `sourced`, the sources',
    /// 0, on its topology.
    ///
    /// # Errors
    ///
    /// brodo's, should it refuse a field made on its topology.
    pub(crate) fn new(background: f32, sourced: bool) -> Result<Self, OpError> {
        let sdf = Grid::new(background);
        let sources = if sourced {
            let t = sdf.topology();
            let field = Field::new(t, 0);
            Some(Box::new(Grid::from_parts(t.clone(), field, Arc::new(uniform::<u32>))?))
        } else {
            None
        };
        Ok(Self { sdf, sources })
    }

    /// Applies `edits` to the SDF's topology, committed once, and gives its remap to both
    /// grids.
    ///
    /// # Errors
    ///
    /// brodo's errors: the sources' refusing the remap, should they hold another topology.
    pub(crate) fn edit(&mut self, edits: &[Edit]) -> Result<(), OpError> {
        let mut editor = self.sdf.topology().edit();
        apply(&mut editor, edits)?;
        let (topology, remap) = editor.commit()?;
        if let Some(sources) = &mut self.sources {
            sources.replace(topology.clone(), &remap)?;
        }
        self.sdf.replace(topology, &remap)?;
        Ok(())
    }
}

/// The values of the leaf-sized region at `origin` in `grid`: its leaf's, or its tile's or
/// the background's throughout.
pub(crate) fn region_values<T: Value>(
    grid: &Grid<T>,
    origin: Coord,
) -> Result<[T; LEAF_VOXELS], OpError> {
    let (t, f) = (grid.topology(), grid.field());
    Ok(match t.locate(origin) {
        Location::Leaf(n) => *f.leaf(t, n)?,
        Location::Tile(n, _) => [f.tile(t, n)?; LEAF_VOXELS],
        Location::Background => [f.background(); LEAF_VOXELS],
    })
}

#[cfg(test)]
mod tests {
    use stampino_param::{
        Blend, BlendOperation, Cylinder, Difference, Extrusion, Graph, Node, Shell, Tpms, TpmsKind,
        Transform, Union, Unit,
    };

    use brodo::grid::Grid;
    use brodo::tree::TileLevel;

    use super::{Edit, LEAF_EDGE, LEAF_VOXELS, Layers, region_origin, sampled, set_tiles};
    use crate::grid::OpError;
    use crate::settings::Settings;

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
        let mut layers = Layers::new(1.0, false)?;
        let tiles = [[0, 0, 0], [8, 0, 0], [0, 16, -8]];
        let mut edits: Vec<Edit> = tiles.iter().map(|o| Edit::AddTile(*o)).collect();
        edits.push(Edit::Activate([16, 0, 0]));
        layers.edit(&edits)?;
        let mut grid: Grid<f32> = layers.sdf;
        set_tiles(&mut grid, |_, _| Ok(-2.0))?;
        let sum = |o: [i32; 3]| f32::from(u8::try_from(o[0] + o[1] - o[2]).unwrap_or(u8::MAX));
        set_tiles(&mut grid, |o, v| Ok(v + 0.5 * sum(o)))?;
        let got = tiles.map(|o| grid.value_at(o).ok().map(f32::to_bits));
        let want = [-2.0_f32, 2.0, 10.0].map(|v| Some(v.to_bits()));
        assert_eq!(got, want, "−2 + (x + y − z)/2");
        assert_eq!(grid.value_at([16, 0, 0])?.to_bits(), 1.0_f32.to_bits(), "the leaf is left");
        Ok(())
    }

    /// The SDF and its sources hold one topology, leaf for leaf and tile for tile, through
    /// rasterizing, a union, a difference, a blend's band widened and narrowed, a shell's
    /// hollowing and a TPMS's cut (ADR-0026): the sources take the SDF's edits by the remap
    /// of one commit, not by edits of their own numbered alike. Each root holds 180 leaves at
    /// least, the TPMS's the fewest, and the union of them all 40 tiles, as written
    /// (2026-11-24).
    #[test]
    fn the_sources_hold_the_sdf_s_topology() -> Result<(), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let a = graph.add(Node::Cylinder(Cylinder::new(6.0, 0.0, 8.0)))?;
        let square = vec![[2.0, -4.0], [10.0, -4.0], [10.0, 4.0], [2.0, 4.0]];
        let b = graph.add(Node::Extrusion(Extrusion::new(square, 1.0, 9.0)))?;
        let roots = [
            graph.add(Node::Union(Union::new(vec![a, b])))?,
            graph.add(Node::Difference(Difference::new(a, b)))?,
            graph.add(Node::Blend(Blend::new(BlendOperation::Union, a, b, 1.0)))?,
            graph.add(Node::Shell(Shell::new(a, 0.5)))?,
            graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, b, 2.0, 0.5)))?,
        ];
        let moved = graph.add(Node::Transform(Transform::new(roots[3]).moved([20.0, 0.0, 0.0])))?;
        let all = graph.add(Node::Union(Union::new(vec![roots[1], roots[2], moved, roots[4]])))?;
        let settings = Settings::new(0.25, Settings::DEFAULT_BAND)?;
        for root in roots.into_iter().chain([all]) {
            let layers = crate::layers(&graph, root, &settings, true, None)?.0;
            let Some(sources) = &layers.sources else { panic!("{root}: no sources") };
            let (s, t) = (layers.sdf.topology(), sources.topology());
            assert!(s.leaf_count() > 150, "{root}: {} leaves", s.leaf_count());
            assert!(root != all || s.tile_count() > 0, "the union of them all: no tile");
            assert_eq!(s.leaf_count(), t.leaf_count(), "{root}: the leaves");
            assert_eq!(s.tile_count(), t.tile_count(), "{root}: the tiles");
            for n in s.leaf_numbers() {
                assert_eq!(s.leaf_origin(n)?, t.leaf_origin(n)?, "{root}: leaf {n:?}");
            }
            for n in s.tile_numbers() {
                assert_eq!(s.tile(n)?, t.tile(n)?, "{root}: tile {n:?}");
            }
        }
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
