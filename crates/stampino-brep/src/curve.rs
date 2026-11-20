//! A closed curve profile cut into its spans, exact (ARCHITECTURE.md §6): the curve's NURBS
//! set in space, cut at its knots into a piece for each knot span of positive length, as the
//! SDF numbers its faces, a curve of one span one closed edge.

use stampino::curve::orientation;
use stampino_param::{Graph, Node, NodeId};

use crate::error::BrepError;
use crate::nurbs::Row;
use crate::{kernel, profile};

/// The closed curve `curve`, the profile of `node`, cut into a row for each knot span of
/// positive length, its control points multiplied by `scale` and set in space by `place`,
/// and run anticlockwise in the plane of the curve's first coordinate across and its second
/// up if `anticlockwise`, else clockwise; each row with its span's number in knot order, as
/// the SDF numbers it.
///
/// # Errors
///
/// [`BrepError::NotFinite`] for a control point not finite once scaled, and the errors in
/// taking its turn, a curve crossing itself among them, evaluating it and cutting it.
pub(crate) fn spans_of(
    graph: &Graph,
    node: NodeId,
    curve: NodeId,
    scale: f64,
    place: impl Fn([f64; 2]) -> arris::math::Point3,
    anticlockwise: bool,
) -> Result<(Vec<Row>, Vec<usize>), BrepError> {
    let id = curve;
    let Node::Curve(curve) = graph.get(id)? else {
        return Err(BrepError::Unsupported { node });
    };
    let turn = orientation(id, curve)?;
    let points = profile::scaled(node, curve.points(), scale)?;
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
    let mut numbers: Vec<usize> = (0..rows.len()).collect();
    if (turn > 0.0) != anticlockwise {
        rows.reverse();
        numbers.reverse();
        rows = rows
            .iter()
            .map(crate::nurbs::reversed)
            .collect::<Option<_>>()
            .ok_or(BrepError::Spline { node })?;
    }
    Ok((rows, numbers))
}

/// The spans of the closed curve `id`: a face's each, swept.
pub(crate) fn span_count(graph: &Graph, node: NodeId, id: NodeId) -> Result<usize, BrepError> {
    let Node::Curve(curve) = graph.get(id)? else {
        return Err(BrepError::Unsupported { node });
    };
    Ok(spans(curve.knots()).count())
}

/// The knot spans of positive length, each as its first knot and its last.
pub(crate) fn spans(knots: &[f64]) -> impl Iterator<Item = (f64, f64)> + '_ {
    knots.windows(2).filter_map(|w| match *w {
        [a, b] if a < b => Some((a, b)),
        _ => None,
    })
}
