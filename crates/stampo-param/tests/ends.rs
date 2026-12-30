//! What the graph asks of a spline's ends and of a path's, a scroll's and a twist's
//! (ADR-0012, ADR-0051, ADR-0052): each refused, and taken, at the ends of what it lets
//! through.

use std::error::Error;
use std::f64::consts::TAU;

use stampo_param::{
    Curve, Curve3d, Extrusion, Graph, GraphError, Law, Loft, MeridionalMap, Node, NodeId, OnMap,
    Profile, Requirement, Scroll, Section, Sweep, Unit,
};

type BoxError = Box<dyn Error + Send + Sync>;

fn graph() -> Graph {
    Graph::new(Unit::Millimetre)
}

fn square() -> Profile {
    Profile::Polygon(vec![[0.0, 0.0], [0.1, 0.0], [0.1, 0.1], [0.0, 0.1]])
}

/// Whether `added` was refused for `parameter`, which must be `requirement`.
fn refused(added: &Result<NodeId, GraphError>, parameter: &str, requirement: Requirement) -> bool {
    matches!(added, Err(GraphError::InvalidParameter { parameter: p, requirement: r, .. })
        if *p == parameter && *r == requirement)
}

/// Knots of degree 2 held three times at each end, and twice at most between, are taken, of a
/// curve, of a curve in space and of a law; held otherwise they are refused, by name.
#[test]
fn a_spline_s_knots_are_clamped() {
    let cases: [(&str, &[f64], bool); 8] = [
        ("one span", &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0], true),
        ("a corner", &[0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0], true),
        ("a start of -0 and 0", &[-0.0, 0.0, 0.0, 1.0, 1.0, 1.0], true),
        ("a start held twice", &[0.0, 0.0, 0.5, 1.0, 2.0, 2.0, 2.0], false),
        ("an end held twice", &[0.0, 0.0, 0.0, 1.0, 1.5, 2.0, 2.0], false),
        ("a start held four times", &[0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 2.0], false),
        ("a jump", &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0], false),
        ("no domain", &[0.0, 0.5, 1.0, 1.0, 1.5, 2.0], false),
    ];
    for (what, knots, taken) in cases {
        let count = knots.len() - 3;
        let at = |k: usize| f64::from(u32::try_from(k).unwrap_or(0));
        let weights = vec![1.0; count];
        let plane = (0..count).map(|k| [at(k), at(k * k)]).collect();
        let space = (0..count).map(|k| [at(k), at(k * k), 1.0]).collect();
        let nodes = [
            Node::Curve(Curve::new(2, knots.to_vec(), plane, weights.clone())),
            Node::Curve3d(Curve3d::new(2, knots.to_vec(), space, weights.clone())),
            Node::Law(Law::new(2, knots.to_vec(), (0..count).map(at).collect(), weights)),
        ];
        for node in nodes {
            let kind = node.kind();
            let added = graph().add(node);
            let right =
                if taken { added.is_ok() } else { refused(&added, "knots", Requirement::Clamped) };
            assert!(right, "{what}, a {kind:?}: {added:?}");
        }
    }
}

/// A rectangle and a triangle of degree 1 are taken as profiles whatever two of their knots
/// are, hundredths below 4 whose span's sixteen parts, added up, pass its end by a rounding;
/// their outlines give each knot's own point.
#[test]
fn a_profile_is_taken_whatever_its_knots() -> Result<(), BoxError> {
    let shapes = [
        [[0.0, 0.0], [2.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 0.0]],
        [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0], [0.0, 0.0]],
    ];
    let mut tried = 0;
    for i in 1..400 {
        for j in i + 1..400 {
            let (a, b) = (f64::from(i) / 100.0, f64::from(j) / 100.0);
            if a + (b - a) / 16.0 * 16.0 <= b {
                continue;
            }
            tried += 1;
            for points in shapes {
                let knots = vec![0.0, 0.0, a, b, b + 1.0, b + 2.0, b + 2.0];
                let curve = Curve::new(1, knots, points.to_vec(), vec![1.0; 5]);
                let mut graph = graph();
                let c = graph.add(Node::Curve(curve))?;
                let added = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(c), 0.0, 1.0)));
                assert!(added.is_ok(), "knots {a} and {b}: {added:?}");
            }
        }
    }
    assert!(tried > 1000, "only {tried} pairs of knots whose parts pass the end");
    Ok(())
}

/// A closed profile whose first and last weights differ, its first point divided by one and
/// its last by the other, is taken, whatever the weights: 200 of them.
#[test]
fn a_profile_s_seam_may_have_unlike_weights() -> Result<(), BoxError> {
    let points = [[0.1, 0.0], [1.0, 0.0], [1.0, 1.0], [0.1, 1.0], [0.1, 0.0]];
    let mut apart = 0;
    for k in 1..=200 {
        let knots = vec![0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0];
        let weights = vec![1.0, 1.0, 1.0, 1.0, f64::from(k) * 0.37];
        let curve = Curve::new(1, knots, points.to_vec(), weights);
        let outline = curve.outline().ok_or("no outline")?;
        apart += usize::from(outline.first() != outline.last());
        let mut graph = graph();
        let c = graph.add(Node::Curve(curve))?;
        let added = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(c), 0.0, 1.0)));
        assert!(added.is_ok(), "the last weight {}: {added:?}", f64::from(k) * 0.37);
    }
    assert!(apart > 20, "only {apart} outlines whose ends round apart");
    Ok(())
}

/// A closed path in space of `size`, its first leg on from its last, aslant to every axis, or
/// turned from it by `kink` of its length.
fn ring(size: f64, kink: f64) -> Curve3d {
    let points = [
        [0.0, 0.0, 0.0],
        [1.0, 2.0 + kink, 3.0],
        [-3.0, 4.0, 3.0],
        [-3.0, -4.0, -3.0],
        [-1.0, -2.0, -3.0],
        [0.0, 0.0, 0.0],
    ];
    let points = points.iter().map(|p| p.map(|c| c * size)).collect();
    let knots = vec![0.0, 0.0, 0.0, 0.0, 0.3, 0.6, 1.0, 1.0, 1.0, 1.0];
    Curve3d::new(3, knots, points, vec![1.0; 6])
}

/// A closed path smooth at its seam is taken whatever its size, and one that turns there
/// refused; a twist about it closes where its
/// ends' directions meet, a whole number of turns apart, and not where they do not, however
/// far apart its ends' angles.
#[test]
fn a_closed_path_s_seam_meets() -> Result<(), BoxError> {
    for size in [1.0, 1e200, 1e-200] {
        for (kink, taken) in [(0.0, true), (1e-6, false)] {
            let mut graph = graph();
            let path = graph.add(Node::Curve3d(ring(size, kink)))?;
            let added = graph.add(Node::Sweep(Sweep::new(square(), path, 2.0)));
            let right = if taken {
                added.is_ok()
            } else {
                refused(&added, "path", Requirement::MeetsSmoothly)
            };
            assert!(right, "a path of size {size:e} turning by {kink:e}: {added:?}");
        }
    }
    let twists = [
        (0.0, 0.0, true),
        (0.3, 0.3 + 3.0 * TAU, true),
        (0.3, 0.3 - 1000.0 * TAU, true),
        (0.0, TAU + 1e-8, false),
        (0.0, 3.0, false),
        (1.5e308, -1.5e308, false),
    ];
    for (from, to, taken) in twists {
        let mut graph = graph();
        let path = graph.add(Node::Curve3d(ring(1.0, 0.0)))?;
        let law = graph.add(Node::Law(Law::linear(from, to)))?;
        let added = graph.add(Node::Sweep(Sweep::new(square(), path, 2.0).twisted(law)));
        let right =
            if taken { added.is_ok() } else { refused(&added, "twist", Requirement::WholeTurns) };
        assert!(right, "a twist from {from:e} to {to:e}: {added:?}");
    }
    Ok(())
}

/// A closed path whose control points repeat at its seam meets itself along its first and last
/// legs between two points apart, and is refused where those meet at an angle, or there is none.
#[test]
fn a_seam_of_repeated_points_meets_along_the_legs_between_points_apart() -> Result<(), BoxError> {
    let knots = vec![0.0, 0.0, 0.0, 0.0, 0.2, 0.4, 0.6, 0.8, 1.0, 1.0, 1.0, 1.0];
    let [seam, one, another] = [[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, -1.0, 0.0]];
    let far = [[-1.0, 1.0, 0.0], [-1.0, -1.0, 0.0]];
    let kinked = [0.9, -1.0, 0.0];
    let cases = [
        ("repeated at both ends", [seam, seam, one, far[0], far[1], another, seam, seam], true),
        ("at the start", [seam, seam, one, far[0], far[1], far[1], another, seam], true),
        ("at the end", [seam, one, far[0], far[0], far[1], another, seam, seam], true),
        ("at an angle", [seam, seam, one, far[0], far[1], kinked, seam, seam], false),
        ("one point", [seam; 8], false),
    ];
    for (name, points, taken) in cases {
        let mut g = graph();
        let path = Curve3d::new(3, knots.clone(), points.to_vec(), vec![1.0; 8]);
        let path = g.add(Node::Curve3d(path))?;
        let added = g.add(Node::Sweep(Sweep::new(square(), path, 2.0)));
        let as_said = added.is_ok() || refused(&added, "path", Requirement::MeetsSmoothly);
        assert!(added.is_ok() == taken && as_said, "{name}: {added:?}");
    }
    Ok(())
}

/// A sweep and a loft along a path on a map whose ends meet in space, by the path closing on
/// the map or by its running a full turn about the axis, are refused; along one that stops
/// short of it, or comes back at another height, they are taken.
#[test]
fn a_path_on_a_map_is_open() -> Result<(), BoxError> {
    let line = |to: [f64; 2]| Curve::polyline(vec![[0.5, 0.2], to]);
    let paths = [
        ("a circle", Curve::circle([0.5, 0.0], 0.2), false),
        ("a full turn", line([0.5, 0.2 + TAU]), false),
        ("two turns back", line([0.5, 0.2 - 2.0 * TAU]), false),
        ("most of a turn", line([0.5, 6.0]), true),
        ("a turn that climbs", line([0.7, 0.2 + TAU]), true),
    ];
    for (what, curve, taken) in paths {
        let mut graph = graph();
        let meridian = graph.add(Node::Curve(Curve::polyline(vec![[5.0, 0.0], [5.0, 5.0]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(meridian)))?;
        let curve = graph.add(Node::Curve(curve))?;
        let path = graph.add(Node::OnMap(OnMap::new(map, curve)))?;
        let sections = vec![Section::new(0.0, square()), Section::new(1.0, square())];
        for node in [
            Node::Sweep(Sweep::new(square(), path, 2.0)),
            Node::Loft(Loft::new(path, sections, 2.0)),
        ] {
            let added = graph.add(node);
            let right =
                if taken { added.is_ok() } else { refused(&added, "path", Requirement::Open) };
            assert!(right, "{what}: {added:?}");
        }
    }
    Ok(())
}

/// A scroll of a full turn is taken from any angle, 2π added to it being rounded: 1000 of
/// them; one a millionth past a full turn is not.
#[test]
fn a_scroll_turns_fully_from_any_angle() -> Result<(), BoxError> {
    let mut graph = graph();
    let laws =
        [graph.add(Node::Law(Law::constant(5.0)))?, graph.add(Node::Law(Law::constant(1.0)))?];
    let mut turned = |from: f64, turn: f64| {
        let angles = [from.into(), (from + turn).into()];
        graph.add(Node::Scroll(Scroll::new(square(), laws, 0.0, angles, 2.0)))
    };
    for k in -500..500 {
        let from = f64::from(k) * 0.01;
        assert!(turned(from, TAU).is_ok(), "a full turn from {from}");
        let past = turned(from, TAU + 1e-6);
        assert!(refused(&past, "to", Requirement::AtMostATurn), "past a turn from {from}");
    }
    Ok(())
}

/// What a curve is used for: a profile, a path in space, a path on a map and a map's meridian.
fn used(
    graph: &mut Graph,
    points: &[[f64; 2]],
    knots: &[f64],
    weights: &[f64],
) -> [Result<NodeId, GraphError>; 4] {
    let degree = u32::try_from(knots.len() - points.len() - 1).unwrap_or(0);
    let add = |graph: &mut Graph| {
        graph.add(Node::Curve(Curve::new(
            degree,
            knots.to_vec(),
            points.to_vec(),
            weights.to_vec(),
        )))
    };
    let space = points.iter().map(|[x, y]| [*x, *y, 1.0]).collect();
    let space = Curve3d::new(degree, knots.to_vec(), space, weights.to_vec());
    let profile = add(graph)
        .and_then(|c| graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(c), 0.0, 1.0))));
    let line = graph.add(Node::Curve(Curve::polyline(vec![[1.0, 0.0], [2.0, 0.0]])));
    let map = line.and_then(|c| graph.add(Node::MeridionalMap(MeridionalMap::new(c))));
    let on = map.and_then(|m| add(graph).and_then(|c| graph.add(Node::OnMap(OnMap::new(m, c)))));
    let meridian = add(graph).and_then(|c| graph.add(Node::MeridionalMap(MeridionalMap::new(c))));
    [profile, graph.add(Node::Curve3d(space)), on, meridian]
}

/// A profile and a path whose neighbouring parameters lie farther apart on it than 2⁻²⁴ of its
/// size are refused, for weights too far apart in a span or a span too narrow beside its knots;
/// a meridian, read from its spans' own ends, is taken, and so is a narrow span of a short part.
#[test]
fn a_curve_its_parameter_cannot_tell_the_points_of_is_refused() -> Result<(), BoxError> {
    let square = [[1.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
    let short = [[1.0, 0.0], [2.0, 0.0], [2.0, 1e-7], [1.0, 1.0], [1.0, 0.0]];
    let even = [0.0, 0.0, 0.25, 0.5, 0.75, 1.0, 1.0];
    let narrow = |by: f64| [0.0, 0.0, 0.25, 0.5, 0.5 + by, 1.0, 1.0];
    let one = [1.0; 5];
    let weighed = |w: f64| [1.0, 1.0, w, 1.0, 1.0];
    let cases = [
        ("even", square, even, one, true),
        ("weights 10^7 apart", square, even, weighed(1e-7), true),
        ("weights 10^9 apart", square, even, weighed(1e-9), false),
        ("weights 10^9 apart the other way", square, even, weighed(1e9), false),
        ("weights 10^300 apart", square, even, weighed(1e-300), false),
        ("a span of 10^-8", square, narrow(1e-8), one, true),
        ("a span of 10^-9", square, narrow(1e-9), one, false),
        // The third side is the short one's now: its span is the one from knot 0.25.
        (
            "a span of 10^-10, short",
            short,
            [0.0, 0.0, 0.25, 0.25 + 1e-10, 0.5, 1.0, 1.0],
            one,
            true,
        ),
    ];
    for (name, points, knots, weights, taken) in cases {
        let mut g = graph();
        let [profile, space, on, meridian] = used(&mut g, &points, &knots, &weights);
        let right = |added: &Result<NodeId, GraphError>, parameter: &str| {
            if taken { added.is_ok() } else { refused(added, parameter, Requirement::Resolved) }
        };
        assert!(right(&profile, "profile"), "{name}: a profile {profile:?}");
        assert!(right(&space, "points"), "{name}: in space {space:?}");
        assert!(right(&on, "curve"), "{name}: on a map {on:?}");
        assert!(meridian.is_ok(), "{name}: a meridian {meridian:?}");
    }
    Ok(())
}

/// Knots farther apart than the largest float are refused, of a law, a curve and one in space.
#[test]
fn knots_over_more_than_the_floats_are_refused() -> Result<(), BoxError> {
    for (end, taken) in [(8e307, true), (1e308, false)] {
        let knots = vec![-end, -end, end, end];
        let mut g = graph();
        let law = g.add(Node::Law(Law::new(1, knots.clone(), vec![1.0, 2.0], vec![1.0; 2])));
        let points = vec![[1.0, 0.0], [2.0, 0.0]];
        let plane = g.add(Node::Curve(Curve::new(1, knots.clone(), points, vec![1.0; 2])));
        let points = vec![[1.0, 0.0, 0.0], [2.0, 0.0, 0.0]];
        let space = g.add(Node::Curve3d(Curve3d::new(1, knots, points, vec![1.0; 2])));
        for added in [law, plane, space] {
            let right = if taken {
                added.is_ok()
            } else {
                refused(&added, "range of the knots", Requirement::Finite)
            };
            assert!(right, "knots to {end:e}: {added:?}");
        }
    }
    Ok(())
}
