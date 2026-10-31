//! A closed curve profile cut into its spans, exact (ARCHITECTURE.md §6): the curve's NURBS
//! set in space, cut at its knots into a piece for each knot span of positive length, as the
//! SDF numbers its faces. A scroll, built by truck, cuts a curve of one span in two halves,
//! since truck has no edge from a vertex to itself.

use stampino::curve::{orientation, point};
use stampino_param::{Graph, Node, NodeId};

use crate::error::{BrepError, ProfileProblem};
use crate::nurbs::Row;
use crate::{kernel, profile};

/// The closed curve `curve`, the profile of `node`, cut into a row for each knot span of
/// positive length, its control points multiplied by `scale` and set in space by `place`,
/// and run anticlockwise in the plane of the curve's first coordinate across and its second
/// up if `anticlockwise`, else clockwise.
///
/// # Errors
///
/// [`BrepError::NotFinite`] for a control point not finite once scaled,
/// [`ProfileProblem::Crossing`] if the polygon through its samples crosses itself, which may
/// miss a crossing between two samples, and the errors in evaluating it and cutting it.
pub(crate) fn spans_of(
    graph: &Graph,
    node: NodeId,
    curve: NodeId,
    scale: f64,
    place: impl Fn([f64; 2]) -> arris::math::Point3,
    anticlockwise: bool,
) -> Result<Vec<Row>, BrepError> {
    let Node::Curve(curve) = graph.get(curve)? else {
        return Err(BrepError::Unsupported { node });
    };
    let points = profile::scaled(node, curve.points(), scale)?;
    if profile::crosses(&samples(curve)?) {
        return Err(BrepError::Profile { node, problem: ProfileProblem::Crossing });
    }
    let knots = curve.knots();
    let degree = usize::try_from(curve.degree()).map_err(|_| BrepError::Spline { node })?;
    let whole = arris::geom::NurbsCurve::new(
        degree,
        knots.to_vec(),
        points.iter().map(|p| place(*p)).collect(),
        curve.weights().to_vec(),
    )
    .map_err(|_| BrepError::Spline { node })?;
    let mut rows = Vec::new();
    for (a, b) in spans(knots) {
        let range = arris::math::Interval::new(a, b).map_err(|e| kernel::refused(node, e))?;
        let piece = whole.segment(range).map_err(|e| kernel::refused(node, e))?;
        rows.push(Row {
            degree: piece.degree(),
            knots: piece.knots().to_vec(),
            points: piece.control_points().to_vec(),
            weights: piece.weights().to_vec(),
        });
    }
    let turn = orientation(curve)?;
    if (turn > 0.0) != anticlockwise {
        rows.reverse();
        rows = rows
            .iter()
            .map(crate::nurbs::reversed)
            .collect::<Option<_>>()
            .ok_or(BrepError::Spline { node })?;
    }
    Ok(rows)
}

/// The spans of the closed curve `id`: a face's each, swept.
pub(crate) fn span_count(graph: &Graph, node: NodeId, id: NodeId) -> Result<usize, BrepError> {
    let Node::Curve(curve) = graph.get(id)? else {
        return Err(BrepError::Unsupported { node });
    };
    Ok(spans(curve.knots()).count())
}

/// Samples a knot span, as the SDF takes the curve's turn (`stampino::curve::orientation`).
const SAMPLES_PER_SPAN: u32 = 16;

/// The polygon through the curve's samples, as its turn's: each span's start, a repeated
/// point taken once.
pub(crate) fn samples(curve: &stampino_param::Curve) -> Result<Vec<[f64; 2]>, stampino::EvalError> {
    let mut samples = Vec::new();
    for (a, b) in spans(curve.knots()) {
        for k in 0..SAMPLES_PER_SPAN {
            let u = a + (b - a) * f64::from(k) / f64::from(SAMPLES_PER_SPAN);
            samples.push(point::<f64>(curve, u)?);
        }
    }
    samples.dedup();
    if samples.len() > 1 && samples.first() == samples.last() {
        samples.pop();
    }
    Ok(samples)
}

/// The edges a scroll, built by truck, cuts the closed curve `id` into: a knot span's each,
/// two for a curve of one.
pub(crate) fn edge_count(graph: &Graph, node: NodeId, id: NodeId) -> Result<usize, BrepError> {
    let Node::Curve(curve) = graph.get(id)? else {
        return Err(BrepError::Unsupported { node });
    };
    Ok(spans(curve.knots()).count().max(2))
}

/// The knot spans of positive length, each as its first knot and its last.
pub(crate) fn spans(knots: &[f64]) -> impl Iterator<Item = (f64, f64)> + '_ {
    knots.windows(2).filter_map(|w| match *w {
        [a, b] if a < b => Some((a, b)),
        _ => None,
    })
}
