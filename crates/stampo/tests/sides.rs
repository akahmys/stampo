//! Which side of a closed curve a point lies on where its nearest point is a corner, a cusp, at a
//! knot or within a span, or control points repeated (ARCHITECTURE.md §4.1, ADR-0012), against the
//! even-odd rule on a fine polyline through the curve and against distances by hand (TESTING.md
//! T8); and the field's slope there against its differences (ADR-0055).

use std::error::Error;
use std::f64::consts::TAU;

use stampo::internal::{orientation, sdf, signed_distance};
use stampo::{Settings, curve, sensitivity};
use stampo_param::{
    Curve, Curve3d, Extrusion, Formula, Graph, Loft, Node, NodeId, Parameter, Profile, Section,
    Transform, Unit, Value,
};

type BoxError = Box<dyn Error + Send + Sync>;

/// The polyline's points through a curve, evenly along its parameter.
const FINE: u32 = 3000;

/// How near the polyline a point is not compared, in the curve's size: above its chords' sag.
const NEAR: f64 = 1e-3;

/// A curve of `degree` whose spans each end at a knot held `degree` times.
fn bezier(degree: u32, points: &[[f64; 2]], weights: Vec<f64>) -> Curve {
    let p = usize::try_from(degree).unwrap_or(1);
    let spans = (points.len() - 1) / p;
    let inner = (1..spans).flat_map(|k| vec![k; p]);
    let knots = std::iter::repeat_n(0, p + 1).chain(inner).chain(vec![spans; p + 1]);
    let knots = knots.map(|k| f64::from(u32::try_from(k).unwrap_or(0))).collect();
    Curve::new(degree, knots, points.to_vec(), weights)
}

/// A solid whose tip, a cusp at a knot, is at (0, 2), up from it.
fn spike() -> Curve {
    let p = [[1.0, 0.0], [0.0, 0.0], [0.0, 2.0], [0.0, 0.0], [-1.0, 0.0]];
    let q = [[-0.5, -0.5], [0.0, -1.0], [0.5, -0.5], [1.0, 0.0]];
    bezier(2, &[&p[..], &q[..]].concat(), vec![1.0; 9])
}

/// A solid about a crack whose tip, the same cusp, is inside it.
fn crack() -> Curve {
    let p = [[1.0, 0.0], [0.0, 0.0], [0.0, 2.0], [0.0, 0.0], [-1.0, 0.0], [-5.0, 0.0]];
    let q = [[-5.0, 4.0], [-5.0, 8.0], [0.0, 8.0], [5.0, 8.0], [5.0, 4.0], [5.0, 0.0], [1.0, 0.0]];
    bezier(2, &[&p[..], &q[..]].concat(), vec![1.0; 13])
}

/// A solid whose tip, a cusp within its first span, is at (5, 7.5), up from it.
fn cusped() -> Curve {
    let p = [[0.0, 0.0], [10.0, 10.0], [0.0, 10.0], [10.0, 0.0], [8.3, -3.0], [6.7, -6.0]];
    let q = [[5.0, -10.0], [3.3, -6.0], [1.7, -3.0], [0.0, 0.0]];
    bezier(3, &[&p[..], &q[..]].concat(), vec![1.0; 10])
}

/// A drop whose corner, at (6, 0), has control points repeated on both its sides.
fn drop() -> Curve {
    let p = vec![[6.0, 0.0], [6.0, 0.0], [-3.0, 5.0], [-3.0, -5.0], [6.0, 0.0], [6.0, 0.0]];
    let knots = vec![0.0, 0.0, 0.0, 0.0, 0.3, 0.7, 1.0, 1.0, 1.0, 1.0];
    Curve::new(3, knots, p, vec![1.0; 6])
}

/// A leaf whose corner, at (0, 0), has control points repeated on one side, of uneven weights.
fn leaf() -> Curve {
    let p = [[0.0, 0.0], [0.0, 0.0], [8.0, -1.0], [8.0, 9.0], [4.0, 5.0], [1.0, 1.5], [0.0, 0.0]];
    bezier(6, &p, vec![1.0, 3.0, 1.0, 0.5, 1.0, 2.0, 1.0])
}

/// A curve of the greatest degree, its weights uneven, a corner where it closes.
fn greatest() -> Curve {
    let at = |k: u32| {
        let (sin, cos) = (TAU * f64::from(k % 25) / 25.0).sin_cos();
        let r = if (k % 25).is_multiple_of(2) { 6.0 } else { 4.0 };
        [r * cos, r * sin]
    };
    let weights = (0..=25).map(|k| if k % 3 == 0 { 5.0 } else { 0.7 }).collect();
    bezier(25, &(0..=25).map(at).collect::<Vec<_>>(), weights)
}

/// `curve` scaled by `s` about the origin, then moved by `by`, run the other way if `back`.
fn placed(curve: &Curve, s: f64, by: [f64; 2], back: bool) -> Curve {
    let mut points: Vec<[f64; 2]> =
        curve.points().iter().map(|[x, y]| [s * x + by[0], s * y + by[1]]).collect();
    let (mut knots, mut weights) = (curve.knots().to_vec(), curve.weights().to_vec());
    if back {
        let last = knots.last().copied().unwrap_or(0.0);
        points.reverse();
        weights.reverse();
        knots = knots.iter().rev().map(|k| last - k).collect();
    }
    Curve::new(curve.degree(), knots, points, weights)
}

fn shapes() -> Vec<(&'static str, Curve)> {
    vec![
        ("spike", spike()),
        ("crack", crack()),
        ("cusp within a span", cusped()),
        ("corner of points repeated on both sides", drop()),
        ("corner of points repeated on one side", leaf()),
        ("greatest degree", greatest()),
    ]
}

/// At points all about each shape, run either way, at the origin and a tenth of its size at 10⁸,
/// the sign is the even-odd rule's on the fine polyline, and the distance the polyline's.
#[test]
fn a_point_s_side_is_a_fine_polyline_s() -> Result<(), BoxError> {
    for (name, shape) in shapes() {
        for (s, by, back) in
            [(1.0, [0.0; 2], false), (1.0, [0.0; 2], true), (0.1, [1e8, -1e8], false)]
        {
            let c = placed(&shape, s, by, back);
            let last = c.knots().last().copied().ok_or("no knots")?;
            let fine = (0..FINE)
                .map(|k| curve::point(&c, last * f64::from(k) / f64::from(FINE)))
                .collect::<Result<Vec<_>, _>>()?;
            let turn = orientation(&c)?;
            assert!(c.is_closed(), "{name}");
            let mut sides = [0; 2];
            // A grid a quarter past the curve's own box, off its symmetries.
            let edge = |c: usize, pick: fn(f64, f64) -> f64, from: f64| {
                fine.iter().map(|p| p[c]).fold(from, pick)
            };
            let boxed = [0, 1]
                .map(|c| [edge(c, f64::min, f64::INFINITY), edge(c, f64::max, f64::NEG_INFINITY)]);
            for k in 0..441 {
                let at = |k: u32, [lo, hi]: [f64; 2]| {
                    lo + (hi - lo) * (1.5 * (f64::from(k) + 0.137) / 20.0 - 0.25)
                };
                let q = [at(k % 21, boxed[0]), at(k / 21, boxed[1])];
                let near = fine.iter().map(|p| (p[0] - q[0]).hypot(p[1] - q[1]));
                let near = near.fold(f64::INFINITY, f64::min);
                if near < 10.0 * s * NEAR {
                    continue;
                }
                let inside = sdf::polygon(q, &fine) < 0.0;
                let d = signed_distance(&c, q, turn)?;
                assert_eq!(d < 0.0, inside, "{name}, {s}, {back}: {d} at {q:?}");
                assert!((d.abs() - near).abs() < 0.02 * s, "{name}: {d} for {near} at {q:?}");
                sides[usize::from(inside)] += 1;
            }
            assert!(sides.iter().all(|n| *n > 10), "{name}: {sides:?} outside and inside");
        }
    }
    Ok(())
}

/// Straight on past each tip and corner the distance is the way gone, outside but past the
/// crack's, inside it.
#[test]
fn past_a_tip_the_distance_is_the_way_gone() -> Result<(), BoxError> {
    let tips = [
        ("spike", spike(), [0.0, 2.0], [0.0, 1.0], 1.0),
        ("crack", crack(), [0.0, 2.0], [0.0, 1.0], -1.0),
        ("cusp within a span", cusped(), [5.0, 7.5], [0.0, 1.0], 1.0),
        ("both sides repeated", drop(), [6.0, 0.0], [1.0, 0.0], 1.0),
        ("one side repeated", leaf(), [0.0, 0.0], [-0.8, -0.6], 1.0),
    ];
    for (name, shape, tip, way, side) in tips {
        for back in [false, true] {
            let c = placed(&shape, 1.0, [0.0; 2], back);
            for far in [1e-6, 1e-3, 0.5, 1.5] {
                let q = [tip[0] + far * way[0], tip[1] + far * way[1]];
                let d = signed_distance(&c, q, orientation(&c)?)?;
                assert!((d - side * far).abs() < 1e-12, "{name}, {back}: {d}, {far} past it");
            }
        }
    }
    Ok(())
}

/// The field of `curve` extruded, at `x`, and its derivative as `x` moves along `d`: the shape
/// moved by −p·d.
fn along(curve: &Curve, x: [f64; 3], d: [f64; 3]) -> Result<[f64; 2], BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let c = g.add(Node::Curve(curve.clone()))?;
    let solid = g.add(Node::Extrusion(Extrusion::of(Profile::Curve(c), -100.0, 100.0)))?;
    let p = g.add(Node::Parameter(Parameter::new("p", 0.0)))?;
    let mut by: [Value; 3] = [0.0; 3].map(Value::Number);
    for (i, (by, d)) in by.iter_mut().zip(d).enumerate() {
        let formula = Formula::new(&format!("f{i}"), &format!("{:?} * p", -d), vec![p])?;
        *by = Value::Scalar(g.add(Node::Formula(formula))?);
    }
    let moved = g.add(Node::Transform(Transform::new(solid).moved(by)))?;
    let found = sensitivity(&g, moved, &Settings::new(1.0, 3)?, p, &[x])?;
    let found = found.first().ok_or("no point")?;
    Ok([found.value, found.derivative])
}

/// The slope on a corner whose control points repeat, and past it and the cusps, either way
/// along several directions, is the field's own difference on that side.
#[test]
fn a_slope_at_and_past_a_corner_is_the_field_s_difference() -> Result<(), BoxError> {
    const STEP: f64 = 1e-6;
    let at = [
        ("on both sides'", drop(), [6.0, 0.0]),
        ("past both sides'", drop(), [7.0, 0.3]),
        ("on one side's", leaf(), [0.0, 0.0]),
        ("past one side's", leaf(), [-0.7, -0.4]),
        ("past a spike", spike(), [0.1, 2.5]),
        ("past a crack", crack(), [0.1, 2.5]),
        ("past a cusp within a span", cusped(), [5.1, 8.5]),
    ];
    for (name, shape, [x, y]) in at {
        for k in 0..8 {
            let (sin, cos) = (0.2 + TAU * f64::from(k) / 8.0).sin_cos();
            let (from, way) = ([x, y, 0.0], [cos, sin, 0.0]);
            let [before, slope] = along(&shape, from, way)?;
            let [after, _] = along(&shape, [x + STEP * cos, y + STEP * sin, 0.0], [0.0; 3])?;
            let want = (after - before) / STEP;
            assert!((slope - want).abs() < 1e-3, "{name}, {way:?}: {slope} instead of {want}");
        }
    }
    Ok(())
}

/// A circle's polygon of radius 0.1 about a hundred points 10⁸ off turns as it is run, either way,
/// and a loft of two, which refuses sections turning apart, takes them.
#[test]
fn a_small_polygon_far_off_turns_as_it_is_run() -> Result<(), BoxError> {
    for k in 0..100 {
        let (sin, cos) = (0.37 * f64::from(k)).sin_cos();
        let round = |r: f64, way: f64| -> Vec<[f64; 2]> {
            let at = |i: u32| (way * TAU * f64::from(i) / 12.0).sin_cos();
            (0..12).map(at).map(|(s, c)| [1e8 * cos + r * c, 1e8 * sin + r * s]).collect()
        };
        for way in [1.0, -1.0] {
            let turn = sdf::turn(&round(0.1, way));
            assert!((turn - way).abs() < 0.5, "{k}: turns {turn} run {way}");
        }
        let mut g = Graph::new(Unit::Millimetre);
        let path = Curve3d::polyline(vec![[0.0; 3], [0.0, 0.0, 10.0]]);
        let path: NodeId = g.add(Node::Curve3d(path))?;
        let section = |at: f64, r: f64| Section::new(at, Profile::Polygon(round(r, 1.0)));
        let loft = Loft::new(path, vec![section(0.0, 0.1), section(1.0, 0.13)], 1.0);
        let loft = stampo::internal::sweep::Swept::loft(&g, &loft);
        assert!(loft.is_ok(), "{k}: {:?}", loft.err());
    }
    Ok(())
}
