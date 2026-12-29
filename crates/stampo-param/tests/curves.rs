//! Curves as nodes (ADR-0012): checked when added, refused where a solid is taken, and
//! written and read like any node.

use stampo_param::Unit;
use std::error::Error;

use stampo_param::{
    Curve, Curve3d, Extrusion, Graph, GraphError, Kind, Law, MAX_DEGREE, Node, NodeId, Profile,
    Representation, Requirement, Revolution, Union, canonical, read,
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
fn a_profile_s_curve_is_closed_and_turned_keeps_to_one_side_of_the_axis() -> Result<(), BoxError> {
    use stampo_param::Extrusion;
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
    let mut graph = Graph::new(Unit::Millimetre);
    let circle = graph.add(Node::Curve(Curve::circle([8.0, 5.0], 3.0)))?;
    let torus = graph.add(Node::Revolution(Revolution::of(Profile::Curve(circle))))?;
    let bytes = canonical(&graph, torus)?;
    let (back, root) = read(&bytes)?;
    assert_eq!(canonical(&back, root)?, bytes);
    Ok(())
}

/// The closed polygon through `points` turned, as a polygon.
fn polygon_turned(points: &[[f64; 2]]) -> Node {
    Node::Revolution(Revolution::new(points.to_vec()))
}

/// The same as a polyline, and the polyline.
fn polyline_turned(graph: &mut Graph, points: &[[f64; 2]]) -> Result<(NodeId, Node), GraphError> {
    let closed = points.iter().chain(points.first()).copied().collect();
    let c = graph.add(Node::Curve(Curve::polyline(closed)))?;
    Ok((c, Node::Revolution(Revolution::of(Profile::Curve(c)))))
}

/// A turned profile may meet the axis along runs of its spans or edges, as a sphere's half
/// circle closed down the axis does along one, but not at a lone corner, nor all along it, a
/// polygon as a curve (ADR-0012, amended 2026-12-27).
#[test]
fn a_turned_profile_meets_the_axis_along_runs_alone() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    stampo_param::primitives::sphere(&mut graph, 5.0)?;
    // A run on the axis from (0, 4) to (0, 3), and a corner on it at (0, 0) besides; a lone
    // corner alone, the first vertex and another; −0 is on the axis as +0 is.
    let lone: [(&[[f64; 2]], usize); 4] = [
        (&[[2.0, 0.0], [2.0, 4.0], [0.0, 4.0], [0.0, 3.0], [1.0, 2.0], [0.0, 0.0]], 5),
        (&[[0.0, 0.0], [1.0, -1.0], [1.0, 1.0]], 0),
        (&[[1.0, -1.0], [1.0, 1.0], [0.0, 0.0]], 2),
        (&[[1.0, -1.0], [1.0, 1.0], [-0.0, 0.0]], 2),
    ];
    for (points, at) in lone {
        let refused = graph.add(polygon_turned(points));
        assert!(
            matches!(refused, Err(GraphError::VertexOnAxis { vertex, .. }) if vertex == at),
            "{points:?}: {refused:?}"
        );
        let (c, turned) = polyline_turned(&mut graph, points)?;
        let refused = graph.add(turned);
        assert!(
            matches!(refused, Err(GraphError::ProfileOnAxis { operand, .. }) if operand == c),
            "{points:?}: {refused:?}"
        );
    }
    let (_, along) = polyline_turned(&mut graph, &[[0.0, 0.0], [0.0, 1.0], [0.0, 2.0]])?;
    let refused = graph.add(along);
    assert!(matches!(refused, Err(GraphError::ProfileOnAxis { .. })), "all along: {refused:?}");
    Ok(())
}

/// A turned profile meeting the axis along one run has a B-rep, along two its SDF alone, a
/// polygon as a curve, whichever its first vertex is: a run's first, one within it, or one off
/// the axis (ADR-0012, amended 2026-12-27).
#[test]
fn a_turned_profile_of_two_runs_along_the_axis_is_sdf_only() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let two = [
        [0.0, 0.0],
        [2.0, 0.0],
        [2.0, 3.0],
        [0.0, 3.0],
        [0.0, 2.0],
        [1.0, 2.0],
        [1.0, 1.0],
        [0.0, 1.0],
        [0.0, 0.5],
    ];
    let one = [[0.0, 0.0], [2.0, 1.0], [2.0, 3.0], [0.0, 4.0], [0.0, 2.0]];
    for (points, whole) in [(&two[..], false), (&one[..], true)] {
        for start in 0..points.len() {
            let mut turned = points.to_vec();
            turned.rotate_left(start);
            for node in [polygon_turned(&turned), polyline_turned(&mut graph, &turned)?.1] {
                let root = graph.add(node)?;
                let brep = matches!(graph.representation(root)?, Representation::Brep(_));
                assert_eq!(brep, whole, "{turned:?}");
            }
        }
    }
    Ok(())
}

/// A closed curve crossing itself, a cubic figure of eight, is refused by each shape it is a
/// profile of, naming the shape and the curve; a circle, its control points apart, is taken
/// (ADR-0012, amended 2026-12-27). Its extrusion, taken before, had the wrong sign at 5 600
/// of 16 384 voxels about it (2026-11-02).
#[test]
fn a_profile_s_curve_crossing_itself_is_refused() -> Result<(), BoxError> {
    use stampo_param::{Curve3d, Extrusion, Loft, Scroll, Section, Sweep, Value};
    let points = [[3.0, 0.0], [5.0, 2.0], [5.0, -2.0], [1.0, 2.0], [1.0, -2.0], [3.0, 0.0]];
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0, 3.0, 3.0];
    let eight = Curve::new(3, knots, points.to_vec(), vec![1.0; 6]);
    for (curve, crosses) in [(eight, true), (Curve::circle([3.0, 0.0], 2.0), false)] {
        let mut graph = Graph::new(Unit::Millimetre);
        let c = graph.add(Node::Curve(curve))?;
        let laws =
            [graph.add(Node::Law(Law::constant(10.0)))?, graph.add(Node::Law(Law::constant(1.0)))?];
        let path = graph.add(Node::Curve3d(Curve3d::polyline(vec![[0.0; 3], [0.0, 0.0, 9.0]])))?;
        let angles = [Value::Number(0.0), Value::Number(1.0)];
        let sections =
            vec![Section::new(0.0, Profile::Curve(c)), Section::new(1.0, Profile::Curve(c))];
        for shape in [
            Node::Extrusion(Extrusion::of(Profile::Curve(c), 0.0, 1.0)),
            Node::Revolution(Revolution::of(Profile::Curve(c))),
            Node::Scroll(Scroll::new(Profile::Curve(c), laws, 0.0, angles, 1.5)),
            Node::Sweep(Sweep::new(Profile::Curve(c), path, 1.5)),
            Node::Loft(Loft::new(path, sections, 1.5)),
        ] {
            let what = format!("{shape:?}");
            let refused = graph.add(shape);
            let named =
                matches!(refused, Err(GraphError::CurveCrossing { operand, .. }) if operand == c);
            assert_eq!(named, crosses, "{what}: {refused:?}");
            assert_eq!(refused.is_ok(), !crosses, "{what}: {refused:?}");
        }
    }
    Ok(())
}

/// A curve, in the plane or in space, and a law are refused where a control point is finite,
/// and its weight, but not their product, which their points are blended from.
#[test]
fn a_weighted_point_past_the_largest_float_is_refused() {
    let knots = || vec![0.0, 0.0, 1.0, 1.0];
    let add = |node| Graph::new(Unit::Millimetre).add(node).err().map(|e| e.to_string());
    for (weight, taken) in [(1e200, false), (1e107, true)] {
        let weights = || vec![1.0, weight];
        let expected =
            |name| (!taken).then(|| format!("node #0: `{name}` must be {}", Requirement::Finite));
        let plane = Curve::new(1, knots(), vec![[0.0, 0.0], [1.0, -1e200]], weights());
        assert_eq!(add(Node::Curve(plane)), expected("points"), "a plane curve");
        let space = Curve3d::new(1, knots(), vec![[0.0; 3], [1.0, 1.0, 1e200]], weights());
        assert_eq!(add(Node::Curve3d(space)), expected("points"), "a curve in space");
        let law = Law::new(1, knots(), vec![1.0, 1e200], weights());
        assert_eq!(add(Node::Law(law)), expected("values"), "a law");
    }
}

/// A profile's curve whose weights are so small that their blend is zero, some of its points
/// then no numbers, is refused by name: ordered along the sweep, such points once ended the
/// program.
#[test]
fn a_profile_s_curve_of_points_not_finite_is_refused() -> Result<(), BoxError> {
    let count = 200_u32;
    let mut points: Vec<[f64; 2]> = (0..count)
        .map(|k| {
            let t = std::f64::consts::TAU * f64::from(k) / f64::from(count);
            [f64::from(k * 7919 % 211) / 211.0, t.sin()]
        })
        .collect();
    points.extend(points.first().copied());
    let least = f64::from_bits(1);
    let weights = (0..=count).map(|k| if k % 40 < 38 { least } else { 1.0 }).collect();
    // A half of the least number, or less, rounds to zero: so do a point's weights, blended,
    // and its coordinates, below one, by them.
    let inner = (1..count - 1).map(f64::from);
    let knots = [0.0; 3].into_iter().chain(inner).chain([f64::from(count - 1); 3]).collect();
    let curve = Curve::new(2, knots, points, weights);
    let outline = curve.outline().ok_or("no outline")?;
    let not = outline.iter().filter(|p| p.iter().any(|c| c.is_nan())).count();
    assert!(not > 300 && not < outline.len() / 2, "{not} of {} not numbers", outline.len());
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Curve(curve))?;
    let error = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(c), 0.0, 1.0))).err();
    assert!(
        matches!(
            error,
            Some(GraphError::InvalidParameter {
                parameter: "profile",
                requirement: Requirement::Finite,
                ..
            })
        ),
        "{error:?}"
    );
    Ok(())
}

/// The longest curve a graph read takes, 99 990 control points, is checked as a profile once:
/// the first shape of it within ten seconds, and twenty more within a quarter of its time,
/// which checked again would take twenty times it.
#[test]
fn a_long_curve_is_checked_once() -> Result<(), BoxError> {
    let count = 99_989_u32;
    let mut points: Vec<[f64; 2]> = (0..count)
        .map(|k| {
            let t = std::f64::consts::TAU * f64::from(k) / f64::from(count);
            [t.cos(), t.sin()]
        })
        .collect();
    points.extend(points.first().copied());
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Curve(Curve::polyline(points)))?;
    let started = std::time::Instant::now();
    graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(c), 0.0, 1.0)))?;
    let first = started.elapsed().as_secs_f64();
    let started = std::time::Instant::now();
    for _ in 0..20 {
        graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(c), 0.0, 1.0)))?;
    }
    let again = started.elapsed().as_secs_f64();
    assert!(first < 10.0 && again < 0.25 * first, "{first} s, then {again} s");
    Ok(())
}
