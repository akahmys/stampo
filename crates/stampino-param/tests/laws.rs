//! Laws as nodes (ADR-0012): checked when added, refused where a curve or a solid is taken,
//! kept above zero where a thickness or a scale is, and written and read like any node.

use stampino_param::Unit;
use std::error::Error;

use stampino_param::{
    Curve, Extrusion, Graph, GraphError, Kind, Law, MeridionalMap, Node, NodeId, OnMap, Profile,
    Requirement, Ruled, Scroll, Thickening, Union, Value, canonical, read,
};

type BoxError = Box<dyn Error + Send + Sync>;

fn add(law: Law) -> Result<NodeId, GraphError> {
    Graph::new(Unit::Millimetre).add(Node::Law(law))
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
    let mut graph = Graph::new(Unit::Millimetre);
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
    let mut graph = Graph::new(Unit::Millimetre);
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

/// The node `law` is taken by: the thickening of a plate, the surface between two lines on
/// discs' maps, or the scale of a scroll of a unit circle about ρ 10; the id it would
/// have, and the error, if any.
fn taken(scroll: bool, law: Law) -> Result<(String, Option<GraphError>), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let law = graph.add(Node::Law(law))?;
    let node = if scroll {
        let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)))?;
        let rho = graph.add(Node::Law(Law::constant(10.0)))?;
        let angles = [Value::Number(0.0), Value::Number(1.0)];
        Node::Scroll(Scroll::new(Profile::Curve(circle), [rho, law], 0.0, angles, 1.0))
    } else {
        let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [1.0, 0.0]])))?;
        let mut paths = Vec::new();
        for z in [0.0, 3.0] {
            let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
            let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
            paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
        }
        let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
        Node::Thickening(Thickening::new(surface, law, 1.0))
    };
    let next = format!("#{}", graph.len());
    Ok((next, graph.add(node).err()))
}

/// A thickening's law and a scroll's scale are refused unless every control value is above
/// zero: one at zero, one running from −1 to 2, and a quadratic above zero throughout, 0.45
/// at its least, whose middle control value is −0.1, since the check reads the control
/// values (ADR-0012, amended 2026-11-10). A law from 0.05 to 4 is taken.
#[test]
fn a_thickness_or_a_scale_keeps_above_zero() -> Result<(), BoxError> {
    let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    for (scroll, parameter) in [(false, "law"), (true, "scale")] {
        assert_eq!(taken(scroll, Law::linear(0.05, 4.0))?.1, None, "{parameter}");
        for law in [
            Law::constant(0.0),
            Law::linear(-1.0, 2.0),
            Law::new(2, knots.clone(), vec![1.0, -0.1, 1.0], vec![1.0; 3]),
        ] {
            let (node, error) = taken(scroll, law)?;
            assert!(
                matches!(
                    &error,
                    Some(GraphError::InvalidParameter {
                        node: n,
                        parameter: p,
                        requirement: Requirement::Positive,
                    }) if n.to_string() == node && *p == parameter
                ),
                "{parameter}: {error:?}"
            );
        }
    }
    Ok(())
}
