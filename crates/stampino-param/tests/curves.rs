//! Curves as nodes (ADR-0012): checked when added, refused where a solid is taken, and
//! written and read like any node.

use stampino_param::Unit;
use std::error::Error;

use stampino_param::{
    Curve, Graph, GraphError, Kind, Law, MAX_DEGREE, Node, NodeId, Requirement, Union, canonical,
    read,
};

type BoxError = Box<dyn Error + Send + Sync>;

fn add(curve: Curve) -> Result<NodeId, GraphError> {
    Graph::new(Unit::Millimetre).add(Node::Curve(curve))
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
    let first = Graph::new(Unit::Millimetre)
        .add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [1.0, 0.0]])));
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

/// A clamped spline of `degree`, as few points as it takes.
fn of_degree(degree: u32) -> (Vec<f64>, usize) {
    let n = usize::try_from(degree).unwrap_or(usize::MAX) + 1;
    let mut knots = vec![0.0; n];
    knots.extend(vec![1.0; n]);
    (knots, n)
}

/// A curve and a law take degree [`MAX_DEGREE`] and refuse one more before a point is
/// blended (TESTING.md T10): a point at degree 3000 took 20 ms (2026-10-26).
#[test]
fn a_curve_and_a_law_take_at_most_the_highest_degree() -> Result<(), BoxError> {
    for degree in [MAX_DEGREE, MAX_DEGREE + 1] {
        let (knots, n) = of_degree(degree);
        let points = (0..=degree).map(|k| [f64::from(k), 0.0]).collect();
        let curve = add(Curve::new(degree, knots.clone(), points, vec![1.0; n]));
        let law = Graph::new(Unit::Millimetre).add(Node::Law(Law::new(
            degree,
            knots,
            vec![1.0; n],
            vec![1.0; n],
        )));
        if degree == MAX_DEGREE {
            curve?;
            law?;
        } else {
            let node = Graph::new(Unit::Millimetre).add(Node::Law(Law::constant(1.0)))?;
            let error = Some(GraphError::DegreeTooHigh { node, degree, most: MAX_DEGREE });
            assert_eq!(curve.err(), error);
            assert_eq!(law.err(), error);
        }
    }
    Ok(())
}

#[test]
fn a_curve_is_no_operand_of_a_union() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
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
    let mut graph = Graph::new(Unit::Millimetre);
    let circle = graph.add(Node::Curve(Curve::circle([2.0, -1.0], 3.7)))?;
    let bytes = canonical(&graph, circle)?;
    let (back, root) = read(&bytes)?;
    assert_eq!(canonical(&back, root)?, bytes);
    assert_eq!(back.get(root)?, graph.get(circle)?);
    Ok(())
}

#[test]
fn a_profile_s_curve_is_closed_and_turned_meets_the_axis_in_one_run_at_most() -> Result<(), BoxError>
{
    use stampino_param::{Extrusion, Profile, Revolution};
    let mut graph = Graph::new(Unit::Millimetre);
    let open = graph.add(Node::Curve(Curve::polyline(vec![[1.0, 0.0], [2.0, 0.0], [2.0, 1.0]])))?;
    let refused = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(open), 0.0, 1.0)));
    assert!(
        matches!(refused, Err(GraphError::OpenProfile { operand, .. }) if operand == open),
        "{refused:?}"
    );
    // A circle touching the axis at a lone point, (0, 0) (ADR-0012, amended 2026-11-09).
    let on_axis = graph.add(Node::Curve(Curve::circle([3.0, 0.0], 3.0)))?;
    let refused = graph.add(Node::Revolution(Revolution::of(Profile::Curve(on_axis))));
    assert!(
        matches!(refused, Err(GraphError::ProfileOnAxis { operand, .. }) if operand == on_axis),
        "{refused:?}"
    );
    let across = graph.add(Node::Curve(Curve::circle([2.0, 0.0], 3.0)))?;
    let refused = graph.add(Node::Revolution(Revolution::of(Profile::Curve(across))));
    assert!(
        matches!(
            refused,
            Err(GraphError::InvalidParameter {
                parameter: "profile",
                requirement: Requirement::NonNegative,
                ..
            })
        ),
        "{refused:?}"
    );
    let off_axis = graph.add(Node::Curve(Curve::circle([8.0, 5.0], 3.0)))?;
    graph.add(Node::Revolution(Revolution::of(Profile::Curve(off_axis))))?;
    let solid = graph.add(Node::Cylinder(stampino_param::Cylinder::new(1.0, 0.0, 1.0)))?;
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
    use stampino_param::{Profile, Revolution};
    let mut graph = Graph::new(Unit::Millimetre);
    let circle = graph.add(Node::Curve(Curve::circle([8.0, 5.0], 3.0)))?;
    let torus = graph.add(Node::Revolution(Revolution::of(Profile::Curve(circle))))?;
    let bytes = canonical(&graph, torus)?;
    let (back, root) = read(&bytes)?;
    assert_eq!(canonical(&back, root)?, bytes);
    Ok(())
}

/// A turned profile may meet the axis along one run of its spans, as a sphere's half circle
/// closed down the axis does, but not at a lone corner, along two runs, or all along it
/// (ADR-0012, amended 2026-11-09).
#[test]
fn a_turned_profile_meets_the_axis_along_one_run_at_most() -> Result<(), BoxError> {
    use stampino_param::primitives::sphere;
    use stampino_param::{Profile, Revolution};
    let mut graph = Graph::new(Unit::Millimetre);
    sphere(&mut graph, 5.0)?;
    let refusals = [
        // A run down the axis from (0, 4) to (0, 0), and a corner on it at (0, 2) besides.
        (
            "a lone corner",
            vec![[0.0, 0.0], [2.0, 1.0], [0.0, 2.0], [2.0, 3.0], [0.0, 4.0], [0.0, 0.0]],
        ),
        (
            "two runs",
            vec![
                [0.0, 0.0],
                [2.0, 1.0],
                [0.0, 2.0],
                [0.0, 3.0],
                [2.0, 4.0],
                [0.0, 5.0],
                [0.0, 0.0],
            ],
        ),
        ("all along it", vec![[0.0, 0.0], [0.0, 1.0], [0.0, 2.0], [0.0, 0.0]]),
    ];
    for (what, points) in refusals {
        let curve = graph.add(Node::Curve(Curve::polyline(points)))?;
        let refused = graph.add(Node::Revolution(Revolution::of(Profile::Curve(curve))));
        assert!(
            matches!(refused, Err(GraphError::ProfileOnAxis { operand, .. }) if operand == curve),
            "{what}: {refused:?}"
        );
    }
    Ok(())
}
