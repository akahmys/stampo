//! The shells nested along a path through a graph are bounded by `Shell::MOST_NESTED`, as a
//! graph is built and as it is read (ADR-0024, amended 2026-11-18): the most along any one
//! path counts, itself included, an operand reached twice once.

use stampino_param::Unit;
use std::error::Error;

use stampino_param::{
    Cylinder, FORMAT, Graph, GraphError, Node, NodeId, Shell, Union, canonical, read,
};

type BoxError = Box<dyn Error + Send + Sync>;

/// A cylinder hollowed `levels` times, each shell of the one before; the last shell's id.
fn chain(graph: &mut Graph, levels: u32) -> Result<NodeId, BoxError> {
    let mut at = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
    for _ in 0..levels {
        at = graph.add(Node::Shell(Shell::new(at, 1.0)))?;
    }
    Ok(at)
}

/// `at` hollowed `levels` times more, the first refusal returned.
fn hollow(graph: &mut Graph, mut at: NodeId, levels: u32) -> Result<NodeId, GraphError> {
    for _ in 0..levels {
        at = graph.add(Node::Shell(Shell::new(at, 1.0)))?;
    }
    Ok(at)
}

/// The id the next node added to `graph` takes, as it prints.
fn next(graph: &Graph) -> String {
    format!("#{}", graph.len())
}

/// The refusal of the node `graph` would add next, holding `count` shells.
fn refused(error: &GraphError, graph: &Graph, count: u32) {
    let GraphError::NestedShells { node, count: found, most } = error else {
        panic!("not refused as nested shells: {error:?}");
    };
    assert_eq!(node.to_string(), next(graph), "the node refused");
    assert_eq!((*found, *most), (count, Shell::MOST_NESTED), "the shells counted");
}

#[test]
fn sixteen_shells_in_a_row_are_taken_and_a_seventeenth_refused() -> Result<(), BoxError> {
    assert_eq!(Shell::MOST_NESTED, 16, "the bound the owner set (2026-11-18)");
    let mut graph = Graph::new(Unit::Millimetre);
    let Ok(sixteen) = chain(&mut graph, 16) else {
        panic!("16 shells in a row were refused");
    };
    let before = graph.len();
    let Err(error) = hollow(&mut graph, sixteen, 1) else {
        panic!("a seventeenth shell was taken");
    };
    refused(&error, &graph, 17);
    assert_eq!(graph.len(), before, "a refused shell is not added");
    Ok(())
}

#[test]
fn a_path_through_a_union_s_second_operand_counts() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let plain = graph.add(Node::Cylinder(Cylinder::new(2.0, 0.0, 1.0)))?;
    let sixteen = chain(&mut graph, 16)?;
    let both = graph.add(Node::Union(Union::new(vec![plain, sixteen])))?;
    let Err(error) = hollow(&mut graph, both, 1) else {
        panic!("a shell of a union holding 16 shells was taken");
    };
    refused(&error, &graph, 17);
    Ok(())
}

#[test]
fn an_operand_reached_twice_counts_once() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let eight = chain(&mut graph, 8)?;
    let twice = graph.add(Node::Union(Union::new(vec![eight, eight])))?;
    let Ok(sixteen) = hollow(&mut graph, twice, 8) else {
        panic!("16 shells along an operand reached twice were refused");
    };
    let Err(error) = hollow(&mut graph, sixteen, 1) else {
        panic!("a seventeenth shell was taken after an operand reached twice");
    };
    refused(&error, &graph, 17);
    Ok(())
}

/// The canonical bytes of a cylinder and `levels` shells in a row, written by hand so that
/// more than the bound can be read.
fn bytes(levels: u32) -> Vec<u8> {
    let number = |x: f64| format!(r#"{{"Number":"0x{:016x}"}}"#, x.to_bits());
    let mut nodes = vec![format!(
        r#"{{"Cylinder":{{"radius":{},"z_min":{},"z_max":{}}}}}"#,
        number(5.0),
        number(0.0),
        number(10.0)
    )];
    for operand in 0..levels {
        nodes.push(format!(r#"{{"Shell":{{"operand":{operand},"thickness":{}}}}}"#, number(1.0)));
    }
    format!(r#"{{"format":{FORMAT},"unit":"mm","nodes":[{}]}}"#, nodes.join(",")).into_bytes()
}

#[test]
fn reading_takes_sixteen_shells_in_a_row_and_refuses_seventeen() -> Result<(), BoxError> {
    let sixteen = bytes(16);
    let Ok((graph, root)) = read(&sixteen) else {
        panic!("16 shells in a row were not read");
    };
    assert_eq!(canonical(&graph, root)?, sixteen, "16 shells read back as written");
    let mut built = Graph::new(Unit::Millimetre);
    let sixteen_built = chain(&mut built, 16)?;
    assert_eq!(canonical(&built, sixteen_built)?, sixteen, "the bytes are a built chain's");
    let Err(error) = read(&bytes(17)) else {
        panic!("17 shells were read");
    };
    refused(&error, &graph, 17);
    Ok(())
}
