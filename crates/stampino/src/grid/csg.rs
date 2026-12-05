//! Booleans of grids (ARCHITECTURE.md §5.1), union, difference and intersection, hard,
//! blended by a rolling ball (ADR-0035) or chamfered by a bevel (ADR-0054): the first
//! operand is consumed and the other's
//! leaves and tiles are joined into it, value by value; its sources, when kept, follow the
//! operand chosen (§5.2).
//!
//! A blend's topology is the hard Boolean's: its union is never above the smaller value and
//! is the smaller where the other is at least the radius away, and its difference and
//! intersection never below the larger, so that with its operands evaluated at a band at
//! least the radius wide (`band::widened`) every region the hard Boolean leaves to the
//! background or a tile is so in the blend too; a chamfer's alike, its band [`Join::reach`].

use brodo::grid::Grid;
use brodo::topology::{Location, Topology};
use brodo::tree::TileLevel;

use super::OpError;
use super::layers::{Edit, Layers, region_values, set_tiles, to_f32};
use super::scalar::Scalar;

/// A boolean: how a voxel's value comes from its two operands', and whether it takes the
/// second's source.
#[derive(Clone, Copy)]
pub(crate) enum Boolean {
    /// The smaller value: `a`'s where both are equal, the earlier operand's.
    Union,
    /// The larger of `a`'s and the negation of `b`'s: `a` with `b` taken out.
    Difference,
    /// The larger value: `a`'s where both are equal, the earlier operand's.
    Intersection,
    /// The operation joined, near where its operands meet, by the join's own term, in
    /// world units.
    Blend(Hard, Join),
}

/// How a blend or a chamfer joins its operands near where they meet: its own term, which
/// takes the hard Boolean's place there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Join {
    /// The rolling ball of the radius (ADR-0035).
    Round(f64),
    /// The bevel at `c1` from the second's face on the first's and `c2` from the first's
    /// on the second's (ADR-0054).
    Bevel(f64, f64),
}

impl Join {
    /// How far from its surface an operand's value is needed: where both of the union's
    /// operands are past it, its own term is neither's value. The round's radius; the
    /// bevel's c1·c2 / (c1 + c2 − √(c1² + c2²)), (1 + 1/√2)·c when symmetric, where the
    /// bevel's term meets the smaller operand's along the diagonal of the two.
    pub(crate) fn reach(self) -> f64 {
        match self {
            Self::Round(r) => r,
            Self::Bevel(c1, c2) => c1 * c2 / (c1 + c2 - c1.hypot(c2)),
        }
    }
}

/// A hard Boolean: how a blend joins away from its rolling ball, and the topology it makes;
/// a blend's operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hard {
    /// The smaller value.
    Union,
    /// The larger of `a`'s and the negation of `b`'s.
    Difference,
    /// The larger value.
    Intersection,
}

impl Hard {
    /// Whether `b` decides the join, not `a`: the smaller's for a union, the negation of
    /// `b`'s when it is the larger for a difference, the larger's for an intersection; `a`,
    /// the earlier operand, where both are equal.
    pub(crate) fn takes_other<T: Scalar>(self, a: T, b: T) -> bool {
        match self {
            Self::Union => b < a,
            Self::Difference => -b > a,
            Self::Intersection => b > a,
        }
    }
}

impl Boolean {
    /// The hard Boolean this one blends, or itself.
    const fn hard(self) -> Hard {
        match self {
            Self::Union => Hard::Union,
            Self::Difference => Hard::Difference,
            Self::Intersection => Hard::Intersection,
            Self::Blend(operation, _) => operation,
        }
    }

    /// The voxel's value from `a`'s `v` and `b`'s `w`, at most `band` either way.
    fn value(self, v: f32, w: f32, band: f32) -> f32 {
        match self {
            Self::Union => v.min(w),
            Self::Difference => v.max(-w),
            Self::Intersection => v.max(w),
            Self::Blend(operation, join) => {
                let (a, b) = (f64::from(v), f64::from(w));
                to_f32(blended(operation, a, b, join)).clamp(-band, band)
            }
        }
    }

    /// Whether `b`'s value `w` decides the voxel, not `a`'s `v`: as the hard Boolean's.
    fn takes_other(self, v: f32, w: f32) -> bool {
        self.hard().takes_other(v, w)
    }
}

/// `a` and `b` joined by `operation` and `join`: the union's join, the difference's and the
/// intersection's of negated values. The grids take it in `f64`, the pointwise field in its
/// scalar, a dual number's gradient through it (ADR-0035, ADR-0054).
pub(crate) fn blended<T: Scalar>(operation: Hard, a: T, b: T, join: Join) -> T {
    blended_with(operation, a, b, join, [0.0; 2])
}

/// [`blended`], the join's lengths carrying their tangents `tangent` by a parameter: the
/// radius's, or the bevel's c1's and c2's (ADR-0055).
pub(crate) fn blended_with<T: Scalar>(
    operation: Hard,
    a: T,
    b: T,
    join: Join,
    [t1, t2]: [f64; 2],
) -> T {
    let union = |a: T, b: T| match join {
        Join::Round(r) => round(a, b, T::constant(r, t1)),
        Join::Bevel(c1, c2) => {
            a.smaller(b).smaller(bevel(a, b, T::constant(c1, t1), T::constant(c2, t2)))
        }
    };
    match operation {
        Hard::Union => union(a, b),
        Hard::Difference => -union(-a, b),
        Hard::Intersection => -union(-a, -b),
    }
}

/// Whether the join's own term decides a join of `a` and `b`, where it is neither's value:
/// the rolling ball's with both of the union's operands within `r`, the bevel's below both.
pub(crate) fn rounded<T: Scalar>(operation: Hard, a: T, b: T, join: Join) -> bool {
    let (x, y) = match operation {
        Hard::Union => (a, b),
        Hard::Difference => (-a, b),
        Hard::Intersection => (-a, -b),
    };
    match join {
        Join::Round(r) => {
            let r = T::from_f64(r);
            x < r && y < r
        }
        Join::Bevel(c1, c2) => bevel(x, y, T::from_f64(c1), T::from_f64(c2)) < x.smaller(y),
    }
}

/// The bevel's term of the union of distances `a` and `b`, (c1·a + c2·b − c1·c2) /
/// √(c1² + c2²): zero at (a, b) = (0, c1) and (c2, 0), the distance to the bevel's plane
/// where the faces meet at right angles (ADR-0054).
fn bevel<T: Scalar>(a: T, b: T, c1: T, c2: T) -> T {
    let scale = T::from_f64(1.0) / c1.hypotenuse(c2);
    c1 * scale * a + c2 * scale * b - c1 * c2 * scale
}

/// The round union of distances `a` and `b` by radius `r`: the smaller where either is at
/// least `r`, else `r` less the distance from (a, b) to (r, r), whose zero set between two
/// planes is the circle of radius `r` tangent to both (ADR-0035).
fn round<T: Scalar>(a: T, b: T, r: T) -> T {
    let zero = T::zero();
    r.larger(a.smaller(b)) - (r - a).larger(zero).hypotenuse((r - b).larger(zero))
}

/// `a` joined with `b`, the next of a node's parts, by `boolean`: a union keeps at every
/// voxel the smaller value, and the source of the operand it came from, `a`'s, the earlier
/// operand's, where both are equal; a difference keeps the larger of `a`'s value and the
/// negation of `b`'s, and the source it came from, `a`'s where both are equal, left to the
/// background where `a` is, a tile of `a` split where `b` has a leaf, and the region left to
/// the background where both hold tiles; an intersection keeps the larger value and the source it came from, `a`'s where both are
/// equal, left to the background where either is, a tile of `a` split where `b` has a
/// leaf and kept where `b` has a tile; a blend's topology is its hard Boolean's.
///
/// Both are on one lattice with one background, as evaluation makes them, and hold leaves
/// and leaf-sized tiles only, so that each leaf-sized region is one leaf, one tile or the
/// background in each.
///
/// # Errors
///
/// [`OpError::UnsupportedTile`] if either holds a tile larger than a leaf;
/// [`OpError::SourcesApart`] if one keeps sources and the other not, or a grid's leaves
/// no longer match its sources'; brodo's errors from editing `a` or reading `b`.
pub(crate) fn join(boolean: Boolean, mut a: Layers, b: &Layers) -> Result<Layers, OpError> {
    debug_assert_eq!(
        a.sdf.field().background().to_bits(),
        b.sdf.field().background().to_bits(),
        "operands share one background",
    );
    leaf_sized_tiles_only(a.sdf.topology())?;
    leaf_sized_tiles_only(b.sdf.topology())?;
    let edits = match boolean.hard() {
        Hard::Union => edits(a.sdf.topology(), b.sdf.topology())?,
        Hard::Difference => taken_out(a.sdf.topology(), b.sdf.topology())?,
        Hard::Intersection => kept_in(a.sdf.topology(), b.sdf.topology())?,
    };
    a.edit(&edits)?;
    let Layers { sdf, sources } = &mut a;
    match (sources, &b.sources) {
        (Some(a_sources), Some(b_sources)) => {
            join_sources(sdf, a_sources, &b.sdf, b_sources, boolean)?;
        }
        (None, None) => {}
        (Some(_), None) | (None, Some(_)) => {
            return Err(OpError::SourcesApart);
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
) -> Result<(), OpError> {
    a_sources.par_update_leaves(|t, n, out| -> Result<(), OpError> {
        let origin = t.leaf_origin(n)?;
        let Location::Leaf(m) = a.topology().locate(origin) else {
            return Err(OpError::SourcesApart);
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
    set_tiles(a_sources, |o, source| {
        Ok(if boolean.takes_other(a.value_at(o)?, b.value_at(o)?) {
            b_sources.value_at(o)?
        } else {
            source
        })
    })
}

/// At every voxel of `a`, its value and `b`'s joined by `boolean`.
fn join_values(a: &mut Grid<f32>, b: &Grid<f32>, boolean: Boolean) -> Result<(), OpError> {
    let band = a.field().background();
    a.par_update_leaves(|t, n, out| -> Result<(), OpError> {
        match b.topology().locate(t.leaf_origin(n)?) {
            Location::Leaf(m) => {
                let other = b.field().leaf(b.topology(), m)?;
                out.iter_mut().zip(other).for_each(|(v, w)| *v = boolean.value(*v, *w, band));
            }
            Location::Tile(m, _) => {
                let w = b.field().tile(b.topology(), m)?;
                out.iter_mut().for_each(|v| *v = boolean.value(*v, w, band));
            }
            Location::Background => {
                let w = b.field().background();
                out.iter_mut().for_each(|v| *v = boolean.value(*v, w, band));
            }
        }
        Ok(())
    })?;
    set_tiles(a, |o, value| Ok(boolean.value(value, b.value_at(o)?, band)))
}

/// The edits that take `b` out of `a`: a tile of `a` split where `b` has a leaf, and left to
/// the background where `b` has a tile; where `a` is the background nothing changes.
fn taken_out(a: &Topology, b: &Topology) -> Result<Vec<Edit>, OpError> {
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

/// The edits that keep of `a` what lies in `b`: a leaf or a tile of `a` left to the
/// background where `b` is the background, the larger value there being the background's;
/// a tile of `a` split where `b` has a leaf; where `a` is the background, or both hold
/// tiles, nothing changes.
fn kept_in(a: &Topology, b: &Topology) -> Result<Vec<Edit>, OpError> {
    let mut edits = Vec::new();
    for n in a.leaf_numbers() {
        let o = a.leaf_origin(n)?;
        if let Location::Background = b.locate(o) {
            edits.push(Edit::Deactivate(o));
        }
    }
    for n in a.tile_numbers() {
        let (_, o) = a.tile(n)?;
        match b.locate(o) {
            Location::Background => {
                edits.push(Edit::Split(o));
                edits.push(Edit::Deactivate(o));
            }
            Location::Leaf(_) => edits.push(Edit::Split(o)),
            Location::Tile(..) => {}
        }
    }
    Ok(edits)
}

/// The edits that give `a` a leaf or a tile wherever `b` has one: decided before the edit,
/// since inside `Grid::edit` the grid is borrowed by the editor.
fn edits(a: &Topology, b: &Topology) -> Result<Vec<Edit>, OpError> {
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
fn leaf_sized_tiles_only(t: &Topology) -> Result<(), OpError> {
    for n in t.tile_numbers() {
        match t.tile(n)? {
            (TileLevel::Lower, _) => {}
            (level @ (TileLevel::Upper | TileLevel::Root), origin) => {
                return Err(OpError::UnsupportedTile { level, origin });
            }
        }
    }
    Ok(())
}
