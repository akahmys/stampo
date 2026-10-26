//! −0 and +0 in a node's parameters give one SDF, as the canonical serialization, which
//! writes both as +0, assumes (ARCHITECTURE.md §4.4).

use std::error::Error;

use brodo::frozen::freeze;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{Cylinder, Extrusion, Graph, Node, NodeId};

type BoxError = Box<dyn Error + Send + Sync>;

fn frozen(graph: &Graph, root: NodeId) -> Result<Vec<u8>, BoxError> {
    let grid =
        evaluate(graph, root, &Settings::new(0.5, Settings::DEFAULT_BAND, Unit::Millimetre)?)?.grid;
    Ok(freeze(grid.topology(), grid.field())?.as_bytes().to_vec())
}

#[test]
fn minus_zero_and_zero_give_the_same_bytes() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let plus = graph.add(Node::Cylinder(Cylinder::new(6.0, 0.0, 9.0)))?;
    let minus = graph.add(Node::Cylinder(Cylinder::new(6.0, -0.0, 9.0)))?;
    assert!(frozen(&graph, plus)? == frozen(&graph, minus)?, "cylinder");

    let square = |zero: f64| vec![[zero, zero], [7.0, zero], [7.0, 5.0], [zero, 5.0]];
    let plus = graph.add(Node::Extrusion(Extrusion::new(square(0.0), 0.0, 9.0)))?;
    let minus = graph.add(Node::Extrusion(Extrusion::new(square(-0.0), -0.0, 9.0)))?;
    assert!(frozen(&graph, plus)? == frozen(&graph, minus)?, "extrusion");
    Ok(())
}
