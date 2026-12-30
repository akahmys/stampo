//! A shape graph and the ids of its nodes (ARCHITECTURE.md §4.1).

use std::collections::BTreeSet;

use crate::error::{GraphError, Requirement};
use crate::node::{self, Node, Shell};
use crate::role::{Meshed, Role};
use crate::scalar::Value;
use crate::unit::Unit;

/// The id of a node: its place in its graph, in the order nodes were added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(u32);

impl NodeId {
    /// The id of the node added `index`-th, counting from zero.
    pub(crate) const fn from_index(index: u32) -> Self {
        Self(index)
    }

    /// Its place in its graph's vectors, if one fits a `usize`.
    fn place(self) -> Option<usize> {
        usize::try_from(self.0).ok()
    }
}

/// Each node's tangent by one parameter, and whether the parameter reaches it: its tangent
/// not zero, or an operand reached (ADR-0055). Made by [`Graph::tangents`].
#[derive(Debug, Clone, PartialEq)]
pub struct Tangents {
    tangents: Vec<f64>,
    reached: Vec<bool>,
}

impl Tangents {
    /// ∂`value`/∂ the parameter: a number's zero, a scalar node's its own; zero for a node
    /// not held.
    #[must_use]
    pub fn of(&self, value: Value) -> f64 {
        match value {
            Value::Number(_) => 0.0,
            Value::Scalar(id) => {
                id.place().and_then(|place| self.tangents.get(place).copied()).unwrap_or(0.0)
            }
        }
    }

    /// Whether the parameter reaches `node`; not for a node not held.
    #[must_use]
    pub fn reaches(&self, node: NodeId) -> bool {
        node.place().and_then(|place| self.reached.get(place).copied()).unwrap_or(false)
    }
}

impl core::fmt::Display for NodeId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// A shape graph. Nodes are appended only, and each refers only to nodes added before it,
/// so the graph is acyclic and the order of its ids is a topological order (ADR-0012). A
/// scalar node's value is found when it is added, and never changes. It carries the unit of
/// length its numbers are in (ADR-0019, amended 2026-11-22).
#[derive(Debug, Clone, PartialEq)]
pub struct Graph {
    unit: Unit,
    nodes: Vec<Node>,
    /// Each node's value, a scalar's; none for another kind.
    values: Vec<Option<f64>>,
    /// Each node's shells along its deepest path, itself counted.
    shells: Vec<u32>,
    /// Whether each node is an exact distance ([`Graph::is_exact_distance`]).
    exact: Vec<bool>,
    /// The curves a profile refers to, each found not to cross itself: looked for once,
    /// however many profiles refer to it.
    profiles: BTreeSet<NodeId>,
}

impl Graph {
    /// An empty graph whose numbers are in `unit`.
    #[must_use]
    pub const fn new(unit: Unit) -> Self {
        Self {
            unit,
            nodes: Vec::new(),
            values: Vec::new(),
            shells: Vec::new(),
            exact: Vec::new(),
            profiles: BTreeSet::new(),
        }
    }

    /// Each node's tangent by the parameter `by`, and whether `by` reaches it (ADR-0055):
    /// a scalar's ∂/∂`by`, `by`'s one, another parameter's zero, a formula's by forward
    /// differentiation of its expression; the nodes walked in the order of their ids, a
    /// topological order, so that each operand's is found first.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownNode`] if the graph holds no node `by`;
    /// [`GraphError::NotAParameter`], naming `by` as both, if it is no parameter; a formula's
    /// expression's.
    pub fn tangents(&self, by: NodeId) -> Result<Tangents, GraphError> {
        if !matches!(self.get(by)?, Node::Parameter(_)) {
            return Err(GraphError::NotAParameter { node: by, operand: by });
        }
        let mut out = Tangents { tangents: Vec::new(), reached: Vec::new() };
        for (place, node) in self.nodes.iter().enumerate() {
            let at = NodeId(u32::try_from(place).map_err(|_| GraphError::Full)?);
            let tangent = if let Node::Formula(formula) = node {
                let mut operands = Vec::new();
                for operand in formula.operands() {
                    let name = self
                        .get(*operand)?
                        .scalar_name()
                        .ok_or(GraphError::UnknownOperand { node: at, operand: *operand })?;
                    let value = Value::Scalar(*operand);
                    operands.push((name, (self.number(value)?, out.of(value))));
                }
                let value = |name: &str| operands.iter().find(|(n, _)| *n == name).map(|(_, v)| *v);
                let (_, d) = formula
                    .expression()
                    .tangent(value)
                    .map_err(|error| GraphError::Expression { node: at, error })?;
                d
            } else if at == by {
                1.0
            } else {
                0.0
            };
            let reached = tangent != 0.0 || node.operands().into_iter().any(|o| out.reaches(o));
            out.tangents.push(tangent);
            out.reached.push(reached);
        }
        Ok(out)
    }

    /// The unit of length its numbers are in.
    #[must_use]
    pub const fn unit(&self) -> Unit {
        self.unit
    }

    /// What `value` comes to: the number, or the scalar node's value.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownNode`] if it refers to a node the graph does not hold, or one
    /// that is no scalar.
    pub fn number(&self, value: Value) -> Result<f64, GraphError> {
        match value {
            Value::Number(n) => Ok(n),
            Value::Scalar(id) => id
                .place()
                .and_then(|place| self.values.get(place).copied().flatten())
                .ok_or(GraphError::UnknownNode(id)),
        }
    }

    /// How many copies `count` comes to, for the node `node`.
    ///
    /// # Errors
    ///
    /// Those of [`Graph::number`], and [`GraphError::InvalidParameter`] if it is not a
    /// whole number, one or more, within `u32`.
    pub fn copies(&self, node: NodeId, count: Value) -> Result<u32, GraphError> {
        node::copies(node, self.number(count)?)
    }

    /// Checks `node` and appends it, returning its id.
    ///
    /// # Errors
    ///
    /// The node's own error if a parameter is invalid, naming the id it would have had;
    /// [`GraphError::NestedShells`] if a path from it would hold more shells than
    /// [`Shell::MOST_NESTED`](crate::Shell::MOST_NESTED); [`GraphError::Full`] if no id is
    /// left.
    pub fn add(&mut self, node: Node) -> Result<NodeId, GraphError> {
        let id = NodeId(u32::try_from(self.nodes.len()).map_err(|_| GraphError::Full)?);
        let number = |value: Value| {
            self.number(value).map_err(|_| match value {
                Value::Scalar(operand) => GraphError::UnknownOperand { node: id, operand },
                Value::Number(_) => GraphError::UnknownNode(id),
            })
        };
        for (operand, expected) in node.typed_operands() {
            let found = self.get(operand).map(Node::kind).unwrap_or(expected);
            if found != expected {
                return Err(GraphError::WrongKind { node: id, operand, expected, found });
            }
        }
        node.check(id, &number)?;
        node.check_operands(id, |operand| self.get(operand).ok())?;
        let profiles = self.profiles(id, &node)?;
        let shells = self.shells(&node);
        if shells > Shell::MOST_NESTED {
            return Err(GraphError::NestedShells {
                node: id,
                count: shells,
                most: Shell::MOST_NESTED,
            });
        }
        let value = if let Node::Parameter(parameter) = &node {
            Some(parameter.value())
        } else if let Node::Formula(formula) = &node {
            let mut operands = Vec::new();
            for operand in formula.operands() {
                let name = self.get(*operand)?.scalar_name();
                let name =
                    name.ok_or(GraphError::UnknownOperand { node: id, operand: *operand })?;
                operands.push((name, number(Value::Scalar(*operand))?));
            }
            Some(formula.evaluate(id, &operands)?)
        } else {
            None
        };
        self.exact.push(self.exact(&node));
        self.nodes.push(node);
        self.values.push(value);
        self.shells.push(shells);
        self.profiles.extend(profiles);
        Ok(id)
    }

    /// The curves `node`'s profiles refer to that no profile before does, each checked not to
    /// cross itself (ADR-0012, amended 2026-12-27).
    fn profiles(&self, id: NodeId, node: &Node) -> Result<Vec<NodeId>, GraphError> {
        let mut found = Vec::new();
        for operand in node.profiles().into_iter().filter(|c| !self.profiles.contains(c)) {
            if let Node::Curve(curve) = self.get(operand)?
                && !found.contains(&operand)
            {
                let refused = |requirement| Err(GraphError::invalid(id, "profile", requirement));
                match curve.crosses_itself() {
                    None => return refused(Requirement::Finite),
                    // Its points no better than their parameters, nor is a crossing of them.
                    Some(_) if !curve.is_resolved() => return refused(Requirement::Resolved),
                    Some(true) => return Err(GraphError::CurveCrossing { node: id, operand }),
                    Some(false) => {}
                }
                found.push(operand);
            }
        }
        Ok(found)
    }

    /// The shells along `node`'s deepest path: itself, if a shell, and the most any operand
    /// holds, so that an operand reached twice counts once.
    fn shells(&self, node: &Node) -> u32 {
        let most = node
            .operands()
            .into_iter()
            .filter_map(|operand| self.shells.get(operand.place()?).copied())
            .max();
        let own = match node.role() {
            Role::Meshed(Meshed::Shell(_) | Meshed::Offset(_)) => 1,
            Role::Meshed(Meshed::Opening(_) | Meshed::Closing(_)) => 2,
            Role::Joined(joined)
                if joined.smooth().is_some_and(|(_, operands)| {
                    operands.into_iter().any(|op| !self.is_exact_distance(op))
                }) =>
            {
                1
            }
            Role::Meshed(Meshed::Tpms(_) | Meshed::Lattice(_))
            | Role::Shape(_)
            | Role::Placed(_)
            | Role::Joined(_)
            | Role::Other(_) => 0,
        };
        own + most.unwrap_or(0)
    }

    /// Whether `id`'s subgraph is structurally a single exact-distance primitive (`Cylinder`,
    /// `Extrusion` or `Revolution`, wrapped only in `Transform` or `Composite`) (ADR-0035, Q31).
    ///
    /// Found once, when the node is added, so that a chain of them is not walked for each
    /// node that asks.
    #[must_use]
    pub fn is_exact_distance(&self, id: NodeId) -> bool {
        id.place().and_then(|place| self.exact.get(place).copied()).unwrap_or(false)
    }

    /// [`Graph::is_exact_distance`] of `node`, its operands added before it. Matches every
    /// [`Node`] variant exhaustively so new node kinds cannot be silently misclassified.
    fn exact(&self, node: &Node) -> bool {
        match node {
            Node::Cylinder(_) | Node::Extrusion(_) | Node::Revolution(_) => true,
            Node::Transform(t) => self.is_exact_distance(t.operand()),
            Node::Composite(c) => c.root().is_some_and(|root| self.is_exact_distance(root)),
            Node::Union(_)
            | Node::Difference(_)
            | Node::Intersection(_)
            | Node::CircularPattern(_)
            | Node::LinearPattern(_)
            | Node::Thickening(_)
            | Node::Scroll(_)
            | Node::Sweep(_)
            | Node::Loft(_)
            | Node::Tpms(_)
            | Node::Lattice(_)
            | Node::Blend(_)
            | Node::Chamfer(_)
            | Node::Shell(_)
            | Node::Offset(_)
            | Node::Opening(_)
            | Node::Closing(_)
            | Node::Curve(_)
            | Node::Curve3d(_)
            | Node::Law(_)
            | Node::MeridionalMap(_)
            | Node::OnMap(_)
            | Node::Ruled(_)
            | Node::Parameter(_)
            | Node::Formula(_) => false,
        }
    }

    /// The node with `id`.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownNode`] if the graph holds no node with `id`.
    pub fn get(&self, id: NodeId) -> Result<&Node, GraphError> {
        id.place().and_then(|place| self.nodes.get(place)).ok_or(GraphError::UnknownNode(id))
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
    use crate::Unit;
    use crate::error::Requirement;
    use crate::law::Law;
    use crate::node::{
        Blend, BlendOperation, CircularPattern, Cylinder, Extrusion, Node, Profile, Revolution,
        Scroll, Union,
    };
    use crate::scalar::Value;
    use crate::template::Composite;

    fn cylinder(radius: f64, z_min: f64, z_max: f64) -> Node {
        Node::Cylinder(Cylinder::new(radius, z_min, z_max))
    }

    #[test]
    fn a_valid_cylinder_is_added_and_read_back_bit_for_bit() -> Result<(), GraphError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let id = graph.add(cylinder(0.3, -1.25, 2.5))?;
        assert_eq!(id, NodeId(0));
        let Node::Cylinder(read) = graph.get(id)? else {
            panic!("node {id} was added as a cylinder");
        };
        let numbers = [read.radius(), read.z_min(), read.z_max()].map(|v| graph.number(v));
        let bits = numbers.map(|n| n.map(f64::to_bits));
        let [a, b, c] = bits;
        let bits = [a?, b?, c?];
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
            let mut graph = Graph::new(Unit::Millimetre);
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
                Graph::new(Unit::Millimetre).add(cylinder(1.0, z_min, z_max)),
                Err(GraphError::EmptyRange { node: NodeId(0), lower: "z_min", upper: "z_max" }),
                "z from {z_min} to {z_max}",
            );
        }
    }

    #[test]
    fn an_error_names_the_id_the_node_would_have_had() -> Result<(), GraphError> {
        let mut graph = Graph::new(Unit::Millimetre);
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
        let mut graph = Graph::new(Unit::Millimetre);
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
        let mut graph = Graph::new(Unit::Millimetre);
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
            assert_eq!(
                Graph::new(Unit::Millimetre).add(extrusion(&profile)),
                Err(error),
                "{profile:?}"
            );
        }
        assert_eq!(Graph::new(Unit::Millimetre).add(extrusion(&[a, b, c])), Ok(node));
    }

    /// A profile crossing itself is refused, naming its node, as an extrusion's, a
    /// revolution's and a scroll's: a bow whose edges cross at a point; a slit, two edges
    /// along each other, where the even-odd rule's inside is bounded by neither; and a loop
    /// over itself. A square, the bow's vertices in another order, is added. The error is
    /// compared whole, the node the one the next node added takes.
    #[test]
    fn a_profile_crossing_itself_is_refused() {
        let bow = vec![[1.0, 0.0], [2.0, 1.0], [2.0, 0.0], [1.0, 1.0]];
        let slit = vec![
            [1.0, 0.0],
            [5.0, 0.0],
            [5.0, 4.0],
            [1.0, 4.0],
            [1.0, 2.0],
            [3.0, 2.0],
            [1.0, 2.0],
        ];
        let loop_ = vec![
            [1.0, 0.0],
            [5.0, 0.0],
            [5.0, 4.0],
            [2.0, 4.0],
            [2.0, -1.0],
            [4.0, -1.0],
            [4.0, 2.0],
            [1.0, 2.0],
        ];
        let square = vec![[1.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0]];
        let mut graph = Graph::new(Unit::Millimetre);
        let laws = [1.0, 0.5].map(|v| graph.add(Node::Law(Law::constant(v))).unwrap());
        let shapes = |profile: &Vec<[f64; 2]>| {
            let angles = [Value::Number(0.0), Value::Number(1.0)];
            [
                Node::Extrusion(Extrusion::new(profile.clone(), 0.0, 1.0)),
                Node::Revolution(Revolution::new(profile.clone())),
                Node::Scroll(Scroll::new(
                    Profile::Polygon(profile.clone()),
                    laws,
                    0.0,
                    angles,
                    1.0,
                )),
            ]
        };
        for profile in [&bow, &slit, &loop_] {
            for shape in shapes(profile) {
                let error = graph.add(shape).err();
                let next = graph.add(cylinder(1.0, 0.0, 1.0)).unwrap();
                assert_eq!(error, Some(GraphError::Crossing { node: next }), "{profile:?}");
            }
        }
        for shape in shapes(&square) {
            assert!(graph.add(shape).is_ok(), "the square refused");
        }
    }

    /// The longest profile a graph read takes, 100 000 vertices
    /// (`ReadLimits::DEFAULT`), is checked within a second: a circle of them, two neighbours
    /// swapped so that two of its edges cross, which is refused. Every pair of its edges
    /// tried, 5 × 10⁹ of them, takes longer.
    #[test]
    fn a_long_profile_is_checked_in_time() {
        let count = 100_000_u32;
        let mut circle: Vec<[f64; 2]> = (0..count)
            .map(|k| {
                let t = std::f64::consts::TAU * f64::from(k) / f64::from(count);
                [t.cos(), t.sin()]
            })
            .collect();
        circle.swap(100, 101);
        let mut graph = Graph::new(Unit::Millimetre);
        let started = std::time::Instant::now();
        let error = graph.add(extrusion(&circle)).err();
        let took = started.elapsed();
        assert_eq!(error, Some(GraphError::Crossing { node: NodeId(0) }));
        assert!(took.as_secs_f64() < 1.0, "checked in {took:?}");
    }

    /// A profile of 100 000 vertices whose edges all end at one point, as far apart as two
    /// floats are, is refused within a second: were no two found to meet, every pair of them
    /// would be tried.
    #[test]
    fn a_long_profile_near_the_largest_float_is_checked_in_time() {
        let star: Vec<[f64; 2]> = (0..50_000_u32)
            .flat_map(|k| [[-1.7e308, 0.0], [1.7e308, 1.0 + f64::from(k)]])
            .collect();
        let started = std::time::Instant::now();
        let error = Graph::new(Unit::Millimetre).add(extrusion(&star)).err();
        let took = started.elapsed();
        assert_eq!(error, Some(GraphError::Crossing { node: NodeId(0) }));
        assert!(took.as_secs_f64() < 1.0, "checked in {took:?}");
    }

    /// 20 000 blends of a cylinder under 20 000 composites, one in another, are added in no
    /// more than eight times what as many blends of the cylinder take, each blend not walking
    /// down to it.
    #[test]
    fn blends_over_a_long_chain_are_added_in_time() -> Result<(), GraphError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
        let mut deep = cylinder;
        for _ in 0..20_000 {
            deep = graph.add(Node::Composite(Composite::new("t", vec![deep])))?;
        }
        assert!(graph.is_exact_distance(deep), "the chain's end is not the cylinder's distance");
        let mut blends = |operand| -> Result<f64, GraphError> {
            let started = std::time::Instant::now();
            for _ in 0..20_000 {
                let union = BlendOperation::Union;
                graph.add(Node::Blend(Blend::new(union, operand, operand, 1.0)))?;
            }
            Ok(started.elapsed().as_secs_f64())
        };
        let (near, far) = (blends(cylinder)?, blends(deep)?);
        assert!(far < 8.0 * near, "{near} s over the cylinder, {far} s over the chain");
        Ok(())
    }

    #[test]
    fn an_extrusion_names_an_empty_z_range() {
        let profile = vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
        assert_eq!(
            Graph::new(Unit::Millimetre).add(Node::Extrusion(Extrusion::new(profile, 2.0, 2.0))),
            Err(GraphError::EmptyRange { node: NodeId(0), lower: "z_min", upper: "z_max" }),
        );
    }

    #[test]
    fn a_pattern_takes_one_copy_or_more_of_a_node_added_before_it() -> Result<(), GraphError> {
        let mut graph = Graph::new(Unit::Millimetre);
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
        assert_eq!(graph.get(pattern)?.operands(), [a]);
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
            let refused = Graph::new(Unit::Millimetre)
                .add(Node::Revolution(Revolution::new(profile.clone())));
            assert_eq!(refused, Err(error), "{profile:?}");
        }
        let on_the_axis = vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
        assert_eq!(
            Graph::new(Unit::Millimetre).add(Node::Revolution(Revolution::new(on_the_axis))),
            Ok(node)
        );
    }
}
