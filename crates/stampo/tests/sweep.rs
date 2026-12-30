//! Sweeps (ARCHITECTURE.md §4.1, ADR-0051) against fields worked out another way (TESTING.md
//! T8), at every voxel of a box holding the band, background and tiles included:
//!
//! - a circle of radius 2.2 along a straight `Curve3d` from z = 0.3 to 9.7: the cylinder;
//! - a circle of radius 2 along a quarter circle of radius 10 about z, a `Curve3d` and an
//!   `OnMap` of a horizontal arc, unscaled: the quarter torus capped by the planes x = 0 and
//!   y = 0, by its closed form, within the turn less the distance to the nearer end disc;
//! - the same circle along the closed `Curve3d` circle of radius 10: the torus;
//! - a rectangle along a straight path, scaled by 1.5 and turned by π/6 all along: the
//!   extrusion of the rectangle so placed; scaled from 1 to 2 and turned a quarter turn along
//!   the way: inside where turned back and scaled down it is within the rectangle;
//! - a circle scaled from 1 to 10 along a straight path 4 long, needing a Lipschitz constant
//!   above 1, declaring 4: against the same sweep at L = 1 with a band of 24 voxels, its
//!   values clamped to the band, and inside within the cone;
//! - a square along a helix of Q33's, its interior negative all along, which the end
//!   planes' excess Q33 measured with is not: its path's own points; a rectangle along it,
//!   inside where the helix's rotation-minimizing frame in closed form puts it;
//! - a rectangle along a closed trefoil, its field not jumping at its seam.
//!
//! A closed path is refused where its ends meet at an angle, its scale differs at its ends
//! or its twist is not a whole number of turns (ADR-0051).

/// What the tests share.
pub mod common;

use common::clamped;

use std::error::Error;
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, TAU};

use brodo::grid::Grid;
use stampo::{Settings, Unit, evaluate, faces_at, sensitivity};
use stampo_param::{
    Curve, Curve3d, Cylinder, Extrusion, Graph, GraphError, Law, MeridionalMap, Node, NodeId,
    OnMap, Parameter, Profile, Requirement, Sweep, Transform, Value,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 1.0;
const BAND: f64 = 3.0 * H;

fn grid(graph: &Graph, root: NodeId) -> Result<Grid<f32>, BoxError> {
    Ok(evaluate(graph, root, &Settings::new(H, Settings::DEFAULT_BAND)?)?.grid)
}

/// Compares `got` with `want` at every voxel of the box, counting those within the band.
fn check(
    got: &Grid<f32>,
    lo: [i32; 3],
    hi: [i32; 3],
    want: impl Fn([i32; 3]) -> Option<f32>,
) -> Result<usize, BoxError> {
    let mut near = 0;
    for z in lo[2]..hi[2] {
        for y in lo[1]..hi[1] {
            for x in lo[0]..hi[0] {
                let v = [x, y, z];
                let Some(w) = want(v) else { continue };
                let g = got.value_at(v)?;
                assert!((g - w).abs() <= 2e-6, "{v:?}: {g} instead of {w}");
                if f64::from(w).abs() < BAND {
                    near += 1;
                }
            }
        }
    }
    Ok(near)
}

fn centre(v: [i32; 3]) -> [f64; 3] {
    v.map(|i| (f64::from(i) + 0.5) * H)
}

/// A quarter circle of radius `r` about z at height 0, from (r, 0, 0) to (0, r, 0).
fn quarter(r: f64) -> Curve3d {
    Curve3d::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        vec![[r, 0.0, 0.0], [r, r, 0.0], [0.0, r, 0.0]],
        vec![1.0, FRAC_1_SQRT_2, 1.0],
    )
}

/// The full circle of radius `r` about z at height 0, four rational quarters, closed.
fn full_circle(r: f64) -> Curve3d {
    let w = FRAC_1_SQRT_2;
    Curve3d::new(
        2,
        vec![0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0],
        vec![
            [r, 0.0, 0.0],
            [r, r, 0.0],
            [0.0, r, 0.0],
            [-r, r, 0.0],
            [-r, 0.0, 0.0],
            [-r, -r, 0.0],
            [0.0, -r, 0.0],
            [r, -r, 0.0],
            [r, 0.0, 0.0],
        ],
        vec![1.0, w, 1.0, w, 1.0, w, 1.0, w, 1.0],
    )
}

/// The quarter torus of a circle of radius 2 about the quarter circle of radius 10, capped
/// by the planes y = 0 at its start and x = 0 at its end: its closed form, where the point
/// is not past both ends at once.
fn quarter_torus([x, y, z]: [f64; 3]) -> Option<f64> {
    let tube = |a: f64, b: f64| (a - 10.0).hypot(b) - 2.0;
    let join = |d: f64, e: f64| if d > 0.0 && e > 0.0 { d.hypot(e) } else { d.max(e) };
    match (x > 0.0, y > 0.0) {
        (true, true) => {
            let to_start = y.hypot(tube(x, z).max(0.0));
            let to_end = x.hypot(tube(y, z).max(0.0));
            Some(join(tube(x.hypot(y), z), -to_start.min(to_end)))
        }
        (true, false) => Some(join(tube(x, z), -y)),
        (false, true) => Some(join(tube(y, z), -x)),
        (false, false) => None,
    }
}

#[test]
fn a_straight_sweep_of_a_circle_is_a_cylinder() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 2.2)))?;
    let path =
        graph.add(Node::Curve3d(Curve3d::polyline(vec![[0.0, 0.0, 0.3], [0.0, 0.0, 9.7]])))?;
    let root = graph.add(Node::Sweep(Sweep::new(Profile::Curve(circle), path, 1.0)))?;
    let mut reference = Graph::new(Unit::Millimetre);
    let cylinder = reference.add(Node::Cylinder(Cylinder::new(2.2, 0.3, 9.7)))?;
    let want = grid(&reference, cylinder)?;
    let near = check(&grid(&graph, root)?, [-7, -7, -5], [7, 7, 15], |v| want.value_at(v).ok())?;
    assert!(near > 500, "{near} voxels within the band");
    Ok(())
}

#[test]
fn a_quarter_arc_sweep_is_a_quarter_torus_along_either_kind_of_path() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 2.0)))?;
    let arc = graph.add(Node::Curve3d(quarter(10.0)))?;
    // The meridian ρ = 10 from z = −5 to 5: m′ = (z + 5)/10, so z = 0 at m′ = 0.5.
    let meridian = graph.add(Node::Curve(Curve::polyline(vec![[10.0, -5.0], [10.0, 5.0]])))?;
    let map = graph.add(Node::MeridionalMap(MeridionalMap::new(meridian)))?;
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.5, 0.0], [0.5, FRAC_PI_2]])))?;
    let on_map = graph.add(Node::OnMap(OnMap::new(map, line)))?;
    for path in [arc, on_map] {
        let root = graph.add(Node::Sweep(Sweep::new(Profile::Curve(circle), path, 1.0)))?;
        let want = |v| quarter_torus(centre(v)).map(|d| clamped(BAND, d));
        let near = check(&grid(&graph, root)?, [-6, -6, -6], [16, 16, 6], want)?;
        assert!(near > 1000, "path {path}: {near} voxels within the band");
    }
    Ok(())
}

/// Paths whose first control points are one, or whose last are, their weights uneven, have no
/// derivative there and are swept as the line and the arc they run along: the cylinder and the
/// quarter torus.
#[test]
fn a_path_from_or_to_repeated_points_is_swept_as_its_way() -> Result<(), BoxError> {
    let [low, high] = [[0.0, 0.0, 0.3], [0.0, 0.0, 9.7]];
    let mid = [0.0, 0.0, 6.1];
    for points in [[low, low, mid, high], [low, mid, high, high], [low, low, high, high]] {
        let mut graph = Graph::new(Unit::Millimetre);
        let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 2.2)))?;
        let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
        let path = Curve3d::new(3, knots, points.to_vec(), vec![1.1, 0.7, 1.7, 0.3]);
        let path = graph.add(Node::Curve3d(path))?;
        let root = graph.add(Node::Sweep(Sweep::new(Profile::Curve(circle), path, 1.0)))?;
        let want = |v| Some(clamped(BAND, common::cylinder_distance(centre(v), 2.2, 0.3, 9.7)));
        let near = check(&grid(&graph, root)?, [-6, -6, -4], [6, 6, 14], want)?;
        assert!(near > 800, "{points:?}: {near} voxels within the band");
    }
    for thetas in [[0.0, 0.0, FRAC_PI_2], [0.0, FRAC_PI_2, FRAC_PI_2]] {
        let mut graph = Graph::new(Unit::Millimetre);
        let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 2.0)))?;
        let meridian = graph.add(Node::Curve(Curve::polyline(vec![[10.0, -5.0], [10.0, 5.0]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(meridian)))?;
        let (knots, on) = (vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], thetas.map(|t| [0.5, t]).to_vec());
        let on = graph.add(Node::Curve(Curve::new(2, knots, on, vec![1.3, 0.7, 0.9])))?;
        let path = graph.add(Node::OnMap(OnMap::new(map, on)))?;
        let root = graph.add(Node::Sweep(Sweep::new(Profile::Curve(circle), path, 1.0)))?;
        let want = |v| quarter_torus(centre(v)).map(|d| clamped(BAND, d));
        let near = check(&grid(&graph, root)?, [-6, -6, -6], [16, 16, 6], want)?;
        assert!(near > 1000, "{thetas:?}: {near} voxels within the band");
    }
    Ok(())
}

/// A closed path whose seam's control points repeat, on both its sides, is swept: its own points
/// lie inside by the profile's half width all along, the seam's among them.
#[test]
fn a_closed_path_of_a_repeated_seam_is_swept_through_it() -> Result<(), BoxError> {
    let knots = vec![0.0, 0.0, 0.0, 0.0, 0.2, 0.4, 0.6, 0.8, 1.0, 1.0, 1.0, 1.0];
    let at = [[10.0, 0.0], [10.0, 0.0], [10.0, 10.0], [-10.0, 10.0], [-10.0, -10.0], [10.0, -10.0]];
    let points = at.iter().chain(&[[10.0, 0.0]; 2]).map(|[x, y]| [*x, *y, 0.0]).collect();
    let path = Curve3d::new(3, knots, points, vec![1.0; 8]);
    let mut graph = Graph::new(Unit::Millimetre);
    let on = graph.add(Node::Curve3d(path.clone()))?;
    let square = Profile::Polygon(vec![[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]]);
    let root = graph.add(Node::Sweep(Sweep::new(square, on, 2.0)))?;
    let p = graph.add(Node::Parameter(Parameter::new("p", 0.0)))?;
    for k in 0..=200 {
        let at = stampo::curve::point_3d(&path, f64::from(k) / 200.0)?;
        let found = sensitivity(&graph, root, &Settings::new(H, 3)?, p, &[at])?;
        let value = found.first().ok_or("no point")?.value;
        assert!((value + 0.5).abs() < 1e-9, "{value} at {k} of 200, {at:?}");
    }
    Ok(())
}

/// Beyond the end where its path's control points repeat, a sweep's slope is its field's: along
/// the path 1, and across it nothing.
#[test]
fn a_slope_beyond_a_path_s_repeated_points_is_the_field_s() -> Result<(), BoxError> {
    let [low, high] = [[0.0, 0.0, 0.3], [0.0, 0.0, 9.7]];
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let path = Curve3d::new(3, knots, vec![low, low, high, high], vec![1.1, 0.7, 1.7, 0.3]);
    for (axis, slopes) in [(0, [0.0, 0.0]), (2, [1.0, -1.0])] {
        let mut graph = Graph::new(Unit::Millimetre);
        let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 2.2)))?;
        let path = graph.add(Node::Curve3d(path.clone()))?;
        let sweep = graph.add(Node::Sweep(Sweep::new(Profile::Curve(circle), path, 1.0)))?;
        let p = graph.add(Node::Parameter(Parameter::new("p", 0.0)))?;
        let mut by = [0.0; 3].map(Value::Number);
        if let Some(by) = by.get_mut(axis) {
            *by = Value::Scalar(p);
        }
        let moved = graph.add(Node::Transform(Transform::new(sweep).moved(by)))?;
        let at = [[0.4, 0.3, -1.0], [0.4, 0.3, 11.0]];
        let found = sensitivity(&graph, moved, &Settings::new(H, 3)?, p, &at)?;
        for ((s, value), slope) in found.iter().zip([1.3, 1.3]).zip(slopes) {
            let off = (s.value - value).abs().max((s.derivative - slope).abs());
            assert!(off < 1e-9, "axis {axis}: {s:?} instead of {value} and {slope}");
        }
    }
    Ok(())
}

#[test]
fn a_sweep_along_a_closed_circle_is_a_torus() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 2.0)))?;
    let path = graph.add(Node::Curve3d(full_circle(10.0)))?;
    let root = graph.add(Node::Sweep(Sweep::new(Profile::Curve(circle), path, 1.0)))?;
    let want = |v| {
        let [x, y, z] = centre(v);
        Some(clamped(BAND, (x.hypot(y) - 10.0).hypot(z) - 2.0))
    };
    let near = check(&grid(&graph, root)?, [-16, -16, -6], [16, 16, 6], want)?;
    assert!(near > 4000, "{near} voxels within the band");
    Ok(())
}

/// A straight sweep from z = 0.3 to 4.3 of `profile`, scaled and twisted by `laws`, its
/// path's parameter running from 0 to 4, so that a law is read at the parameter's fraction
/// of the way and not at the parameter.
fn straight(
    graph: &mut Graph,
    profile: Profile,
    [scale, twist]: [Law; 2],
    lipschitz: f64,
) -> Result<NodeId, BoxError> {
    let line = Curve3d::new(
        1,
        vec![0.0, 0.0, 4.0, 4.0],
        vec![[0.0, 0.0, 0.3], [0.0, 0.0, 4.3]],
        vec![1.0; 2],
    );
    let path = graph.add(Node::Curve3d(line))?;
    let [scale, twist] = [scale, twist].map(|law| graph.add(Node::Law(law)));
    let sweep = Sweep::new(profile, path, lipschitz).scaled(scale?).twisted(twist?);
    Ok(graph.add(Node::Sweep(sweep))?)
}

/// A rectangle 2 by 1 scaled by 1.5 and turned by π/6 all along: the extrusion of the
/// rectangle so scaled and turned, the path's first normal being x along z.
#[test]
fn a_constant_scale_and_twist_make_an_extrusion() -> Result<(), BoxError> {
    let rectangle = vec![[-1.0, -0.5], [1.0, -0.5], [1.0, 0.5], [-1.0, 0.5]];
    let (sin, cos) = (TAU / 12.0).sin_cos();
    let turned =
        rectangle.iter().map(|[a, b]| [1.5 * (cos * a - sin * b), 1.5 * (sin * a + cos * b)]);
    let mut graph = Graph::new(Unit::Millimetre);
    let laws = [Law::constant(1.5), Law::constant(TAU / 12.0)];
    let root = straight(&mut graph, Profile::Polygon(rectangle.clone()), laws, 1.0)?;
    let mut reference = Graph::new(Unit::Millimetre);
    let extrusion = reference.add(Node::Extrusion(Extrusion::new(turned.collect(), 0.3, 4.3)))?;
    let want = grid(&reference, extrusion)?;
    let near = check(&grid(&graph, root)?, [-6, -6, -4], [6, 6, 9], |v| want.value_at(v).ok())?;
    assert!(near > 300, "{near} voxels within the band");
    Ok(())
}

/// The same rectangle along the same path, scaled from 1 to 2 and turned from 0 to a
/// quarter turn: a voxel's centre is inside, its value negative, where turned back by the
/// twist at its z and scaled down it lies within the rectangle, by more than 10⁻⁹, at a
/// voxel of 0.25.
#[test]
fn a_linear_scale_and_twist_turn_and_grow_the_profile_along_the_path() -> Result<(), BoxError> {
    let h = 0.25;
    let rectangle = vec![[-1.0, -0.5], [1.0, -0.5], [1.0, 0.5], [-1.0, 0.5]];
    let mut graph = Graph::new(Unit::Millimetre);
    let laws = [Law::linear(1.0, 2.0), Law::linear(0.0, FRAC_PI_2)];
    let root = straight(&mut graph, Profile::Polygon(rectangle), laws, 2.0)?;
    let got = evaluate(&graph, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?.grid;
    let (mut inside, mut outside) = (0, 0);
    for z in 0..18 {
        for y in -12..12 {
            for x in -12..12 {
                let [px, py, pz] = [x, y, z].map(|i| (f64::from(i) + 0.5) * h);
                let t = (pz - 0.3) / 4.0;
                if !(0.0..=1.0).contains(&t) {
                    continue;
                }
                let (s, (sin, cos)) = (1.0 + t, (FRAC_PI_2 * t).sin_cos());
                let (a, b) = ((cos * px + sin * py) / s, (-sin * px + cos * py) / s);
                let margin = (1.0 - a.abs()).min(0.5 - b.abs());
                if margin.abs() <= 1e-9 {
                    continue;
                }
                let value = got.value_at([x, y, z])?;
                assert_eq!(value < 0.0, margin > 0.0, "{:?}: {value}", [px, py, pz]);
                if margin > 0.0 { inside += 1 } else { outside += 1 }
            }
        }
    }
    assert!(inside > 20 && outside > 200, "{inside} inside, {outside} outside");
    Ok(())
}

/// A circle of radius 1 scaled from 1 to 10 along the path 4 long, needing a Lipschitz
/// constant above 1 at a voxel of 0.5 and the default band, declaring 4: at L = 1, 416
/// voxels of this box are wrong against the same sweep at L = 1 with a band of 24 voxels,
/// and at L = 2 none (measured 2026-12-01). Its sign is the cone's, ρ < s(t).
#[test]
fn a_steeply_scaled_sweep_needing_a_lipschitz_constant_above_one_is_its_wide_band()
-> Result<(), BoxError> {
    let h = 0.5;
    let band = f64::from(Settings::DEFAULT_BAND) * h;
    let make = |lipschitz: f64| -> Result<(Graph, NodeId), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)))?;
        let laws = [Law::linear(1.0, 10.0), Law::constant(0.0)];
        let root = straight(&mut graph, Profile::Curve(circle), laws, lipschitz)?;
        Ok((graph, root))
    };
    let (graph, root) = make(4.0)?;
    let got = evaluate(&graph, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?.grid;
    let (wide, wide_root) = make(1.0)?;
    let reference = evaluate(&wide, wide_root, &Settings::new(h, 24)?)?.grid;
    let (mut near, mut signed) = (0, 0);
    for z in -8..18 {
        for y in -26..26 {
            for x in -26..26 {
                let v = [x, y, z];
                let want = f64::from(reference.value_at(v)?).clamp(-band, band);
                let g = f64::from(got.value_at(v)?);
                assert!((g - want).abs() <= 2e-6, "{v:?}: {g} instead of {want}");
                if want.abs() < band {
                    near += 1;
                }
                let [px, py, pz] = v.map(|i| (f64::from(i) + 0.5) * h);
                let t = (pz - 0.3) / 4.0;
                let margin = (1.0 + 9.0 * t) - px.hypot(py);
                if (0.0..=1.0).contains(&t) && margin.abs() > 1e-9 {
                    assert_eq!(g < 0.0, margin > 0.0, "{v:?}: {g}");
                    signed += 1;
                }
            }
        }
    }
    assert!(near > 2000 && signed > 10_000, "{near} within the band, {signed} signed");
    Ok(())
}

/// One turn of the helix of radius 5 rising 6, (5 cos φ, 5 sin φ, cφ), c = 6/2π, through
/// 33 points by `Curve3d::through`.
fn helix() -> Result<Curve3d, BoxError> {
    let turn: Vec<[f64; 3]> = (0..=32)
        .map(|k| {
            let t = f64::from(k) / 32.0;
            [5.0 * (TAU * t).cos(), 5.0 * (TAU * t).sin(), 6.0 * t]
        })
        .collect();
    Ok(Curve3d::through(&turn)?)
}

/// Q33's helix, one turn of radius 5 and pitch 6, with a square of side 1.5: every point of
/// its path within its ends is inside, its field negative, and its faces are its sides and
/// its two ends, `sweep<id>:side <k>`, `start` and `end`.
#[test]
fn a_helix_sweep_is_inside_all_along_and_names_its_faces() -> Result<(), BoxError> {
    let helix = helix()?;
    let mut graph = Graph::new(Unit::Millimetre);
    let path = graph.add(Node::Curve3d(helix.clone()))?;
    let square = vec![[-0.75, -0.75], [0.75, -0.75], [0.75, 0.75], [-0.75, 0.75]];
    let root = graph.add(Node::Sweep(Sweep::new(Profile::Polygon(square), path, 1.0)))?;
    // At a voxel of 0.5 a point lies within √3/4 of its voxel's centre, inside the square.
    let sdf = evaluate(&graph, root, &Settings::new(0.5, Settings::DEFAULT_BAND)?)?;
    let mut inside = 0;
    for k in 1..200 {
        let p: [f64; 3] = stampo::curve::point_3d(&helix, f64::from(k) / 200.0)?;
        #[expect(clippy::cast_possible_truncation, reason = "voxel indices of a small box")]
        let v = p.map(|c| (c / 0.5).floor() as i32);
        let value = sdf.grid.value_at(v)?;
        assert!(value < 0.0, "{p:?} on the path: {value}");
        inside += 1;
    }
    assert_eq!(inside, 199);
    // A unit past each end along its tangent, (0, 2π·5, 6) made a unit, and 0.6 out from
    // the path's middle, (−5, 0, 3), within the square.
    let t = [0.0, TAU * 5.0, 6.0].map(|c| c / (TAU * 5.0).hypot(6.0));
    let at = [[5.0, -t[1], -t[2]], [5.0, t[1], 6.0 + t[2]], [-5.6, 0.0, 3.0]];
    let names = faces_at(&graph, root, &Settings::new(0.5, Settings::DEFAULT_BAND)?, &at)?;
    let names: Vec<String> = names.into_iter().map(Option::unwrap_or_default).collect();
    assert_eq!(names[0], format!("sweep{root}:start"), "{names:?}");
    assert_eq!(names[1], format!("sweep{root}:end"), "{names:?}");
    assert!(names[2].starts_with(&format!("sweep{root}:side ")), "{names:?}");
    Ok(())
}

/// How far within the rectangle of half-sides 0.6 and 0.3 the point `p` lies, read in the
/// exact helix's rotation-minimizing frame in closed form at its nearest point, negative
/// outside; none where that point is within 0.3 of the helix's ends in φ.
fn helix_rectangle_margin(p: [f64; 3]) -> Option<f64> {
    let c = 6.0 / TAU;
    let w = 5.0_f64.hypot(c);
    let at = |phi: f64| [5.0 * phi.cos(), 5.0 * phi.sin(), c * phi];
    let squared = |phi: f64| {
        let q = at(phi);
        (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)
    };
    // The nearest point: the best of 400 samples, then golden sections a sample either side.
    let step = TAU / 400.0;
    let best = (0..=400)
        .map(|k| f64::from(k) * step)
        .min_by(|a, b| squared(*a).total_cmp(&squared(*b)))
        .unwrap_or(0.0);
    let (mut lo, mut hi) = (best - step, best + step);
    for _ in 0..80 {
        let (a, b) = (hi - (hi - lo) * 0.618, lo + (hi - lo) * 0.618);
        if squared(a) < squared(b) { hi = b } else { lo = a }
    }
    let phi = 0.5 * (lo + hi);
    if !(0.3..=TAU - 0.3).contains(&phi) {
        return None;
    }
    let (s, co) = phi.sin_cos();
    let t = [-5.0 * s / w, 5.0 * co / w, c / w];
    let (n, b) = ([-co, -s, 0.0], [c * s / w, -c * co / w, 5.0 / w]);
    let (sa, ca) = (std::f64::consts::PI - c / w * phi).sin_cos();
    let u = [0, 1, 2].map(|i| ca * n[i] + sa * b[i]);
    let v = [t[1] * u[2] - t[2] * u[1], t[2] * u[0] - t[0] * u[2], t[0] * u[1] - t[1] * u[0]];
    let q = at(phi);
    let d = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let dot = |e: [f64; 3]| d[0] * e[0] + d[1] * e[1] + d[2] * e[2];
    Some((0.6 - dot(u).abs()).min(0.3 - dot(v).abs()))
}

/// A rectangle of half-sides 0.6 and 0.3 along the helix: within the path, away from its
/// ends, a voxel's centre is inside, its value negative, where its offset from the exact
/// helix's nearest point, read in the helix's rotation-minimizing frame in closed form, lies
/// within the rectangle by more than 0.01, the spline's and the frame's stations' error far
/// below it. That frame turns from Frenet's (N, B) by α with α′ = −τ along the arc
/// (Bishop's equations), τ = c/w², w = √(25 + c²), the arc wφ: α = π − (c/w)·φ, its first
/// normal x = −N(0) at φ = 0, as the sweep's first normal is the axis least along the first
/// tangent.
#[test]
fn a_helix_sweep_follows_the_helix_s_rotation_minimizing_frame() -> Result<(), BoxError> {
    let h = 0.25;
    let mut graph = Graph::new(Unit::Millimetre);
    let path = graph.add(Node::Curve3d(helix()?))?;
    let rectangle = vec![[-0.6, -0.3], [0.6, -0.3], [0.6, 0.3], [-0.6, 0.3]];
    let root = graph.add(Node::Sweep(Sweep::new(Profile::Polygon(rectangle), path, 1.0)))?;
    let got = evaluate(&graph, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?.grid;
    let (mut inside, mut outside) = (0, 0);
    for z in -8..32 {
        for y in -24..24 {
            for x in -24..24 {
                let p = [x, y, z].map(|i| (f64::from(i) + 0.5) * h);
                let value = got.value_at([x, y, z])?;
                if value.abs() > 0.5 {
                    continue;
                }
                let Some(margin) = helix_rectangle_margin(p) else { continue };
                if margin.abs() <= 0.01 {
                    continue;
                }
                assert_eq!(value < 0.0, margin > 0.0, "{p:?}: {value}, margin {margin}");
                if margin > 0.0 { inside += 1 } else { outside += 1 }
            }
        }
    }
    assert!(inside > 500 && outside > 2000, "{inside} inside, {outside} outside");
    Ok(())
}

/// A closed C1 cubic whose control polygon follows a trefoil at 12 points, three times Q33's
/// (x = sin t + 2 sin 2t, y = cos t − 2 cos 2t, z = −sin 3t), its first and last legs alike.
fn trefoil() -> Curve3d {
    let n = 12;
    let c: Vec<[f64; 3]> = (0..n)
        .map(|k| {
            let t = TAU * f64::from(k) / f64::from(n);
            [t.sin() + 2.0 * (2.0 * t).sin(), t.cos() - 2.0 * (2.0 * t).cos(), -(3.0 * t).sin()]
                .map(|v| 3.0 * v)
        })
        .collect();
    let e = [0, 1, 2].map(|i| 0.25 * (c[1][i] - c[c.len() - 1][i]));
    let mut points = vec![c[0], [0, 1, 2].map(|i| c[0][i] + e[i])];
    points.extend_from_slice(&c[1..]);
    points.push([0, 1, 2].map(|i| c[0][i] - e[i]));
    points.push(c[0]);
    let spans = points.len() - 3;
    let mut knots = vec![0.0; 4];
    #[expect(clippy::cast_precision_loss, reason = "a few spans")]
    knots.extend((1..spans).map(|i| i as f64 / spans as f64));
    knots.extend([1.0; 4]);
    let count = points.len();
    Curve3d::new(3, knots, points, vec![1.0; count])
}

/// A rectangle of half-sides 1 and 0.2 along the closed trefoil, whose frame turns once round
/// by a holonomy of −2.068 at the sweep's 64 stations (measured 2026-12-01 by a probe of the
/// frame's ends): the frame undone of it meets itself, so that the field changes between
/// neighbouring voxels within the band by at most 1.5 h; left in, the rectangle would turn at
/// the seam by the holonomy, and the field jump there by more than half its long side.
#[test]
fn a_sweep_along_a_closed_trefoil_meets_itself_at_its_seam() -> Result<(), BoxError> {
    let h = 0.1;
    let band = 3.0 * h;
    let knot = trefoil();
    let mut graph = Graph::new(Unit::Millimetre);
    let path = graph.add(Node::Curve3d(knot.clone()))?;
    let rectangle = vec![[-1.0, -0.2], [1.0, -0.2], [1.0, 0.2], [-1.0, 0.2]];
    let root = graph.add(Node::Sweep(Sweep::new(Profile::Polygon(rectangle), path, 1.0)))?;
    let got = evaluate(&graph, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?.grid;
    let seam: [f64; 3] = stampo::curve::point_3d(&knot, 0.0)?;
    #[expect(clippy::cast_possible_truncation, reason = "voxel indices of a small box")]
    let centre = seam.map(|c| (c / h).floor() as i32);
    let (mut pairs, mut steepest) = (0, 0.0_f32);
    for dz in -15..15 {
        for dy in -15..15 {
            for dx in -15..15 {
                let v = [centre[0] + dx, centre[1] + dy, centre[2] + dz];
                let a = got.value_at(v)?;
                for axis in 0..3 {
                    let mut w = v;
                    w[axis] += 1;
                    let b = got.value_at(w)?;
                    if f64::from(a.abs()) < band && f64::from(b.abs()) < band {
                        steepest = steepest.max((a - b).abs());
                        pairs += 1;
                    }
                }
            }
        }
    }
    assert!(f64::from(steepest) <= 1.5 * h, "a step of {steepest} at the seam");
    assert!(pairs > 1000, "{pairs} pairs within the band");
    Ok(())
}

/// A closed path's seam (ADR-0051): its ends' directions apart, the scale's ends unequal and
/// a twist of a turn and a half are each refused; a twist of a whole turn is not. A scale
/// reaching zero is refused on any path.
#[test]
fn a_closed_path_meets_itself_smoothly_its_scale_and_twist_too() -> Result<(), BoxError> {
    let square = || Profile::Polygon(vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]);
    let refused = |error: GraphError, parameter: &str, requirement: Requirement| {
        assert!(
            matches!(&error, GraphError::InvalidParameter { parameter: p, requirement: r, .. }
                if *p == parameter && *r == requirement),
            "{error:?}"
        );
    };
    let mut graph = Graph::new(Unit::Millimetre);
    // A square loop through four points, its ends meeting at a right angle.
    let kinked = Curve3d::polyline(vec![
        [10.0, 0.0, 0.0],
        [0.0, 10.0, 0.0],
        [-10.0, 0.0, 0.0],
        [0.0, -10.0, 0.0],
        [10.0, 0.0, 0.0],
    ]);
    let kinked = graph.add(Node::Curve3d(kinked))?;
    let error = graph.add(Node::Sweep(Sweep::new(square(), kinked, 1.0))).err();
    refused(error.ok_or("a kinked seam taken")?, "path", Requirement::MeetsSmoothly);

    let circle = graph.add(Node::Curve3d(full_circle(10.0)))?;
    let growing = graph.add(Node::Law(Law::linear(1.0, 1.5)))?;
    let error = graph.add(Node::Sweep(Sweep::new(square(), circle, 1.0).scaled(growing))).err();
    refused(
        error.ok_or("a scale unequal at the seam taken")?,
        "scale",
        Requirement::SameAtBothEnds,
    );

    let half = graph.add(Node::Law(Law::linear(0.0, 1.5 * TAU)))?;
    let error = graph.add(Node::Sweep(Sweep::new(square(), circle, 1.0).twisted(half))).err();
    refused(error.ok_or("a turn and a half taken")?, "twist", Requirement::WholeTurns);

    let whole = graph.add(Node::Law(Law::linear(0.0, TAU)))?;
    graph.add(Node::Sweep(Sweep::new(square(), circle, 1.0).twisted(whole)))?;

    // A scale falling to zero, on an open path as on any.
    let line = graph.add(Node::Curve3d(Curve3d::polyline(vec![[0.0; 3], [0.0, 0.0, 4.0]])))?;
    let falling = graph.add(Node::Law(Law::linear(1.0, 0.0)))?;
    let error = graph.add(Node::Sweep(Sweep::new(square(), line, 1.0).scaled(falling))).err();
    refused(error.ok_or("a scale reaching zero taken")?, "scale", Requirement::Positive);
    Ok(())
}

/// Beside the end of a steep cone, its circle scaled from 2 to 22 in 2, the end's face is nearer
/// than its side: the distance to the face, the profile there at its own scale, less than none
/// inside, at both ends' sides, with its slope along the axis and across it.
#[test]
fn beside_a_scaled_end_the_field_is_the_distance_to_its_face() -> Result<(), BoxError> {
    let field = |rho: f64, z: f64| {
        let end = z.hypot((rho - 2.0).max(0.0)).min((2.0 - z).hypot((rho - 22.0).max(0.0)));
        (rho - (2.0 + 10.0 * z)).max(-end)
    };
    for (axis, along) in [(0, [1.0, 0.0]), (2, [0.0, 1.0])] {
        let mut graph = Graph::new(Unit::Millimetre);
        let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)))?;
        let path = Curve3d::polyline(vec![[0.0; 3], [0.0, 0.0, 2.0]]);
        let path = graph.add(Node::Curve3d(path))?;
        let law = graph.add(Node::Law(Law::linear(2.0, 22.0)))?;
        let of = Sweep::new(Profile::Curve(circle), path, 11.0).scaled(law);
        let sweep = graph.add(Node::Sweep(of))?;
        let p = graph.add(Node::Parameter(Parameter::new("p", 0.0)))?;
        let mut by = [0.0; 3].map(Value::Number);
        if let Some(by) = by.get_mut(axis) {
            *by = Value::Scalar(p);
        }
        let moved = graph.add(Node::Transform(Transform::new(sweep).moved(by)))?;
        for [rho, z] in [[2.1_f64, 0.1_f64], [2.3, 0.2], [1.5, 0.2], [3.0, 0.4]] {
            let end = z.hypot((rho - 2.0).max(0.0));
            assert!((field(rho, z) + end).abs() < 1e-15, "the side is nearer at {rho}, {z}");
            let e = 1e-6;
            let ahead = field(rho - e * along[0], z - e * along[1]);
            let slope = (ahead - field(rho + e * along[0], z + e * along[1])) / (2.0 * e);
            let found = sensitivity(&graph, moved, &Settings::new(0.25, 3)?, p, &[[rho, 0.0, z]])?;
            let found = found.first().ok_or("no point")?;
            let off = (found.value - field(rho, z)).abs();
            assert!(off < 1e-12, "{found:?} at {rho}, {z}, {off} off");
            assert!((found.derivative - slope).abs() < 1e-8, "{found:?}, not {slope}, axis {axis}");
        }
    }
    Ok(())
}
