//! What `stampo` and `stampo-brep` take of this crate and a user does not: hidden from its
//! documentation, and changed or removed with no line in CHANGELOG.md (ADR-0062).

pub use crate::bernstein::{MOST_DEGREE, bezier, binomials, product};
pub use crate::bspline::{MOST_ROWS, Rows, Side, Spline, blended};
pub use crate::interpolate::{Interpolation, degree};
pub use crate::node::turn_between;
pub use crate::role::{Joined, Meshed, Placed, Role, Shape};
