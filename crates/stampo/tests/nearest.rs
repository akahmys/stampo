//! The point of a curve nearest a given point (ARCHITECTURE.md §5.1), against references
//! worked out another way (TESTING.md T8).
//!
//! Worked out first: on a circle the squared distance, as a function of the angle, has one
//! minimum, so the best of 16 samples a quarter lies within a sample of it, and the
//! bracket holds it; only points near the centre, from which every point is as near, are
//! left out.

use std::error::Error;

use stampo::EvalError;
use stampo::curve::{Search, nearest, orientation, signed_distance};
use stampo_param::Curve;

type BoxError = Box<dyn Error + Send + Sync>;

/// A distance's error: the golden-section bracket's width, squared, far below this.
const DISTANCE_TOLERANCE: f64 = 1e-9;
/// A nearest point's error: the bracket's width times the curve's speed, below this.
const POINT_TOLERANCE: f64 = 1e-6;

#[test]
fn a_circle_s_nearest_point_is_along_the_ray_from_its_centre() -> Result<(), BoxError> {
    let (c, r) = ([2.0, -1.0], 3.7);
    let circle = Curve::circle(c, r);
    let mut checked = 0;
    for i in -16..=27 {
        for j in -16..=16 {
            let p = [f64::from(i) * 0.37, f64::from(j) * 0.37];
            let (dx, dy) = (p[0] - c[0], p[1] - c[1]);
            let rho = dx.hypot(dy);
            if rho < 0.5 {
                continue;
            }
            let found = nearest(&circle, p, &Search::DEFAULT)?;
            assert!((found.distance - (rho - r).abs()).abs() <= DISTANCE_TOLERANCE, "{p:?}");
            let want = [c[0] + r * dx / rho, c[1] + r * dy / rho];
            let off = (found.point[0] - want[0]).hypot(found.point[1] - want[1]);
            assert!(off <= POINT_TOLERANCE, "{p:?}: {:?}, not {want:?}", found.point);
            checked += 1;
        }
    }
    assert!(checked > 1000, "{checked} points");
    Ok(())
}

/// The distance from `p` to a segment, by its parameter along it, worked out here.
fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
    let s = (((p[0] - a[0]) * ex + (p[1] - a[1]) * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
    (p[0] - a[0] - s * ex).hypot(p[1] - a[1] - s * ey)
}

#[test]
fn a_polyline_s_nearest_point_is_its_nearest_segment_s() -> Result<(), BoxError> {
    let corners = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [1.0, 5.0]];
    let line = Curve::polyline(corners.to_vec());
    for i in -10..=20 {
        for j in -10..=20 {
            let p = [f64::from(i) * 0.4 - 1.0, f64::from(j) * 0.4 - 1.0];
            let want = corners
                .windows(2)
                .map(|w| segment_distance(p, w[0], w[1]))
                .fold(f64::INFINITY, f64::min);
            let found = nearest(&line, p, &Search::DEFAULT)?;
            assert!(
                (found.distance - want).abs() <= DISTANCE_TOLERANCE,
                "{p:?}: {} not {want}",
                found.distance
            );
        }
    }
    Ok(())
}

#[test]
fn past_an_open_curve_s_end_its_end_is_nearest() -> Result<(), BoxError> {
    let line = Curve::polyline(vec![[0.0, 0.0], [4.0, 0.0]]);
    let found = nearest(&line, [-3.0, -1.0], &Search::DEFAULT)?;
    assert!(found.u.abs() <= Search::DEFAULT.tolerance, "u = {}", found.u);
    assert!(found.point[0].hypot(found.point[1]) <= POINT_TOLERANCE);
    Ok(())
}

/// A span of control points on one line that turns back along it, from 0 out past 2 and back
/// to it, reaches 8/3 at two thirds, and is not taken for the edge between its ends: worked
/// out by hand, x(u) = 8u − 6u².
#[test]
fn a_span_turning_back_on_its_line_is_no_edge() -> Result<(), BoxError> {
    let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0];
    let points = vec![[0.0, 0.0], [4.0, 0.0], [2.0, 0.0], [1.0, 3.0], [0.0, 0.0]];
    let curve = Curve::new(2, knots, points, vec![1.0; 5]);
    let d = signed_distance(&curve, [2.6, -1.0], 1.0, &Search::DEFAULT)?;
    assert!((d.abs() - 1.0).abs() < 1e-9, "{d}");
    Ok(())
}

/// About a corner of 4°, the search finds the corner only within its tolerance, as often
/// on one side of its knot as on the other. Worked out first (2026-10-24): taking both
/// tangents at the parameter found gave 4 528 wrong signs in 40 560 points whose nearest
/// point is a corner of 4° to 156°; taking them at the knot, none.
#[test]
fn at_a_sharp_corner_the_sign_takes_the_corner_s_two_tangents() -> Result<(), BoxError> {
    let apex = [10.0 - 6.0 * 4.0_f64.to_radians().cos(), 6.0 * 4.0_f64.to_radians().sin()];
    let triangle = Curve::polyline(vec![[0.0, 0.0], [10.0, 0.0], apex, [0.0, 0.0]]);
    let turn = orientation(&triangle)?;
    // Inside: left of each edge, the triangle being anticlockwise.
    let left = |a: [f64; 2], b: [f64; 2], p: [f64; 2]| {
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 0.0
    };
    let (mut checked, mut wrong) = (0, 0);
    for i in 0..60 {
        for j in 0..60 {
            let r = 0.05 + 2.0 * f64::from(i) / 59.0;
            let t = std::f64::consts::TAU * f64::from(j) / 60.0;
            let p = [10.0 + r * t.cos(), r * t.sin()];
            let inside = left([0.0, 0.0], [10.0, 0.0], p)
                && left([10.0, 0.0], apex, p)
                && left(apex, [0.0, 0.0], p);
            let d = signed_distance(&triangle, p, turn, &Search::DEFAULT)?;
            checked += 1;
            if (d < 0.0) != inside {
                wrong += 1;
            }
        }
    }
    assert_eq!((wrong, checked), (0, 3600));
    Ok(())
}

#[test]
fn a_search_given_too_few_steps_says_so() {
    let circle = Curve::circle([0.0, 0.0], 1.0);
    let few = Search { max_steps: 2, ..Search::DEFAULT };
    assert_eq!(nearest(&circle, [2.0, 0.5], &few), Err(EvalError::NotConverged { steps: 2 }));
}
