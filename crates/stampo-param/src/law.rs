//! Distributions, or laws (ARCHITECTURE.md §4.1, ADR-0012): a value along a parameter, such
//! as a blade's thickness or angle, as a NURBS of one dimension: a degree, a knot vector,
//! a value for each control point and their weights.

use crate::curve::check_spline;
use crate::error::{GraphError, Requirement};
use crate::graph::NodeId;

/// A scalar NURBS of its parameter, which runs from its first knot to its last.
#[derive(Debug, Clone, PartialEq)]
pub struct Law {
    degree: u32,
    knots: Vec<f64>,
    values: Vec<f64>,
    weights: Vec<f64>,
}

impl Law {
    /// A law of `degree` on `knots`, through the weighted `values`, not yet checked.
    #[must_use]
    pub const fn new(degree: u32, knots: Vec<f64>, values: Vec<f64>, weights: Vec<f64>) -> Self {
        Self { degree, knots, values, weights }
    }

    /// The law running linearly from `start` at 0 to `end` at 1.
    #[must_use]
    pub fn linear(start: f64, end: f64) -> Self {
        Self::new(1, vec![0.0, 0.0, 1.0, 1.0], vec![start, end], vec![1.0, 1.0])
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

    pub(crate) fn check(&self, node: NodeId) -> Result<(), GraphError> {
        check_spline(node, self.degree, &self.knots, self.values.len(), &self.weights)?;
        if !self.values.iter().all(|v| v.is_finite()) {
            return Err(GraphError::InvalidParameter {
                node,
                parameter: "values",
                requirement: Requirement::Finite,
            });
        }
        Ok(())
    }
}
