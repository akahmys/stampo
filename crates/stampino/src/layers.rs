//! The grids an evaluation builds (ARCHITECTURE.md §5.2): the SDF and, when asked, its
//! sources, edited alike.
//!
//! brodo's `Grid` holds one field and does not hand out the remap of its edits, so the
//! sources are a grid of their own. Given the same edits, two topologies number their
//! leaves alike, in the Morton order of their origins; a leaf's origin is still checked
//! wherever one grid's leaf is matched with the other's.

use brodo::error::TreeError;
use brodo::field::Value;
use brodo::grid::Grid;
use brodo::topology::{Location, Topology, TopologyEditor};
use brodo::tree::{Coord, TileLevel};

use crate::error::EvalError;

/// The number of voxels in a leaf.
pub(crate) const LEAF_VOXELS: usize = 512;

/// A leaf's edge, in voxels.
pub(crate) const LEAF_EDGE: i64 = 8;

/// A leaf-sized region's origin, if all of its voxels lie in brodo's coordinates.
pub(crate) fn region_origin(o: [i64; 3]) -> Option<Coord> {
    let mut out = [0; 3];
    for (c, o) in out.iter_mut().zip(o) {
        *c = i32::try_from(o).ok().filter(|c| c.checked_add(7).is_some())?;
    }
    Some(out)
}

/// The origins of a topology's leaves, then of its tiles, each in its numbering's order.
pub(crate) fn origins(t: &Topology) -> Result<Vec<Coord>, EvalError> {
    let mut out: Vec<Coord> = Vec::with_capacity(t.leaf_count() + t.tile_count());
    for n in t.leaf_numbers() {
        out.push(t.leaf_origin(n)?);
    }
    for n in t.tile_numbers() {
        out.push(t.tile(n)?.1);
    }
    Ok(out)
}

/// A value as the grid's `f32`.
pub(crate) fn to_f32(value: f64) -> f32 {
    <f32 as crate::Scalar>::from_f64(value)
}

/// A field's value at a voxel as the grid's `f32`, at most `band` either way; refused if not
/// finite, which a clamp would keep and the grid hold as no distance (ADR-0016, amended
/// 2026-11-10).
pub(crate) fn sampled(value: f64, band: f64) -> Result<f32, EvalError> {
    if !value.is_finite() {
        return Err(EvalError::NotFinite);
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

/// Whether a shape rasterized records its source, and under which number (from 1; 0 is
/// beyond the band).
#[derive(Clone, Copy)]
pub(crate) enum Tag {
    /// No sources are kept.
    Off,
    /// The shape's number in the table of sources.
    On(u32),
}

/// The sources of an evaluation, kept or not.
#[derive(Clone)]
pub(crate) enum Sources {
    /// Not kept.
    Off,
    /// Kept: at each voxel the number of the shape that decides it, 0 beyond the band.
    On(Box<Grid<u32>>),
}

/// The SDF and its sources.
#[derive(Clone)]
pub(crate) struct Layers {
    /// The SDF.
    pub(crate) sdf: Grid<f32>,
    /// Its sources, edited as it is.
    pub(crate) sources: Sources,
}

impl Layers {
    /// Empty grids: the SDF's background `background`, the sources' 0.
    pub(crate) fn new(background: f32, tag: Tag) -> Self {
        let sources = match tag {
            Tag::Off => Sources::Off,
            Tag::On(_) => Sources::On(Box::new(Grid::new(0))),
        };
        Self { sdf: Grid::new(background), sources }
    }

    /// Applies `edits` to both grids.
    ///
    /// # Errors
    ///
    /// brodo's errors; [`EvalError::SourcesApart`] if the grids no longer hold as many
    /// leaves and tiles.
    pub(crate) fn edit(&mut self, edits: &[Edit]) -> Result<(), EvalError> {
        self.sdf.edit(|e| apply(e, edits))?;
        if let Sources::On(sources) = &mut self.sources {
            sources.edit(|e| apply(e, edits))?;
            let (a, b) = (self.sdf.topology(), sources.topology());
            if a.leaf_count() != b.leaf_count() || a.tile_count() != b.tile_count() {
                return Err(EvalError::SourcesApart);
            }
        }
        Ok(())
    }
}

/// The values of the leaf-sized region at `origin` in `grid`: its leaf's, or its tile's or
/// the background's throughout.
pub(crate) fn region_values<T: Value>(
    grid: &Grid<T>,
    origin: Coord,
) -> Result<[T; LEAF_VOXELS], EvalError> {
    let (t, f) = (grid.topology(), grid.field());
    Ok(match t.locate(origin) {
        Location::Leaf(n) => *f.leaf(t, n)?,
        Location::Tile(n, _) => [f.tile(t, n)?; LEAF_VOXELS],
        Location::Background => [f.background(); LEAF_VOXELS],
    })
}

#[cfg(test)]
mod tests {
    use super::sampled;
    use crate::error::EvalError;

    /// A value not finite is refused, NaN and either infinity; a finite one is clamped to
    /// the band, its sign kept at zero.
    #[test]
    fn a_value_not_finite_is_refused() {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(matches!(sampled(value, 3.0), Err(EvalError::NotFinite)), "{value}");
        }
        let got = [5.0, -5.0, 1.25, -0.0].map(|v| sampled(v, 3.0).map(f32::to_bits).ok());
        assert_eq!(got, [3.0_f32, -3.0, 1.25, -0.0].map(|v| Some(v.to_bits())));
    }
}
