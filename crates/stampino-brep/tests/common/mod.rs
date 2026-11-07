//! What the tests share.

use stampino::Unit;
use stampino_brep::{Brep, BrepError};
use stampino_param::{Graph, NodeId, Representation};

/// The B-rep of `root`, checked to have one (ADR-0013); an SDF-only root is refused as
/// [`BrepError::Unsupported`], naming the node that has none.
pub fn brep(graph: &Graph, root: NodeId, unit: Unit) -> Result<Brep, BrepError> {
    match graph.representation(root)? {
        Representation::Brep(shape) => stampino_brep::brep(&shape, unit),
        Representation::SdfOnly(shape) => Err(BrepError::Unsupported { node: shape.node() }),
    }
}
