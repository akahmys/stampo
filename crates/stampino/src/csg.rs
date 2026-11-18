//! Booleans of grids (ARCHITECTURE.md §5.1), union, difference and intersection, hard or
//! blended by a rolling ball (ADR-0035): the first operand is consumed and the other's
//! leaves and tiles are joined into it, value by value; its sources, when kept, follow the
//! operand chosen (§5.2).
//!
//! A blend's topology is the hard Boolean's: its union is never above the smaller value and
//! is the smaller where the other is at least the radius away, and its difference and
//! intersection never below the larger, so that with its operands evaluated at a band at
//! least the radius wide (`band::widened`) every region the hard Boolean leaves to the
//! background or a tile is so in the blend too.

use brodo::grid::Grid;
use brodo::topology::{Location, Topology};
use brodo::tree::TileLevel;

use stampino_param::{BlendOperation, Graph, Node};

use crate::error::EvalError;
use crate::layers::{Edit, Layers, Sources, region_values, to_f32};
use crate::scalar::Scalar;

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
    /// The operation blended by the rolling ball of the radius, in world units.
    Blend(BlendOperation, f64),
}

/// A hard Boolean: how a blend joins away from its rolling ball, and the topology it makes.
#[derive(Clone, Copy)]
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

impl From<BlendOperation> for Hard {
    fn from(operation: BlendOperation) -> Self {
        match operation {
            BlendOperation::Union => Self::Union,
            BlendOperation::Difference => Self::Difference,
            BlendOperation::Intersection => Self::Intersection,
        }
    }
}

impl Boolean {
    /// How `node`, placed at `scale`, joins its parts: a difference's second taken out of
    /// its first, an intersection's two intersected, a blend's by its operation and radius
    /// times `scale`, as its operands' distances are, any other's united.
    ///
    /// # Errors
    ///
    /// The graph's, finding a blend's radius.
    pub(crate) fn of(graph: &Graph, node: &Node, scale: f64) -> Result<Self, EvalError> {
        Ok(match node {
            Node::Difference(_) => Self::Difference,
            Node::Intersection(_) => Self::Intersection,
            Node::Blend(b) => Self::Blend(b.operation(), scale * graph.number(b.radius())?),
            Node::Union(_)
            | Node::CircularPattern(_)
            | Node::LinearPattern(_)
            | Node::Composite(_)
            | Node::Transform(_)
            | Node::Tpms(_)
            | Node::Shell(_)
            | Node::Cylinder(_)
            | Node::Extrusion(_)
            | Node::Revolution(_)
            | Node::Thickening(_)
            | Node::Scroll(_)
            | Node::Curve(_)
            | Node::Law(_)
            | Node::MeridionalMap(_)
            | Node::OnMap(_)
            | Node::Ruled(_)
            | Node::Parameter(_)
            | Node::Formula(_) => Self::Union,
        })
    }

    /// The hard Boolean this one blends, or itself.
    fn hard(self) -> Hard {
        match self {
            Self::Union => Hard::Union,
            Self::Difference => Hard::Difference,
            Self::Intersection => Hard::Intersection,
            Self::Blend(operation, _) => Hard::from(operation),
        }
    }

    /// The voxel's value from `a`'s `v` and `b`'s `w`, at most `band` either way.
    fn value(self, v: f32, w: f32, band: f32) -> f32 {
        match self {
            Self::Union => v.min(w),
            Self::Difference => v.max(-w),
            Self::Intersection => v.max(w),
            Self::Blend(operation, r) => {
                let (a, b) = (f64::from(v), f64::from(w));
                to_f32(blended(operation, a, b, r)).clamp(-band, band)
            }
        }
    }

    /// Whether `b`'s value `w` decides the voxel, not `a`'s `v`: as the hard Boolean's.
    fn takes_other(self, v: f32, w: f32) -> bool {
        self.hard().takes_other(v, w)
    }
}

/// `a` and `b` joined by `operation` blended by the rolling ball of `r`: the union's round
/// join, the difference's and the intersection's of negated values. The grids take it in
/// `f64`, the pointwise field in its scalar, a dual number's gradient through it (ADR-0035).
pub(crate) fn blended<T: Scalar>(operation: BlendOperation, a: T, b: T, r: f64) -> T {
    match operation {
        BlendOperation::Union => round(a, b, r),
        BlendOperation::Difference => -round(-a, b, r),
        BlendOperation::Intersection => -round(-a, -b, r),
    }
}

/// Whether the rolling ball decides a blend of `a` and `b`: both of the round union's
/// operands within `r`, where it is neither's value.
pub(crate) fn rounded<T: Scalar>(operation: BlendOperation, a: T, b: T, r: f64) -> bool {
    let (x, y) = match operation {
        BlendOperation::Union => (a, b),
        BlendOperation::Difference => (-a, b),
        BlendOperation::Intersection => (-a, -b),
    };
    let r = T::from_f64(r);
    x < r && y < r
}

/// The round union of distances `a` and `b` by radius `r`: the smaller where either is at
/// least `r`, else `r` less the distance from (a, b) to (r, r), whose zero set between two
/// planes is the circle of radius `r` tangent to both (ADR-0035).
fn round<T: Scalar>(a: T, b: T, r: f64) -> T {
    let (r, zero) = (T::from_f64(r), T::zero());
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
/// [`EvalError::UnsupportedTile`] if either holds a tile larger than a leaf;
/// [`EvalError::SourcesApart`] if one keeps sources and the other not, or a grid's leaves
/// no longer match its sources'; brodo's errors from editing `a` or reading `b`.
pub(crate) fn join(boolean: Boolean, mut a: Layers, b: &Layers) -> Result<Layers, EvalError> {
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
    let band = a.field().background();
    a.par_update_leaves(|t, n, out| -> Result<(), EvalError> {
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
    let tiles: Vec<_> = a.topology().tile_numbers().collect();
    for n in tiles {
        let (_, o) = a.topology().tile(n)?;
        let value = boolean.value(a.field().tile(a.topology(), n)?, b.value_at(o)?, band);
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

/// The edits that keep of `a` what lies in `b`: a leaf or a tile of `a` left to the
/// background where `b` is the background, the larger value there being the background's;
/// a tile of `a` split where `b` has a leaf; where `a` is the background, or both hold
/// tiles, nothing changes.
fn kept_in(a: &Topology, b: &Topology) -> Result<Vec<Edit>, EvalError> {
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
