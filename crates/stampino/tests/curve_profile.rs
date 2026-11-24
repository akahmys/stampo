//! Profiles that refer to curve nodes (ARCHITECTURE.md §4.1), against distances worked out
//! another way (TESTING.md T8): a circle extruded is a cylinder, turned about z a torus; a
//! closed polyline extruded is a box or an L, at their convex and concave corners alike.
//!
//! Worked out first (2026-10-24), on the same rule and exact distances: the sign by the
//! pseudo-normal of the one-sided tangents was right at 20 000 points about a square
//! (either way round) and an L.

/// What the tests share.
pub mod common;

use std::error::Error;

use brodo::grid::Grid;
use stampino::{EvalError, Settings, Unit, evaluate};
use stampino_param::{
    Curve, Extrusion, Graph, Law, Node, NodeId, Profile, Revolution, Scroll, Value,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;
/// A value's error: the search's (10⁻⁹) and f32's rounding at the band's largest value.
const VALUE_TOLERANCE: f32 = 2e-6;

fn grid(build: impl FnOnce(&mut Graph) -> Result<NodeId, BoxError>) -> Result<Grid<f32>, BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = build(&mut graph)?;
    Ok(evaluate(&graph, root, &Settings::new(H, Settings::DEFAULT_BAND)?)?.grid)
}

fn check(
    grid: &Grid<f32>,
    box_: [std::ops::Range<i32>; 3],
    reference: impl Fn([f64; 3]) -> f64,
) -> Result<(), BoxError> {
    let [xs, ys, zs] = box_;
    for z in zs {
        for y in ys.clone() {
            for x in xs.clone() {
                let v = [x, y, z];
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "the reference, rounded to f32"
                )]
                let want = reference(common::centre(v, H)).clamp(-BAND, BAND) as f32;
                let got = grid.value_at(v)?;
                assert!((got - want).abs() <= VALUE_TOLERANCE, "{v:?}: {got} instead of {want}");
            }
        }
    }
    Ok(())
}

fn extruded(graph: &mut Graph, curve: Curve, z: (f64, f64)) -> Result<NodeId, BoxError> {
    let c = graph.add(Node::Curve(curve))?;
    Ok(graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(c), z.0, z.1)))?)
}

#[test]
fn a_circle_extruded_is_a_cylinder() -> Result<(), BoxError> {
    let g = grid(|graph| extruded(graph, Curve::circle([0.0, 0.0], 5.0), (0.0, 10.0)))?;
    check(&g, [-16..16, -16..16, -6..26], |p| common::cylinder_distance(p, 5.0, 0.0, 10.0))
}

#[test]
fn a_circle_turned_is_a_torus() -> Result<(), BoxError> {
    let g = grid(|graph| {
        let c = graph.add(Node::Curve(Curve::circle([8.0, 5.0], 3.0)))?;
        Ok(graph.add(Node::Revolution(Revolution::of(Profile::Curve(c))))?)
    })?;
    check(&g, [-28..28, -28..28, -6..26], |[x, y, z]| (x.hypot(y) - 8.0).hypot(z - 5.0) - 3.0)
}

#[test]
fn a_clockwise_circle_gives_the_same_cylinder() -> Result<(), BoxError> {
    let mut clockwise = Curve::circle([0.0, 0.0], 5.0);
    let points: Vec<[f64; 2]> = clockwise.points().iter().map(|[x, y]| [*x, -*y]).collect();
    clockwise = Curve::new(
        clockwise.degree(),
        clockwise.knots().to_vec(),
        points,
        clockwise.weights().to_vec(),
    );
    let g = grid(|graph| extruded(graph, clockwise, (0.0, 10.0)))?;
    check(&g, [-16..16, -16..16, -6..26], |p| common::cylinder_distance(p, 5.0, 0.0, 10.0))
}

/// The signed distance to the box [x0, x1] × [y0, y1] × [z0, z1], by its excess per axis.
fn box_distance(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> f64 {
    let q: Vec<f64> =
        (0..3).map(|k| (p[k] - 0.5 * (lo[k] + hi[k])).abs() - 0.5 * (hi[k] - lo[k])).collect();
    q.iter().map(|c| c.max(0.0).powi(2)).sum::<f64>().sqrt() + q[0].max(q[1]).max(q[2]).min(0.0)
}

#[test]
fn closed_polylines_extruded_have_their_corners() -> Result<(), BoxError> {
    let square = Curve::polyline(vec![[0.0, 0.0], [6.0, 0.0], [6.0, 6.0], [0.0, 6.0], [0.0, 0.0]]);
    let g = grid(|graph| extruded(graph, square, (0.0, 4.0)))?;
    check(&g, [-6..18, -6..18, -6..14], |p| box_distance(p, [0.0, 0.0, 0.0], [6.0, 6.0, 4.0]))?;
    let l =
        vec![[0.0, 0.0], [8.0, 0.0], [8.0, 3.0], [3.0, 3.0], [3.0, 8.0], [0.0, 8.0], [0.0, 0.0]];
    let g = grid(|graph| extruded(graph, Curve::polyline(l), (0.0, 4.0)))?;
    check(&g, [-6..22, -6..22, -6..14], |[x, y, z]| {
        let d = l_distance([x, y]);
        let dz = (-z).max(z - 4.0);
        if d < 0.0 && dz < 0.0 { d.max(dz) } else { d.max(0.0).hypot(dz.max(0.0)) }
    })
}

/// The L's edges written out by hand, each axis-aligned: (along x, fixed coordinate, from,
/// to).
const L_EDGES: [(bool, f64, f64, f64); 6] = [
    (true, 0.0, 0.0, 8.0),
    (false, 8.0, 0.0, 3.0),
    (true, 3.0, 3.0, 8.0),
    (false, 3.0, 3.0, 8.0),
    (true, 8.0, 0.0, 3.0),
    (false, 0.0, 0.0, 8.0),
];

/// The signed distance in the plane to the L: to the nearest edge, each by its excess
/// along the edge and its offset across it; inside if in either rectangle.
fn l_distance([x, y]: [f64; 2]) -> f64 {
    let mut nearest = f64::INFINITY;
    for (along_x, fixed, from, to) in L_EDGES {
        let (s, t) = if along_x { (x, y) } else { (y, x) };
        nearest = nearest.min((from - s).max(s - to).max(0.0).hypot(t - fixed));
    }
    let inside = ((0.0..=8.0).contains(&x) && (0.0..=3.0).contains(&y))
        || ((0.0..=3.0).contains(&x) && (0.0..=8.0).contains(&y));
    if inside { -nearest } else { nearest }
}

/// An acute corner, about 17°, where a one-sided tangent gives the wrong side (worked out
/// first: 1 587 wrong signs in 40 000 points, the pseudo-normal none): the curve's
/// extrusion against the same triangle as a polygon, a path of its own (the even-odd rule
/// and segments' distances).
#[test]
fn an_acute_corner_takes_the_pseudo_normal() -> Result<(), BoxError> {
    let triangle = vec![[0.0, 0.0], [10.0, 0.0], [0.0, 3.0]];
    let mut closed = triangle.clone();
    closed.push([0.0, 0.0]);
    let curved = grid(|graph| extruded(graph, Curve::polyline(closed), (0.0, 4.0)))?;
    let polygon =
        grid(|graph| Ok(graph.add(Node::Extrusion(Extrusion::new(triangle, 0.0, 4.0)))?))?;
    check(&curved, [-6..26, -6..12, -6..14], |p| {
        let v = p.map(|c| (c / H - 0.5).round());
        #[expect(clippy::cast_possible_truncation, reason = "voxel indices of a small box")]
        let v = v.map(|c| c as i32);
        polygon.value_at(v).map_or(f64::NAN, f64::from)
    })
}

/// A closed curve crossing itself, a cubic figure of eight, is refused where its turn is
/// taken, naming the curve, as an extrusion's profile and as a scroll's: measured first
/// (2026-11-02), its extrusion took the wrong sign at 5 600 of 16 384 voxels about it, by up
/// to the band's width. A circle, its control points apart, is evaluated.
#[test]
fn a_curve_crossing_itself_is_refused() -> Result<(), BoxError> {
    let points = [[0.0, 0.0], [2.0, 2.0], [2.0, -2.0], [-2.0, 2.0], [-2.0, -2.0], [0.0, 0.0]];
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0, 3.0, 3.0];
    let eight = Curve::new(3, knots, points.to_vec(), vec![1.0; 6]);
    let settings = Settings::new(H, Settings::DEFAULT_BAND)?;
    for (curve, crosses) in [(eight, true), (Curve::circle([0.0, 0.0], 2.0), false)] {
        let mut graph = Graph::new(Unit::Millimetre);
        let c = graph.add(Node::Curve(curve))?;
        let laws =
            [graph.add(Node::Law(Law::constant(10.0)))?, graph.add(Node::Law(Law::constant(1.0)))?];
        let angles = [Value::Number(0.0), Value::Number(1.0)];
        let shapes = [
            graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(c), 0.0, 1.0)))?,
            graph.add(Node::Scroll(Scroll::new(Profile::Curve(c), laws, 0.0, angles, 1.5)))?,
        ];
        for root in shapes {
            let error = evaluate(&graph, root, &settings).err();
            if crosses {
                assert_eq!(error, Some(EvalError::Crossing { node: c }), "node {root}");
            } else {
                assert_eq!(error, None, "node {root}");
            }
        }
    }
    Ok(())
}
