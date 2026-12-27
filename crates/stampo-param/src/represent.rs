//! How a graph's root is represented (ARCHITECTURE.md §4.3, ADR-0013): with a B-rep, or
//! by its SDF only, a type of its own that `stampo-brep` does not accept.
//!
//! Every node says whether it has a B-rep (`Node::has_brep`); the root has one when no
//! node it reaches lacks one. [`Graph::representation`] finds which, and only it makes a
//! [`Brepable`] or an [`SdfOnly`], so that holding one shows the root was checked.

use std::collections::BTreeSet;

use crate::error::GraphError;
use crate::graph::{Graph, NodeId};
use crate::node::Node;
use crate::role::Role;

/// A graph's root that reaches no SDF-only node: it has a B-rep.
#[derive(Debug, Clone, Copy)]
pub struct Brepable<'g> {
    graph: &'g Graph,
    root: NodeId,
}

impl<'g> Brepable<'g> {
    /// The graph.
    #[must_use]
    pub const fn graph(&self) -> &'g Graph {
        self.graph
    }

    /// The root.
    #[must_use]
    pub const fn root(&self) -> NodeId {
        self.root
    }
}

/// A graph's root that reaches an SDF-only node: SDF only, no B-rep, no STEP.
#[derive(Debug, Clone, Copy)]
pub struct SdfOnly<'g> {
    graph: &'g Graph,
    root: NodeId,
    node: NodeId,
}

impl<'g> SdfOnly<'g> {
    /// The graph.
    #[must_use]
    pub const fn graph(&self) -> &'g Graph {
        self.graph
    }

    /// The root.
    #[must_use]
    pub const fn root(&self) -> NodeId {
        self.root
    }

    /// An SDF-only node the root reaches: the first a depth-first walk from it finds,
    /// operands in their order.
    #[must_use]
    pub const fn node(&self) -> NodeId {
        self.node
    }
}

/// How a graph's root is represented.
#[derive(Debug, Clone, Copy)]
pub enum Representation<'g> {
    /// With a B-rep.
    Brep(Brepable<'g>),
    /// By its SDF only.
    SdfOnly(SdfOnly<'g>),
}

impl Graph {
    /// How `root` is represented: by its SDF only if it reaches a node without a B-rep,
    /// found by a walk with a stack over the nodes it reaches, each once.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownNode`] if the graph holds no node `root`, and
    /// [`GraphError::NotASolid`] if it makes no solid.
    pub fn representation(&self, root: NodeId) -> Result<Representation<'_>, GraphError> {
        if let Role::Other(found) = self.get(root)?.role() {
            return Err(GraphError::NotASolid { node: root, found });
        }
        let (mut stack, mut seen) = (vec![root], BTreeSet::new());
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            let node: &Node = self.get(id)?;
            if !node.has_brep(|id| self.get(id).ok()) {
                return Ok(Representation::SdfOnly(SdfOnly { graph: self, root, node: id }));
            }
            stack.extend(node.operands().into_iter().rev());
        }
        Ok(Representation::Brep(Brepable { graph: self, root }))
    }
}
