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
use brodo::tree::Axis;
use stampo::{Settings, Unit, evaluate, faces_at};
use stampo_param::{Curve, Extrusion, Graph, Node, NodeId, Profile, Revolution};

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

/// `curve` moved so that a point on a multiple of the voxel size is a voxel's centre.
fn centred(curve: Curve) -> Curve {
    let points = curve.points().iter().map(|p| p.map(|c| c + 0.5 * H)).collect();
    Curve::new(curve.degree(), curve.knots().to_vec(), points, curve.weights().to_vec())
}

/// The closed curves through `corners`, moved as [`centred`] does: a polyline, and one of
/// quadratic spans bent out by 10⁻⁹ mm, no edge of it straight.
fn straight_and_bent(corners: &[[f64; 2]]) -> [Curve; 2] {
    let [mut straight, mut bent] = [Vec::new(), Vec::new()];
    let mut knots = vec![0.0; 3];
    for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
        let out = 1e-9 / ex.hypot(ey);
        let middle = [f64::midpoint(a[0], b[0]) + out * ey, f64::midpoint(a[1], b[1]) - out * ex];
        straight.push(*a);
        bent.extend([*a, middle]);
        knots.extend([knots.last().copied().unwrap_or(0.0) + 1.0; 2]);
    }
    straight.extend(corners.first().copied());
    bent.extend(corners.first().copied());
    knots.extend(knots.last().copied());
    let count = bent.len();
    [Curve::polyline(straight), Curve::new(2, knots, bent, vec![1.0; count])].map(centred)
}

/// The value at the voxel whose centre [`centred`] moves `at` to, in the plane's middle.
fn value_on(grid: &Grid<f32>, at: [f64; 2]) -> Result<f32, BoxError> {
    #[expect(clippy::cast_possible_truncation, reason = "a multiple of the voxel size")]
    let [x, y] = at.map(|c| (c / H).round() as i32);
    let value = grid.value_at([x, y, 0])?;
    assert!(value.abs() < 1e-30, "{at:?}: {value} on the surface");
    Ok(value)
}

/// A voxel's centre on an L's corner, five turning outwards and one inwards, is signed as the
/// L is where it moves to along the first direction of ADR-0044, (1, √2) in the plane: each
/// quarter turn of the L, each way round, its edges straight and bent.
#[test]
fn a_corner_on_the_lattice_is_signed_by_both_its_sides() -> Result<(), BoxError> {
    let l = [[0.0, 0.0], [8.0, 0.0], [8.0, 3.0], [3.0, 3.0], [3.0, 8.0], [0.0, 8.0]];
    let turned = |q: [f64; 2], n: i32| (0..n).fold(q, |[x, y], _| [-y, x]);
    let [mut inside, mut outside] = [0; 2];
    for (quarters, reversed) in (0..4).flat_map(|k| [(k, false), (k, true)]) {
        let mut corners = l.map(|q| turned(q, quarters));
        if reversed {
            corners.reverse();
        }
        for curve in straight_and_bent(&corners) {
            let degree = curve.degree();
            let grid = grid(|graph| extruded(graph, curve, (-1.1, 1.1)))?;
            for [x, y] in corners {
                let moved = turned([x + 1e-6, y + 1e-6 * 2.0_f64.sqrt()], 4 - quarters);
                let within = l_distance(moved) < 0.0;
                let found = value_on(&grid, [x, y])? < 0.0;
                assert_eq!(found, within, "({x}, {y}) of degree {degree}, {quarters} quarters");
                inside += u32::from(within);
                outside += u32::from(!within);
            }
        }
    }
    assert!(inside > 0 && outside > 0, "{inside} corners inside, {outside} outside");
    Ok(())
}

/// A voxel's centre on a circle's knot, where its quarters meet smoothly, is on it exactly,
/// and signed by its normal along the same direction: two inside, two outside.
#[test]
fn a_smooth_knot_on_the_lattice_is_signed_by_its_normal() -> Result<(), BoxError> {
    let circle = centred(Curve::circle([0.0, 0.0], 4.0));
    let grid = grid(|graph| extruded(graph, circle, (-1.1, 1.1)))?;
    for (at, inside) in
        [([4.0, 0.0], false), ([0.0, 4.0], false), ([-4.0, 0.0], true), ([0.0, -4.0], true)]
    {
        assert_eq!(value_on(&grid, at)? < 0.0, inside, "{at:?}");
    }
    Ok(())
}

/// The face at a point past a corner is the side starting there, and a turned profile's edge
/// on the axis is none, however near: a rectangle as a polyline and, turned, as a polygon too.
#[test]
fn a_face_is_a_side_off_the_axis_the_one_starting_at_a_corner() -> Result<(), BoxError> {
    let corners = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]];
    let settings = Settings::new(H, Settings::DEFAULT_BAND)?;
    let mut graph = Graph::new(Unit::Millimetre);
    let closed = corners.iter().chain(corners.first()).copied().collect();
    let curve = graph.add(Node::Curve(Curve::polyline(closed)))?;
    let box_ = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(curve), -2.0, 2.0)))?;
    let past = [[4.3, -0.3, 0.1], [4.3, 3.3, 0.1], [-0.3, 3.3, 0.1]];
    for (k, name) in (1..4).zip(faces_at(&graph, box_, &settings, &past)?) {
        let side = name.as_ref().is_some_and(|name| name.ends_with(&format!(":side {k}")));
        assert!(side, "past corner {k}: {name:?}");
    }
    for profile in [Profile::Polygon(corners.to_vec()), Profile::Curve(curve)] {
        let turned = graph.add(Node::Revolution(Revolution::of(profile)))?;
        let names = faces_at(&graph, turned, &settings, &[[0.1, 0.0, 1.3]])?;
        let bottom = names.iter().flatten().filter(|name| name.ends_with(":edge 0")).count();
        assert_eq!(bottom, 1, "by the axis: {names:?}");
    }
    Ok(())
}

/// A grid's values and its Hermite data's fractions and normals, their bits in order.
type Bits = (Vec<u32>, Vec<Option<[u32; 4]>>);

/// The bits of the solid `root` of `graph`.
fn bits(graph: &Graph, root: NodeId) -> Result<Bits, BoxError> {
    let settings = Settings::new(H, Settings::DEFAULT_BAND)?;
    let sdf = evaluate(graph, root, &settings.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?)?;
    let (topology, field) = (sdf.grid.topology(), sdf.grid.field());
    let mut values = Vec::new();
    for n in topology.leaf_numbers() {
        values.extend(topology.leaf_origin(n)?.map(i32::cast_unsigned));
        values.extend(field.leaf(topology, n)?.iter().map(|v| v.to_bits()));
    }
    let set = sdf.hermite.as_ref().ok_or("no Hermite data")?;
    let mut crossings = Vec::new();
    for n in set.topology().leaf_numbers() {
        for axis in [Axis::X, Axis::Y, Axis::Z] {
            crossings.extend((0..512).map(|place| {
                let c = set.crossings().get(n, axis, place)?;
                let [x, y, z] = c.normal.map(f32::to_bits);
                Some([c.fraction.to_bits(), x, y, z])
            }));
        }
    }
    Ok((values, crossings))
}

/// A closed polyline makes the solid its polygon makes, bit for bit, its crossings too: a
/// star, extruded and turned, each way round, its vertices off the lattice (ADR-0012,
/// amended 2026-12-27).
#[test]
fn a_polyline_is_evaluated_as_its_polygon() -> Result<(), BoxError> {
    let star: Vec<[f64; 2]> = (0..10)
        .map(|k| {
            let r = if k % 2 == 0 { 4.0 } else { 2.0 };
            let t = std::f64::consts::TAU * (f64::from(k) + 0.3) / 10.0;
            [6.53 + r * t.cos(), 0.07 + r * t.sin()]
        })
        .collect();
    for reversed in [false, true] {
        let mut points = star.clone();
        if reversed {
            points.reverse();
        }
        let closed = points.iter().chain(points.first()).copied().collect();
        let mut graph = Graph::new(Unit::Millimetre);
        let curve = graph.add(Node::Curve(Curve::polyline(closed)))?;
        let forms = [Profile::Polygon(points), Profile::Curve(curve)];
        let extruded = forms.clone().map(|p| Node::Extrusion(Extrusion::of(p, -2.03, 3.11)));
        let turned = forms.map(|p| Node::Revolution(Revolution::of(p)));
        for [polygon, polyline] in [extruded, turned] {
            let polygon = graph.add(polygon)?;
            let polyline = graph.add(polyline)?;
            let (a, b) = (bits(&graph, polygon)?, bits(&graph, polyline)?);
            let crossings = a.1.iter().flatten().count();
            assert!(crossings > 500, "{crossings} crossings");
            assert!(a == b, "a polyline's bits are not its polygon's, reversed: {reversed}");
        }
    }
    Ok(())
}

/// A spool: a profile along the axis from z = 0 to 1 and from 3 to 4, a cavity of radius 1
/// between them, open to nothing. As a polygon and as a closed polyline, its distance is the
/// nearest of its edges off the axis, negative within (ADR-0012, amended 2026-12-27).
#[test]
fn a_profile_of_two_runs_along_the_axis_is_evaluated() -> Result<(), BoxError> {
    let spool = vec![
        [0.0, 0.0],
        [3.0, 0.0],
        [3.0, 4.0],
        [0.0, 4.0],
        [0.0, 3.0],
        [1.0, 3.0],
        [1.0, 1.0],
        [0.0, 1.0],
    ];
    let mut closed = spool.clone();
    closed.push([0.0, 0.0]);
    let reference = |[x, y, z]: [f64; 3]| {
        let rho = x.hypot(y);
        // The solid cylinder less the cavity: the nearer face decides inside the wall, and
        // the corner's edge past two of them.
        let rect = |r: f64, a: f64, b: f64| {
            let (d, e) = (rho - r, (a - z).max(z - b));
            d.max(e).min(0.0) + d.max(0.0).hypot(e.max(0.0))
        };
        rect(3.0, 0.0, 4.0).max(-rect(1.0, 1.0, 3.0))
    };
    let polygon = grid(|g| Ok(g.add(Node::Revolution(Revolution::new(spool)))?))?;
    let polyline = grid(|g| {
        let c = g.add(Node::Curve(Curve::polyline(closed)))?;
        Ok(g.add(Node::Revolution(Revolution::of(Profile::Curve(c))))?)
    })?;
    for made in [polygon, polyline] {
        check(&made, [-9..9, -9..9, -3..11], reference)?;
    }
    Ok(())
}
