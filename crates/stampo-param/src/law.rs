//! Distributions, or laws (ARCHITECTURE.md §4.1, ADR-0012): a value along a parameter, such
//! as a blade's thickness or angle, as a NURBS of one dimension: a degree, a knot vector,
//! a value for each control point and their weights.

use crate::curve::{check_spline, finite_rows};
use crate::error::{GraphError, InterpolationError};
use crate::graph::NodeId;
use crate::interpolate::{Spline, spline};

/// A scalar NURBS of its parameter, which runs from its first knot to its last, clamped, as a
/// graph checks.
#[derive(Debug, Clone, PartialEq)]
pub struct Law {
    degree: u32,
    knots: Vec<f64>,
    values: Vec<f64>,
    weights: Vec<f64>,
    /// What its values keep within, found once: many nodes may share one law of 100 000
    /// values, each asking it (ADR-0043).
    range: Range,
}

/// What a law's values keep within.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Range {
    /// Whether every control value is above zero.
    positive: bool,
    /// The largest control value in size.
    largest: f64,
    /// The bound on its slope.
    slope: Option<f64>,
}

impl Law {
    /// A law of `degree` on `knots`, through the weighted `values`, not yet checked.
    #[must_use]
    pub fn new(degree: u32, knots: Vec<f64>, values: Vec<f64>, weights: Vec<f64>) -> Self {
        let range = Range {
            positive: values.iter().all(|v| *v > 0.0),
            largest: values.iter().map(|v| v.abs()).fold(0.0, f64::max),
            slope: slope(degree, &knots, &values, &weights),
        };
        Self { degree, knots, values, weights, range }
    }

    /// The law running linearly from `start` at 0 to `end` at 1.
    #[must_use]
    pub fn linear(start: f64, end: f64) -> Self {
        Self::new(1, vec![0.0, 0.0, 1.0, 1.0], vec![start, end], vec![1.0, 1.0])
    }

    /// The cubic law through `points`, each an abscissa and its value, at the abscissae
    /// themselves (ADR-0037): its parameter runs from the first abscissa to the last, not
    /// rescaled to 0 to 1; of degree n − 1 below four points, its knots the abscissae's
    /// averages, its weights 1. It is the law for data of the form y = f(x), which it
    /// reproduces where f is a polynomial of its degree at most.
    ///
    /// A thickening reads a law at its surface's t, from 0 to 1, so a law for one takes
    /// abscissae on 0 to 1; a scroll reads it over its domain, whatever it is. Values above
    /// zero can give control values that are not, which a thickening and a scroll's scale
    /// refuse.
    ///
    /// # Errors
    ///
    /// [`InterpolationError`], its index naming a point: fewer than 2 points or more than
    /// [`MAX_POINTS`](crate::MAX_POINTS); an abscissa or a value not finite; an abscissa not
    /// above the one before it; a spline past the largest float, its knots or its control
    /// values; a system too near singular to solve.
    pub fn through(points: &[[f64; 2]]) -> Result<Self, InterpolationError> {
        // A point whose value is not finite is given an abscissa that is not either, so
        // that the interpolation refuses it at its index once the points are counted.
        let abscissae: Vec<f64> =
            points.iter().map(|&[x, y]| if y.is_finite() { x } else { f64::NAN }).collect();
        let values: Vec<[f64; 1]> = points.iter().map(|&[_, y]| [y]).collect();
        let Spline { degree, knots, controls, weights } = spline(&abscissae, &values)?;
        let values = controls.into_iter().map(|[v]| v).collect();
        Ok(Self::new(degree, knots, values, weights))
    }

    /// The law equal to `value` from 0 to 1.
    #[must_use]
    pub fn constant(value: f64) -> Self {
        Self::linear(value, value)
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

    /// The control values, in order.
    #[must_use]
    pub fn values(&self) -> &[f64] {
        &self.values
    }

    /// The weights, one a control value.
    #[must_use]
    pub fn weights(&self) -> &[f64] {
        &self.weights
    }

    /// Whether every control value is above zero, so that the law, its weights positive, is.
    #[must_use]
    pub const fn is_positive(&self) -> bool {
        self.range.positive
    }

    /// The largest control value in size, which the law, its weights positive, keeps within.
    #[must_use]
    pub const fn largest(&self) -> f64 {
        self.range.largest
    }

    /// A bound on the law's slope over its domain: the largest of its derivative's control
    /// values in size, p (vᵢ₊₁ − vᵢ) / (tᵢ₊ₚ₊₁ − tᵢ₊₁), within whose range the derivative of
    /// a spline whose weights are all one lies (ADR-0059); none for a law with a weight
    /// other than one, a bound past the largest float, or, in no law a graph takes, a knot
    /// repeated so often that a denominator is zero, whose value may jump.
    #[must_use]
    pub const fn slope_bound(&self) -> Option<f64> {
        self.range.slope
    }

    pub(crate) fn check(&self, node: NodeId) -> Result<(), GraphError> {
        check_spline(node, self.degree, &self.knots, self.values.len(), &self.weights)?;
        let values: Vec<[f64; 1]> = self.values.iter().map(|v| [*v]).collect();
        finite_rows(node, "values", &values, &self.weights)
    }
}

/// [`Law::slope_bound`] of a law's parts.
fn slope(degree: u32, knots: &[f64], values: &[f64], weights: &[f64]) -> Option<f64> {
    if weights.iter().any(|w| w.to_bits() != 1.0_f64.to_bits()) {
        return None;
    }
    let (p, order) = (f64::from(degree), usize::try_from(degree).ok()?);
    let mut most = 0.0_f64;
    for (i, pair) in values.windows(2).enumerate() {
        let (lo, hi) = (knots.get(i + 1)?, knots.get((i + 1).checked_add(order)?)?);
        if hi <= lo {
            return None;
        }
        let &[v0, v1] = pair else { return None };
        // Each halved, so that no difference leaves the range of f64 where the slope does not,
        // and multiplied by the degree last.
        most = most.max(((0.5 * v1 - 0.5 * v0) / (0.5 * hi - 0.5 * lo) * p).abs());
    }
    most.is_finite().then_some(most)
}
