//! Whether a solid's faces are seen from a direction (ARCHITECTURE.md §5.1, ADR-0057), for a
//! parting direction or a core, the process's rules left to the user (ADR-0011).
//!
//! A facet ([`crate::facets`]) is seen from d when its normal n has n·d > 0 and the ray from
//! its point along d meets no triangle of the Dual Contouring mesh [`crate::surface_area`]
//! sums but its own quad's two.
//!
//! # The error, by the voxel
//!
//! One-sided, as ARCHITECTURE.md §5.1 and ADR-0057 state it: hidden facets are not read
//! seen, and some of the area that is seen is read hidden, within the bound they give.

use crate::grid::qef::{self, Facet};
use crate::grid::sight::{self, Tree};
use crate::grid::vector::{finite, length};
use crate::{EvalError, Sdf};
use stampo_param::Requirement;

/// A solid's facets and its mesh's triangles in a hierarchy, built once for every direction
/// asked (ADR-0057).
pub struct Visibility {
    facets: Vec<Facet>,
    tree: Tree,
}

impl Visibility {
    /// The facets of `sdf`, as [`crate::facets`] gives them, and its mesh's hierarchy.
    ///
    /// # Errors
    ///
    /// [`EvalError::NoHermite`] if `sdf` holds no Hermite data; [`EvalError::MeshTooLarge`]
    /// if the mesh's vertices or triangles overflow `u32` or a cell overflows `i32`; brodo's
    /// errors from reading Hermite data.
    pub fn new(sdf: &Sdf) -> Result<Self, EvalError> {
        let hermite = sdf.hermite.as_ref().ok_or(EvalError::NoHermite)?;
        let (facets, mesh) = qef::facets_and_mesh(hermite, sdf.meta.transform[0][0])?;
        let tree = Tree::new(&mesh)?;
        Ok(Self { facets, tree })
    }

    /// The facets, in [`crate::facets`]'s order.
    #[must_use]
    pub fn facets(&self) -> &[Facet] {
        &self.facets
    }

    /// Whether each facet is seen from `direction`, in the facets' order: its normal has
    /// n·d > 0 and the ray from its point along `direction` meets no other part of the
    /// surface. Serial.
    ///
    /// # Errors
    ///
    /// [`EvalError::InvalidSetting`] if `direction` is not finite or has no length.
    pub fn seen(&self, direction: [f64; 3]) -> Result<Vec<bool>, EvalError> {
        let invalid = |requirement| EvalError::InvalidSetting { setting: "direction", requirement };
        if !finite(direction) {
            return Err(invalid(Requirement::Finite));
        }
        if length(direction) <= 0.0 {
            return Err(invalid(Requirement::Positive));
        }
        Ok(sight::seen(&self.facets, &self.tree, direction))
    }
}
