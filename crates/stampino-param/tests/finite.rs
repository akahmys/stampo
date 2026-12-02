//! Every single number a node holds is refused when added unless finite, by an error naming
//! the node and the parameter, and so is every list of numbers (ARCHITECTURE.md §4.1): one
//! check of finiteness for every node.

use stampino_param::Unit;

use stampino_param::{
    Blend, BlendOperation, Chamfer, CircularPattern, Closing, Curve, Cylinder, Extrusion, Graph,
    GraphError, Law, LinearPattern, Node, NodeId, Offset, Opening, Parameter, Profile, Requirement,
    Scroll, Shell, Tpms, TpmsKind, Transform,
};

/// The node a case adds, given a solid, a constant law and the value tried.
type Build = fn(NodeId, NodeId, f64) -> Node;

fn square() -> Vec<[f64; 2]> {
    vec![[1.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0]]
}

fn scroll(law: NodeId, [centre_z, from, to, lipschitz]: [f64; 4]) -> Node {
    let range = [from.into(), to.into()];
    Node::Scroll(Scroll::new(Profile::Polygon(square()), [law; 2], centre_z, range, lipschitz))
}

fn turned(s: NodeId, axis: [f64; 3], angle: f64) -> Node {
    Node::Transform(Transform::new(s).turned(axis, angle))
}

fn chamfer(s: NodeId, distances: [f64; 2]) -> Node {
    Node::Chamfer(Chamfer::asymmetric(BlendOperation::Union, [s, s], distances))
}

/// Each parameter a single number of a node, by its name, and the node holding the value.
fn cases() -> Vec<(&'static str, Build)> {
    vec![
        ("radius", |_, _, v| Node::Cylinder(Cylinder::new(v, 0.0, 1.0))),
        ("z_min", |_, _, v| Node::Cylinder(Cylinder::new(1.0, v, 3.0))),
        ("z_max", |_, _, v| Node::Cylinder(Cylinder::new(1.0, 0.0, v))),
        ("z_min", |_, _, v| Node::Extrusion(Extrusion::new(square(), v, 3.0))),
        ("z_max", |_, _, v| Node::Extrusion(Extrusion::new(square(), 0.0, v))),
        ("centre_z", |_, l, v| scroll(l, [v, 0.0, 1.0, 1.5])),
        ("from", |_, l, v| scroll(l, [0.0, v, 3.0, 1.5])),
        ("to", |_, l, v| scroll(l, [0.0, 0.0, v, 1.5])),
        ("lipschitz", |_, l, v| scroll(l, [0.0, 0.0, 1.0, v])),
        ("period", |s, _, v| Node::Tpms(Tpms::new(TpmsKind::Gyroid, s, v, 1.0))),
        ("thickness", |s, _, v| Node::Tpms(Tpms::new(TpmsKind::Gyroid, s, 10.0, v))),
        ("thickness", |s, _, v| Node::Shell(Shell::new(s, v))),
        ("distance", |s, _, v| Node::Offset(Offset::new(s, v))),
        ("radius", |s, _, v| Node::Opening(Opening::new(s, v))),
        ("radius", |s, _, v| Node::Closing(Closing::new(s, v))),
        ("radius", |s, _, v| Node::Blend(Blend::new(BlendOperation::Union, s, s, v))),
        ("c1", |s, _, v| chamfer(s, [v, 1.0])),
        ("c2", |s, _, v| chamfer(s, [1.0, v])),
        ("count", |s, _, v| Node::CircularPattern(CircularPattern::of(s, v))),
        ("step", |s, _, v| Node::LinearPattern(LinearPattern::new(s, [1.0, v, 0.0], 2.0))),
        ("count", |s, _, v| Node::LinearPattern(LinearPattern::new(s, [1.0, 0.0, 0.0], v))),
        ("scale", |s, _, v| Node::Transform(Transform::new(s).scaled(v))),
        ("mirror", |s, _, v| Node::Transform(Transform::new(s).mirrored([1.0, 0.0, v]))),
        ("axis", |s, _, v| turned(s, [v, 0.0, 1.0], 0.5)),
        ("angle", |s, _, v| turned(s, [0.0, 0.0, 1.0], v)),
        ("translation", |s, _, v| Node::Transform(Transform::new(s).moved([0.0, 0.0, v]))),
        ("value", |_, _, v| Node::Parameter(Parameter::new("a", v))),
    ]
}

/// A graph of a cylinder and a constant law, and their ids.
fn fresh() -> Result<(Graph, NodeId, NodeId), GraphError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let solid = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    let law = graph.add(Node::Law(Law::constant(1.0)))?;
    Ok((graph, solid, law))
}

/// The node a list's case adds, given the number put in the list.
type Holding = fn(f64) -> Node;

/// A curve of degree one of three control points.
fn curve(knots: [f64; 5], points: [[f64; 2]; 3], weights: [f64; 3]) -> Node {
    Node::Curve(Curve::new(1, knots.into(), points.into(), weights.into()))
}

/// A law of degree one of three values.
fn law(knots: [f64; 5], values: [f64; 3], weights: [f64; 3]) -> Node {
    Node::Law(Law::new(1, knots.into(), values.into(), weights.into()))
}

const KNOTS: [f64; 5] = [0.0, 0.0, 1.0, 2.0, 2.0];
const POINTS: [[f64; 2]; 3] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]];

/// Each list of numbers a node holds, by its name, and the node with `v` in it.
fn lists() -> Vec<(&'static str, Holding)> {
    vec![
        ("profile", |v| {
            Node::Extrusion(Extrusion::new(vec![[1.0, 0.0], [2.0, 0.0], [v, 1.0]], 0.0, 1.0))
        }),
        ("knots", |v| curve([0.0, 0.0, 1.0, v, v], POINTS, [1.0; 3])),
        ("points", |v| curve(KNOTS, [[0.0, 0.0], [1.0, v], [1.0, 1.0]], [1.0; 3])),
        ("weights", |v| curve(KNOTS, POINTS, [1.0, v, 1.0])),
        ("knots", |v| law([0.0, 0.0, 1.0, v, v], [1.0; 3], [1.0; 3])),
        ("values", |v| law(KNOTS, [1.0, v, 1.0], [1.0; 3])),
        ("weights", |v| law(KNOTS, [1.0; 3], [1.0, v, 1.0])),
    ]
}

#[test]
fn every_list_not_finite_names_its_node_and_its_list() -> Result<(), GraphError> {
    for (parameter, build) in lists() {
        let node = Graph::new(Unit::Millimetre).add(build(2.0))?;
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                Graph::new(Unit::Millimetre).add(build(value)),
                Err(GraphError::InvalidParameter {
                    node,
                    parameter,
                    requirement: Requirement::Finite,
                }),
                "{parameter} at {value}",
            );
        }
    }
    Ok(())
}

#[test]
fn every_value_not_finite_names_its_node_and_its_parameter() -> Result<(), GraphError> {
    for (parameter, build) in cases() {
        let (mut graph, solid, law) = fresh()?;
        let node = graph.add(build(solid, law, 2.0))?;
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let (mut graph, solid, law) = fresh()?;
            assert_eq!(
                graph.add(build(solid, law, value)),
                Err(GraphError::InvalidParameter {
                    node,
                    parameter,
                    requirement: Requirement::Finite,
                }),
                "{parameter} at {value}",
            );
        }
    }
    Ok(())
}
