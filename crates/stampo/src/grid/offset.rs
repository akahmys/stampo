//! Offsets, openings and closings of a solid via its Hermite-QEF surface
//! (ARCHITECTURE.md §5.1, ADR-0032, ADR-0045), their grids pentola's (ADR-0060).
//!
//! `Offset(S, r)` evaluates `d_QEF(S) - r` clamped to the band, where `d_QEF(S)` is the
//! signed Euclidean distance to the operand's Hermite-QEF Dual Contouring mesh (`qef::dc_mesh`),
//! signed by the operand's φ. `Opening(S, r)` and `Closing(S, r)` compose two offsets with
//! fresh Hermite-QEF reconstruction in between.

use brodo::hermite::Hermite;
use pentola::offset::{Options, offset_from};
use pentola::sdf::Sdf;

use super::nearest::{Nearest, sided};
use super::qef;
use super::scalar::{Dual, Probe, Scalar};
use super::{Lattice, OpError};

/// An offset's operand's Hermite-QEF surface, kept for pointwise evaluation and Hermite data
/// (ADR-0032, ADR-0045).
pub(crate) struct Shifted {
    /// The QEF mesh's nearest point search.
    pub(crate) nearest: Nearest,
    /// Search reach: `|distance| + band`.
    pub(crate) reach: f64,
    /// Signed offset distance in world units (positive outwards, negative inwards).
    pub(crate) distance: f64,
    /// Whether this redistanced surface serves as a `Blend` operand (ADR-0035, Q31).
    pub(crate) for_blend: bool,
}

impl Shifted {
    /// The offset's value `d_QEF(S) - distance` at `p`, from its operand's value `solid`.
    pub(crate) fn value(&self, solid: f64, p: [f64; 3]) -> f64 {
        sided(solid, self.nearest.distance(p, self.reach)) - self.distance
    }

    /// The offset's value and gradient at `p` for Hermite crossings and `decided`.
    /// When `distance == 0.0` for a standalone `Offset`, the surface is the operand's own
    /// (returns `(solid, false)`). For a `Blend` operand (`for_blend`), returns `d_QEF` and
    /// its gradient away from the operand's zero set so the fillet matches the redistanced
    /// grid while keeping `decides = false`.
    pub(crate) fn dual(&self, solid: Dual, p: [f64; 3], probe: &Probe) -> (Dual, bool) {
        if self.distance == 0.0 {
            return (solid, false);
        }
        let (unsigned, foot) = self.nearest.nearest(p, self.reach);
        let value = sided(solid.value, unsigned) - self.distance;
        let Some(q) = foot.filter(|_| unsigned > 0.0) else {
            return (Dual::from_f64(value), true);
        };
        let sign = if solid.value < 0.0 { -1.0 } else { 1.0 };
        let grad = [0, 1, 2].map(|k| sign * (p[k] - q[k]) / unsigned);
        (Dual::new(value, grad, probe), true)
    }
}

/// `solid` offset by `distance`, in world units, from its Hermite-QEF surface built from
/// `hermite`; by zero, `solid` redistanced: every value the distance to that surface, signed
/// by `solid`'s φ and clamped to the band.
///
/// # Errors
///
/// [`OpError::OffsetOverBudget`] if more regions would be made leaves than the lattice
/// allows; those of [`qef::dc_mesh`]; brodo's from editing and reading the grids.
pub(crate) fn shift(
    solid: Sdf,
    hermite: &Hermite,
    distance: f64,
    lattice: &Lattice,
) -> Result<(Sdf, Shifted), OpError> {
    let nearest = Nearest::new(qef::dc_mesh(hermite, lattice.voxel_size())?)?;
    let out = offset_from(solid, nearest.search(), distance, &most(lattice))?;
    let reach = distance.abs() + lattice.band_width();
    Ok((out, Shifted { nearest, reach, distance, for_blend: false }))
}

/// Redistances a non-exact-distance `Blend` operand via its Hermite-QEF surface (ADR-0035, Q31).
///
/// # Errors
///
/// Those of [`shift`].
pub(crate) fn shift_blend(
    solid: Sdf,
    hermite: &Hermite,
    lattice: &Lattice,
) -> Result<(Sdf, Shifted), OpError> {
    let (out, shifted) = shift(solid, hermite, 0.0, lattice)?;
    Ok((out, Shifted { for_blend: true, ..shifted }))
}

/// pentola's settings holding an offset to the regions `lattice` allows.
pub(crate) fn most(lattice: &Lattice) -> Options {
    Options::new().with_max_regions(lattice.max_regions())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::error::Error;

    use pentola::sdf::Sdf;
    use stampo_param::{Extrusion, Graph, Node};

    use super::shift;
    use crate::grid::{OpError, shell};
    use crate::{Settings, Unit, evaluate};

    /// An offset either way and a shell past the lattice's most regions are refused by
    /// [`OpError::OffsetOverBudget`], and at the most they make are not: a box of 40 voxels,
    /// deep enough for tiles, whose evaluation's own count, checked first, is not in the way.
    #[test]
    fn an_offset_or_a_shell_past_the_regions_is_refused() -> Result<(), Box<dyn Error>> {
        let mut graph = Graph::new(Unit::Millimetre);
        let square = vec![[-5.1, -5.1], [5.1, -5.1], [5.1, 5.1], [-5.1, 5.1]];
        let root = graph.add(Node::Extrusion(Extrusion::new(square, -5.1, 5.1)))?;
        let settings = Settings::new(0.25, 3)?.with_hermite(64)?;
        let made = evaluate(&graph, root, &settings)?;
        let hermite = made.hermite.as_ref().ok_or("no Hermite data")?;
        assert!(made.grid.topology().tile_count() > 1, "tiles to split");
        let solid = Sdf::from_parts(made.grid, settings.meta(Unit::Millimetre, BTreeMap::new())?)?;
        let made = |step: usize, most: u64| -> Result<(), Box<dyn Error>> {
            let lattice = settings.with_max_regions(most)?.lattice();
            match step {
                0 => shift(solid.clone(), hermite, 1.0, &lattice).map(|_| ())?,
                1 => shift(solid.clone(), hermite, -1.0, &lattice).map(|_| ())?,
                _ => shell::hollow(solid.clone(), hermite, 1.0, &lattice).map(|_| ())?,
            }
            Ok(())
        };
        for step in 0..3 {
            let refused = made(step, 1).err().and_then(|e| e.downcast::<OpError>().ok());
            assert!(
                matches!(
                    refused.as_deref(),
                    Some(OpError::OffsetOverBudget { regions: 2, most: 1 })
                ),
                "{step}: {refused:?}"
            );
            assert!(made(step, 1 << 16).is_ok(), "{step} within its budget");
        }
        Ok(())
    }
}
