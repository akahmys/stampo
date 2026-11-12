//! Curves in space (ARCHITECTURE.md §4.1): a plane curve read as meridional coordinates
//! (m′, θ), carried into space by a meridional map.
//!
//! Its point at t is the map's at c(t) = (m′, θ). Its derivative, by the chain rule:
//! with u the meridian's parameter at m′, du/dm′ = 1/(dm′/du) = ρ/|C′(u)|, so
//! dρ/dt = ρ_u·(du/dm′)·m′_t and dz/dt alike, and
//! dP/dt = (ρ′ cos θ − ρ sin θ·θ′, ρ′ sin θ + ρ cos θ·θ′, z′).

use stampino_param::{Curve, Graph, Kind, Node, NodeId};

use crate::curve::{self, Side};
use crate::error::EvalError;
use crate::map::Meridional;

/// The meridian and the curve of the `OnMap` node `id`, without building its map.
///
/// # Errors
///
/// [`EvalError::WrongKind`] if `id` or its operands are not what an `OnMap` node and its map
/// take.
pub(crate) fn parts(graph: &Graph, id: NodeId) -> Result<(&Curve, &Curve), EvalError> {
    let wrong = |node, expected| EvalError::WrongKind { node, expected };
    let Node::OnMap(on) = graph.get(id)? else {
        return Err(wrong(id, Kind::Path));
    };
    let Node::MeridionalMap(map) = graph.get(on.map())? else {
        return Err(wrong(on.map(), Kind::Map));
    };
    let Node::Curve(meridian) = graph.get(map.meridian())? else {
        return Err(wrong(map.meridian(), Kind::Curve));
    };
    let Node::Curve(curve) = graph.get(on.curve())? else {
        return Err(wrong(on.curve(), Kind::Curve));
    };
    Ok((meridian, curve))
}

/// A plane curve on a meridional map.
#[derive(Debug, Clone)]
pub struct Path<'a> {
    map: Meridional<'a>,
    curve: &'a Curve,
}

impl<'a> Path<'a> {
    /// `curve`, in (m′, θ), on the map about `meridian`.
    ///
    /// # Errors
    ///
    /// Those of [`Meridional::new`].
    pub fn new(meridian: &'a Curve, curve: &'a Curve) -> Result<Self, EvalError> {
        Ok(Self { map: Meridional::new(meridian)?, curve })
    }

    /// The path node `id` of `graph` makes.
    ///
    /// # Errors
    ///
    /// [`EvalError::WrongKind`] if `id` or its operands are not what an `OnMap` node and
    /// its map take; those of [`Path::new`].
    pub fn of(graph: &'a Graph, id: NodeId) -> Result<Self, EvalError> {
        let (meridian, curve) = parts(graph, id)?;
        Self::new(meridian, curve)
    }

    /// The curve's knots, which break its parameter into spans.
    #[must_use]
    pub fn knots(&self) -> &[f64] {
        self.curve.knots()
    }

    /// The curve's first and last parameter.
    #[must_use]
    pub fn domain(&self) -> [f64; 2] {
        let knots = self.curve.knots();
        [knots.first().copied().unwrap_or(0.0), knots.last().copied().unwrap_or(0.0)]
    }

    /// The point at `t`, clamped to the curve's domain.
    ///
    /// # Errors
    ///
    /// Those of [`Meridional::point`].
    pub fn point(&self, t: f64) -> Result<[f64; 3], EvalError> {
        let [m, theta]: [f64; 2] = curve::point(self.curve, t)?;
        self.map.point(m, theta)
    }

    /// The derivative by `t`, one-sided as [`curve::tangent`] is.
    ///
    /// # Errors
    ///
    /// Those of [`Meridional::parameter`].
    pub fn tangent(&self, t: f64, side: Side) -> Result<[f64; 3], EvalError> {
        let [m, theta]: [f64; 2] = curve::point(self.curve, t)?;
        let [dm, dtheta]: [f64; 2] = curve::tangent(self.curve, t, side)?;
        let u = self.map.parameter(m)?;
        let [rho, _]: [f64; 2] = curve::point(self.map.meridian(), u)?;
        // The meridian's span on `side` of t: where m′ falls with t, the other one.
        let along = match (side, dm < 0.0) {
            (Side::Before, true) | (Side::After, false) => Side::After,
            (Side::After, true) | (Side::Before, false) => Side::Before,
        };
        let [rho_u, z_u]: [f64; 2] = curve::tangent(self.map.meridian(), u, along)?;
        // Where m′ is clamped, the point does not move with it. du/dm′ = ρ/|C′| of that span.
        let moving = (0.0..=self.map.length()).contains(&m);
        let du = if moving { dm * rho / rho_u.hypot(z_u) } else { 0.0 };
        let (drho, dz) = (rho_u * du, z_u * du);
        let (sin, cos) = theta.sin_cos();
        Ok([drho * cos - rho * sin * dtheta, drho * sin + rho * cos * dtheta, dz])
    }
}
