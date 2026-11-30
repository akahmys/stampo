//! Plane curves as NURBS (ARCHITECTURE.md §4.1, ADR-0012): a degree, a knot vector, control
//! points and their weights. Weights make conics exact: a quarter circle is a quadratic
//! whose middle weight is √2/2.

use crate::error::{GraphError, InterpolationError, Requirement};
use crate::graph::NodeId;
use crate::interpolate::{Spline, spline};
use crate::node::finite_all;

/// The highest degree a curve or a law may have: evaluating a point blends the degree
/// squared, so an untrusted degree is bounded before any point is found (TESTING.md T10).
pub const MAX_DEGREE: u32 = 25;

/// A plane NURBS curve. Its parameter runs from its first knot to its last.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    degree: u32,
    knots: Vec<f64>,
    points: Vec<[f64; 2]>,
    weights: Vec<f64>,
}

impl Curve {
    /// A curve of `degree` on `knots`, through the weighted `points`, not yet checked.
    #[must_use]
    pub const fn new(
        degree: u32,
        knots: Vec<f64>,
        points: Vec<[f64; 2]>,
        weights: Vec<f64>,
    ) -> Self {
        Self { degree, knots, points, weights }
    }

    /// The polyline through `points`, in order: degree 1, its knots clamped and uniform, its
    /// weights 1.
    #[must_use]
    pub fn polyline(points: Vec<[f64; 2]>) -> Self {
        let n = points.len();
        let mut knots = vec![0.0];
        knots.extend((0..n).map(|k| f64::from(u32::try_from(k).unwrap_or(u32::MAX))));
        knots.push(knots.last().copied().unwrap_or(0.0));
        Self { degree: 1, weights: vec![1.0; n], knots, points }
    }

    /// The cubic through `points`, in order, at their chord lengths summed and divided by
    /// their total, its parameter running from 0 to 1 (ADR-0037): of degree n − 1 below four
    /// points, its knots the parameters' averages, its weights 1. It passes through each
    /// point; it is not made closed, nor given end tangents.
    ///
    /// # Errors
    ///
    /// [`InterpolationError`], its index naming a point: fewer than 2 points or more than
    /// [`MAX_POINTS`](crate::MAX_POINTS); a point not finite, or one at which the chords'
    /// sum passes the largest float; a point not past the one before it, the same point or
    /// too near it for its parameter to rise; a spline past the largest float; a system too
    /// near singular to solve.
    pub fn through(points: &[[f64; 2]]) -> Result<Self, InterpolationError> {
        let chords: Vec<f64> = points
            .iter()
            .zip(points.iter().skip(1))
            .map(|([x0, y0], [x1, y1])| (x1 - x0).hypot(y1 - y0))
            .collect();
        let total: f64 = chords.iter().sum();
        let mut parameters: Vec<f64> = points.first().map(|_| 0.0).into_iter().collect();
        let mut sum = 0.0;
        for chord in &chords {
            sum += chord;
            parameters.push(sum / total);
        }
        let Spline { degree, knots, controls, weights } = spline(&parameters, points)?;
        Ok(Self { degree, knots, points: controls, weights })
    }

    /// The circle of `radius` about `centre`, anticlockwise from its point at angle 0: four
    /// quadratic quarters, their middle weights √2/2, its parameter running from 0 to 1.
    #[must_use]
    pub fn circle(centre: [f64; 2], radius: f64) -> Self {
        let [cx, cy] = centre;
        let corners = [
            [1.0, 0.0],
            [1.0, 1.0],
            [0.0, 1.0],
            [-1.0, 1.0],
            [-1.0, 0.0],
            [-1.0, -1.0],
            [0.0, -1.0],
            [1.0, -1.0],
            [1.0, 0.0],
        ];
        let points = corners.iter().map(|[x, y]| [cx + radius * x, cy + radius * y]).collect();
        let w = std::f64::consts::FRAC_1_SQRT_2;
        let weights = vec![1.0, w, 1.0, w, 1.0, w, 1.0, w, 1.0];
        let knots = vec![0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0];
        Self { degree: 2, knots, points, weights }
    }

    /// The degree.
    #[must_use]
    pub const fn degree(&self) -> u32 {
        self.degree
    }

    /// The knots, in order.
    #[must_use]
    pub fn knots(&self) -> &[f64] {
        &self.knots
    }

    /// The control points, in order.
    #[must_use]
    pub fn points(&self) -> &[[f64; 2]] {
        &self.points
    }

    /// The weights, one a control point.
    #[must_use]
    pub fn weights(&self) -> &[f64] {
        &self.weights
    }

    /// Whether the curve is closed: its knots clamped at both ends, the degree's order of
    /// them alike, and its first and last control points equal, −0 as +0.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        let order = usize::try_from(self.degree).unwrap_or(usize::MAX).saturating_add(1);
        let alike = |knots: &mut dyn Iterator<Item = &f64>| {
            let first = knots.next().map(|k| (k + 0.0).to_bits());
            knots.take(order.saturating_sub(1)).all(|k| Some((k + 0.0).to_bits()) == first)
        };
        let bits = |p: &[f64; 2]| p.map(|c| (c + 0.0).to_bits());
        alike(&mut self.knots.iter())
            && alike(&mut self.knots.iter().rev())
            && self.points.first().map(bits) == self.points.last().map(bits)
    }

    /// The control points' indices of each knot span of positive length, in order: span i of
    /// the knots, from knot i to knot i + 1, is blended from points i − degree to i.
    fn span_points(&self) -> Vec<core::ops::RangeInclusive<usize>> {
        let degree = usize::try_from(self.degree).unwrap_or(usize::MAX);
        self.knots
            .windows(2)
            .enumerate()
            .filter(|(i, k)| *i >= degree && *i < self.points.len() && k.first() < k.last())
            .map(|(i, _)| i.saturating_sub(degree)..=i)
            .collect()
    }

    /// Whether each knot span of positive length, in order, lies on the axis of a turn: its
    /// control points' first coordinate, ρ, all zero, so that it sweeps nothing.
    #[must_use]
    pub fn spans_on_axis(&self) -> Vec<bool> {
        let zero = |j: &usize| self.points.get(*j).is_some_and(|p| p.first() == Some(&0.0));
        self.span_points().into_iter().map(|mut r| r.all(|j| zero(&j))).collect()
    }

    /// Whether the closed curve, turned about the axis ρ = 0, meets the axis only along one
    /// run of its spans lying on it, or not at all (ADR-0012, amended 2026-11-09): its spans
    /// on the axis one run, cyclically, some span off it; every control point on the axis
    /// one of a span on it, the first point and the last being one; and a span off the axis
    /// meeting it, if at all, only at its first or last point, where the run leaves it. A
    /// curve touching the axis at a lone point, or along two runs, does not.
    #[must_use]
    pub fn meets_axis_in_one_run(&self) -> bool {
        let zero = |j: usize| self.points.get(j).is_some_and(|p| p.first() == Some(&0.0));
        let count = self.points.len();
        if !(0..count).any(zero) {
            return true;
        }
        let spans = self.span_points();
        let on = self.spans_on_axis();
        let runs = (0..on.len())
            .filter(|&s| {
                let before = (s + on.len() - 1) % on.len();
                on.get(s) == Some(&true) && on.get(before) == Some(&false)
            })
            .count();
        if runs != 1 {
            return false;
        }
        // Each control point a span on the axis blends, marked once: the work is the spans'
        // points, not their product with the points.
        let mut held = vec![false; count];
        for r in spans.iter().zip(&on).filter(|(_, o)| **o).map(|(r, _)| r.clone()) {
            for j in r {
                if let Some(h) = held.get_mut(j) {
                    *h = true;
                }
            }
        }
        let last = count.saturating_sub(1);
        let seam = held.first() == Some(&true) || held.get(last) == Some(&true);
        let held = |j: usize| held.get(j) == Some(&true) || ((j == 0 || j == last) && seam);
        if (0..count).any(|j| zero(j) && !held(j)) {
            return false;
        }
        spans
            .iter()
            .zip(&on)
            .all(|(r, o)| *o || (r.start().saturating_add(1)..*r.end()).all(|j| !zero(j)))
    }

    pub(crate) fn check(&self, node: NodeId) -> Result<(), GraphError> {
        check_spline(node, self.degree, &self.knots, self.points.len(), &self.weights)?;
        finite_all(node, "points", self.points.iter().flatten())
    }
}

/// A 3D NURBS curve in space (ARCHITECTURE.md §4.1, ADR-0050). Its parameter runs from its
/// first knot to its last.
#[derive(Debug, Clone, PartialEq)]
pub struct Curve3d {
    degree: u32,
    knots: Vec<f64>,
    points: Vec<[f64; 3]>,
    weights: Vec<f64>,
}

impl Curve3d {
    /// A 3D curve of `degree` on `knots`, through the weighted `points`, not yet checked.
    #[must_use]
    pub const fn new(
        degree: u32,
        knots: Vec<f64>,
        points: Vec<[f64; 3]>,
        weights: Vec<f64>,
    ) -> Self {
        Self { degree, knots, points, weights }
    }

    /// The 3D polyline through `points`, in order: degree 1, its knots clamped and uniform,
    /// its weights 1.
    #[must_use]
    pub fn polyline(points: Vec<[f64; 3]>) -> Self {
        let n = points.len();
        let mut knots = vec![0.0];
        knots.extend((0..n).map(|k| f64::from(u32::try_from(k).unwrap_or(u32::MAX))));
        knots.push(knots.last().copied().unwrap_or(0.0));
        Self { degree: 1, weights: vec![1.0; n], knots, points }
    }

    /// The 3D cubic through `points`, in order, at their Euclidean chord lengths summed and
    /// divided by their total, its parameter running from 0 to 1 (ADR-0037, ADR-0050): of
    /// degree n − 1 below four points, its knots the parameters' averages, its weights 1. It
    /// passes through each point; it is not made closed, nor given end tangents.
    ///
    /// # Errors
    ///
    /// [`InterpolationError`], its index naming a point: fewer than 2 points or more than
    /// [`MAX_POINTS`](crate::MAX_POINTS); a point not finite, or one at which the chords'
    /// sum passes the largest float; a point not past the one before it, the same point or
    /// too near it for its parameter to rise; a spline past the largest float; a system too
    /// near singular to solve.
    pub fn through(points: &[[f64; 3]]) -> Result<Self, InterpolationError> {
        let chords: Vec<f64> = points
            .iter()
            .zip(points.iter().skip(1))
            .map(|([x0, y0, z0], [x1, y1, z1])| (x1 - x0).hypot(y1 - y0).hypot(z1 - z0))
            .collect();
        let total: f64 = chords.iter().sum();
        let mut parameters: Vec<f64> = points.first().map(|_| 0.0).into_iter().collect();
        let mut sum = 0.0;
        for chord in &chords {
            sum += chord;
            parameters.push(sum / total);
        }
        let Spline { degree, knots, controls, weights } = spline(&parameters, points)?;
        Ok(Self { degree, knots, points: controls, weights })
    }

    /// The degree.
    #[must_use]
    pub const fn degree(&self) -> u32 {
        self.degree
    }

    /// The knots, in order.
    #[must_use]
    pub fn knots(&self) -> &[f64] {
        &self.knots
    }

    /// The 3D control points, in order.
    #[must_use]
    pub fn points(&self) -> &[[f64; 3]] {
        &self.points
    }

    /// The weights, one a control point.
    #[must_use]
    pub fn weights(&self) -> &[f64] {
        &self.weights
    }

    /// Whether the curve is closed: its knots clamped at both ends, the degree's order of
    /// them alike, and its first and last control points equal, −0 as +0.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        let order = usize::try_from(self.degree).unwrap_or(usize::MAX).saturating_add(1);
        let alike = |knots: &mut dyn Iterator<Item = &f64>| {
            let first = knots.next().map(|k| (k + 0.0).to_bits());
            knots.take(order.saturating_sub(1)).all(|k| Some((k + 0.0).to_bits()) == first)
        };
        let bits = |p: &[f64; 3]| p.map(|c| (c + 0.0).to_bits());
        alike(&mut self.knots.iter())
            && alike(&mut self.knots.iter().rev())
            && self.points.first().map(bits) == self.points.last().map(bits)
    }

    pub(crate) fn check(&self, node: NodeId) -> Result<(), GraphError> {
        check_spline(node, self.degree, &self.knots, self.points.len(), &self.weights)?;
        finite_all(node, "points", self.points.iter().flatten())
    }
}

/// Checks what a curve and a law share: the degree from 1 to [`MAX_DEGREE`], at least its order of
/// control points, `count`, as many knots as points and order, as many weights as points,
/// knots and weights finite, weights positive, knots never decreasing over a domain of
/// some length.
pub(crate) fn check_spline(
    node: NodeId,
    degree: u32,
    knots: &[f64],
    count: usize,
    weights: &[f64],
) -> Result<(), GraphError> {
    if degree == 0 {
        return Err(GraphError::invalid(node, "degree", Requirement::Positive));
    }
    if degree > MAX_DEGREE {
        return Err(GraphError::DegreeTooHigh { node, degree, most: MAX_DEGREE });
    }
    let order = usize::try_from(degree).unwrap_or(usize::MAX).saturating_add(1);
    if count < order {
        return Err(GraphError::TooFewVertices { node, count, minimum: order });
    }
    let expected = count.saturating_add(order);
    for (what, found, expected) in
        [("knots", knots.len(), expected), ("weights", weights.len(), count)]
    {
        if found != expected {
            return Err(GraphError::Mismatch { node, what, found, expected });
        }
    }
    finite_all(node, "knots", knots)?;
    finite_all(node, "weights", weights)?;
    if !weights.iter().all(|w| *w > 0.0) {
        return Err(GraphError::invalid(node, "weights", Requirement::Positive));
    }
    if let Some(at) = knots.windows(2).position(|pair| matches!(pair, [a, b] if b < a)) {
        return Err(GraphError::DecreasingKnots { node, at: at + 1 });
    }
    match (knots.first(), knots.last()) {
        (Some(first), Some(last)) if first < last => Ok(()),
        _ => Err(GraphError::EmptyRange { node, lower: "first knot", upper: "last knot" }),
    }
}
