//! Shape graphs: the declarative description of a shape that `stampo` evaluates
//! (ARCHITECTURE.md §4).

pub mod bernstein;
pub mod bspline;
pub mod canonical;
pub mod crossing;
pub mod curve;
pub mod error;
pub mod expr;
pub mod graph;
pub mod interpolate;
pub mod law;
pub mod node;
pub mod primitives;
pub mod represent;
pub mod role;
pub mod scalar;
pub mod template;
pub mod unit;

pub use canonical::{FORMAT, ReadLimits, canonical, graph_hash, read, read_with};
pub use crossing::crosses;
pub use curve::{Curve, Curve3d, MAX_DEGREE};
pub use error::{GraphError, InterpolationError, Limit, Requirement};
pub use expr::{ExprError, ExprErrorKind, Expression};
pub use graph::{Graph, NodeId, Tangents};
pub use interpolate::{Interpolation, MAX_POINTS};
pub use law::Law;
pub use node::{
    Blend, BlendOperation, Chamfer, CircularPattern, Closing, Cylinder, Difference, Extrusion,
    Intersection, Kind, Lattice, LatticeCell, LinearPattern, Loft, MIN_LOFT_SECTIONS,
    MIN_PROFILE_VERTICES, MeridionalMap, Node, Offset, OnMap, Opening, Profile, Revolution, Ruled,
    SEAM_ANGLE, Scroll, Section, Shell, Sweep, Thickening, Tpms, TpmsKind, Transform, Union,
};
pub use represent::{Brepable, Representation, SdfOnly};
pub use role::{Joined, Meshed, Placed, Role, Shape};
pub use scalar::{Formula, MAX_OPERANDS, Parameter, Value};
pub use template::{Composite, Template, instantiate};
pub use unit::Unit;
