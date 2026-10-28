//! Booleans of grids (ARCHITECTURE.md §5.1), union and difference: the first operand is
//! consumed and the other's leaves and tiles are joined into it, value by value; its
//! sources, when kept, follow the operand chosen (§5.2).

use brodo::grid::Grid;
use brodo::topology::{Location, Topology};
use brodo::tree::TileLevel;

use crate::error::EvalError;
use crate::layers::{Edit, Layers, Sources, region_values};

/// A boolean: how a voxel's value comes from its two operands', and whether it takes the
/// second's source.
#[derive(Clone, Copy)]
enum Boolean {
    /// The smaller value: `a`'s where both are equal, the earlier operand's.
    Union,
    /// The larger of `a`'s and the negation of `b`'s: `a` with `b` taken out.
    Difference,
}

impl Boolean {
    fn value(self, v: f32, w: f32) -> f32 {
        match self {
            Self::Union => v.min(w),
            Self::Difference => v.max(-w),
        }
    }

    /// Whether `b`'s value `w` decides the voxel, not `a`'s `v`.
    fn takes_other(self, v: f32, w: f32) -> bool {
        match self {
            Self::Union => w < v,
            Self::Difference => -w > v,
        }
    }
}

/// The union of `a` and `b`: at every voxel the smaller value, and the source of the
/// operand it came from; where both are equal, `a`'s, the earlier operand's.
///
/// Both are on one lattice with one background, as evaluation makes them, and hold leaves
/// and leaf-sized tiles only, so that each leaf-sized region is one leaf, one tile or the
/// background in each.
///
/// # Errors
///
/// [`EvalError::UnsupportedTile`] if either holds a tile larger than a leaf;
/// [`EvalError::SourcesApart`] if one keeps sources and the other not, or a grid's leaves
/// no longer match its sources'; brodo's errors from editing `a` or reading `b`.
pub(crate) fn union(a: Layers, b: &Layers) -> Result<Layers, EvalError> {
    combine(a, b, Boolean::Union)
}

/// `a` with `b` taken out: at every voxel the larger of `a`'s value and the negation of
/// `b`'s, and the source of the operand it came from, `a`'s where both are equal. Where `a`
/// is the background, so is the difference; where `a` holds a tile and `b` a leaf, the tile
/// is split; where both hold tiles, the region is left to the background.
///
/// # Errors
///
/// Those of [`union`].
pub(crate) fn difference(a: Layers, b: &Layers) -> Result<Layers, EvalError> {
    combine(a, b, Boolean::Difference)
}

fn combine(mut a: Layers, b: &Layers, boolean: Boolean) -> Result<Layers, EvalError> {
    debug_assert_eq!(
        a.sdf.field().background().to_bits(),
        b.sdf.field().background().to_bits(),
        "operands share one background",
    );
    leaf_sized_tiles_only(a.sdf.topology())?;
    leaf_sized_tiles_only(b.sdf.topology())?;
    let edits = match boolean {
        Boolean::Union => edits(a.sdf.topology(), b.sdf.topology())?,
        Boolean::Difference => taken_out(a.sdf.topology(), b.sdf.topology())?,
    };
    a.edit(&edits)?;
    let Layers { sdf, sources } = &mut a;
    match (sources, &b.sources) {
        (Sources::On(a_sources), Sources::On(b_sources)) => {
            join_sources(sdf, a_sources, &b.sdf, b_sources, boolean)?;
        }
        (Sources::Off, Sources::Off) => {}
        (Sources::On(_), Sources::Off) | (Sources::Off, Sources::On(_)) => {
            return Err(EvalError::SourcesApart);
        }
    }
    join_values(sdf, &b.sdf, boolean)?;
    Ok(a)
}

/// Where `b`'s value decides, by `boolean`, `b`'s source: read before `a`'s values are
/// joined.
fn join_sources(
    a: &Grid<f32>,
    a_sources: &mut Grid<u32>,
    b: &Grid<f32>,
    b_sources: &Grid<u32>,
    boolean: Boolean,
) -> Result<(), EvalError> {
    a_sources.par_update_leaves(|t, n, out| -> Result<(), EvalError> {
        let origin = t.leaf_origin(n)?;
        let Location::Leaf(m) = a.topology().locate(origin) else {
            return Err(EvalError::SourcesApart);
        };
        let mine = a.field().leaf(a.topology(), m)?;
        let (theirs, their_sources) =
            (region_values(b, origin)?, region_values(b_sources, origin)?);
        let pairs = mine.iter().zip(&theirs).zip(&their_sources);
        for (source, ((value, other), other_source)) in out.iter_mut().zip(pairs) {
            if boolean.takes_other(*value, *other) {
                *source = *other_source;
            }
        }
        Ok(())
    })?;
    let tiles: Vec<_> = a_sources.topology().tile_numbers().collect();
    for n in tiles {
        let (_, o) = a_sources.topology().tile(n)?;
        if boolean.takes_other(a.value_at(o)?, b.value_at(o)?) {
            a_sources.set_tile(n, b_sources.value_at(o)?)?;
        }
    }
    Ok(())
}

/// At every voxel of `a`, its value and `b`'s joined by `boolean`.
fn join_values(a: &mut Grid<f32>, b: &Grid<f32>, boolean: Boolean) -> Result<(), EvalError> {
    a.par_update_leaves(|t, n, out| -> Result<(), EvalError> {
        match b.topology().locate(t.leaf_origin(n)?) {
            Location::Leaf(m) => {
                let other = b.field().leaf(b.topology(), m)?;
                out.iter_mut().zip(other).for_each(|(v, w)| *v = boolean.value(*v, *w));
            }
            Location::Tile(m, _) => {
                let w = b.field().tile(b.topology(), m)?;
                out.iter_mut().for_each(|v| *v = boolean.value(*v, w));
            }
            Location::Background => {
                let w = b.field().background();
                out.iter_mut().for_each(|v| *v = boolean.value(*v, w));
            }
        }
        Ok(())
    })?;
    let tiles: Vec<_> = a.topology().tile_numbers().collect();
    for n in tiles {
        let (_, o) = a.topology().tile(n)?;
        let value = boolean.value(a.field().tile(a.topology(), n)?, b.value_at(o)?);
        a.set_tile(n, value)?;
    }
    Ok(())
}

/// The edits that take `b` out of `a`: a tile of `a` split where `b` has a leaf, and left to
/// the background where `b` has a tile; where `a` is the background nothing changes.
fn taken_out(a: &Topology, b: &Topology) -> Result<Vec<Edit>, EvalError> {
    let mut edits = Vec::new();
    for n in b.leaf_numbers() {
        let o = b.leaf_origin(n)?;
        if let Location::Tile(..) = a.locate(o) {
            edits.push(Edit::Split(o));
        }
    }
    for n in b.tile_numbers() {
        let (_, o) = b.tile(n)?;
        if let Location::Tile(..) = a.locate(o) {
            edits.push(Edit::Split(o));
            edits.push(Edit::Deactivate(o));
        }
    }
    Ok(edits)
}

/// The edits that give `a` a leaf or a tile wherever `b` has one: decided before the edit,
/// since inside `Grid::edit` the grid is borrowed by the editor.
fn edits(a: &Topology, b: &Topology) -> Result<Vec<Edit>, EvalError> {
    let mut edits = Vec::new();
    for n in b.leaf_numbers() {
        let o = b.leaf_origin(n)?;
        match a.locate(o) {
            Location::Background => edits.push(Edit::Activate(o)),
            Location::Tile(..) => edits.push(Edit::Split(o)),
            Location::Leaf(_) => {}
        }
    }
    for n in b.tile_numbers() {
        let (_, o) = b.tile(n)?;
        match a.locate(o) {
            Location::Background => edits.push(Edit::AddTile(o)),
            Location::Leaf(_) | Location::Tile(..) => {}
        }
    }
    Ok(edits)
}

/// Refuses a topology holding a tile larger than a leaf.
fn leaf_sized_tiles_only(t: &Topology) -> Result<(), EvalError> {
    for n in t.tile_numbers() {
        match t.tile(n)? {
            (TileLevel::Lower, _) => {}
            (level @ (TileLevel::Upper | TileLevel::Root), origin) => {
                return Err(EvalError::UnsupportedTile { level, origin });
            }
        }
    }
    Ok(())
}
