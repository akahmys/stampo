//! Values of a law (ARCHITECTURE.md §4.1), generic over the scalar (§4.5): de Boor's
//! algorithm on homogeneous values, (w·v, w), shared with curves, then the division by the
//! weight.

use stampino_param::{Graph, Kind, Law, Node, NodeId};

use crate::curve::{Spline, de_boor};
use crate::error::EvalError;
use crate::scalar::Scalar;

/// The law node `id` of `graph`.
///
/// # Errors
///
/// [`EvalError::WrongKind`] if `id` is not a law.
pub(crate) fn of(graph: &Graph, id: NodeId) -> Result<&Law, EvalError> {
    let Node::Law(law) = graph.get(id)? else {
        return Err(EvalError::WrongKind { node: id, expected: Kind::Law });
    };
    Ok(law)
}

/// The value of `law` at the fraction `t` of its domain, from its first knot at 0 to its
/// last at 1: as a scroll and a sweep read their laws along their way.
///
/// # Errors
///
/// Those of [`value`].
pub(crate) fn at_fraction(law: &Law, t: f64) -> Result<f64, EvalError> {
    let knots = law.knots();
    let (a, b) = (knots.first().copied().unwrap_or(0.0), knots.last().copied().unwrap_or(1.0));
    value(law, a + t * (b - a))
}

/// The value of `law` at the fraction `t` of its domain carrying its tangent, `tv` its
/// value, as [`at_fraction`] (ADR-0055).
///
/// # Errors
///
/// Those of [`value`].
pub(crate) fn at_fraction_at<T: Scalar>(law: &Law, t: T, tv: f64) -> Result<T, EvalError> {
    let knots = law.knots();
    let (a, b) = (knots.first().copied().unwrap_or(0.0), knots.last().copied().unwrap_or(1.0));
    let u = T::from_f64(a) + t * T::from_f64(b - a);
    value_at(law, u, a + tv * (b - a))
}

/// The value of `law` at parameter `t` carrying its tangent, `tv` its value (ADR-0055).
///
/// # Errors
///
/// Those of [`value`].
pub(crate) fn value_at<T: Scalar>(law: &Law, t: T, tv: f64) -> Result<T, EvalError> {
    let row = |at: usize| {
        Some([law.weights().get(at)? * law.values().get(at)?, 0.0, *law.weights().get(at)?])
    };
    let spline =
        Spline { degree: law.degree(), knots: law.knots(), count: law.values().len(), row };
    let [v, _, w]: [T; 3] = crate::curve::de_boor_at(&spline, t, tv)?;
    Ok(v / w)
}

/// The value of `law` at parameter `t`, clamped to its first and last knot.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] if the law's degree, knots, values and weights do not fit
/// together, as one a graph has checked always does.
pub fn value<T: Scalar>(law: &Law, t: f64) -> Result<T, EvalError> {
    let row = |at: usize| {
        Some([law.weights().get(at)? * law.values().get(at)?, 0.0, *law.weights().get(at)?])
    };
    let spline =
        Spline { degree: law.degree(), knots: law.knots(), count: law.values().len(), row };
    let [v, _, w]: [T; 3] = de_boor(&spline, t)?;
    Ok(v / w)
}
