//! What the tests share.

use stampo_brep::{Brep, BrepError};
use stampo_param::{Graph, NodeId, Representation};

/// The B-rep of `root`, checked to have one (ADR-0013), in the graph's unit; an SDF-only
/// root is refused as [`BrepError::Unsupported`], naming the node that has none.
pub fn brep(graph: &Graph, root: NodeId) -> Result<Brep, BrepError> {
    match graph.representation(root)? {
        Representation::Brep(shape) => stampo_brep::brep(&shape),
        Representation::SdfOnly(shape) => Err(BrepError::Unsupported { node: shape.node() }),
    }
}
