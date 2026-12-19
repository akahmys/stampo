//! The slope of a solid's faces against a direction (ARCHITECTURE.md §5.1, ADR-0056): its
//! surface's area by the angle its outward normal makes with the direction, for a draft
//! angle or an overhang, the process's thresholds left to the user (ADR-0011).
//!
//! Each Hermite crossing's normal, the field's gradient where the surface crosses a voxel
//! edge, stands for the area of its quad in the Dual Contouring mesh [`crate::surface_area`]
//! sums, so that the areas sum to that surface area.
//!
//! # The error, by the voxel
//!
//! A normal is the field's own, within `f32`'s rounding; the error lies in the area each
//! normal stands for, a quad spanning a voxel of a curved face. Measured on closed forms
//! (`spikes/q40-slope`, 2026-12-12), the area by angle, allowing 1°, lies within 2.06·10⁻² of
//! the area at a voxel of 1/50 of the largest dimension on a torus whose tube's radius is a
//! sixteenth of its size, within 7.1·10⁻³ on the other shapes measured, and the torus's
//! within 7.1·10⁻³ at 1/100. A crossing off a sharp edge takes one face's normal; one on
//! the edge, where the edge lies on a lattice plane, takes their bisector, as M1's casing
//! showed at h 1 (`spikes/q44-m1-slope-visibility`, 2026-12-19); which it should take is
//! Q45's.

use crate::grid::qef;
pub use crate::grid::qef::Facet;
use crate::grid::vector::{cross, dot, finite, length};
use crate::{EvalError, Sdf};
use stampo_param::Requirement;

/// Each Hermite crossing of `sdf` as a [`Facet`], its place, its normal and the area it
/// stands for, in Hermite data's order (ADR-0056).
///
/// # Errors
///
/// [`EvalError::NoHermite`] if `sdf` holds no Hermite data; [`EvalError::MeshTooLarge`] if
/// the mesh's vertices overflow `u32` or a cell overflows `i32`; brodo's errors from reading
/// Hermite data.
pub fn facets(sdf: &Sdf) -> Result<Vec<Facet>, EvalError> {
    let (hermite, h) = sdf.hermite_at_voxel()?;
    Ok(qef::facets(hermite, h)?)
}

/// The area of `facets` whose normal makes an angle θ with `direction` in `[from, to)`,
/// radians, θ in `[0, π]`: 0 along the direction, π against it. Summed serially in the
/// facets' order.
///
/// # Errors
///
/// [`EvalError::InvalidSetting`] if `direction` is not finite or has no length, or `from` or
/// `to` is not finite.
pub fn area_between(
    facets: &[Facet],
    direction: [f64; 3],
    from: f64,
    to: f64,
) -> Result<f64, EvalError> {
    checked_direction(direction)?;
    let invalid = |setting, requirement| EvalError::InvalidSetting { setting, requirement };
    if !from.is_finite() {
        return Err(invalid("from", Requirement::Finite));
    }
    if !to.is_finite() {
        return Err(invalid("to", Requirement::Finite));
    }
    let mut area = 0.0;
    for f in facets {
        let theta = length(cross(f.normal, direction)).atan2(dot(f.normal, direction));
        if from <= theta && theta < to {
            area += f.area;
        }
    }
    Ok(area)
}

/// Refuses `direction` if it is not finite or has no length, as the measurements against a
/// direction take one.
///
/// # Errors
///
/// [`EvalError::InvalidSetting`] if `direction` is not finite or has no length.
pub(crate) fn checked_direction(direction: [f64; 3]) -> Result<(), EvalError> {
    let invalid = |requirement| EvalError::InvalidSetting { setting: "direction", requirement };
    if !finite(direction) {
        return Err(invalid(Requirement::Finite));
    }
    if length(direction) <= 0.0 {
        return Err(invalid(Requirement::Positive));
    }
    Ok(())
}
