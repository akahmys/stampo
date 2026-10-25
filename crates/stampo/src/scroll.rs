//! A scroll's field (ARCHITECTURE.md §4.1): a closed profile turned about z from one angle to
//! another, at the angle's fraction t of the way placed at (ρc(t), zc) and scaled by s(t).
//!
//! At a point (ρ, θ, z), θ's angle past the start α, within the range: its profile is the
//! one at t = α/Δ, Δ the range, and the excess over the ends −ρ·sin of the angle to the
//! nearer, at most a right angle. Past the range: the profile at the nearer end, the point
//! turned into its half-plane, (ρ·cos β, z), β the angle to it, at most a right angle, and
//! the excess ρ·sin β. The profile's distance in its half-plane is s times its local one at
//! the point moved back and scaled down; the two are joined as an extrusion's are. A full
//! turn has no ends. The field changes faster than the distance where the profile changes
//! with t, so the node declares its Lipschitz constant (ADR-0028).

use core::f64::consts::{FRAC_PI_2, TAU};

use stampo_param::{Curve, Graph, Kind, Law, Node, Profile, Scroll};

use crate::curve::{self, Search};
use crate::error::EvalError;
use crate::law;
use crate::sdf;

/// A scroll ready to evaluate: its profile, its laws and its numbers found.
pub(crate) struct Scrolled<'g> {
    profile: Shape<'g>,
    centre_rho: &'g Law,
    scale: &'g Law,
    centre_z: f64,
    from: f64,
    range: f64,
    /// The declared Lipschitz constant.
    pub(crate) lipschitz: f64,
}

/// A profile and how its local distance is found.
enum Shape<'g> {
    Polygon(&'g [[f64; 2]]),
    Curve(&'g Curve, f64),
}

/// The law node `id`.
fn law_of(graph: &Graph, id: stampo_param::NodeId) -> Result<&Law, EvalError> {
    let Node::Law(law) = graph.get(id)? else {
        return Err(EvalError::WrongKind { node: id, expected: Kind::Law });
    };
    Ok(law)
}

impl<'g> Scrolled<'g> {
    pub(crate) fn new(graph: &'g Graph, s: &'g Scroll) -> Result<Self, EvalError> {
        let profile = match s.profile() {
            Profile::Polygon(polygon) => Shape::Polygon(polygon),
            Profile::Curve(c) => {
                let Node::Curve(curve) = graph.get(*c)? else {
                    return Err(EvalError::WrongKind { node: *c, expected: Kind::Curve });
                };
                Shape::Curve(curve, curve::orientation(curve)?)
            }
        };
        let [from, to] = s.angles().map(|v| graph.number(v));
        let (from, to) = (from?, to?);
        Ok(Self {
            profile,
            centre_rho: law_of(graph, s.centre_rho())?,
            scale: law_of(graph, s.scale())?,
            centre_z: graph.number(s.centre_z())?,
            from,
            range: to - from,
            lipschitz: graph.number(s.lipschitz())?,
        })
    }

    /// A law's value at t, its domain taken as [0, 1].
    fn at(law: &Law, t: f64) -> Result<f64, EvalError> {
        let knots = law.knots();
        let (a, b) = (knots.first().copied().unwrap_or(0.0), knots.last().copied().unwrap_or(1.0));
        law::value(law, a + t * (b - a))
    }

    /// The field at `p`.
    pub(crate) fn field(&self, [x, y, z]: [f64; 3], search: &Search) -> Result<f64, EvalError> {
        let rho = x.hypot(y);
        let alpha = (y.atan2(x) - self.from).rem_euclid(TAU);
        let full = self.range >= TAU;
        let (t, plane_rho, excess) = if full || alpha <= self.range {
            let near = alpha.min(self.range - alpha).min(FRAC_PI_2);
            let excess = if full { f64::NEG_INFINITY } else { -rho * near.sin() };
            (alpha / self.range, rho, excess)
        } else {
            let (past_end, before_start) = (alpha - self.range, TAU - alpha);
            let (t, beta) =
                if past_end <= before_start { (1.0, past_end) } else { (0.0, before_start) };
            let beta = beta.min(FRAC_PI_2);
            (t, rho * beta.cos(), rho * beta.sin())
        };
        let (c, s) = (Self::at(self.centre_rho, t)?, Self::at(self.scale, t)?);
        let local = [(plane_rho - c) / s, (z - self.centre_z) / s];
        let d = match self.profile {
            Shape::Polygon(polygon) => sdf::polygon(local, polygon),
            Shape::Curve(curve, turn) => curve::signed_distance(curve, local, turn, search)?,
        };
        Ok(sdf::extrude(s * d, excess))
    }

    /// The box the solid lies in, as (ρ, z) bounds: the centre's largest ρ plus the largest
    /// scale times the profile's farthest point, its control points' for a curve.
    pub(crate) fn reach(&self) -> (f64, [f64; 2]) {
        let points: &[[f64; 2]] = match self.profile {
            Shape::Polygon(polygon) => polygon,
            Shape::Curve(curve, _) => curve.points(),
        };
        let far = points.iter().map(|[a, b]| a.hypot(*b)).fold(0.0, f64::max);
        let largest = |law: &Law| law.values().iter().map(|v| v.abs()).fold(0.0, f64::max);
        let r = largest(self.scale) * far;
        (largest(self.centre_rho) + r, [self.centre_z - r, self.centre_z + r])
    }
}
