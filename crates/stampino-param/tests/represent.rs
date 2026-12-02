//! How a graph's root is represented (ARCHITECTURE.md §4.3, ADR-0013): with a B-rep unless
//! it reaches an SDF-only node, a TPMS, however deep, and only what it reaches counts; none
//! for a root that makes no solid.

use stampino_param::Unit;
use std::error::Error;

use stampino_param::{
    Blend, BlendOperation, Chamfer, CircularPattern, Curve, Cylinder, Graph, GraphError, Kind,
    Node, NodeId, Parameter, Representation, Requirement, Shell, Tpms, TpmsKind, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

/// The SDF-only node `root` reaches, if any.
fn sdf_only(graph: &Graph, root: NodeId) -> Result<Option<NodeId>, BoxError> {
    Ok(match graph.representation(root)? {
        Representation::Brep(shape) => {
            assert_eq!(shape.root(), root, "the B-rep's root");
            None
        }
        Representation::SdfOnly(shape) => {
            assert_eq!(shape.root(), root, "the SDF-only root");
            Some(shape.node())
        }
    })
}

fn cylinder(graph: &mut Graph) -> Result<NodeId, BoxError> {
    Ok(graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?)
}

fn tpms(graph: &mut Graph, body: NodeId) -> Result<NodeId, BoxError> {
    Ok(graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, body, 10.0, 1.0)))?)
}

#[test]
fn a_cylinder_has_a_b_rep() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = cylinder(&mut graph)?;
    assert_eq!(sdf_only(&graph, root)?, None, "a cylinder is SDF-only");
    Ok(())
}

#[test]
fn a_tpms_is_sdf_only() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let body = cylinder(&mut graph)?;
    let root = tpms(&mut graph, body)?;
    assert_eq!(sdf_only(&graph, root)?, Some(root), "a TPMS has a B-rep");
    Ok(())
}

#[test]
fn a_tpms_deep_below_makes_the_root_sdf_only() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let body = cylinder(&mut graph)?;
    let sheet = tpms(&mut graph, body)?;
    let other = cylinder(&mut graph)?;
    let union = graph.add(Node::Union(Union::new(vec![other, sheet])))?;
    let root = graph.add(Node::CircularPattern(CircularPattern::new(union, 3)))?;
    assert_eq!(sdf_only(&graph, root)?, Some(sheet), "a pattern of a TPMS has a B-rep");
    Ok(())
}

#[test]
fn a_tpms_the_root_does_not_reach_does_not_count() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let body = cylinder(&mut graph)?;
    tpms(&mut graph, body)?;
    let root = cylinder(&mut graph)?;
    assert_eq!(sdf_only(&graph, root)?, None, "a cylinder beside a TPMS is SDF-only");
    Ok(())
}

/// A blend has no B-rep (ADR-0035): the root reaching one, deep below, is SDF-only by it.
#[test]
fn a_blend_makes_the_root_sdf_only() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let (a, b) = (cylinder(&mut graph)?, cylinder(&mut graph)?);
    let blend = Blend::new(BlendOperation::Intersection, a, b, 1.0);
    let blend = graph.add(Node::Blend(blend))?;
    let other = cylinder(&mut graph)?;
    let root = graph.add(Node::Union(Union::new(vec![other, blend])))?;
    assert_eq!(sdf_only(&graph, root)?, Some(blend), "a union of a blend has a B-rep");
    Ok(())
}

/// A blend's radius is finite and positive, as its value comes to.
#[test]
fn a_blend_s_radius_is_finite_and_positive() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let (a, b) = (cylinder(&mut graph)?, cylinder(&mut graph)?);
    for (radius, wanted) in [
        (0.0, Requirement::Positive),
        (-1.0, Requirement::Positive),
        (f64::NAN, Requirement::Finite),
        (f64::INFINITY, Requirement::Finite),
    ] {
        let added = graph.add(Node::Blend(Blend::new(BlendOperation::Union, a, b, radius)));
        assert!(
            matches!(added, Err(GraphError::InvalidParameter { parameter: "radius", requirement, .. }) if requirement == wanted),
            "radius {radius}: {added:?}"
        );
    }
    graph.add(Node::Blend(Blend::new(BlendOperation::Union, a, b, 1e-9)))?;
    Ok(())
}

/// A chamfer has no B-rep (ADR-0054): the root reaching one is SDF-only by it.
#[test]
fn a_chamfer_makes_the_root_sdf_only() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let (a, b) = (cylinder(&mut graph)?, cylinder(&mut graph)?);
    let chamfer = graph.add(Node::Chamfer(Chamfer::new(BlendOperation::Difference, a, b, 1.0)))?;
    let other = cylinder(&mut graph)?;
    let root = graph.add(Node::Union(Union::new(vec![other, chamfer])))?;
    assert_eq!(sdf_only(&graph, root)?, Some(chamfer), "a union of a chamfer has a B-rep");
    Ok(())
}

/// A chamfer's distances are each finite and positive, as their values come to.
#[test]
fn a_chamfer_s_distances_are_finite_and_positive() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let (a, b) = (cylinder(&mut graph)?, cylinder(&mut graph)?);
    for (bad, wanted) in [
        (0.0, Requirement::Positive),
        (-1.0, Requirement::Positive),
        (f64::NAN, Requirement::Finite),
        (f64::INFINITY, Requirement::Finite),
    ] {
        for (distances, name) in [([bad, 1.0], "c1"), ([1.0, bad], "c2")] {
            let chamfer = Chamfer::asymmetric(BlendOperation::Union, [a, b], distances);
            let added = graph.add(Node::Chamfer(chamfer));
            assert!(
                matches!(added, Err(GraphError::InvalidParameter { parameter, requirement, .. }) if parameter == name && requirement == wanted),
                "{name} {bad}: {added:?}"
            );
        }
    }
    graph.add(Node::Chamfer(Chamfer::asymmetric(BlendOperation::Union, [a, b], [1e-9, 2.0])))?;
    Ok(())
}

/// A shell has no B-rep (ADR-0036).
#[test]
fn a_shell_is_sdf_only() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let body = cylinder(&mut graph)?;
    let root = graph.add(Node::Shell(Shell::new(body, 1.0)))?;
    assert_eq!(sdf_only(&graph, root)?, Some(root), "a shell has a B-rep");
    Ok(())
}

/// A TPMS's period and thickness are each finite and positive, as their values come to.
#[test]
fn a_tpms_s_period_and_thickness_are_finite_and_positive() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let body = cylinder(&mut graph)?;
    for (bad, wanted) in [
        (0.0, Requirement::Positive),
        (-1.0, Requirement::Positive),
        (f64::NAN, Requirement::Finite),
        (f64::INFINITY, Requirement::Finite),
    ] {
        for (parameter, period, thickness) in [("period", bad, 1.0), ("thickness", 10.0, bad)] {
            let added = graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, body, period, thickness)));
            assert!(
                matches!(added, Err(GraphError::InvalidParameter { parameter: p, requirement, .. }) if p == parameter && requirement == wanted),
                "{parameter} {bad}: {added:?}"
            );
        }
    }
    graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, body, 1e-9, 1e-9)))?;
    Ok(())
}

/// A shell's thickness is finite and positive, as its value comes to.
#[test]
fn a_shell_s_thickness_is_finite_and_positive() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let body = cylinder(&mut graph)?;
    for (thickness, wanted) in [
        (0.0, Requirement::Positive),
        (-1.0, Requirement::Positive),
        (f64::NAN, Requirement::Finite),
        (f64::INFINITY, Requirement::Finite),
    ] {
        let added = graph.add(Node::Shell(Shell::new(body, thickness)));
        assert!(
            matches!(added, Err(GraphError::InvalidParameter { parameter: "thickness", requirement, .. }) if requirement == wanted),
            "thickness {thickness}: {added:?}"
        );
    }
    graph.add(Node::Shell(Shell::new(body, 1e-9)))?;
    Ok(())
}

#[test]
fn a_root_that_makes_no_solid_has_no_representation() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let curve = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 3.0)))?;
    let parameter = graph.add(Node::Parameter(Parameter::new("r", 2.0)))?;
    for (root, found) in [(curve, Kind::Curve), (parameter, Kind::Scalar)] {
        let refused = graph.representation(root).err();
        assert_eq!(refused, Some(GraphError::NotASolid { node: root, found }), "{found:?}");
    }
    Ok(())
}
