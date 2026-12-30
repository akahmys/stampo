//! A shape's field and its slope are its size's alone (ARCHITECTURE.md §5.1): made smaller by a
//! power of two, which rounds nothing, a shape of each kind has at the points made smaller the
//! same field so much smaller and the same slope, bit for bit, as long as its lengths' squares
//! are floats; and past that a slope that is no number is refused, not given.

use std::error::Error;

use stampo::{EvalError, Sensitivity, Settings, sensitivity};
use stampo_param::{
    Curve, Curve3d, Extrusion, Formula, Graph, Law, Loft, Node, NodeId, Parameter, Profile,
    Revolution, Ruled, Scroll, Section, Sweep, Thickening, Transform, Unit, Value,
};

type BoxError = Box<dyn Error + Send + Sync>;

/// A shape's graph at a size, and its root.
type Make = fn(&mut Graph, f64) -> Result<NodeId, BoxError>;

fn square(size: f64) -> Profile {
    let h = 0.5 * size;
    Profile::Polygon(vec![[-h, -h], [h, -h], [h, h], [-h, h]])
}

/// A cubic in space of a corner's shape, moved by `y`.
fn arc(size: f64, y: f64) -> Curve3d {
    let points = [[0.0, y, 0.0], [0.0, y, 4.0], [4.0, y + 1.0, 8.0], [8.0, y, 8.0]];
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let points = points.iter().map(|q| q.map(|c| c * size)).collect();
    Curve3d::new(3, knots, points, vec![1.0, 2.0, 1.0, 1.0])
}

fn polygon(graph: &mut Graph, s: f64) -> Result<NodeId, BoxError> {
    Ok(graph.add(Node::Extrusion(Extrusion::of(square(3.0 * s), -s, s)))?)
}

fn circle(graph: &mut Graph, s: f64) -> Result<NodeId, BoxError> {
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.5 * s)))?;
    Ok(graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(circle), -s, s)))?)
}

fn ring(graph: &mut Graph, s: f64) -> Result<NodeId, BoxError> {
    let circle = graph.add(Node::Curve(Curve::circle([3.0 * s, 0.0], s)))?;
    Ok(graph.add(Node::Revolution(Revolution::of(Profile::Curve(circle))))?)
}

fn sweep(graph: &mut Graph, s: f64) -> Result<NodeId, BoxError> {
    let path = graph.add(Node::Curve3d(arc(s, 0.0)))?;
    Ok(graph.add(Node::Sweep(Sweep::new(square(s), path, 2.0)))?)
}

fn loft(graph: &mut Graph, s: f64) -> Result<NodeId, BoxError> {
    let path = graph.add(Node::Curve3d(arc(s, 0.0)))?;
    let sections = vec![Section::new(0.0, square(s)), Section::new(1.0, square(1.5 * s))];
    Ok(graph.add(Node::Loft(Loft::new(path, sections, 2.0)))?)
}

fn scroll(graph: &mut Graph, s: f64) -> Result<NodeId, BoxError> {
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], s)))?;
    let centre = graph.add(Node::Law(Law::linear(4.0 * s, 6.0 * s)))?;
    let scale = graph.add(Node::Law(Law::linear(1.0, 1.5)))?;
    let angles = [Value::Number(0.0), Value::Number(3.0)];
    let of = Scroll::new(Profile::Curve(circle), [centre, scale], 0.0, angles, 2.0);
    Ok(graph.add(Node::Scroll(of))?)
}

fn thickening(graph: &mut Graph, s: f64) -> Result<NodeId, BoxError> {
    let from = graph.add(Node::Curve3d(arc(s, 0.0)))?;
    let to = graph.add(Node::Curve3d(arc(s, 3.0)))?;
    let surface = graph.add(Node::Ruled(Ruled::new(from, to)))?;
    let law = graph.add(Node::Law(Law::linear(s, 1.5 * s)))?;
    Ok(graph.add(Node::Thickening(Thickening::new(surface, law, 2.0)))?)
}

const SHAPES: [(&str, Make); 7] = [
    ("a polygon extruded", polygon),
    ("a circle extruded", circle),
    ("a circle turned", ring),
    ("a sweep", sweep),
    ("a loft", loft),
    ("a scroll", scroll),
    ("a thickening", thickening),
];

/// The field of `make`'s shape at `size`, and its slope along x, at `at`, in its size.
fn asked(make: Make, size: f64, at: [f64; 3]) -> Result<Sensitivity, BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let shape = make(&mut graph, size)?;
    let p = graph.add(Node::Parameter(Parameter::new("p", 0.0)))?;
    let back = graph.add(Node::Formula(Formula::new("back", "-1.0 * p", vec![p])?))?;
    let by = [Value::Scalar(back), Value::Number(0.0), Value::Number(0.0)];
    let moved = graph.add(Node::Transform(Transform::new(shape).moved(by)))?;
    let found = sensitivity(&graph, moved, &Settings::new(1.0, 3)?, p, &[at.map(|c| c * size)])?;
    Ok(found.first().copied().ok_or("no point")?)
}

#[test]
fn a_shape_s_field_is_the_same_at_any_size() -> Result<(), BoxError> {
    let points = [[2.2, 0.4, 0.3], [0.3, 0.2, 0.1], [4.9, 0.6, 3.0], [1.0, 1.0, 6.0]];
    for (name, make) in SHAPES {
        for at in points {
            let one = asked(make, 1.0, at)?;
            assert!(one.derivative.is_finite() && one.value.abs() > 1e-3, "{name}: {one:?}");
            for power in [-20, -100, -300] {
                let size = 2.0_f64.powi(power);
                let small = asked(make, size, at)?;
                let same = (small.value / size).to_bits() == one.value.to_bits()
                    && small.derivative.to_bits() == one.derivative.to_bits();
                assert!(same, "{name} at {at:?}, 2^{power}: {small:?}, not {one:?}");
            }
        }
    }
    Ok(())
}

#[test]
fn a_slope_that_is_no_number_is_refused() {
    let mut refused = 0;
    for (name, make) in SHAPES {
        match asked(make, 2.0_f64.powi(-560), [2.2, 0.4, 0.3]) {
            Ok(found) => assert!(found.derivative.is_finite(), "{name}: {found:?}"),
            Err(e) => {
                assert_eq!(e.downcast_ref(), Some(&EvalError::NotFinite), "{name}");
                refused += 1;
            }
        }
    }
    assert!(refused > 2, "{refused} refused");
}

/// A point so far from a curve that the square of the distance is no float is refused, not answered by no
/// number.
#[test]
fn a_point_too_far_from_a_curve_is_refused() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = circle(&mut graph, 1.0)?;
    let p = graph.add(Node::Parameter(Parameter::new("p", 0.0)))?;
    let of = |far: f64| sensitivity(&graph, root, &Settings::new(1.0, 3)?, p, &[[far, 0.0, 0.0]]);
    let found = of(1e150)?.first().copied().ok_or("no point")?;
    assert!((found.value / 1e150 - 1.0).abs() < 1e-12, "{found:?}");
    for far in [1e160, 1e200, 1e300] {
        assert_eq!(of(far).err(), Some(EvalError::NotFinite), "{far:e}");
    }
    Ok(())
}
