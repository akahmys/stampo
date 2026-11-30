//! Nested blends with non-exact-distance operands count against `Shell::MOST_NESTED` (16,
//! ADR-0035, ADR-0024): sixteen nested blends succeed and a seventeenth is refused by
//! `GraphError::NestedShells`.

use std::error::Error;

use stampino::{Settings, Unit, evaluate};
use stampino_param::{Blend, BlendOperation, Cylinder, Graph, GraphError, Node, Shell};

type BoxError = Box<dyn Error + Send + Sync>;

#[test]
fn sixteen_nested_blends_succeed_and_a_seventeenth_is_refused() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let small = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    // First blend has two exact-distance operands (count 0); the next 16 add 1 each.
    let mut last = graph.add(Node::Blend(Blend::new(BlendOperation::Union, small, small, 0.5)))?;
    for _ in 0..Shell::MOST_NESTED {
        last = graph.add(Node::Blend(Blend::new(BlendOperation::Union, last, small, 0.5)))?;
    }
    let err = graph
        .add(Node::Blend(Blend::new(BlendOperation::Union, last, small, 0.5)))
        .expect_err("17th nested QEF blend must be refused");
    assert!(
        matches!(
            err,
            GraphError::NestedShells { count, most, .. }
                if count == Shell::MOST_NESTED + 1 && most == Shell::MOST_NESTED
        ),
        "unexpected error: {err:?}"
    );
    let grid = evaluate(&graph, last, &Settings::new(0.25, 3)?)?.grid;
    let inside = grid.value_at([0, 0, 1])?.to_bits();
    assert_eq!(inside, (-0.75_f32).to_bits(), "inside the cylinder");
    Ok(())
}
