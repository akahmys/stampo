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

use stampo_param::{Graph, Law, Scroll, Tangents};

use crate::Face;
use crate::Scalar;
use crate::curve::Search;
use crate::error::EvalError;
use crate::law;
use crate::region::{Bounded, Normal, Region};
use crate::scalar::Sens;
use crate::sdf;
use crate::sens;

/// A scroll ready to evaluate: its profile, its laws and its numbers found.
pub(crate) struct Scrolled<'g> {
    profile: Bounded<'g>,
    centre_rho: &'g Law,
    scale: &'g Law,
    centre_z: f64,
    from: f64,
    range: f64,
    /// The declared Lipschitz constant.
    pub(crate) lipschitz: f64,
    /// The tangents by a parameter of `from`, `to` and `centre_z` (ADR-0055).
    tangents: [f64; 3],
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

impl<'g> Scrolled<'g> {
    pub(crate) fn new(
        graph: &'g Graph,
        s: &'g Scroll,
        by: Option<&Tangents>,
    ) -> Result<Self, EvalError> {
        let profile = Bounded::new(graph, s.profile(), Search::DEFAULT)?;
        let [from, to] = s.angles().map(|v| graph.number(v));
        let (from, to) = (from?, to?);
        let tangent = |v| by.map_or(0.0, |t| t.of(v));
        Ok(Self {
            profile,
            centre_rho: law::of(graph, s.centre_rho())?,
            scale: law::of(graph, s.scale())?,
            centre_z: graph.number(s.centre_z())?,
            from,
            range: to - from,
            lipschitz: graph.number(s.lipschitz())?,
            tangents: [tangent(s.angles()[0]), tangent(s.angles()[1]), tangent(s.centre_z())],
        })
    }

    /// The field at `p`, a point carrying its tangent by a parameter, and its tangent
    /// (ADR-0055): `place` taken in `Sens`, the start and end angles and the centre's z
    /// carrying theirs, the laws at a fraction carrying its; the profile's distance by its
    /// region's.
    pub(crate) fn sens(&self, p: [Sens; 3]) -> Result<Sens, EvalError> {
        if p.iter().all(|e| e.d == 0.0) && self.tangents.iter().all(|d| *d == 0.0) {
            return Ok(sens::c(self.field(sens::values3(p))?));
        }
        let [x, y, z] = p;
        let [d_from, d_to, d_z] = self.tangents;
        let from = sens::s(self.from, d_from);
        let range = sens::s(self.range, d_to - d_from);
        let rho = x.hypotenuse(y);
        let raw = sens::atan2(y, x) - from;
        let alpha = sens::s(raw.v.rem_euclid(TAU), raw.d);
        let (tau, quarter) = (sens::c(TAU), sens::c(FRAC_PI_2));
        let full = range >= tau;
        let (t, plane_rho, excess) = if full || alpha <= range {
            let near = alpha.smaller(range - alpha).smaller(quarter);
            let excess =
                if full { sens::c(f64::NEG_INFINITY) } else { -(rho * sens::sin_cos(near).0) };
            (alpha / range, rho, excess)
        } else {
            let (past_end, before_start) = (alpha - range, tau - alpha);
            let (t, beta) = if past_end <= before_start {
                (sens::c(1.0), past_end)
            } else {
                (sens::c(0.0), before_start)
            };
            let beta = beta.smaller(quarter);
            let (sin, cos) = sens::sin_cos(beta);
            (t, rho * cos, rho * sin)
        };
        let c = law::at_fraction_at(self.centre_rho, t, t.v)?;
        let scale = law::at_fraction_at(self.scale, t, t.v)?;
        let local = [(plane_rho - c) / scale, (z - sens::s(self.centre_z, d_z)) / scale];
        let d = self.profile.distance_in(local, local.map(|e| e.v), Normal::Exact)?;
        Ok(sdf::extrude(scale * d, excess))
    }

    /// The field at `p`.
    pub(crate) fn field(&self, p: [f64; 3]) -> Result<f64, EvalError> {
        let place = self.place(p)?;
        let d = self.profile.distance(place.local)?;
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
        let (c, scale) = (law::at_fraction(self.centre_rho, t)?, law::at_fraction(self.scale, t)?);
        let local = [(plane_rho - c) / scale, (z - self.centre_z) / scale];
        Ok(Place { local, scale, excess, start })
    }

    /// The face deciding at `p`: the profile's edge or span as an extrusion's side, or the
    /// nearer end, `start` or `end`, where its excess is the larger, as an extrusion's ends
    /// are (ADR-0020). Its normal is not had here: NaN.
    pub(crate) fn face(&self, p: [f64; 3]) -> Result<Face, EvalError> {
        let place = self.place(p)?;
        let (d, k) =
            self.profile.nearest(place.local)?.map_or((f64::INFINITY, 0), |n| (n.distance, n.side));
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
        self.profile.sides()
    }

    /// The box the solid lies in, as (ρ, z) bounds: the centre's largest ρ plus the largest
    /// scale times the profile's farthest point, its control points' for a curve.
    pub(crate) fn reach(&self) -> (f64, [f64; 2]) {
        let r = self.scale.largest() * self.profile.reach();
        (self.centre_rho.largest() + r, [self.centre_z - r, self.centre_z + r])
    }
}
