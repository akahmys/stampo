//! Booleans of grids (ARCHITECTURE.md §5.1): the first operand is consumed and the other's
//! leaves and tiles are joined into it, value by value; its sources, when kept, follow the
//! operand chosen (§5.2).

use brodo::grid::Grid;
use brodo::parallel::par_update;
use brodo::topology::{Location, Topology};
use brodo::tree::TileLevel;

use crate::error::EvalError;
use crate::layers::{Edit, Layers, Sources, region_values};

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
pub(crate) fn union(mut a: Layers, b: &Layers) -> Result<Layers, EvalError> {
    debug_assert_eq!(
        a.sdf.field().background().to_bits(),
        b.sdf.field().background().to_bits(),
        "operands share one background",
    );
    leaf_sized_tiles_only(a.sdf.topology())?;
    leaf_sized_tiles_only(b.sdf.topology())?;
    let edits = edits(a.sdf.topology(), b.sdf.topology())?;
    a.edit(&edits)?;
    let Layers { sdf, sources } = &mut a;
    match (sources, &b.sources) {
        (Sources::On(a_sources), Sources::On(b_sources)) => {
            join_sources(sdf, a_sources, &b.sdf, b_sources)?;
        }
        (Sources::Off, Sources::Off) => {}
        (Sources::On(_), Sources::Off) | (Sources::Off, Sources::On(_)) => {
            return Err(EvalError::SourcesApart);
        }
    }
    join_values(sdf, &b.sdf)?;
    Ok(a)
}

/// Where `b`'s value is smaller than `a`'s, `b`'s source: read before `a`'s values are
/// joined.
fn join_sources(
    a: &Grid<f32>,
    a_sources: &mut Grid<u32>,
    b: &Grid<f32>,
    b_sources: &Grid<u32>,
) -> Result<(), EvalError> {
    let (t, f) = a_sources.parts_mut();
    par_update(t, f, |n, out| -> Result<(), EvalError> {
        let origin = t.leaf_origin(n)?;
        let Location::Leaf(m) = a.topology().locate(origin) else {
            return Err(EvalError::SourcesApart);
        };
        let mine = a.field().leaf(a.topology(), m)?;
        let (theirs, their_sources) =
            (region_values(b, origin)?, region_values(b_sources, origin)?);
        let pairs = mine.iter().zip(&theirs).zip(&their_sources);
        for (source, ((value, other), other_source)) in out.iter_mut().zip(pairs) {
            if other < value {
                *source = *other_source;
            }
        }
        Ok(())
    })?;
    for n in t.tile_numbers() {
        let (_, o) = t.tile(n)?;
        if b.value_at(o)? < a.value_at(o)? {
            f.set_tile(t, n, b_sources.value_at(o)?)?;
        }
    }
    Ok(())
}

/// At every voxel of `a`, the smaller of `a`'s and `b`'s values.
fn join_values(a: &mut Grid<f32>, b: &Grid<f32>) -> Result<(), EvalError> {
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
    Ok(())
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
