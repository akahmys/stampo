//! Plane curves as NURBS (ARCHITECTURE.md §4.1, ADR-0012): a degree, a knot vector, control
//! points and their weights. Weights make conics exact: a quarter circle is a quadratic
//! whose middle weight is √2/2.

use crate::bspline::{self, Side, Spline as Rows};
use crate::error::{GraphError, InterpolationError, Requirement};
use crate::graph::NodeId;
use crate::interpolate::{Spline, spline};
use crate::node::finite_all;

/// The highest degree a curve or a law may have: evaluating a point blends the degree
/// squared, so an untrusted degree is bounded before any point is found (TESTING.md T10).
pub const MAX_DEGREE: u32 = 25;

/// The farthest a profile's or a path's curve may go between two neighbouring values of its
/// parameter, over its size: half an ulp of the `f32` a grid holds a distance in, 2⁻²⁴ (ADR-0012).
const STEP: f64 = 0.5 * f32::EPSILON as f64;

/// How many parts a knot span is cut into, evenly, by the points of [`Curve::outline`].
const OUTLINE_PARTS: u32 = 16;

/// A plane NURBS curve. Its parameter runs from its first knot to its last, which are
/// clamped, as a graph checks.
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
        Self { degree: 1, weights: vec![1.0; n], knots: polyline_knots(n), points }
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
        let parameters = chord_parameters(points, &chords)?;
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
        closed(self.degree, &self.knots, &self.points)
    }

    /// The curve's homogeneous control rows (w·x, w·y, w), as de Boor's algorithm takes them.
    #[doc(hidden)]
    #[must_use]
    pub fn rows(&self) -> Rows<'_, impl Fn(usize) -> Option<[f64; 3]> + '_> {
        let row = |at: usize| {
            let [x, y] = *self.points.get(at)?;
            let w = *self.weights.get(at)?;
            Some([w * x, w * y, w])
        };
        Rows { degree: self.degree, knots: &self.knots, count: self.points.len(), row }
    }

    /// The curve's points at the ends of each knot span of positive length and evenly between
    /// them, sixteen parts a span, in the parameter's order, a knot's once: the polygon that
    /// gives a closed curve's turn and shows whether it crosses itself (ADR-0012). None for a
    /// curve whose parts do not fit together, as one a graph has checked always do.
    #[must_use]
    pub fn outline(&self) -> Option<Vec<[f64; 2]>> {
        let rows = self.rows();
        let place = usize::try_from(self.degree).ok()?;
        let mut out = Vec::new();
        let mut last = None;
        for pair in self.knots.windows(2) {
            let &[a, b] = pair else { return None };
            if b <= a {
                continue;
            }
            let step = (b - a) / f64::from(OUTLINE_PARTS);
            for k in 0..=OUTLINE_PARTS {
                // The span's end is its knot, which its parts added up may pass by a rounding.
                let u = if k == OUTLINE_PARTS { b } else { (a + step * f64::from(k)).min(b) };
                if last == Some(u.to_bits()) {
                    continue;
                }
                last = Some(u.to_bits());
                let mut d = [[0.0; 3]; bspline::MOST_ROWS];
                bspline::blended(&rows, u, Side::After, self.degree, &mut d, |v| v)?;
                let [x, y, w] = *d.get(place)?;
                out.push([x / w, y / w]);
            }
        }
        Some(out)
    }

    /// Whether the closed curve crosses itself, by the polygon through its [`Curve::outline`],
    /// a repeated point taken once: a crossing between two of its points may be missed. None
    /// if a point of the polygon is not finite, as one is whose weights are all so small that
    /// their blend is zero.
    pub(crate) fn crosses_itself(&self) -> Option<bool> {
        let mut polygon = self.outline()?;
        if !polygon.iter().flatten().all(|c| c.is_finite()) {
            return None;
        }
        // The last point is the first, each divided by its own weight, and may round apart.
        if self.is_closed() {
            polygon.pop();
        }
        polygon.dedup();
        if polygon.len() > 1 && polygon.first() == polygon.last() {
            polygon.pop();
        }
        Some(crate::crossing::crosses(&polygon))
    }

    /// Whether its parameter tells its points apart ([`resolved`]).
    pub(crate) fn is_resolved(&self) -> bool {
        resolved((self.degree, &self.knots), (&self.points, &self.weights))
    }

    /// Each knot span of positive length, in order: its two knots, and the indices of the
    /// control points it is blended from, i − degree to i for the span from knot i to knot
    /// i + 1.
    #[must_use]
    pub fn spans(&self) -> Vec<([f64; 2], core::ops::RangeInclusive<usize>)> {
        let degree = usize::try_from(self.degree).unwrap_or(usize::MAX);
        self.knots
            .windows(2)
            .enumerate()
            .filter(|(i, k)| *i >= degree && *i < self.points.len() && k.first() < k.last())
            .filter_map(|(i, k)| match k {
                &[a, b] => Some(([a, b], i.saturating_sub(degree)..=i)),
                _ => None,
            })
            .collect()
    }

    /// Whether each knot span of positive length, in order, lies on the axis of a turn: its
    /// control points' first coordinate, ρ, all zero, so that it sweeps nothing.
    #[must_use]
    pub fn spans_on_axis(&self) -> Vec<bool> {
        let zero = |j: &usize| self.points.get(*j).is_some_and(|p| p.first() == Some(&0.0));
        self.spans().into_iter().map(|(_, mut r)| r.all(|j| zero(&j))).collect()
    }

    /// How many runs of its spans on the axis ρ = 0, cyclically, the closed curve has.
    #[must_use]
    pub fn runs_on_axis(&self) -> usize {
        runs(&self.spans_on_axis())
    }

    /// Whether the closed curve, turned about the axis ρ = 0, meets the axis only along runs
    /// of its spans lying on it, or not at all (ADR-0012, amended 2026-12-27): some span off
    /// the axis; every control point on the axis one of a span on it, the first point and the
    /// last being one; and a span off the axis meeting it, if at all, only at its first or
    /// last point, where a run leaves it. A curve touching the axis at a lone point does not.
    #[must_use]
    pub fn meets_axis_along_spans(&self) -> bool {
        let zero = |j: usize| self.points.get(j).is_some_and(|p| p.first() == Some(&0.0));
        let count = self.points.len();
        if !(0..count).any(zero) {
            return true;
        }
        let spans: Vec<_> = self.spans().into_iter().map(|(_, r)| r).collect();
        let on = self.spans_on_axis();
        if runs(&on) == 0 {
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
        finite_rows(node, "points", self.points.iter().copied(), &self.weights)
    }
}

/// The longest side of the box of `points`, halved, so that no difference passes the largest
/// float.
fn half_extent<const D: usize>(points: &[[f64; D]]) -> f64 {
    let side = |c: usize| {
        let of = points.iter().filter_map(|p| p.get(c)).map(|c| 0.5 * c);
        of.clone().fold(f64::NEG_INFINITY, f64::max) - of.fold(f64::INFINITY, f64::min)
    };
    (0..D).map(side).fold(0.0, f64::max)
}

/// Whether the curve goes no farther than [`STEP`] of its size between two neighbouring values
/// of its parameter, so that a point of it can be named by one. A span's speed is within
/// p·(w_max/w_min)·d/h: d the size of the control points it is blended from, h its width.
fn resolved<const D: usize>(
    (degree, knots): (u32, &[f64]),
    (points, weights): (&[[f64; D]], &[f64]),
) -> bool {
    let size = half_extent(points);
    let order = usize::try_from(degree).unwrap_or(usize::MAX).saturating_add(1);
    let ends = knots.iter().zip(knots.iter().skip(1)).skip(order.saturating_sub(1));
    ends.zip(points.windows(order).zip(weights.windows(order))).all(|((a, b), (own, w))| {
        let across = half_extent(own);
        if a >= b || across <= 0.0 {
            return true;
        }
        let (least, most) =
            w.iter().fold((f64::INFINITY, 0.0_f64), |(l, m), w| (l.min(*w), m.max(*w)));
        let apart = f64::EPSILON * a.abs().max(b.abs());
        f64::from(degree) * (most / least) * (across / size) * (apart / (b - a)) <= STEP
    })
}

/// A 3D NURBS curve in space (ARCHITECTURE.md §4.1, ADR-0050). Its parameter runs from its
/// first knot to its last, which are clamped, as a graph checks.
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
        Self { degree: 1, weights: vec![1.0; n], knots: polyline_knots(n), points }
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
        let parameters = chord_parameters(points, &chords)?;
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
        closed(self.degree, &self.knots, &self.points)
    }

    pub(crate) fn check(&self, node: NodeId) -> Result<(), GraphError> {
        check_spline(node, self.degree, &self.knots, self.points.len(), &self.weights)?;
        finite_rows(node, "points", self.points.iter().copied(), &self.weights)?;
        // A path always: a plane curve may be a meridian, whose map is read from its own ends.
        if resolved((self.degree, &self.knots), (&self.points, &self.weights)) {
            Ok(())
        } else {
            Err(GraphError::invalid(node, "points", Requirement::Resolved))
        }
    }
}

/// How many runs of `true` a cycle has: none where all of it is one.
pub(crate) fn runs(cycle: &[bool]) -> usize {
    let before = cycle.iter().cycle().skip(cycle.len().saturating_sub(1));
    cycle.iter().zip(before).filter(|(here, before)| **here && !**before).count()
}

/// A polyline's knots through `n` points: clamped and uniform, 0, 0, 1, …, n − 1, n − 1.
fn polyline_knots(n: usize) -> Vec<f64> {
    let mut knots = vec![0.0];
    knots.extend((0..n).map(|k| f64::from(u32::try_from(k).unwrap_or(u32::MAX))));
    knots.push(knots.last().copied().unwrap_or(0.0));
    knots
}

/// The parameters of `points`, `chords` apart: their chord lengths summed and divided by their
/// total, from 0 to 1; all 0 where every point is one, and none for no point. The first point
/// not finite is refused by its own place, its chords, and so every parameter, being no
/// numbers.
fn chord_parameters<const D: usize>(
    points: &[[f64; D]],
    chords: &[f64],
) -> Result<Vec<f64>, InterpolationError> {
    if let Some(index) = points.iter().position(|p| !p.iter().all(|c| c.is_finite())) {
        return Err(InterpolationError::NotFinite { index });
    }
    let total: f64 = chords.iter().sum();
    let total = if total > 0.0 { total } else { 1.0 };
    let mut parameters: Vec<f64> = points.first().map(|_| 0.0).into_iter().collect();
    let mut sum = 0.0;
    for chord in chords {
        sum += chord;
        parameters.push(sum / total);
    }
    Ok(parameters)
}

/// Whether a curve of `degree` on `knots` through `points` is closed: its knots clamped at
/// both ends, the degree's order of them alike, and its first and last control points
/// equal, −0 as +0.
fn closed<const D: usize>(degree: u32, knots: &[f64], points: &[[f64; D]]) -> bool {
    let order = usize::try_from(degree).unwrap_or(usize::MAX).saturating_add(1);
    let alike = |knots: &mut dyn Iterator<Item = &f64>| {
        let first = knots.next().map(|k| (k + 0.0).to_bits());
        knots.take(order.saturating_sub(1)).all(|k| Some((k + 0.0).to_bits()) == first)
    };
    let bits = |p: &[f64; D]| p.map(|c| (c + 0.0).to_bits());
    alike(&mut knots.iter())
        && alike(&mut knots.iter().rev())
        && points.first().map(bits) == points.last().map(bits)
}

/// Refuses the node's list `parameter` of control points unless each is finite, and its
/// product by its weight, which a point of the curve is blended from, is too.
pub(crate) fn finite_rows<const D: usize>(
    node: NodeId,
    parameter: &'static str,
    points: impl IntoIterator<Item = [f64; D]>,
    weights: &[f64],
) -> Result<(), GraphError> {
    points.into_iter().zip(weights).try_for_each(|(point, w)| {
        finite_all(node, parameter, &point)?;
        finite_all(node, parameter, &point.map(|c| w * c))
    })
}

/// Whether `knots`, never decreasing, hold the first `order` times and the last as often, and
/// none between as often: the spline then runs from its first control point at its first knot
/// to its last at its last, and does not jump.
fn clamped(order: usize, knots: &[f64]) -> bool {
    let last = knots.len().saturating_sub(order);
    knots
        .windows(order)
        .enumerate()
        .all(|(at, held)| (held.first() == held.last()) == (at == 0 || at == last))
}

/// Checks what a curve and a law share: the degree from 1 to [`MAX_DEGREE`], at least its order of
/// control points, `count`, as many knots as points and order, as many weights as points,
/// knots and weights finite, weights positive, knots never decreasing over a domain of
/// some length, and clamped ([`clamped`]).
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
    if knots.first() >= knots.last() {
        return Err(GraphError::EmptyRange { node, lower: "first knot", upper: "last knot" });
    }
    if let (Some(first), Some(last)) = (knots.first(), knots.last()) {
        finite_all(node, "range of the knots", &[last - first])?;
    }
    if !clamped(order, knots) {
        return Err(GraphError::invalid(node, "knots", Requirement::Clamped));
    }
    Ok(())
}
