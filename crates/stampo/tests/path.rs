//! Curves on a meridional map (ARCHITECTURE.md §4.1) against closed forms worked out by
//! hand (TESTING.md T8), each the line θ = k·m′ on a map whose m′ has one:
//!
//! - on a disc's map, z fixed and ρ = ρ₀·e^{m′}: a logarithmic spiral, whose derivative by
//!   m′ is ρ·e_ρ + k·ρ·e_θ;
//! - on a cylinder's, ρ = R and z = z₀ + R·m′: a helix, whose derivative by m′ is
//!   (−kR sin km′, kR cos km′, R).
//!
//! The line is a polyline from (0, 0) to (L, kL), its parameter t from 0 to 1, so m′ = L·t
//! and every derivative by t is L times that by m′.
//!
//! A path in space, a polyline through three turns of a helix, has its nearest point to
//! each of 648 points about it as far as the nearest of its segments by their closed form,
//! though its search leaves out the spans that cannot hold it (ADR-0050). A helix on a
//! cylinder's map is nearest a point straight out from one of its points at that point: no
//! point of the cylinder is nearer.

use std::error::Error;

use stampo::EvalError;
use stampo::curve::Side;
use stampo::path::Path;
use stampo_param::{Curve, Curve3d, Graph, GraphError, Kind, MeridionalMap, Node, OnMap, Unit};

type BoxError = Box<dyn Error + Send + Sync>;

fn close(got: [f64; 3], want: [f64; 3], what: &str) {
    let off = (0..3).map(|i| (got[i] - want[i]).powi(2)).sum::<f64>().sqrt();
    let size = want.iter().map(|c| c * c).sum::<f64>().sqrt().max(1.0);
    assert!(off <= 1e-9 * size, "{what}: {got:?} against {want:?}");
}

fn check(
    meridian: &Curve,
    k: f64,
    want: impl Fn(f64) -> ([f64; 3], [f64; 3]),
) -> Result<(), BoxError> {
    let length = stampo::map::Meridional::new(meridian)?.length();
    let line = Curve::polyline(vec![[0.0, 0.0], [length, k * length]]);
    let path = Path::new(meridian, &line)?;
    for step in 0..=20_u32 {
        let t = f64::from(step) / 20.0;
        let (point, by_m) = want(length * t);
        close(path.point(t)?, point, "point");
        for side in [Side::Before, Side::After] {
            close(path.tangent(t, side)?, by_m.map(|c| length * c), "derivative");
        }
    }
    Ok(())
}

#[test]
fn a_line_on_a_disc_s_map_is_a_logarithmic_spiral() -> Result<(), BoxError> {
    let (rho0, z, k) = (1.5, 2.0, 0.7);
    let disc = Curve::polyline(vec![[rho0, z], [6.0, z]]);
    check(&disc, k, |m: f64| {
        let (rho, theta) = (rho0 * m.exp(), k * m);
        let (s, c) = theta.sin_cos();
        ([rho * c, rho * s, z], [rho * c - k * rho * s, rho * s + k * rho * c, 0.0])
    })
}

#[test]
fn a_line_on_a_cylinder_s_map_is_a_helix() -> Result<(), BoxError> {
    let (r, z0, k) = (2.5, -1.0, -1.3);
    let cylinder = Curve::polyline(vec![[r, z0], [r, 4.0]]);
    check(&cylinder, k, |m: f64| {
        let (s, c) = (k * m).sin_cos();
        ([r * c, r * s, z0 + r * m], [-k * r * s, k * r * c, r])
    })
}

/// A cylinder's side, ρ = R from z₀ to z₁, then a disc, z = z₁ from ρ = R outward: a corner
/// at m′_k = (z₁ − z₀)/R, where the line θ = k·m′ turns from a helix to a logarithmic
/// spiral. Its derivative at the corner is the helix's from the side m′ comes from and the
/// spiral's from the side it goes to, whichever way the line runs (the review's defect #4).
#[test]
fn a_path_s_derivative_at_a_corner_of_the_meridian_is_its_side_s() -> Result<(), BoxError> {
    let (r, z0, z1, k) = (2.0, 0.0, 1.0, 0.3);
    // The disc's span is longer than the side's: |C′| differs across the corner.
    let meridian = Curve::polyline(vec![[r, z0], [r, z1], [5.0 * r, z1]]);
    // m′ at the corner as the map has it: the side's span on its own.
    let side = Curve::polyline(vec![[r, z0], [r, z1]]);
    let mk = stampo::map::Meridional::new(&side)?.length();
    assert!((mk - (z1 - z0) / r).abs() < 1e-12, "{mk}");
    let (s, c) = (k * mk).sin_cos();
    let helix = [-k * r * s, k * r * c, r];
    let spiral = [r * c - k * r * s, r * s + k * r * c, 0.0];
    // From m′ = 0 to 2m′_k and back: at t = ½, m′ = m′_k exactly.
    for (ends, rate, before, after) in [
        ([[0.0, 0.0], [2.0 * mk, 2.0 * k * mk]], 2.0 * mk, helix, spiral),
        ([[2.0 * mk, 2.0 * k * mk], [0.0, 0.0]], -2.0 * mk, spiral, helix),
    ] {
        let line = Curve::polyline(ends.to_vec());
        let path = Path::new(&meridian, &line)?;
        let [x, y, z] = path.point(0.5)?;
        close([x, y, z], [r * c, r * s, z1], "point at the corner");
        close(path.tangent(0.5, Side::Before)?, before.map(|v| rate * v), "derivative before");
        close(path.tangent(0.5, Side::After)?, after.map(|v| rate * v), "derivative after");
    }
    Ok(())
}

#[test]
fn a_path_takes_a_map_then_a_curve() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let meridian = graph.add(Node::Curve(Curve::polyline(vec![[1.0, 0.0], [3.0, 0.0]])))?;
    let map = graph.add(Node::MeridionalMap(MeridionalMap::new(meridian)))?;
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [1.0, 0.5]])))?;
    let swapped = graph.add(Node::OnMap(OnMap::new(line, map)));
    assert!(
        matches!(
            swapped,
            Err(GraphError::WrongKind { expected: Kind::Map, found: Kind::Curve, .. })
        ),
        "{swapped:?}"
    );
    let path = graph.add(Node::OnMap(OnMap::new(map, line)))?;
    let [x, y, z] = Path::of(&graph, path)?.point(0.0)?;
    assert!((x - 1.0).abs() < 1e-12 && y.abs() < 1e-12 && z.abs() < 1e-12, "{x} {y} {z}");
    let not = Path::of(&graph, map);
    assert!(matches!(not, Err(EvalError::WrongKind { expected: Kind::Path, .. })), "{not:?}");
    Ok(())
}

#[test]
fn a_point_straight_out_from_a_helix_is_nearest_where_it_left() -> Result<(), BoxError> {
    let (r, k, out) = (2.5, -1.3, 0.75);
    let cylinder = Curve::polyline(vec![[r, -1.0], [r, 4.0]]);
    let line = Curve::polyline(vec![[0.0, 0.0], [2.0, 2.0 * k]]);
    let path = Path::new(&cylinder, &line)?;
    // The ends, and 98 parameters between, few of them the search's samples.
    for step in 0..=99_u32 {
        let t = f64::from(step) / 99.0;
        let [x, y, z] = path.point(t)?;
        let near = path.nearest([x * (1.0 + out / r), y * (1.0 + out / r), z])?;
        let off = (near.distance - out).abs();
        assert!(off < 1e-9 && (near.t - t).abs() < 1e-6, "left at {t}, nearest {near:?}");
    }
    Ok(())
}

/// The distance from `p` to the segment from `a` to `b`, in closed form.
fn to_segment(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [0, 1, 2].map(|i| b[i] - a[i]);
    let along = (0..3).map(|i| (p[i] - a[i]) * d[i]).sum::<f64>();
    let s = (along / (0..3).map(|i| d[i] * d[i]).sum::<f64>()).clamp(0.0, 1.0);
    (0..3).map(|i| (p[i] - a[i] - s * d[i]).powi(2)).sum::<f64>().sqrt()
}

#[test]
fn a_polyline_s_nearest_point_is_its_nearest_segment_s() -> Result<(), BoxError> {
    // Three turns of a helix of radius 5 rising 10, through 64 points: points near its
    // axis lie about as far from every turn, points beside it nearest one span of many.
    let helix: Vec<[f64; 3]> = (0..64_u32)
        .map(|k| {
            let a = 6.0 * std::f64::consts::PI * f64::from(k) / 63.0;
            [5.0 * a.cos(), 5.0 * a.sin(), 10.0 * f64::from(k) / 63.0]
        })
        .collect();
    let path_curve = Curve3d::polyline(helix.clone());
    let path = Path::from_curve3d(&path_curve);
    let mut points = 0;
    for i in -4..=4_i32 {
        for j in -4..=4_i32 {
            for k in -1..=6_i32 {
                let p = [
                    1.73 * f64::from(i) + 0.11,
                    1.73 * f64::from(j) + 0.07,
                    1.9 * f64::from(k) + 0.3,
                ];
                let want = helix
                    .windows(2)
                    .map(|s| to_segment(p, s[0], s[1]))
                    .fold(f64::INFINITY, f64::min);
                let near = path.nearest(p)?;
                assert!(
                    (near.distance - want).abs() <= 1e-9 * want.max(1.0),
                    "at {p:?} the nearest point lies {} away, the nearest segment {want}",
                    near.distance
                );
                points += 1;
            }
        }
    }
    assert_eq!(points, 648, "the points judged");
    Ok(())
}
