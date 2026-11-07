//! How a graph's root is represented (ARCHITECTURE.md §4.3, ADR-0013): with a B-rep unless
//! it reaches an SDF-only node, a TPMS, however deep, and only what it reaches counts.

use std::error::Error;

use stampino_param::{
    CircularPattern, Cylinder, Graph, Node, NodeId, Representation, Tpms, TpmsKind, Union,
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
    let mut graph = Graph::new();
    let root = cylinder(&mut graph)?;
    assert_eq!(sdf_only(&graph, root)?, None, "a cylinder is SDF-only");
    Ok(())
}

#[test]
fn a_tpms_is_sdf_only() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let body = cylinder(&mut graph)?;
    let root = tpms(&mut graph, body)?;
    assert_eq!(sdf_only(&graph, root)?, Some(root), "a TPMS has a B-rep");
    Ok(())
}

#[test]
fn a_tpms_deep_below_makes_the_root_sdf_only() -> Result<(), BoxError> {
    let mut graph = Graph::new();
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
    let mut graph = Graph::new();
    let body = cylinder(&mut graph)?;
    tpms(&mut graph, body)?;
    let root = cylinder(&mut graph)?;
    assert_eq!(sdf_only(&graph, root)?, None, "a cylinder beside a TPMS is SDF-only");
    Ok(())
}
