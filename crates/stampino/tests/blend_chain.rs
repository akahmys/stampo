//! A chain of blends as long as a graph the reader accepts (`ReadLimits::DEFAULT`'s nodes,
//! `docs/templates/plan.md` item 8, ADR-0035): each joins the last with one small cylinder,
//! so that finding the band, a walk of every instance once, and the joins, one each, grow with the
//! chain alone. In a test binary of its own, its time apart from the others': 7.503 s for
//! the chain of blends and 7.448 s for the same chain of hard unions, in the dev profile
//! (2026-11-09, at a load of 2.48 and 3.99 at the start), so that the blend adds nothing
//! the join did not cost.

use std::error::Error;

use stampino::{Settings, Unit, evaluate};
use stampino_param::{Blend, BlendOperation, Cylinder, Graph, Node, ReadLimits};

type BoxError = Box<dyn Error + Send + Sync>;

#[test]
fn a_chain_of_blends_as_long_as_the_reader_accepts() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let small = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    let mut last = small;
    for _ in 1..ReadLimits::DEFAULT.nodes {
        last = graph.add(Node::Blend(Blend::new(BlendOperation::Union, last, small, 0.5)))?;
    }
    let grid = evaluate(&graph, last, &Settings::new(0.25, 3, Unit::Millimetre)?)?.grid;
    let inside = grid.value_at([0, 0, 1])?.to_bits();
    assert_eq!(inside, (-0.75_f32).to_bits(), "inside the cylinder");
    Ok(())
}
