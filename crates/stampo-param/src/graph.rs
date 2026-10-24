//! A shape graph and the ids of its nodes (ARCHITECTURE.md §4.1).

use crate::error::GraphError;
use crate::node::Node;

/// The id of a node: its place in its graph, in the order nodes were added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(u32);

impl NodeId {
    /// The id of the node added `index`-th, counting from zero.
    pub(crate) const fn from_index(index: u32) -> Self {
        Self(index)
    }
}

impl core::fmt::Display for NodeId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// A shape graph. Nodes are appended only, and each refers only to nodes added before it,
/// so the graph is acyclic and the order of its ids is a topological order (ADR-0012).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Graph {
    nodes: Vec<Node>,
}

impl Graph {
    /// An empty graph.
    #[must_use]
    pub const fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    /// Checks `node` and appends it, returning its id.
    ///
    /// # Errors
    ///
    /// The node's own error if a parameter is invalid, naming the id it would have had;
    /// [`GraphError::Full`] if no id is left.
    pub fn add(&mut self, node: Node) -> Result<NodeId, GraphError> {
        let id = NodeId(u32::try_from(self.nodes.len()).map_err(|_| GraphError::Full)?);
        node.check(id)?;
        for (place, operand) in node.operands().iter().enumerate() {
            let expected = node.operand_kind(place);
            let found = self.get(*operand).map(Node::kind).unwrap_or(expected);
            if found != expected {
                return Err(GraphError::WrongKind { node: id, operand: *operand, expected, found });
            }
        }
        node.check_operands(id, |operand| self.get(operand).ok())?;
        self.nodes.push(node);
        Ok(id)
    }

    /// The node with `id`.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownNode`] if the graph holds no node with `id`.
    pub fn get(&self, id: NodeId) -> Result<&Node, GraphError> {
        usize::try_from(id.0)
            .ok()
            .and_then(|place| self.nodes.get(place))
            .ok_or(GraphError::UnknownNode(id))
    }

    /// The number of nodes.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the graph holds no node.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::{Graph, GraphError, NodeId};
    use crate::error::Requirement;
    use crate::node::{CircularPattern, Cylinder, Extrusion, Node, Revolution, Union};

    fn cylinder(radius: f64, z_min: f64, z_max: f64) -> Node {
        Node::Cylinder(Cylinder::new(radius, z_min, z_max))
    }

    #[test]
    fn a_valid_cylinder_is_added_and_read_back_bit_for_bit() -> Result<(), GraphError> {
        let mut graph = Graph::new();
        let id = graph.add(cylinder(0.3, -1.25, 2.5))?;
        assert_eq!(id, NodeId(0));
        let Node::Cylinder(read) = graph.get(id)? else {
            panic!("node {id} was added as a cylinder");
        };
        let bits = [read.radius(), read.z_min(), read.z_max()].map(f64::to_bits);
        assert_eq!(bits, [0.3, -1.25, 2.5].map(f64::to_bits));
        Ok(())
    }

    #[test]
    fn a_radius_not_positive_or_not_finite_names_the_node_and_the_radius() {
        let cases = [
            (0.0, Requirement::Positive),
            (-1.0, Requirement::Positive),
            (f64::NAN, Requirement::Finite),
            (f64::INFINITY, Requirement::Finite),
        ];
        for (radius, requirement) in cases {
            let mut graph = Graph::new();
            assert_eq!(
                graph.add(cylinder(radius, 0.0, 1.0)),
                Err(GraphError::InvalidParameter {
                    node: NodeId(0),
                    parameter: "radius",
                    requirement,
                }),
                "radius {radius}",
            );
            assert!(graph.is_empty(), "radius {radius}: a refused node is not added");
        }
    }

    #[test]
    fn an_empty_z_range_names_both_bounds() {
        for (z_min, z_max) in [(1.0, 1.0), (2.0, 1.0)] {
            assert_eq!(
                Graph::new().add(cylinder(1.0, z_min, z_max)),
                Err(GraphError::EmptyRange { node: NodeId(0), lower: "z_min", upper: "z_max" }),
                "z from {z_min} to {z_max}",
            );
        }
    }

    #[test]
    fn an_error_names_the_id_the_node_would_have_had() -> Result<(), GraphError> {
        let mut graph = Graph::new();
        graph.add(cylinder(1.0, 0.0, 1.0))?;
        assert_eq!(
            graph.add(cylinder(1.0, 0.0, f64::NEG_INFINITY)),
            Err(GraphError::InvalidParameter {
                node: NodeId(1),
                parameter: "z_max",
                requirement: Requirement::Finite,
            }),
        );
        assert_eq!(graph.get(NodeId(1)), Err(GraphError::UnknownNode(NodeId(1))));
        Ok(())
    }

    #[test]
    fn a_union_takes_two_operands_or_more() -> Result<(), GraphError> {
        let mut graph = Graph::new();
        let a = graph.add(cylinder(1.0, 0.0, 1.0))?;
        assert_eq!(
            graph.add(Node::Union(Union::new(vec![a]))),
            Err(GraphError::TooFewOperands { node: NodeId(1), count: 1, minimum: 2 }),
        );
        assert_eq!(graph.add(Node::Union(Union::new(vec![a, a])))?, NodeId(1));
        Ok(())
    }

    #[test]
    fn a_union_names_an_operand_not_added_before_it() -> Result<(), GraphError> {
        let mut graph = Graph::new();
        let a = graph.add(cylinder(1.0, 0.0, 1.0))?;
        for operand in [NodeId(1), NodeId(7)] {
            assert_eq!(
                graph.add(Node::Union(Union::new(vec![a, operand]))),
                Err(GraphError::UnknownOperand { node: NodeId(1), operand }),
                "operand {operand}",
            );
        }
        Ok(())
    }

    fn extrusion(profile: &[[f64; 2]]) -> Node {
        Node::Extrusion(Extrusion::new(profile.to_vec(), 0.0, 1.0))
    }

    #[test]
    fn a_profile_takes_three_finite_vertices_and_no_edge_of_length_zero() {
        let [a, b, c] = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
        let node = NodeId(0);
        let not_finite = GraphError::InvalidParameter {
            node,
            parameter: "profile",
            requirement: Requirement::Finite,
        };
        let cases = [
            (vec![a, b], GraphError::TooFewVertices { node, count: 2, minimum: 3 }),
            (vec![a, b, [f64::NAN, 1.0]], not_finite),
            (vec![a, b, b, c], GraphError::ZeroLengthEdge { node, edge: 1 }),
            (vec![a, b, c, a], GraphError::ZeroLengthEdge { node, edge: 3 }),
        ];
        for (profile, error) in cases {
            assert_eq!(Graph::new().add(extrusion(&profile)), Err(error), "{profile:?}");
        }
        assert_eq!(Graph::new().add(extrusion(&[a, b, c])), Ok(node));
    }

    #[test]
    fn an_extrusion_names_an_empty_z_range() {
        let profile = vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
        assert_eq!(
            Graph::new().add(Node::Extrusion(Extrusion::new(profile, 2.0, 2.0))),
            Err(GraphError::EmptyRange { node: NodeId(0), lower: "z_min", upper: "z_max" }),
        );
    }

    #[test]
    fn a_pattern_takes_one_copy_or_more_of_a_node_added_before_it() -> Result<(), GraphError> {
        let mut graph = Graph::new();
        let a = graph.add(cylinder(1.0, 0.0, 1.0))?;
        assert_eq!(
            graph.add(Node::CircularPattern(CircularPattern::new(a, 0))),
            Err(GraphError::InvalidParameter {
                node: NodeId(1),
                parameter: "count",
                requirement: Requirement::Positive,
            }),
        );
        assert_eq!(
            graph.add(Node::CircularPattern(CircularPattern::new(NodeId(1), 3))),
            Err(GraphError::UnknownOperand { node: NodeId(1), operand: NodeId(1) }),
        );
        let pattern = graph.add(Node::CircularPattern(CircularPattern::new(a, 1)))?;
        assert_eq!(graph.get(pattern)?.operands(), &[a]);
        Ok(())
    }

    #[test]
    fn a_revolution_checks_its_profile_and_refuses_a_negative_radius() {
        let node = NodeId(0);
        let invalid =
            |requirement| GraphError::InvalidParameter { node, parameter: "profile", requirement };
        let cases = [
            (
                vec![[0.0, 0.0], [1.0, 0.0]],
                GraphError::TooFewVertices { node, count: 2, minimum: 3 },
            ),
            (vec![[0.0, 0.0], [1.0, 0.0], [1.0, f64::NAN]], invalid(Requirement::Finite)),
            (
                vec![[0.0, 0.0], [1.0, 0.0], [1.0, 0.0]],
                GraphError::ZeroLengthEdge { node, edge: 1 },
            ),
            (vec![[0.0, 0.0], [1.0, 0.0], [-0.5, 1.0]], invalid(Requirement::NonNegative)),
        ];
        for (profile, error) in cases {
            let refused = Graph::new().add(Node::Revolution(Revolution::new(profile.clone())));
            assert_eq!(refused, Err(error), "{profile:?}");
        }
        let on_the_axis = vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
        assert_eq!(Graph::new().add(Node::Revolution(Revolution::new(on_the_axis))), Ok(node));
    }
}
