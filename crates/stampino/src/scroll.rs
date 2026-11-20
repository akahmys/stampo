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

use stampino_param::{Curve, Graph, Kind, Law, Node, Profile, Scroll};

use crate::Face;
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

/// Where a point lies against a scroll.
struct Place {
    /// The point in the profile's local plane.
    local: [f64; 2],
    /// The profile's scale there.
    scale: f64,
    /// The excess over the ends: negative within the turn, −∞ for a full turn.
    excess: f64,
    /// Whether the end nearer is the start.
    start: bool,
}

/// A profile and how its local distance is found.
enum Shape<'g> {
    Polygon(&'g [[f64; 2]]),
    Curve(&'g Curve, f64),
}

impl<'g> Scrolled<'g> {
    pub(crate) fn new(graph: &'g Graph, s: &'g Scroll) -> Result<Self, EvalError> {
        let profile = match s.profile() {
            Profile::Polygon(polygon) => Shape::Polygon(polygon),
            Profile::Curve(c) => {
                let Node::Curve(curve) = graph.get(*c)? else {
                    return Err(EvalError::WrongKind { node: *c, expected: Kind::Curve });
                };
                Shape::Curve(curve, curve::orientation(*c, curve)?)
            }
        };
        let [from, to] = s.angles().map(|v| graph.number(v));
        let (from, to) = (from?, to?);
        Ok(Self {
            profile,
            centre_rho: law::of(graph, s.centre_rho())?,
            scale: law::of(graph, s.scale())?,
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
    pub(crate) fn field(&self, p: [f64; 3], search: &Search) -> Result<f64, EvalError> {
        let place = self.place(p)?;
        let d = match self.profile {
            Shape::Polygon(polygon) => sdf::polygon(place.local, polygon),
            Shape::Curve(curve, turn) => curve::signed_distance(curve, place.local, turn, search)?,
        };
        Ok(sdf::extrude(place.scale * d, place.excess))
    }

    /// Where `p` lies against the scroll: the profile's local point, its scale, the excess
    /// over the ends, and whether the end nearer is the start.
    fn place(&self, [x, y, z]: [f64; 3]) -> Result<Place, EvalError> {
        let rho = x.hypot(y);
        let alpha = (y.atan2(x) - self.from).rem_euclid(TAU);
        let full = self.range >= TAU;
        let (t, plane_rho, excess, start) = if full || alpha <= self.range {
            let near = alpha.min(self.range - alpha).min(FRAC_PI_2);
            let excess = if full { f64::NEG_INFINITY } else { -rho * near.sin() };
            (alpha / self.range, rho, excess, alpha <= self.range - alpha)
        } else {
            let (past_end, before_start) = (alpha - self.range, TAU - alpha);
            let (t, beta) =
                if past_end <= before_start { (1.0, past_end) } else { (0.0, before_start) };
            let beta = beta.min(FRAC_PI_2);
            (t, rho * beta.cos(), rho * beta.sin(), past_end > before_start)
        };
        let (c, scale) = (Self::at(self.centre_rho, t)?, Self::at(self.scale, t)?);
        let local = [(plane_rho - c) / scale, (z - self.centre_z) / scale];
        Ok(Place { local, scale, excess, start })
    }

    /// The face deciding at `p`: the profile's edge or span as an extrusion's side, or the
    /// nearer end, `start` or `end`, where its excess is the larger, as an extrusion's ends
    /// are (ADR-0020). Its normal is not had here: NaN.
    pub(crate) fn face(&self, p: [f64; 3], search: &Search) -> Result<Face, EvalError> {
        let place = self.place(p)?;
        let (d, k) = match self.profile {
            Shape::Polygon(polygon) => {
                let k = sdf::nearest_edge(place.local, polygon, |_, _| true).map_or(0, |(k, _)| k);
                (sdf::polygon(place.local, polygon), k)
            }
            Shape::Curve(curve, turn) => {
                let foot = curve::outward(curve, place.local, turn, search)?;
                (foot.distance, foot.span)
            }
        };
        let sides = self.sides();
        let normal = [f64::NAN; 3];
        Ok(if place.scale * d >= place.excess {
            Face { ordinal: k, normal }
        } else if place.start {
            Face { ordinal: sides, normal }
        } else {
            Face { ordinal: sides + 1, normal }
        })
    }

    /// Its sides: its profile's edges or spans.
    pub(crate) fn sides(&self) -> usize {
        match self.profile {
            Shape::Polygon(polygon) => polygon.len(),
            Shape::Curve(curve, _) => curve::spans(curve),
        }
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
