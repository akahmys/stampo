//! A curve is evaluated as part of a solid, never as one (ADR-0012).

use std::error::Error;

use stampino::{EvalError, Settings, Unit, evaluate};
use stampino_param::{Curve, Graph, Node};

type BoxError = Box<dyn Error + Send + Sync>;

#[test]
fn a_curve_evaluated_alone_is_no_solid() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 3.0)))?;
    let refused = evaluate(&graph, circle, &Settings::new(0.5, 3, Unit::Millimetre)?);
    assert!(matches!(refused, Err(EvalError::NotASolid { node }) if node == circle), "{refused:?}");
    Ok(())
}
