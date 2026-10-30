//! A closed curve profile as a wire, its edges exact (ARCHITECTURE.md §6): the curve's NURBS
//! set in space, cut at its knots into an edge for each knot span of positive length, as the
//! SDF numbers its faces, or in two halves if it has one span, since truck has no edge from a
//! vertex to itself.

use stampino::curve::{orientation, point};
use stampino_param::{Graph, Node, NodeId};
use truck_modeling::{
    BSplineCurve, BoundedCurve, Curve, Cut, Edge, KnotVec, NurbsCurve, Point3, Vector4, Wire,
    builder,
};

use crate::error::{BrepError, ProfileProblem};
use crate::profile;

/// Samples a knot span, as the SDF takes the curve's turn (`stampino::curve::orientation`).
const SAMPLES_PER_SPAN: u32 = 16;

/// The closed curve `curve`, the profile of `node`, as a wire, its control points multiplied
/// by `scale` and set in space by `place`, and its edges run anticlockwise in the plane of
/// the curve's first coordinate across and its second up if `anticlockwise`, else
/// clockwise.
///
/// # Errors
///
/// [`BrepError::NotFinite`] for a control point not finite once scaled,
/// [`ProfileProblem::Crossing`] if the polygon through its samples crosses itself, which may
/// miss a crossing between two samples, and the errors in evaluating it and in joining its
/// edges.
pub(crate) fn wire(
    graph: &Graph,
    node: NodeId,
    curve: NodeId,
    scale: f64,
    place: impl Fn([f64; 2]) -> Point3,
    anticlockwise: bool,
) -> Result<Wire, BrepError> {
    let Node::Curve(curve) = graph.get(curve)? else {
        return Err(BrepError::Unsupported { node });
    };
    let points = profile::scaled(node, curve.points(), scale)?;
    if profile::crosses(&samples(curve)?) {
        return Err(BrepError::Profile { node, problem: ProfileProblem::Crossing });
    }
    let knots = curve.knots();
    let homogeneous = points.iter().zip(curve.weights()).map(|(p, w)| {
        let p = place(*p);
        Vector4::new(w * p.x, w * p.y, w * p.z, *w)
    });
    let spline = BSplineCurve::try_new(KnotVec::from(knots.to_vec()), homogeneous.collect())
        .map_err(|_| BrepError::Spline { node })?;
    let wire = edges(node, NurbsCurve::new(spline), knots)?;
    let turn = orientation(curve)?;
    Ok(if (turn > 0.0) == anticlockwise { wire } else { wire.inverse() })
}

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

/// The edges of the closed curve `id`'s wire: a knot span's each, two for a curve of one.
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

/// The closed curve `rest` on `knots` as a wire, cut at each knot inside its range, or at its
/// middle if none is.
fn edges(node: NodeId, mut rest: NurbsCurve<Vector4>, knots: &[f64]) -> Result<Wire, BrepError> {
    let (first, last) = (knots.first().copied(), knots.last().copied());
    let mut cuts: Vec<f64> =
        knots.iter().copied().filter(|k| Some(*k) > first && Some(*k) < last).collect();
    cuts.dedup();
    if cuts.is_empty() {
        cuts.extend(first.zip(last).map(|(a, b)| 0.5 * (a + b)));
    }
    // Cut from the end, each cut leaving the curve before it.
    let mut pieces: Vec<NurbsCurve<Vector4>> = cuts.iter().rev().map(|t| rest.cut(*t)).collect();
    pieces.push(rest);
    pieces.reverse();
    // Never empty: `rest` is pushed last.
    let Some(first) = pieces.first() else { return Err(BrepError::Spline { node }) };
    let start = builder::vertex(first.front());
    let (mut front, mut edges) = (start.clone(), Vec::new());
    let count = pieces.len();
    for (k, piece) in pieces.into_iter().enumerate() {
        // The last edge ends at the first's start, the seam.
        let back = if k + 1 == count { start.clone() } else { builder::vertex(piece.back()) };
        let edge = Edge::try_new(&front, &back, Curve::NurbsCurve(piece))
            .map_err(|e| BrepError::Topology { node, source: e.into() })?;
        edges.push(edge);
        front = back;
    }
    Ok(edges.into_iter().collect())
}
