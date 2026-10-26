//! Laws as nodes (ADR-0012): checked when added, refused where a curve or a solid is taken,
//! and written and read like any node.

use std::error::Error;

use stampino_param::{
    Extrusion, Graph, GraphError, Kind, Law, Node, NodeId, Profile, Requirement, Union, canonical,
    read,
};

type BoxError = Box<dyn Error + Send + Sync>;

fn add(law: Law) -> Result<NodeId, GraphError> {
    Graph::new().add(Node::Law(law))
}

#[test]
fn a_law_is_checked_when_added() {
    let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    let quadratic =
        |values: Vec<f64>, weights: Vec<f64>| Law::new(2, knots.clone(), values, weights);
    assert!(add(quadratic(vec![1.0, 5.0, 2.0], vec![1.0, 3.0, 1.0])).is_ok());
    assert!(add(Law::linear(2.0, 4.0)).is_ok());
    assert!(add(Law::constant(-1.5)).is_ok());
    let refused = |law, what: &str| {
        let got = add(law);
        assert!(got.is_err(), "{what} was taken");
        got.err()
    };
    let value =
        refused(quadratic(vec![1.0, f64::INFINITY, 2.0], vec![1.0; 3]), "a value not finite");
    assert!(
        matches!(
            value,
            Some(GraphError::InvalidParameter {
                parameter: "values",
                requirement: Requirement::Finite,
                ..
            })
        ),
        "{value:?}"
    );
    let counted = refused(quadratic(vec![1.0, 2.0], vec![1.0; 2]), "too few values");
    assert!(
        matches!(counted, Some(GraphError::TooFewVertices { count: 2, minimum: 3, .. })),
        "{counted:?}"
    );
    let weights = refused(quadratic(vec![1.0, 5.0, 2.0], vec![1.0, 1.0]), "weights counted");
    assert!(matches!(weights, Some(GraphError::Mismatch { what: "weights", .. })), "{weights:?}");
    refused(Law::new(0, vec![0.0, 1.0], vec![1.0], vec![1.0]), "degree 0");
    refused(quadratic(vec![1.0, 5.0, 2.0], vec![1.0, -1.0, 1.0]), "a negative weight");
    refused(Law::new(1, vec![0.0, 0.0, 0.0, 0.0], vec![1.0, 2.0], vec![1.0; 2]), "an empty domain");
}

#[test]
fn a_law_is_neither_a_profile_nor_an_operand_of_a_union() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let law = graph.add(Node::Law(Law::linear(1.0, 2.0)))?;
    let profile = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(law), 0.0, 1.0)));
    assert!(
        matches!(
            profile,
            Err(GraphError::WrongKind { operand, expected: Kind::Curve, found: Kind::Law, .. }) if operand == law
        ),
        "{profile:?}"
    );
    let union = graph.add(Node::Union(Union::new(vec![law, law])));
    assert!(
        matches!(union, Err(GraphError::WrongKind { expected: Kind::Solid, found: Kind::Law, .. })),
        "{union:?}"
    );
    Ok(())
}

#[test]
fn a_law_is_written_and_read_back() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let law = Law::new(
        2,
        vec![0.0, 0.0, 0.0, 0.3, 1.0, 1.0, 1.0],
        vec![1.0, -0.0, 2.5, 4.0],
        vec![1.0, 2.0, 0.5, 1.0],
    );
    let id = graph.add(Node::Law(law.clone()))?;
    let bytes = canonical(&graph, id)?;
    let (read_graph, root) = read(&bytes)?;
    let Node::Law(back) = read_graph.get(root)? else {
        return Err("not a law".into());
    };
    assert_eq!(
        back.values().iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
        [1.0_f64, 0.0, 2.5, 4.0].map(f64::to_bits)
    );
    assert_eq!(
        (back.degree(), back.knots(), back.weights()),
        (law.degree(), law.knots(), law.weights())
    );
    assert!(canonical(&read_graph, root)? == bytes);
    Ok(())
}
