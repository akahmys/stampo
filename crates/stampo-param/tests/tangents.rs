//! A formula's tangent by a parameter (ADR-0055), against derivatives worked out by hand: at
//! ordinary values, and where a function is infinitely steep, undefined to one side, or its
//! derivative's own steps leave the range of f64.

use std::error::Error;
use std::f64::consts::{LN_2, PI};

use stampo_param::{
    ExprError, Expression, Formula, Graph, GraphError, Node, Parameter, Unit, Value,
};

type BoxError = Box<dyn Error + Send + Sync>;

/// `text`'s tangent, `a` and `b` each a value and its own tangent.
fn tangent(text: &str, a: (f64, f64), b: (f64, f64)) -> Result<f64, ExprError> {
    let value = |name: &str| Some(if name == "a" { a } else { b });
    Expression::parse(text)?.tangent(value).map(|(_, d)| d)
}

/// An expression, `a`, `b`, and the tangent wanted.
type Row = (&'static str, (f64, f64), (f64, f64), f64);

/// Each row's tangent, to within 4 units in the last place of `want`.
fn check(rows: &[Row]) -> Result<(), BoxError> {
    for (text, a, b, want) in rows {
        let got = tangent(text, *a, *b)?;
        let near = (got - want).abs() <= 4.0 * f64::EPSILON * want.abs();
        assert!(
            near || got.to_bits() == want.to_bits(),
            "{text} at {a:?}, {b:?}: {got}, not {want}"
        );
    }
    Ok(())
}

/// Every operator's and function's tangent at an ordinary value.
#[test]
fn a_tangent_is_the_derivative_worked_out() -> Result<(), BoxError> {
    let (m, n) = ((3.0, 2.0), (4.0, -1.0));
    check(&[
        ("-a", m, n, -2.0),
        ("a + b", m, n, 1.0),
        ("a - b", m, n, 3.0),
        ("a * b", m, n, 5.0),
        ("a / b", m, n, 11.0 / 16.0),
        ("sqrt(b)", m, n, -0.25),
        ("abs(-a)", m, n, 2.0),
        ("exp(a)", m, n, 2.0 * 3.0_f64.exp()),
        ("ln(b)", m, n, -0.25),
        ("sin(a)", m, n, 2.0 * 3.0_f64.cos()),
        ("cos(a)", m, n, -2.0 * 3.0_f64.sin()),
        ("tan(a)", m, n, 2.0 / 3.0_f64.cos().powi(2)),
        ("asin(a / 5)", m, n, 0.5),
        ("acos(a / 5)", m, n, -0.5),
        ("atan(a)", m, n, 0.2),
        ("atan2(a, b)", m, n, 11.0 / 25.0),
        ("min(a, b)", m, n, 2.0),
        ("max(a, b)", m, n, -1.0),
        ("pow(a, 2)", m, n, 12.0),
        ("pow(2, b)", m, n, -16.0 * LN_2),
        ("pow(a, b)", m, n, 216.0 - 81.0 * 3.0_f64.ln()),
    ])
}

/// What does not move carries nothing, however steep a function is there.
#[test]
fn what_does_not_move_carries_no_tangent() -> Result<(), BoxError> {
    let one = (1.0, 1.0);
    check(&[
        ("a + sqrt(b)", one, (0.0, 0.0), 1.0),
        ("a + asin(b)", one, (1.0, 0.0), 1.0),
        ("a + acos(b)", one, (-1.0, 0.0), 1.0),
        ("a + pow(b, 0.5)", one, (0.0, 0.0), 1.0),
        ("a + pow(-2, b)", one, (2.0, 0.0), 1.0),
        ("a + atan2(b, b)", one, (0.0, 0.0), 1.0),
        ("a + atan(1 / b)", one, (0.0, 0.0), 1.0),
        ("a + b / 1e200", one, (1e-200, 0.0), 1.0),
    ])
}

/// 0ⁿ is 0 at every n above 0, and x⁰ 1 at every x: neither moves.
#[test]
fn a_power_at_zero_does_not_move() -> Result<(), BoxError> {
    check(&[
        ("pow(a, b)", (0.0, 0.0), (2.0, 1.0), 0.0),
        ("pow(a, 0)", (0.0, 1.0), (0.0, 0.0), 0.0),
        ("pow(a, b)", (0.0, 1.0), (1.0, 1.0), 1.0),
        ("pow(a, b)", (0.0, 1.0), (2.0, 1.0), 0.0),
    ])
}

/// A min's and a max's operand that is no number is passed over with its tangent, and a tie's
/// tangent is towards a larger parameter.
#[test]
fn a_minimum_s_tangent_is_its_operand_s() -> Result<(), BoxError> {
    let (one, none) = ((1.0, 1.0), (-1.0, 5.0));
    check(&[
        ("min(a, ln(b))", one, none, 1.0),
        ("min(ln(b), a)", one, none, 1.0),
        ("max(a, ln(b))", one, none, 1.0),
        ("max(ln(b), a)", one, none, 1.0),
        ("min(a, b)", one, (1.0, -2.0), -2.0),
        ("min(b, a)", one, (1.0, -2.0), -2.0),
        ("max(a, b)", one, (1.0, -2.0), 1.0),
        ("max(b, a)", one, (1.0, -2.0), 1.0),
        ("min(a, b)", one, (2.0, -2.0), 1.0),
        ("max(a, b)", one, (2.0, -2.0), -2.0),
    ])
}

/// A tangent within f64's range is found where a square on the way to it is not, and to its
/// last places next to an arcsine's end.
#[test]
fn a_tangent_s_steps_stay_in_range() -> Result<(), BoxError> {
    let near = 1.0 - 2.0_f64.powi(-40);
    // 1 − near², exactly 2⁻³⁹ − 2⁻⁸⁰.
    let gap = 2.0_f64.powi(-39) - 2.0_f64.powi(-80);
    check(&[
        ("a / b", (1.0, 1.0), (1e200, 0.0), 1e-200),
        ("a / b", (1e-180, 1.0), (1e-170, 0.0), 1e170),
        ("a / b", (1e200, 0.0), (1e200, 1e200), -1.0),
        ("a / b", (1e-200, 0.0), (1e-200, 1e-200), -1.0),
        ("atan2(a, b)", (1e200, 1e200), (1e200, 0.0), 0.5),
        ("atan2(a, b)", (1e-200, 1e-200), (1e-200, 0.0), 0.5),
        ("atan(a)", (1e200, 1e300), (0.0, 0.0), 1e-100),
        ("asin(a)", (near, 1.0), (0.0, 0.0), 1.0 / gap.sqrt()),
        ("acos(a)", (near, 1.0), (0.0, 0.0), -1.0 / gap.sqrt()),
    ])
}

/// One that moves where a function is infinitely steep has no finite tangent, nor one where a
/// tie's other operand has none: neither is answered by a number.
#[test]
fn a_tangent_that_is_no_number_is_said_so() -> Result<(), BoxError> {
    let zero = (0.0, 1.0);
    for text in ["sqrt(a)", "asin(a + 1)", "pow(a, 0.5)", "atan2(a, a)", "sqrt(a) * sqrt(a)"] {
        let got = tangent(text, zero, zero)?;
        assert!(!got.is_finite(), "{text}: {got}");
    }
    for text in ["min(b, sqrt(a) * sqrt(a))", "max(sqrt(a) * sqrt(a), b)"] {
        let got = tangent(text, zero, zero)?;
        assert!(got.is_nan(), "{text}: {got}");
    }
    Ok(())
}

/// A graph's tangents by p reach no formula of k alone, and one of both only by p; those by a
/// node it does not hold, or by one that is no parameter, are refused.
#[test]
fn a_graph_s_tangents_are_by_a_parameter_alone() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let k = graph.add(Node::Parameter(Parameter::new("k", 0.0)))?;
    let p = graph.add(Node::Parameter(Parameter::new("p", 1.0)))?;
    let alone = graph.add(Node::Formula(Formula::new("alone", "sqrt(k)", vec![k])?))?;
    let both = graph.add(Node::Formula(Formula::new("both", "sqrt(k) + pi * p", vec![k, p])?))?;
    let by = graph.tangents(p)?;
    assert!(!by.reaches(alone), "reached by a parameter it does not name");
    assert!(by.reaches(both));
    assert_eq!(by.of(Value::Scalar(both)).to_bits(), PI.to_bits());
    let mut other = graph.clone();
    let far = other.add(Node::Parameter(Parameter::new("far", 1.0)))?;
    assert!(matches!(graph.tangents(far), Err(GraphError::UnknownNode(id)) if id == far));
    assert!(matches!(graph.tangents(both), Err(GraphError::NotAParameter { .. })));
    Ok(())
}
