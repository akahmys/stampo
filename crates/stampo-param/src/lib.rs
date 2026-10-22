//! Shape graphs: the declarative description of a shape that `stampo` evaluates
//! (ARCHITECTURE.md §4).

pub mod canonical;
pub mod error;
pub mod graph;
pub mod node;

pub use canonical::{FORMAT, canonical, graph_hash, read};
pub use error::{GraphError, Requirement};
pub use graph::{Graph, NodeId};
pub use node::{
    CircularPattern, Cylinder, Extrusion, MIN_PROFILE_VERTICES, Node, Revolution, Union,
};
