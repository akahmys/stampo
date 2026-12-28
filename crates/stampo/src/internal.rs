//! What `stampo-brep` and the tests take of this crate and a user does not: hidden from its
//! documentation, and changed or removed with no line in CHANGELOG.md (ADR-0062).

pub use crate::curve::{Search, orientation, signed_distance};
pub use crate::instance::{Place, Placements};
pub use crate::named::FaceNames;
pub use crate::transform::{Affine, Placement, copy_angle, sin_cos};

/// The profiles' distances.
pub mod sdf {
    pub use crate::sdf::{polygon, turn};
}

/// A sweep's and a loft's stations and sections.
pub mod sweep {
    pub use crate::sweep::{Blended, Station, Swept};
}

/// Arithmetic on points in space.
pub mod vector {
    pub use crate::grid::vector::{SQRT_3, along, blend, cross, dot, finite, length, sub, unit};
}
