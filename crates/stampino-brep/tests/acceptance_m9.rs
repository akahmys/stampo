//! M9's acceptance (ROADMAP.md §2), its B-rep and STEP; its SDF, Hermite data and STL are
//! `stampino`'s `tests/acceptance_m9.rs`. Each bound was set before it was measured (the
//! acceptance's plan, 2026-12-04).
//!
//! - **A sweep.** A circle of radius 0.6 along `Curve3d::through` 17 points of a helix of
//!   radius 4 rising 6 in a turn, spaced unevenly: one solid that arris's fast check passes,
//!   written as STEP, each side face sampled between its fitted points within `SIDE` of the
//!   tube, the distance to the path less 0.6, the path's nearest point found by 256 samples
//!   and a golden-section search about the nearest; and its volume within `VOLUME` of the
//!   tube's, π · 0.6² times the path's length, relatively (Pappus's theorem, the path
//!   bending far less than 0.6 across). Arris's full check took 322 s on it in the dev
//!   profile, past a test binary's 80 s of CPU; the volume stands for its enclosed volume
//!   (the owner, 2026-12-04).
//! - **A loft.** A circle of radius 1 lofted to one of radius 2 along a straight path from
//!   z = 0.3 to 4.3: one solid that arris's full check passes, written as STEP, each side
//!   within `SIDE` of the frustum, and its volume within `VOLUME` of the frustum's,
//!   π/3 · 4 · (1 + 2 + 4), relatively.

mod common;
use common::brep;

use std::f64::consts::{PI, TAU};

use stampino::Unit;
use stampino::curve::point_3d;
use stampino_brep::Brep;
use stampino_brep::arris::check::{Level, check};
use stampino_brep::arris::geom::Surface;
use stampino_param::{Curve, Curve3d, Graph, Loft, Node, Profile, Section, Sweep};

type V = [f64; 3];

/// How far a side's point may lie from the zero set, in mm: Q33's and Q34's 10⁻⁴.
const SIDE: f64 = 1e-4;
/// A volume's relative error.
const VOLUME: f64 = 1e-6;
const TUBE: f64 = 0.6;
const Z: [f64; 2] = [0.3, 4.3];
const R: [f64; 2] = [1.0, 2.0];

/// 17 points of the helix at fractions of the turn spaced unevenly, closer at its start.
fn helix_points() -> Vec<V> {
    (0..=16)
        .map(|k| {
            let a = f64::from(k) / 16.0;
            let s = a + 0.15 * a * (1.0 - a);
            [4.0 * (TAU * s).cos(), 4.0 * (TAU * s).sin(), 6.0 * s]
        })
        .collect()
}

fn distance(p: V, q: V) -> f64 {
    (p[0] - q[0]).hypot(p[1] - q[1]).hypot(p[2] - q[2])
}

/// The smallest of `distance` over [0, 1]: its least of 256 samples, then a golden-section
/// search across the samples either side.
fn least(distance: &dyn Fn(f64) -> f64) -> f64 {
    const N: u32 = 256;
    let at = |i: u32| f64::from(i) / f64::from(N);
    let best = (0..=N).min_by(|&a, &b| distance(at(a)).total_cmp(&distance(at(b)))).unwrap_or(0);
    let (mut lo, mut hi) = (at(best.saturating_sub(2)), at((best + 2).min(N)));
    let g = (5.0_f64.sqrt() - 1.0) / 2.0;
    for _ in 0..80 {
        let (a, b) = (hi - g * (hi - lo), lo + g * (hi - lo));
        if distance(a) < distance(b) {
            hi = b;
        } else {
            lo = a;
        }
    }
    distance(0.5 * (lo + hi))
}

/// The points of `brep`'s one solid's curved faces, each sampled at 17 × 17 parameters.
fn side_points(brep: &Brep) -> Vec<V> {
    let m = brep.model();
    let mut points = Vec::new();
    for h in m.faces(brep.bodies()[0]).unwrap() {
        let surface = m.surface(m.face(h.id).unwrap().surface()).unwrap();
        let Surface::Nurbs(surface) = surface else { continue };
        for i in 0..=16 {
            for j in 0..=16 {
                let p = surface.eval(f64::from(i) / 16.0, f64::from(j) / 16.0).point;
                points.push([p.x, p.y, p.z]);
            }
        }
    }
    points
}

/// One solid that arris's check at `level` passes, written as STEP.
fn checked(brep: &Brep, level: Level) {
    assert_eq!(brep.bodies().len(), 1, "one solid");
    let report = check(brep.model(), brep.bodies()[0], level);
    assert!(report.is_ok(), "the check finds {report}");
    let step = brep.step().unwrap();
    assert!(step.starts_with("ISO-10303-21;"), "the STEP's header");
}

#[test]
fn a_sweep_s_b_rep_along_a_curve_through_points_is_its_tube() {
    let curve = Curve3d::through(&helix_points()).unwrap();
    let mut graph = Graph::new(Unit::Millimetre);
    let path = graph.add(Node::Curve3d(curve.clone())).unwrap();
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], TUBE))).unwrap();
    let root = graph.add(Node::Sweep(Sweep::new(Profile::Curve(circle), path, 1.0))).unwrap();
    let built = brep(&graph, root).unwrap();
    checked(&built, Level::Fast);
    let at = |u: f64| point_3d::<f64>(&curve, u).unwrap();
    let points = side_points(&built);
    let worst =
        points.iter().map(|&p| (least(&|u| distance(p, at(u))) - TUBE).abs()).fold(0.0, f64::max);
    // The path's length by a polyline of 2¹⁶ chords, short of the arc by under 10⁻⁹ of it.
    let n = 1_u32 << 16;
    let length: f64 = (0..n)
        .map(|i| distance(at(f64::from(i) / f64::from(n)), at(f64::from(i + 1) / f64::from(n))))
        .sum();
    let volume = built.mass_properties().unwrap().volume;
    let exact = PI * TUBE * TUBE * length;
    let off = (volume - exact).abs() / exact;
    assert!(off <= VOLUME, "the volume {volume} against {exact}");
    assert!(points.len() > 1000, "{} points", points.len());
    assert!(worst <= SIDE, "a side's point {worst} mm off");
}

#[test]
fn a_loft_s_b_rep_of_two_circles_is_its_frustum() {
    let mut graph = Graph::new(Unit::Millimetre);
    let line = Curve3d::polyline(vec![[0.0, 0.0, Z[0]], [0.0, 0.0, Z[1]]]);
    let path = graph.add(Node::Curve3d(line)).unwrap();
    let [a, b] = R.map(|r| graph.add(Node::Curve(Curve::circle([0.0, 0.0], r))).unwrap());
    let sections = vec![Section::new(0.0, Profile::Curve(a)), Section::new(1.0, Profile::Curve(b))];
    let root = graph.add(Node::Loft(Loft::new(path, sections, 2.0))).unwrap();
    let built = brep(&graph, root).unwrap();
    checked(&built, Level::Full);
    // The cone's side: at height z the radius 1 + (z − 0.3)/4, its distance across the
    // meridian's line, whose normal is (4, −1)/√17.
    let points = side_points(&built);
    let worst = points
        .iter()
        .map(|p| (4.0 * (p[0].hypot(p[1]) - R[0]) - (p[2] - Z[0])).abs() / 17.0_f64.sqrt())
        .fold(0.0, f64::max);
    let volume = built.mass_properties().unwrap().volume;
    let exact = PI / 3.0 * (Z[1] - Z[0]) * (R[0] * R[0] + R[0] * R[1] + R[1] * R[1]);
    let off = (volume - exact).abs() / exact;
    assert!(points.len() > 1000, "{} points", points.len());
    assert!(worst <= SIDE, "a side's point {worst} mm off");
    assert!(off <= VOLUME, "the volume {volume} against {exact}");
}
