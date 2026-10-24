//! Curves as nodes (ADR-0012): checked when added, refused where a solid is taken, and
//! written and read like any node.

use std::error::Error;

use stampo_param::{
    Curve, Graph, GraphError, Kind, Node, NodeId, Requirement, Union, canonical, read,
};

type BoxError = Box<dyn Error + Send + Sync>;

fn add(curve: Curve) -> Result<NodeId, GraphError> {
    Graph::new().add(Node::Curve(curve))
}

#[test]
fn a_curve_is_checked_when_added() {
    let line = |knots: Vec<f64>, weights: Vec<f64>| {
        Curve::new(1, knots, vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]], weights)
    };
    let good_knots = vec![0.0, 0.0, 1.0, 2.0, 2.0];
    assert!(add(line(good_knots.clone(), vec![1.0; 3])).is_ok());
    let cases = [
        (Curve::new(0, vec![0.0, 1.0], vec![[0.0, 0.0]], vec![1.0]), "degree"),
        (Curve::new(2, vec![0.0; 4], vec![[0.0, 0.0]], vec![1.0]), "too few points"),
        (line(vec![0.0, 0.0, 1.0, 2.0], vec![1.0; 3]), "knots counted"),
        (line(good_knots.clone(), vec![1.0; 2]), "weights counted"),
        (line(vec![0.0, 0.0, 2.0, 1.0, 2.0], vec![1.0; 3]), "decreasing knots"),
        (line(good_knots.clone(), vec![1.0, 0.0, 1.0]), "a weight of zero"),
        (line(good_knots, vec![1.0, f64::NAN, 1.0]), "a weight not finite"),
        (line(vec![1.0; 5], vec![1.0; 3]), "an empty domain"),
    ];
    for (curve, what) in cases {
        assert!(add(curve).is_err(), "{what} was taken");
    }
}

#[test]
fn each_refusal_names_what_is_wrong() {
    let line = |knots: Vec<f64>, weights: Vec<f64>| {
        Curve::new(1, knots, vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]], weights)
    };
    let first = Graph::new().add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [1.0, 0.0]])));
    let node = first.unwrap_or_else(|e| panic!("{e}"));
    let refused = |curve| add(curve).err();
    assert_eq!(
        refused(line(vec![0.0, 0.0, 1.0, 2.0], vec![1.0; 3])),
        Some(GraphError::Mismatch { node, what: "knots", found: 4, expected: 5 })
    );
    assert_eq!(
        refused(line(vec![0.0, 0.0, 2.0, 1.0, 2.0], vec![1.0; 3])),
        Some(GraphError::DecreasingKnots { node, at: 3 })
    );
    assert_eq!(
        refused(line(vec![0.0, 0.0, 1.0, 2.0, 2.0], vec![1.0, 0.0, 1.0])),
        Some(GraphError::InvalidParameter {
            node,
            parameter: "weights",
            requirement: Requirement::Positive
        })
    );
    assert_eq!(
        refused(line(vec![1.0; 5], vec![1.0; 3])),
        Some(GraphError::EmptyRange { node, lower: "first knot", upper: "last knot" })
    );
}

#[test]
fn a_curve_is_no_operand_of_a_union() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)))?;
    let refused = graph.add(Node::Union(Union::new(vec![circle, circle])));
    assert!(
        matches!(refused, Err(GraphError::WrongKind { operand, expected: Kind::Solid, found: Kind::Curve, .. }) if operand == circle),
        "{refused:?}"
    );
    Ok(())
}

#[test]
fn a_curve_is_written_and_read_back() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let circle = graph.add(Node::Curve(Curve::circle([2.0, -1.0], 3.7)))?;
    let bytes = canonical(&graph, circle)?;
    let (back, root) = read(&bytes)?;
    assert_eq!(canonical(&back, root)?, bytes);
    assert_eq!(back.get(root)?, graph.get(circle)?);
    Ok(())
}

#[test]
fn a_profile_s_curve_is_closed_and_turned_keeps_off_the_axis() -> Result<(), BoxError> {
    use stampo_param::{Extrusion, Profile, Revolution};
    let mut graph = Graph::new();
    let open = graph.add(Node::Curve(Curve::polyline(vec![[1.0, 0.0], [2.0, 0.0], [2.0, 1.0]])))?;
    let refused = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(open), 0.0, 1.0)));
    assert!(
        matches!(refused, Err(GraphError::OpenProfile { operand, .. }) if operand == open),
        "{refused:?}"
    );
    let on_axis = graph.add(Node::Curve(Curve::circle([3.0, 0.0], 3.0)))?;
    let refused = graph.add(Node::Revolution(Revolution::of(Profile::Curve(on_axis))));
    assert!(
        matches!(
            refused,
            Err(GraphError::InvalidParameter {
                parameter: "profile",
                requirement: Requirement::Positive,
                ..
            })
        ),
        "{refused:?}"
    );
    let off_axis = graph.add(Node::Curve(Curve::circle([8.0, 5.0], 3.0)))?;
    graph.add(Node::Revolution(Revolution::of(Profile::Curve(off_axis))))?;
    let solid = graph.add(Node::Cylinder(stampo_param::Cylinder::new(1.0, 0.0, 1.0)))?;
    let refused = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(solid), 0.0, 1.0)));
    assert!(
        matches!(
            refused,
            Err(GraphError::WrongKind { expected: Kind::Curve, found: Kind::Solid, .. })
        ),
        "{refused:?}"
    );
    Ok(())
}

#[test]
fn a_profile_s_curve_is_written_and_read_back() -> Result<(), BoxError> {
    use stampo_param::{Profile, Revolution};
    let mut graph = Graph::new();
    let circle = graph.add(Node::Curve(Curve::circle([8.0, 5.0], 3.0)))?;
    let torus = graph.add(Node::Revolution(Revolution::of(Profile::Curve(circle))))?;
    let bytes = canonical(&graph, torus)?;
    let (back, root) = read(&bytes)?;
    assert_eq!(canonical(&back, root)?, bytes);
    Ok(())
}
