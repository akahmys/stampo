//! Booleans of grids (ARCHITECTURE.md §5.1): the first operand is consumed and the other's
//! leaves and tiles are joined into it, value by value.

use brodo::grid::Grid;
use brodo::parallel::par_update;
use brodo::topology::{Location, Topology};
use brodo::tree::{Coord, TileLevel};

use crate::error::EvalError;

/// The union of `a` and `b`: at every voxel the smaller value.
///
/// Both are on one lattice with one background, as evaluation makes them, and hold leaves
/// and leaf-sized tiles only, so that each leaf-sized region is one leaf, one tile or the
/// background in each.
///
/// # Errors
///
/// [`EvalError::UnsupportedTile`] if either holds a tile larger than a leaf; brodo's
/// errors from editing `a` or reading `b`.
pub(crate) fn union(mut a: Grid<f32>, b: &Grid<f32>) -> Result<Grid<f32>, EvalError> {
    debug_assert_eq!(
        a.field().background().to_bits(),
        b.field().background().to_bits(),
        "operands share one background",
    );
    leaf_sized_tiles_only(a.topology())?;
    leaf_sized_tiles_only(b.topology())?;
    let edits = edits(a.topology(), b.topology())?;
    a.edit(|e| {
        edits.iter().try_for_each(|edit| match *edit {
            Edit::Activate(o) => e.activate(o).map(|_| ()),
            Edit::Split(o) => e.split_tile(o),
            Edit::AddTile(o) => e.add_tile(TileLevel::Lower, o),
        })
    })?;
    let (t, f) = a.parts_mut();
    par_update(t, f, |n, out| -> Result<(), EvalError> {
        match b.topology().locate(t.leaf_origin(n)?) {
            Location::Leaf(m) => {
                let other = b.field().leaf(b.topology(), m)?;
                out.iter_mut().zip(other).for_each(|(v, w)| *v = v.min(*w));
            }
            Location::Tile(m, _) => {
                let w = b.field().tile(b.topology(), m)?;
                out.iter_mut().for_each(|v| *v = v.min(w));
            }
            Location::Background => {
                let w = b.field().background();
                out.iter_mut().for_each(|v| *v = v.min(w));
            }
        }
        Ok(())
    })?;
    for n in t.tile_numbers() {
        let (_, o) = t.tile(n)?;
        let value = f.tile(t, n)?.min(b.value_at(o)?);
        f.set_tile(t, n, value)?;
    }
    Ok(a)
}

/// One edit of the first operand's topology.
#[derive(Clone, Copy)]
enum Edit {
    /// A leaf where it holds the background.
    Activate(Coord),
    /// Its tile split, where the other operand has a leaf.
    Split(Coord),
    /// A tile where it holds the background.
    AddTile(Coord),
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
