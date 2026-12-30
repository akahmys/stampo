//! The point of a curve nearest a given point (ARCHITECTURE.md §5.1), against references
//! worked out another way (TESTING.md T8).
//!
//! Worked out first: on a circle the squared distance, as a function of the angle, has one
//! minimum, so the best of 16 samples a quarter lies within a sample of it, and the
//! bracket holds it; only points near the centre, from which every point is as near, are
//! left out.
//!
//! None missed: on curves of degrees up to 25 and weights up to a hundred times 1 either way,
//! against the least of 1000 points a span, some lying where 16 a span show no bracket; and so
//! on paths on a map and on ruled surfaces, whose distance's slope is no polynomial.

use std::error::Error;

use stampo::EvalError;
use stampo::curve::{nearest, nearest_3d, point, point_3d};
use stampo::internal::{orientation, signed_distance};
use stampo::path::Path;
use stampo::surface::Ruled;
use stampo_param::{Curve, Curve3d};

type BoxError = Box<dyn Error + Send + Sync>;

/// A distance's error: the parameter's, squared, far below this.
const DISTANCE_TOLERANCE: f64 = 1e-9;
/// A nearest point's error: the parameter's times the curve's speed, below this.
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
            let found = nearest(&circle, p)?;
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
            let found = nearest(&line, p)?;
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
    let found = nearest(&line, [-3.0, -1.0])?;
    assert!(found.u.abs() <= 0.0, "u = {}", found.u);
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
    let d = signed_distance(&curve, [2.6, -1.0], 1.0)?;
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
            let d = signed_distance(&triangle, p, turn)?;
            checked += 1;
            if (d < 0.0) != inside {
                wrong += 1;
            }
        }
    }
    assert_eq!((wrong, checked), (0, 3600));
    Ok(())
}

/// Numbers from 0 to 1, the same on every run.
struct Random(u64);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        f64::from(u32::try_from(self.0 >> 32).unwrap_or(0)) / f64::from(u32::MAX)
    }

    fn from(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
}

/// A curve's degree, knots, control points in space and weights.
type Net = (u32, Vec<f64>, Vec<[f64; 3]>, Vec<f64>);

/// An open curve's net about the origin, its points anywhere, its weights within `spread` times 1 either way.
fn net(degree: u32, spans: u32, spread: f64, r: &mut Random) -> Net {
    let order = usize::try_from(degree).unwrap_or(0) + 1;
    let mut knots = vec![0.0; order];
    knots.extend((1..spans).map(|k| f64::from(k) / f64::from(spans)));
    knots.extend(vec![1.0; order]);
    let count = degree + spans;
    let points: Vec<_> = (0..count).map(|_| [(); 3].map(|()| r.from(-5.0, 5.0))).collect();
    let weights = points.iter().map(|_| spread.powf(r.from(-1.0, 1.0))).collect();
    (degree, knots, points, weights)
}

/// The least of the distances `at` gives at 1000 points a span, and whether 16 a span show no
/// bracket about it: no sample no farther than its neighbours beside it.
fn sampled(
    spans: u32,
    at: impl Fn(f64) -> Result<f64, EvalError>,
) -> Result<(f64, bool), EvalError> {
    let of = |each: u32| -> Result<Vec<f64>, EvalError> {
        (0..=each * spans).map(|k| at(f64::from(k) / f64::from(each * spans))).collect()
    };
    let (fine, coarse) = (of(1000)?, of(16)?);
    let (mut least, mut place) = (f64::INFINITY, 0);
    for (k, d) in fine.iter().enumerate() {
        if *d < least {
            (least, place) = (*d, k);
        }
    }
    // The coarse samples either side of it.
    let before = place * 16 / 1000;
    let low = |k: usize| {
        let own = coarse.get(k).copied().unwrap_or(f64::INFINITY);
        let beside = [k.checked_sub(1), Some(k + 1)];
        beside.iter().flatten().filter_map(|j| coarse.get(*j)).all(|d| own <= *d)
    };
    Ok((least, !(low(before) || low(before + 1))))
}

#[test]
fn no_nearest_point_is_missed() -> Result<(), BoxError> {
    let mut r = Random(7);
    let (mut hidden, mut hidden_3d, mut asked) = (0, 0, 0);
    for (degree, spans, spread) in
        [(3, 5, 1.0), (3, 5, 100.0), (12, 1, 10.0), (25, 1, 10.0), (25, 1, 100.0)]
    {
        for _ in 0..12 {
            let (degree, knots, points, weights) = net(degree, spans, spread, &mut r);
            let plane = points.iter().map(|[x, y, _]| [*x, *y]).collect();
            let curve = Curve::new(degree, knots.clone(), plane, weights.clone());
            let space = Curve3d::new(degree, knots, points, weights);
            let path = Path::from_curve3d(&space);
            for k in 0..40 {
                // Anywhere about it, or by an end of it, where it runs fastest.
                let p = if k % 2 == 0 {
                    [r.from(-7.0, 7.0), r.from(-7.0, 7.0), r.from(-3.0, 3.0)]
                } else {
                    let by: [f64; 3] = point_3d(&space, f64::from(k / 2 % 2))?;
                    by.map(|c| c + r.from(-0.1, 0.1))
                };
                let q = [p[0], p[1]];
                let from =
                    |u: f64| point(&curve, u).map(|[x, y]: [f64; 2]| (x - q[0]).hypot(y - q[1]));
                let from_3d = |u: f64| {
                    let [x, y, z]: [f64; 3] = point_3d(&space, u)?;
                    Ok((x - p[0]).hypot(y - p[1]).hypot(z - p[2]))
                };
                let ((least, missed), (least_3d, missed_3d)) =
                    (sampled(spans, from)?, sampled(spans, from_3d)?);
                let (found, signed) = (nearest(&curve, q)?, signed_distance(&curve, q, 1.0)?);
                let (in_space, on_path) = (nearest_3d(&space, p)?, path.nearest(p)?);
                for (what, d, least) in [
                    ("nearest", found.distance, least),
                    ("signed_distance", signed.abs(), least),
                    ("nearest_3d", in_space.distance, least_3d),
                    ("a path", on_path.distance, least_3d),
                ] {
                    assert!(d <= least + DISTANCE_TOLERANCE, "{what}: {d}, not {least}, at {p:?}");
                }
                // Each a distance the curve has.
                assert!((from(found.u)? - found.distance).abs() <= DISTANCE_TOLERANCE);
                assert!((from_3d(in_space.u)? - in_space.distance).abs() <= DISTANCE_TOLERANCE);
                hidden += u32::from(missed);
                hidden_3d += u32::from(missed_3d);
                asked += 1;
            }
        }
    }
    assert!(hidden > 1 && hidden_3d > 1, "{hidden} and {hidden_3d} of {asked} hidden");
    Ok(())
}

/// Two paths, and the one between them where the second is the first.
struct Fixture {
    name: &'static str,
    meridians: Option<[Curve; 2]>,
    nets: [Net; 2],
}

/// On a map whose meridian is a cubic, or three lines, or a line along the axis, a path running
/// past both of its ends; or in space.
fn fixtures(r: &mut Random) -> Vec<Fixture> {
    let cubic = |z: f64| {
        let points = vec![[1.5, z + 2.0], [1.9, z - 0.3], [4.0, z - 0.7], [6.5, z + 0.4], [9.0, z]];
        let knots = vec![0.0, 0.0, 0.0, 0.0, 0.4, 1.0, 1.0, 1.0, 1.0];
        Curve::new(3, knots, points, vec![1.0, 0.8, 1.0, 1.3, 1.0])
    };
    let lines = |z| Curve::polyline(vec![[1.5, z], [4.0, z + 1.7], [6.1, z - 0.9], [9.0, z]]);
    let along = |z| Curve::polyline(vec![[2.0, z], [2.0, z + 5.0]]);
    let mut out = Vec::new();
    for (degree, spans, spread) in [(3, 5, 1.0), (3, 5, 100.0), (12, 2, 10.0), (25, 1, 100.0)] {
        for (name, meridians) in [
            ("in space", None),
            ("on a cubic", Some([cubic(0.0), cubic(1.3)])),
            ("on lines", Some([lines(0.0), lines(1.3)])),
            ("along the axis", Some([along(0.0), along(1.3)])),
        ] {
            let nets = [(); 2].map(|()| {
                let (degree, knots, mut points, weights) = net(degree, spans, spread, r);
                if meridians.is_some() {
                    // m′ from −0.5 to 3, a meridian's being 1.9 to 2.5 long; θ to a turn.
                    points =
                        points.iter().map(|[x, y, _]| [1.25 + 0.35 * x, 0.6 * y, 0.0]).collect();
                }
                (degree, knots, points, weights)
            });
            out.push(Fixture { name, meridians, nets });
        }
    }
    out
}

/// The distance from `p` to the segment from `a` to `b`.
fn from_segment(p: [f64; 3], [a, b]: [[f64; 3]; 2]) -> f64 {
    let d = [0, 1, 2].map(|c| b[c] - a[c]);
    let (over, own) =
        (0..3).fold((0.0, 0.0), |(o, l), c| (o + (p[c] - a[c]) * d[c], l + d[c] * d[c]));
    let s = if own > 0.0 { (over / own).clamp(0.0, 1.0) } else { 0.0 };
    (0..3).map(|c| (p[c] - a[c] - s * d[c]).powi(2)).sum::<f64>().sqrt()
}

/// The points asked about the rulings `at`: about them, by an end, between two and on the axis.
fn asked(at: &[[[f64; 3]; 2]], r: &mut Random) -> Vec<[f64; 3]> {
    let one = |r: &mut Random| {
        let places = f64::from(u32::try_from(at.len() - 1).unwrap_or(0));
        let place = r.from(0.0, places).floor();
        // The place, counted to rather than cast.
        let k = (0..at.len() - 1).take_while(|k| f64::from(u32::try_from(*k).unwrap_or(0)) < place);
        at[k.count()][0]
    };
    let mut out = Vec::new();
    for _ in 0..10 {
        let (x, y) = (one(r), one(r));
        let between = [0, 1, 2].map(|c| 0.5 * (x[c] + y[c]));
        out.push(between);
        out.push(between.map(|c| c + r.from(-1.5, 1.5)));
        out.push(at[0][0].map(|c| c + r.from(-0.1, 0.1)));
        out.push([0.0, 0.0, r.from(-3.0, 5.0)]);
    }
    out
}

#[test]
fn no_nearest_point_on_a_map_or_a_ruled_surface_is_missed() -> Result<(), BoxError> {
    let mut r = Random(11);
    let (mut hidden, mut count) = ([0_u32; 2], 0);
    for Fixture { name, meridians, nets } in fixtures(&mut r) {
        let spans = u32::try_from(nets[0].1.windows(2).filter(|w| w[0] < w[1]).count())?;
        let plane = nets.clone().map(|(degree, knots, points, weights)| {
            Curve::new(degree, knots, points.iter().map(|[x, y, _]| [*x, *y]).collect(), weights)
        });
        let space = nets.map(|(d, knots, points, weights)| Curve3d::new(d, knots, points, weights));
        let path = |k: usize| match &meridians {
            Some(meridians) => Path::new(&meridians[k], &plane[k]),
            None => Ok(Path::from_curve3d(&space[k])),
        };
        let (alone, surface) = (path(0)?, Ruled::new(path(0)?, path(1)?));
        // Every ruling of 1000 a span, taken once; those of 16 a span are among 2000's.
        let places = 2000 * spans;
        let rulings = (0..=places)
            .map(|k| {
                let t = f64::from(k) / f64::from(places);
                Ok([surface.point(0.0, t)?, surface.point(1.0, t)?])
            })
            .collect::<Result<Vec<_>, EvalError>>()?;
        for p in asked(&rulings, &mut r) {
            let (on_path, on_surface) = (alone.nearest(p)?, surface.nearest(p)?);
            for (k, (d, own)) in [
                (on_path.distance, alone.point(on_path.t)?.map(|c| [c, c])),
                (on_surface.distance, on_surface.point.map(|c| [c, c])),
            ]
            .into_iter()
            .enumerate()
            {
                let from =
                    |[a, b]: [[f64; 3]; 2]| from_segment(p, if k == 0 { [a, a] } else { [a, b] });
                let all: Vec<f64> = rulings.iter().map(|ends| from(*ends)).collect();
                let least = all.iter().copied().fold(f64::INFINITY, f64::min);
                assert!(d <= least + DISTANCE_TOLERANCE, "{name}, {k}: {d}, not {least}, at {p:?}");
                // A distance it has.
                let own = from_segment(p, [own.map(|c| c[0]); 2]);
                assert!((own - d).abs() <= DISTANCE_TOLERANCE, "{name}, {k}: {own}, not {d}");
                // Hidden where no sample of 16 a span no farther than those beside it is beside it.
                let coarse: Vec<f64> = all.iter().step_by(125).copied().collect();
                let place = all.iter().position(|d| *d <= least).unwrap_or(0) / 125;
                let low = |k: usize| {
                    let beside = [k.checked_sub(1), Some(k + 1)];
                    let own = coarse.get(k).copied().unwrap_or(f64::INFINITY);
                    beside.iter().flatten().filter_map(|j| coarse.get(*j)).all(|d| own <= *d)
                };
                hidden[k] += u32::from(!(low(place) || low(place + 1)));
            }
            count += 1;
        }
    }
    assert!(hidden.iter().all(|n| *n > 1), "{hidden:?} of {count} hidden");
    Ok(())
}

#[test]
fn a_point_past_a_blade_s_end_is_nearest_the_end_itself() -> Result<(), BoxError> {
    let line = |z: f64| {
        let points = vec![[0.0, 0.0, z], [2.0, 0.7, z], [4.0, 0.9, z + 0.3], [6.0, 0.1, z]];
        Curve3d::new(3, vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], points, vec![1.0; 4])
    };
    let (a, b) = (line(0.0), line(2.0));
    let surface = Ruled::new(Path::from_curve3d(&a), Path::from_curve3d(&b));
    for (end, inside) in [(0.0, 0.01), (1.0, 0.99)] {
        for s in [0.1, 0.5, 0.9] {
            let (at, by) = (surface.point(s, end)?, surface.point(s, inside)?);
            let near = surface.nearest([0, 1, 2].map(|c| at[c] + 5.0 * (at[c] - by[c])))?;
            // The end's face is named by its parameter alone.
            assert_eq!(near.t.to_bits(), f64::to_bits(end), "{near:?} past {end}");
        }
    }
    Ok(())
}

#[test]
fn a_point_on_the_axis_is_as_near_every_point_of_an_arc_about_it() -> Result<(), BoxError> {
    // Past the meridian's end the path stays at its radius: ten turns, every point as near.
    let meridian = Curve::polyline(vec![[1.0, 0.0], [3.0, 1.0]]);
    let on = Curve::polyline(vec![[9.0, 0.0], [9.0, 20.0 * std::f64::consts::PI]]);
    let near = Path::new(&meridian, &on)?.nearest([0.0, 0.0, 5.0])?;
    assert!((near.distance - 5.0).abs() <= DISTANCE_TOLERANCE, "{near:?}");
    Ok(())
}

/// Beside a curve's end, from 10⁻³ off it to a rounding of it, the end is nearest, whichever end
/// it is, wherever the curve lies and where a span's end is worked out a rounding from its last
/// control point: the span the end is of is not left out as farther than itself.
#[test]
fn beside_a_curve_s_end_the_end_is_nearest() -> Result<(), BoxError> {
    for shift in [0.0, 0.3, -7.1, 1e3] {
        let ends = [[shift + 0.3, shift], [shift + 0.9, shift]];
        let line = Curve::polyline(ends.to_vec());
        let bent = vec![ends[0], [shift + 0.5, shift + 0.2], [shift + 0.7, shift - 0.2], ends[1]];
        let knots = vec![0.0, 0.0, 0.0, 0.45, 1.0, 1.0, 1.0];
        let bent = Curve::new(2, knots, bent, vec![1.0, 1.3, 0.7, 1.9]);
        for (curve, (end, way)) in [&line, &bent]
            .into_iter()
            .flat_map(|c| ends.into_iter().zip([-1.0, 1.0]).map(move |of| (c, of)))
        {
            for k in 12..60 {
                let p = [end[0] + way * 0.75_f64.powi(2 * k), end[1]];
                let (off, found) = ((p[0] - end[0]).abs(), nearest(curve, p)?);
                let rounding = 8.0 * f64::EPSILON * (1.0 + shift.abs());
                assert!((found.distance - off).abs() <= rounding, "{found:?}, {off} off {end:?}");
            }
        }
    }
    Ok(())
}

/// Of points as near, the first along the curve is given, within a span, at a knot and at an
/// end: x = 3t − 2t² reaches 1 at a half and at its end, there and back again.
#[test]
fn of_points_as_near_the_first_is_given() -> Result<(), BoxError> {
    let points = vec![[0.0, 0.0], [1.5, 0.0], [1.0, 0.0]];
    let within = Curve::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], points, vec![1.0; 3]);
    let back = Curve::polyline(vec![[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [0.0, 0.0]]);
    let knot = back.knots().get(2).copied().ok_or("no knot")?;
    for (curve, p, first) in
        [(&within, [1.0, 0.0], 0.5), (&back, [1.0, 0.0], knot), (&back, [0.0, 0.0], 0.0)]
    {
        let found = nearest(curve, p)?;
        assert!(found.distance <= 0.0 && (found.u - first).abs() <= 0.0, "{found:?}, not {first}");
    }
    Ok(())
}

/// A coordinate past 10¹⁵⁰, whose square may be no float, is refused, of the curve or of the
/// point, on a plane curve, one in space, a path on a map and a surface; at 10¹⁵⁰ it is taken.
#[test]
fn a_point_too_far_for_its_square_is_refused() -> Result<(), BoxError> {
    for (size, taken) in [(1e150, true), (1.1e150, false), (1e200, false)] {
        let circle = Curve::circle([0.0, 0.0], 0.5 * size);
        let of = nearest(&circle, [size, 0.0]).map(|n| n.distance);
        let line = |y: f64| Curve3d::polyline(vec![[0.0, y, 0.0], [0.5 * size, y, 0.0]]);
        let (a, b) = (line(0.0), line(1.0));
        let space = nearest_3d(&a, [size, 0.0, 0.0]).map(|n| n.distance);
        let ruled = Ruled::new(Path::from_curve3d(&a), Path::from_curve3d(&b));
        let ruled = ruled.nearest([size, 0.0, 0.0]).map(|n| n.distance);
        let meridian = Curve::polyline(vec![[1.0, 0.0], [2.0, 0.0]]);
        let on = Curve::polyline(vec![[0.0, 0.0], [0.5, 0.0]]);
        let path = Path::new(&meridian, &on)?.nearest([size, 0.0, 0.0]).map(|n| n.distance);
        let whole = path.map(|d| 0.5 * d);
        for (name, found) in [("plane", of), ("space", space), ("ruled", ruled), ("map", whole)] {
            let right = match &found {
                Ok(d) => taken && (d / (0.5 * size) - 1.0).abs() < 1e-12,
                Err(e) => !taken && *e == EvalError::NotFinite,
            };
            assert!(right, "{name} at {size:e}: {found:?}");
        }
        let far = nearest(&Curve::circle([0.0, 0.0], size), [1.0, 0.0]);
        assert_eq!(far.is_ok(), taken, "a curve of {size:e}: {far:?}");
    }
    Ok(())
}
