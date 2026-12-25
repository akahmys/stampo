//! Booleans of grids (ARCHITECTURE.md §5.1), union, difference and intersection, hard,
//! blended by a rolling ball (ADR-0035) or chamfered by a bevel (ADR-0054), made by pentola
//! (ADR-0060), and the joins' formulas the pointwise field takes in its own scalars.
//!
//! A blend's topology is the hard Boolean's: its union is never above the smaller value and
//! is the smaller where the other is at least the radius away, and its difference and
//! intersection never below the larger, so that with its operands evaluated at a band at
//! least the radius wide (`band::widened`) every region the hard Boolean leaves to the
//! background or a tile is so in the blend too; a chamfer's alike, its band [`Join::reach`].

use brodo::grid::Grid;
use pentola::csg::Options;
use pentola::sdf::Sdf;

use super::OpError;
use super::scalar::Scalar;

/// A boolean: how a voxel's value comes from its two operands'.
#[derive(Clone, Copy)]
pub(crate) enum Boolean {
    /// The smaller value.
    Union,
    /// The larger of `a`'s and the negation of `b`'s: `a` with `b` taken out.
    Difference,
    /// The larger value.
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
    /// bevel's term meets the smaller operand's along the diagonal of the two; taken as
    /// (c1 + c2 + √(c1² + c2²)) / 2, the same, as pentola takes it to check the band.
    pub(crate) fn reach(self) -> f64 {
        match self {
            Self::Round(r) => r,
            Self::Bevel(c1, c2) => (c1 + c2 + c1.hypot(c2)) / 2.0,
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

/// `grid`, made on the lattice and at the band of `other`, as an SDF there.
///
/// # Errors
///
/// [`OpError::NotFinite`] for a value not finite.
pub(crate) fn on_the_lattice_of(other: &Sdf, grid: Grid<f32>) -> Result<Sdf, OpError> {
    Ok(Sdf::from_parts(grid, other.meta().clone())?)
}

/// `a` joined with `b`, the next of a node's parts, by `boolean`, by pentola's Booleans
/// (ADR-0060): a union keeps at every voxel the smaller value, a difference the larger of
/// `a`'s and the negation of `b`'s, an intersection the larger. A blend's and a chamfer's
/// values are [`blended`]'s in `f64`, bit for bit, as the pointwise field has them.
///
/// Both are on one lattice with one band, as evaluation makes them, the band at least a
/// blend's or a chamfer's reach (`band::widened`).
///
/// # Errors
///
/// pentola's: brodo's from editing `a` or reading `b`, and those its checks raise, which no
/// input reaches, evaluation giving it only SDFs it made alike.
pub(crate) fn join(boolean: Boolean, a: Sdf, b: &Sdf) -> Result<Sdf, OpError> {
    let hard = Options::new();
    let (operation, options) = match boolean {
        Boolean::Union => (Hard::Union, hard),
        Boolean::Difference => (Hard::Difference, hard),
        Boolean::Intersection => (Hard::Intersection, hard),
        Boolean::Blend(operation, Join::Round(r)) => (operation, hard.with_round(r)),
        Boolean::Blend(operation, Join::Bevel(c1, c2)) => (operation, hard.with_bevel(c1, c2)),
    };
    Ok(match operation {
        Hard::Union => pentola::csg::union(a, b, &options),
        Hard::Difference => pentola::csg::difference(a, b, &options),
        Hard::Intersection => pentola::csg::intersection(a, b, &options),
    }?)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::error::Error;

    use pentola::sdf::Sdf;
    use stampo_param::{Cylinder, Graph, Node, Transform};

    use super::{Boolean, Hard, Join, blended, join};
    use crate::{Settings, Unit, sdf_grid};

    type BoxError = Box<dyn Error + Send + Sync>;

    /// pentola's Booleans give at every voxel of the leaves made the bits of the formulas
    /// here, which the pointwise field, and so Hermite data, takes: hard, by a rolling ball
    /// and by an uneven bevel, over two cylinders whose edges cross off the lattice.
    #[test]
    fn a_grid_s_join_is_the_pointwise_field_s_to_the_bit() -> Result<(), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let a = graph.add(Node::Cylinder(Cylinder::new(2.03, -1.04, 3.01)))?;
        let b = graph.add(Node::Cylinder(Cylinder::new(1.52, -2.03, 2.02)))?;
        let b = graph.add(Node::Transform(Transform::new(b).moved([2.51, 0.07, 0.0])))?;
        let settings = Settings::new(0.25, 6)?;
        let meta = settings.meta(Unit::Millimetre, BTreeMap::new())?;
        let sdf = |root| -> Result<Sdf, BoxError> {
            Ok(Sdf::from_parts(sdf_grid(&graph, root, &settings, None)?, meta.clone())?)
        };
        let (a, b) = (sdf(a)?, sdf(b)?);
        let (round, bevel) = (Join::Round(0.83), Join::Bevel(0.71, 0.43));
        for operation in [Hard::Union, Hard::Difference, Hard::Intersection] {
            let hard = match operation {
                Hard::Union => Boolean::Union,
                Hard::Difference => Boolean::Difference,
                Hard::Intersection => Boolean::Intersection,
            };
            let kinds = [
                (hard, None),
                (Boolean::Blend(operation, round), Some(round)),
                (Boolean::Blend(operation, bevel), Some(bevel)),
            ];
            for (boolean, smooth) in kinds {
                let made = join(boolean, a.clone(), &b)?;
                let (mut voxels, mut own) = (0, 0);
                for n in made.grid().topology().leaf_numbers() {
                    for v in made.grid().topology().leaf_voxels(n)? {
                        let (x, y) = (a.grid().value_at(v)?, b.grid().value_at(v)?);
                        let taken = if operation == Hard::Difference { -y } else { y };
                        let hard = if operation.takes_other(x, y) { taken } else { x };
                        let want = smooth.map_or(hard, |join| {
                            let band = a.grid().field().background();
                            let value = blended(operation, f64::from(x), f64::from(y), join);
                            super::super::layers::to_f32(value).clamp(-band, band)
                        });
                        let got = made.grid().value_at(v)?;
                        assert_eq!(got.to_bits(), want.to_bits(), "{operation:?} {smooth:?} {v:?}");
                        voxels += 1;
                        own += u32::from(want.to_bits() != hard.to_bits());
                    }
                }
                assert!(voxels > 0, "{operation:?} {smooth:?}: no leaf");
                assert_eq!(own > 0, smooth.is_some(), "{operation:?} {smooth:?}: {own} its own");
            }
        }
        Ok(())
    }
}
