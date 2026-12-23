//! A law's values (ARCHITECTURE.md §4.1) against values worked out another way (TESTING.md
//! T8): Bernstein polynomials for one span, the Cox–de Boor recursion of the basis
//! functions for several, both divided by the weighted basis's sum.

/// What the tests share.
pub mod common;

use common::float;

use std::error::Error;

use stampo::law::value;
use stampo::{EvalError, Settings, Unit, evaluate};
use stampo_param::{Graph, InterpolationError, Law, MAX_POINTS, Node};

type BoxError = Box<dyn Error + Send + Sync>;

const CLOSE: f64 = 1e-12;

fn parameters() -> impl Iterator<Item = f64> {
    (0..=40_u32).map(|k| f64::from(k) / 40.0)
}

/// What a law keeps within, by its control values: their largest in size, a negative one
/// counted, and whether each is above zero, zero and no number not.
#[test]
fn a_law_s_largest_value_and_its_sign_are_its_control_values() {
    let law = |values: [f64; 3]| {
        Law::new(1, vec![0.0, 0.0, 1.0, 2.0, 2.0], values.to_vec(), vec![1.0; 3])
    };
    for (values, largest, positive) in [
        ([1.0, 4.0, 2.0], 4.0, true),
        ([1.0, -4.0, 2.0], 4.0, false),
        ([1.0, 0.0, 2.0], 2.0, false),
        ([1.0, 2.0, f64::NAN], 2.0, false),
    ] {
        let found = law(values);
        assert_eq!(found.largest().to_bits(), f64::to_bits(largest), "{values:?}");
        assert_eq!(found.is_positive(), positive, "{values:?}");
    }
}

#[test]
fn a_linear_law_runs_straight_and_is_clamped() -> Result<(), BoxError> {
    let law = Law::linear(2.0, 4.0);
    for t in parameters() {
        let v: f64 = value(&law, t)?;
        assert!((v - (2.0 + 2.0 * t)).abs() < CLOSE, "{t}: {v}");
    }
    assert_eq!(value::<f64>(&law, -1.0)?.to_bits(), 2.0_f64.to_bits());
    assert_eq!(value::<f64>(&law, 2.0)?.to_bits(), 4.0_f64.to_bits());
    let constant: f32 = value(&Law::constant(-1.5), 0.7)?;
    assert_eq!(constant.to_bits(), (-1.5_f32).to_bits());
    Ok(())
}

#[test]
fn a_rational_quadratic_is_its_bernstein_form() -> Result<(), BoxError> {
    let (values, weights) = ([1.0, 5.0, 2.0], [1.0, 3.0, 1.0]);
    let law = Law::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], values.to_vec(), weights.to_vec());
    for t in parameters() {
        let b = [(1.0 - t).powi(2), 2.0 * t * (1.0 - t), t * t];
        let num: f64 = (0..3).map(|i| b[i] * weights[i] * values[i]).sum();
        let den: f64 = (0..3).map(|i| b[i] * weights[i]).sum();
        let v: f64 = value(&law, t)?;
        assert!((v - num / den).abs() < CLOSE, "{t}: {v} against {}", num / den);
    }
    Ok(())
}

/// The basis function N_{i,p} at `t` by the Cox–de Boor recursion, its spans half-open but
/// for the last, closed at the domain's end.
fn basis(knots: &[f64], i: usize, p: usize, t: f64) -> f64 {
    if p == 0 {
        let (lo, hi) = (knots[i], knots[i + 1]);
        let last = hi.to_bits() == knots[knots.len() - 1].to_bits() && lo < hi;
        return if (lo <= t && t < hi) || (last && t.to_bits() == hi.to_bits()) {
            1.0
        } else {
            0.0
        };
    }
    let part = |num: f64, den: f64| if den == 0.0 { 0.0 } else { num / den };
    part(t - knots[i], knots[i + p] - knots[i]) * basis(knots, i, p - 1, t)
        + part(knots[i + p + 1] - t, knots[i + p + 1] - knots[i + 1])
            * basis(knots, i + 1, p - 1, t)
}

#[test]
fn a_law_of_several_spans_is_its_basis_sum() -> Result<(), BoxError> {
    let knots = [0.0, 0.0, 0.0, 0.3, 0.5, 1.0, 1.0, 1.0];
    let values = [1.0, -2.0, 4.0, 0.5, 3.0];
    let weights = [1.0, 2.0, 0.5, 1.0, 1.5];
    let law = Law::new(2, knots.to_vec(), values.to_vec(), weights.to_vec());
    for t in parameters() {
        let n: Vec<f64> = (0..5).map(|i| basis(&knots, i, 2, t) * weights[i]).collect();
        let want = (0..5).map(|i| n[i] * values[i]).sum::<f64>() / n.iter().sum::<f64>();
        let v: f64 = value(&law, t)?;
        assert!((v - want).abs() < CLOSE, "{t}: {v} against {want}");
    }
    Ok(())
}

#[test]
fn a_law_evaluated_alone_is_no_solid() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let law = graph.add(Node::Law(Law::linear(1.0, 2.0)))?;
    let refused = evaluate(&graph, law, &Settings::new(0.5, 3)?);
    assert!(matches!(refused, Err(EvalError::NotASolid { node }) if node == law), "{refused:?}");
    Ok(())
}

/// Q18's spacings: the n − 1 steps between n points, 1 each, alternating 1 and 4, rising
/// evenly from 1 to 4, or 1 over the first half and 10 over the second.
const SPACINGS: [&str; 4] = ["even", "alternating", "ramp", "cluster"];

/// `n` abscissae from `a` to `b` at `spacing`, the last `b` exactly.
fn abscissae(spacing: &str, n: usize, a: f64, b: f64) -> Vec<f64> {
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

/// A2: through a cubic's values at its abscissae on [−1, 2], at each spacing, from 4 to 33
/// points, the law is the cubic within 1e-9 of its largest value over 1001 abscissae, Q18's
/// spike's measure; measured 1.377e-15 at most (2026-11-19). Uneven spacings make the
/// abscissae differ from evenly spaced ones, which the test asserts.
#[test]
fn a_law_through_a_cubic_s_values_is_the_cubic() -> Result<(), BoxError> {
    let cubic = |x: f64| ((x - 2.0) * x + 0.5) * x + 1.0;
    let samples: Vec<f64> = (0..=1000).map(|s| -1.0 + 3.0 * float(s) / 1000.0).collect();
    let top = samples.iter().map(|&x| cubic(x).abs()).fold(0.0, f64::max);
    let mut uneven = 0;
    for spacing in SPACINGS {
        for n in [4, 5, 9, 17, 33] {
            let xs = abscissae(spacing, n, -1.0, 2.0);
            if xs
                .iter()
                .enumerate()
                .any(|(i, x)| (x - (-1.0 + 3.0 * float(i) / float(n - 1))).abs() > 1e-3)
            {
                uneven += 1;
            }
            let points: Vec<[f64; 2]> = xs.iter().map(|&x| [x, cubic(x)]).collect();
            let law = Law::through(&points)?;
            for &x in &samples {
                let off = (value::<f64>(&law, x)? - cubic(x)).abs();
                assert!(off <= 1e-9 * top, "{spacing}, {n} points, at {x}: {off:e}");
            }
        }
    }
    assert!(uneven >= 15, "only {uneven} sets are spaced unevenly");
    Ok(())
}

/// A1: through sin x + 2 on [0, 6], at each spacing, from 2 to 33 points, the law takes
/// each value at its abscissa within 1e-9 of 3, the values' bound; measured 4.441e-16 at
/// most (2026-11-19).
#[test]
fn a_law_through_values_takes_them_at_their_abscissae() -> Result<(), BoxError> {
    for spacing in SPACINGS {
        for n in [2, 3, 9, 33] {
            let points: Vec<[f64; 2]> =
                abscissae(spacing, n, 0.0, 6.0).iter().map(|&x| [x, x.sin() + 2.0]).collect();
            let law = Law::through(&points)?;
            for &[x, y] in &points {
                let off = (value::<f64>(&law, x)? - y).abs();
                assert!(off <= 1e-9 * 3.0, "{spacing}, {n} points, at {x}: {off:e}");
            }
        }
    }
    Ok(())
}

/// The degree is n − 1 below four points and 3 from four, on knots clamped at the first
/// abscissa and the last.
#[test]
fn a_law_through_few_values_is_of_lower_degree_on_its_abscissae() -> Result<(), BoxError> {
    let points = |n: usize| -> Vec<[f64; 2]> {
        (0..n).map(|i| [1.0 + 2.0 * float(i), float(i * i)]).collect()
    };
    let cases: [(usize, u32, Vec<f64>); 3] = [
        (2, 1, vec![1.0, 1.0, 3.0, 3.0]),
        (3, 2, vec![1.0, 1.0, 1.0, 5.0, 5.0, 5.0]),
        (4, 3, vec![1.0, 1.0, 1.0, 1.0, 7.0, 7.0, 7.0, 7.0]),
    ];
    for (n, degree, knots) in cases {
        let law = Law::through(&points(n))?;
        assert_eq!((law.degree(), law.knots()), (degree, knots.as_slice()), "{n} points");
        assert_eq!(law.weights(), vec![1.0; n].as_slice());
    }
    Ok(())
}

/// What cannot be passed through is refused, its index naming the point; 256 points, the
/// most, give a law a graph takes (measured 139 ms in the dev profile, 2026-11-19).
#[test]
fn a_law_through_values_refuses_what_it_cannot_pass_through() -> Result<(), BoxError> {
    let many: Vec<[f64; 2]> = (0..=MAX_POINTS).map(|i| [float(i), 0.0]).collect();
    let cases = [
        (vec![], InterpolationError::TooFewPoints { count: 0, minimum: 2 }),
        (vec![[0.0, f64::NAN]], InterpolationError::TooFewPoints { count: 1, minimum: 2 }),
        (many, InterpolationError::TooManyPoints { count: 257, most: 256 }),
        (vec![[0.0, 0.0], [f64::NAN, 1.0], [2.0, 0.0]], InterpolationError::NotFinite { index: 1 }),
        (
            vec![[0.0, 0.0], [1.0, f64::INFINITY], [f64::NAN, 0.0]],
            InterpolationError::NotFinite { index: 1 },
        ),
        (
            vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [2.0, 0.0]],
            InterpolationError::NotIncreasing { index: 2 },
        ),
        (vec![[0.0, 0.0], [2.0, 0.0], [1.0, 1.0]], InterpolationError::NotIncreasing { index: 2 }),
    ];
    for (points, error) in cases {
        assert_eq!(Law::through(&points).err(), Some(error), "{} points", points.len());
    }
    // Finite values whose control values pass the largest float: an overflow, not a
    // singular system (ADR-0024, M4a's review).
    let past = [[0.0, 0.0], [1.0, 1.7e308], [1.1, -1.7e308], [2.0, 0.0], [3.0, 1.0]];
    assert_eq!(Law::through(&past).err(), Some(InterpolationError::Overflow));
    let most: Vec<[f64; 2]> =
        abscissae("cluster", MAX_POINTS, 0.0, 1.0).iter().map(|&x| [x, x * x]).collect();
    Graph::new(Unit::Millimetre).add(Node::Law(Law::through(&most)?))?;
    Ok(())
}
