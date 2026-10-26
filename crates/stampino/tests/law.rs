//! A law's values (ARCHITECTURE.md §4.1) against values worked out another way (TESTING.md
//! T8): Bernstein polynomials for one span, the Cox–de Boor recursion of the basis
//! functions for several, both divided by the weighted basis's sum.

use std::error::Error;

use stampino::law::value;
use stampino::{EvalError, Settings, Unit, evaluate};
use stampino_param::{Graph, Law, Node};

type BoxError = Box<dyn Error + Send + Sync>;

const CLOSE: f64 = 1e-12;

fn parameters() -> impl Iterator<Item = f64> {
    (0..=40_u32).map(|k| f64::from(k) / 40.0)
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
    let mut graph = Graph::new();
    let law = graph.add(Node::Law(Law::linear(1.0, 2.0)))?;
    let refused = evaluate(&graph, law, &Settings::new(0.5, 3, Unit::Millimetre)?);
    assert!(matches!(refused, Err(EvalError::NotASolid { node }) if node == law), "{refused:?}");
    Ok(())
}
