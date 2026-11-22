//! Templates (ARCHITECTURE.md §4.2, ADR-0012): a device part is the user's code, which builds
//! a subgraph of generic nodes from parameters; stampino provides the composite node that makes
//! the subgraph one node from outside, and the expansion that passes parameters in.

use crate::error::GraphError;
use crate::graph::{Graph, NodeId};
use crate::node::Node;
use crate::scalar::{Parameter, check_name};
use crate::unit::Unit;

/// A template: a name, the parameters it declares with their defaults, and the procedure
/// that builds its subgraph.
pub trait Template {
    /// The template's name, a scalar's kind of name.
    fn name(&self) -> &str;

    /// The parameters it takes, each a name and its default, in the order `build` takes
    /// their nodes.
    fn parameters(&self) -> Vec<(String, f64)>;

    /// The unit of length its numbers, its parameters' defaults among them, are in
    /// (ADR-0019, amended 2026-11-22).
    fn unit(&self) -> Unit;

    /// Builds the subgraph in `graph` from the parameter nodes `parameters`, in the order
    /// [`Template::parameters`] declares them, and returns its root, a solid.
    ///
    /// # Errors
    ///
    /// Any error of [`Graph::add`].
    fn build(&self, graph: &mut Graph, parameters: &[NodeId]) -> Result<NodeId, GraphError>;
}

/// Expands `template` into `graph`: its parameters as parameter nodes, each its default or
/// the value `overrides` gives it, the last given winning; then its subgraph; then the
/// composite node of both, whose id is returned.
///
/// # Errors
///
/// [`GraphError::UnitMismatch`] if the template's unit is not the graph's;
/// [`GraphError::UnknownParameter`] for an override the template does not declare; any
/// error of [`Template::build`] or [`Graph::add`].
pub fn instantiate(
    graph: &mut Graph,
    template: &dyn Template,
    overrides: &[(&str, f64)],
) -> Result<NodeId, GraphError> {
    if template.unit() != graph.unit() {
        return Err(GraphError::UnitMismatch {
            template: template.name().to_owned(),
            unit: template.unit(),
            graph: graph.unit(),
        });
    }
    let declared = template.parameters();
    if let Some((name, _)) = overrides.iter().find(|(n, _)| !declared.iter().any(|(d, _)| d == n)) {
        return Err(GraphError::UnknownParameter {
            template: template.name().to_owned(),
            name: (*name).to_owned(),
        });
    }
    let mut operands = Vec::new();
    for (name, default) in &declared {
        let value = overrides.iter().rev().find(|(n, _)| n == name).map_or(*default, |(_, v)| *v);
        operands.push(graph.add(Node::Parameter(Parameter::new(name, value)))?);
    }
    let root = template.build(graph, &operands)?;
    operands.push(root);
    graph.add(Node::Composite(Composite::new(template.name(), operands)))
}

/// A template's subgraph as one node: the template's name, its parameter nodes, and the
/// subgraph's root, a solid, last. It evaluates as its root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Composite {
    template: String,
    operands: Vec<NodeId>,
}

impl Composite {
    /// The composite of the template `template`, its parameter nodes then its root in
    /// `operands`, not yet checked.
    #[must_use]
    pub fn new(template: &str, operands: Vec<NodeId>) -> Self {
        Self { template: template.to_owned(), operands }
    }

    /// The template's name.
    #[must_use]
    pub fn template(&self) -> &str {
        &self.template
    }

    /// Its parameter nodes, in the template's order.
    #[must_use]
    pub fn parameters(&self) -> &[NodeId] {
        self.operands.split_last().map_or(&[], |(_, parameters)| parameters)
    }

    /// Its subgraph's root.
    #[must_use]
    pub fn root(&self) -> Option<NodeId> {
        self.operands.last().copied()
    }

    /// Its operands: its parameters, then its root.
    pub(crate) const fn operands(&self) -> &Vec<NodeId> {
        &self.operands
    }

    pub(crate) fn check(&self, node: NodeId) -> Result<(), GraphError> {
        check_name(node, &self.template)?;
        if self.operands.is_empty() {
            return Err(GraphError::TooFewOperands { node, count: 0, minimum: 1 });
        }
        Ok(())
    }
}
