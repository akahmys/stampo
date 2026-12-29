//! A curve is evaluated as part of a solid, never as one (ADR-0012), and a curve through
//! points passes through them at chord length (ADR-0037).

/// What the tests share.
pub mod common;

use common::float;

use std::error::Error;
use std::f64::consts::PI;

use stampo::curve::{Side, point, tangent};
use stampo::law::value;
use stampo::{EvalError, Settings, Unit, evaluate};
use stampo_param::{Curve, Curve3d, Graph, InterpolationError, Law, MAX_DEGREE, MAX_POINTS, Node};

type BoxError = Box<dyn Error + Send + Sync>;

#[test]
fn a_curve_evaluated_alone_is_no_solid() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 3.0)))?;
    let refused = evaluate(&graph, circle, &Settings::new(0.5, 3)?);
    assert!(matches!(refused, Err(EvalError::NotASolid { node }) if node == circle), "{refused:?}");
    Ok(())
}

/// The spacings of Q18's spike: the n − 1 steps between n points, 1 each, alternating 1 and
/// 4, rising evenly from 1 to 4, or 1 over the first half and 10 over the second.
const SPACINGS: [&str; 4] = ["even", "alternating", "ramp", "cluster"];

/// `n` positions from `a` to `b` at `spacing`, the last `b` exactly.
fn positions(spacing: &str, n: usize, a: f64, b: f64) -> Vec<f64> {
    let m = n - 1;
    let steps: Vec<f64> = (0..m)
        .map(|k| match spacing {
            "alternating" if k % 2 == 1 => 4.0,
            "ramp" => 1.0 + 3.0 * float(k) / float(m.max(2) - 1),
            "cluster" if k >= m / 2 => 10.0,
            _ => 1.0,
        })
        .collect();
    let total: f64 = steps.iter().sum();
    let mut x = vec![a];
    let mut sum = 0.0;
    for s in &steps {
        sum += s;
        x.push(a + (b - a) * sum / total);
    }
    if let Some(last) = x.last_mut() {
        *last = b;
    }
    x
}

/// `n` points on the unit circle's arc from 0 to 270°, at `spacing`.
fn arc(spacing: &str, n: usize) -> Vec<[f64; 2]> {
    positions(spacing, n, 0.0, 1.5 * PI).iter().map(|a| [a.cos(), a.sin()]).collect()
}

/// The chord lengths of `points`, summed and divided by their total, computed here apart
/// from `Curve::through`.
fn chord_parameters(points: &[[f64; 2]]) -> Vec<f64> {
    let chords: Vec<f64> =
        points.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).collect();
    let total: f64 = chords.iter().sum();
    let mut sum = 0.0;
    std::iter::once(0.0)
        .chain(chords.iter().map(|c| {
            sum += c;
            sum / total
        }))
        .collect()
}

/// A1: the curve passes through each point, at its chord-length parameter, within 1e-9 of
/// the points' extent; measured 5.551e-16 at most (2026-11-19). Uneven spacings make chord
/// length differ from i/(n − 1), which the test asserts.
#[test]
fn a_curve_through_points_passes_through_them_at_chord_length() -> Result<(), BoxError> {
    let mut sets: Vec<Vec<[f64; 2]>> = Vec::new();
    for spacing in SPACINGS {
        for n in [9, 17, 33] {
            sets.push(arc(spacing, n));
        }
    }
    for n in 2..=4 {
        sets.push((0..n).map(|i| [float(i), float(i * i)]).collect());
    }
    let mut uneven = 0;
    for points in &sets {
        let curve = Curve::through(points)?;
        let u = chord_parameters(points);
        let n = points.len();
        if u.iter().enumerate().any(|(i, t)| (t - float(i) / float(n - 1)).abs() > 1e-3) {
            uneven += 1;
        }
        let lo = points.iter().fold([f64::MAX; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
        let hi = points.iter().fold([f64::MIN; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
        let extent = (hi[0] - lo[0]).hypot(hi[1] - lo[1]);
        for (i, (p, &t)) in points.iter().zip(&u).enumerate() {
            let q = point(&curve, t)?;
            let off = (q[0] - p[0]).hypot(q[1] - p[1]);
            assert!(off <= 1e-9 * extent, "{n} points, point {i}: {off:e}");
        }
    }
    assert!(uneven >= 9, "only {uneven} sets are spaced unevenly in chord length");
    Ok(())
}

/// The largest distance from the unit circle over 20 000 samples, and how many times the
/// turn of the tangent changes sign, a change counted above 1e-12 of the tangents' product.
fn against_the_circle(curve: &Curve) -> Result<(f64, usize), BoxError> {
    const SAMPLES: usize = 20_000;
    let mut deviation: f64 = 0.0;
    let (mut last, mut last_sign, mut changes): (Option<[f64; 2]>, i8, usize) = (None, 0, 0);
    for s in 0..=SAMPLES {
        let t = float(s) / float(SAMPLES);
        let p = point(curve, t)?;
        deviation = deviation.max((p[0].hypot(p[1]) - 1.0).abs());
        let d = tangent(curve, t, Side::After)?;
        if let Some(e) = last {
            let cross = e[0] * d[1] - e[1] * d[0];
            if cross.abs() > 1e-12 * e[0].hypot(e[1]) * d[0].hypot(d[1]) {
                let sign = if cross > 0.0 { 1 } else { -1 };
                if last_sign != 0 && sign != last_sign {
                    changes += 1;
                }
                last_sign = sign;
            }
        }
        last = Some(d);
    }
    Ok((deviation, changes))
}

/// A3: through 33 points on a 270° arc, at each spacing, the curve keeps within 1e-3 of the
/// circle, measured 1.428e-4 at most; from 9 to 33 points its turn never changes sign. At
/// 33 points alternating, uniform parameters were 1.354e-2 off and centripetal 1.039e-2
/// (2026-11-19).
#[test]
fn a_curve_through_an_arc_keeps_to_it() -> Result<(), BoxError> {
    for spacing in SPACINGS {
        for n in [9, 17, 33] {
            let (deviation, changes) = against_the_circle(&Curve::through(&arc(spacing, n))?)?;
            assert_eq!(changes, 0, "{spacing}, {n} points: the turn changed sign");
            if n == 33 {
                assert!(deviation <= 1e-3, "{spacing}, {n} points: {deviation:e} off");
            }
        }
    }
    Ok(())
}

/// The degree is n − 1 below four points and 3 from four, on knots clamped on 0 to 1.
#[test]
fn a_curve_through_few_points_is_of_lower_degree() -> Result<(), BoxError> {
    let points = |n: usize| -> Vec<[f64; 2]> { (0..n).map(|i| [float(i), float(i * i)]).collect() };
    let cases: [(usize, u32, Vec<f64>); 3] = [
        (2, 1, vec![0.0, 0.0, 1.0, 1.0]),
        (3, 2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0]),
        (4, 3, vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]),
    ];
    for (n, degree, knots) in cases {
        let curve = Curve::through(&points(n))?;
        assert_eq!((curve.degree(), curve.knots()), (degree, knots.as_slice()), "{n} points");
        assert_eq!(curve.weights(), vec![1.0; n].as_slice());
    }
    Ok(())
}

/// What cannot be passed through is refused, its index naming the point; 256 points, the
/// most, give a curve a graph takes (measured 138 ms in the dev profile, 2026-11-19).
#[test]
fn a_curve_through_points_refuses_what_it_cannot_pass_through() -> Result<(), BoxError> {
    let refused = |points: &[[f64; 2]]| Curve::through(points).err();
    let many: Vec<[f64; 2]> = (0..=MAX_POINTS).map(|i| [float(i), 0.0]).collect();
    let cases = [
        (vec![], InterpolationError::TooFewPoints { count: 0, minimum: 2 }),
        (vec![[0.0, 0.0]], InterpolationError::TooFewPoints { count: 1, minimum: 2 }),
        (many, InterpolationError::TooManyPoints { count: 257, most: 256 }),
        (vec![[0.0, 0.0], [1.0, f64::NAN], [2.0, 0.0]], InterpolationError::NotFinite { index: 1 }),
        (
            vec![[-1e308, 0.0], [1e308, 0.0], [1e308, 1.0]],
            InterpolationError::NotFinite { index: 1 },
        ),
        (
            vec![[0.0, 0.0], [1.0, 0.0], [1.0, 0.0], [2.0, 0.0]],
            InterpolationError::NotIncreasing { index: 2 },
        ),
        (vec![[1.0, 1.0], [1.0, 1.0]], InterpolationError::NotIncreasing { index: 1 }),
        (
            vec![[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [3.0, f64::NAN], [4.0, 0.0]],
            InterpolationError::NotFinite { index: 3 },
        ),
        (
            vec![[f64::INFINITY, 0.0], [1.0, 0.0], [2.0, 0.0]],
            InterpolationError::NotFinite { index: 0 },
        ),
    ];
    for (points, error) in cases {
        let space: Vec<_> = points.iter().map(|[x, y]| [*x, 0.5, *y]).collect();
        assert_eq!(Curve3d::through(&space).err(), Some(error), "{space:?} in space");
        assert_eq!(refused(&points), Some(error), "{} points", points.len());
    }
    let most = arc("cluster", MAX_POINTS);
    Graph::new(Unit::Millimetre).add(Node::Curve(Curve::through(&most)?))?;
    Ok(())
}

/// A curve and a law of the highest degree a graph takes, [`MAX_DEGREE`], are evaluated, de
/// Boor's rows held for every one of its order: each a Bézier whose control points lie evenly
/// on a line, so that it is the line at its parameter (linear precision), its derivative the
/// line's. One degree more, which no graph takes, is refused.
#[test]
fn a_curve_and_a_law_of_the_highest_degree_are_evaluated() -> Result<(), BoxError> {
    let bezier = |degree: u32| {
        let n = usize::try_from(degree).unwrap_or(usize::MAX);
        let at: Vec<f64> = (0..=n).map(|i| float(i) / float(n)).collect();
        let knots = [vec![0.0; n + 1], vec![1.0; n + 1]].concat();
        let points = at.iter().map(|x| [*x, 1.0 - *x]).collect();
        let curve = Curve::new(degree, knots.clone(), points, vec![1.0; n + 1]);
        (curve, Law::new(degree, knots, at, vec![1.0; n + 1]))
    };
    let (curve, law) = bezier(MAX_DEGREE);
    let mut worst: f64 = 0.0;
    for k in 0..=40_u32 {
        let t = f64::from(k) / 40.0;
        let [x, y]: [f64; 2] = point(&curve, t)?;
        let [dx, dy]: [f64; 2] = tangent(&curve, t, Side::After)?;
        let v: f64 = value(&law, t)?;
        for off in [x - t, y - (1.0 - t), dx - 1.0, dy + 1.0, v - t] {
            worst = worst.max(off.abs());
        }
    }
    // Measured 7.4e-15 at most, the derivative's (2026-11-26).
    assert!(worst < 1e-13, "worst {worst:e}");
    let (curve, law) = bezier(MAX_DEGREE + 1);
    assert_eq!(point(&curve, 0.5), Err(EvalError::InvalidCurve));
    assert_eq!(tangent(&curve, 0.5, Side::After), Err(EvalError::InvalidCurve));
    assert_eq!(value(&law, 0.5), Err(EvalError::InvalidCurve));
    Ok(())
}
