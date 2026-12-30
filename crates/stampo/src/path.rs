//! Curves in space (ARCHITECTURE.md §4.1, ADR-0050): either a plane curve read as
//! meridional coordinates (m′, θ) carried into space by a meridional map, or a 3D NURBS curve
//! directly in space.
//!
//! For an `OnMap` path, its point at t is the map's at c(t) = (m′, θ). Its derivative, by
//! the chain rule: with u the meridian's parameter at m′, du/dm′ = 1/(dm′/du) = ρ/|C′(u)|,
//! so dρ/dt = ρ_u·(du/dm′)·m′_t and dz/dt alike, and
//! dP/dt = (ρ′ cos θ − ρ sin θ·θ′, ρ′ sin θ + ρ cos θ·θ′, z′).

use std::sync::OnceLock;

use stampo_param::{Curve, Curve3d, Graph, Kind, Node, NodeId};

use crate::along::{self, Cell, Ready};
use crate::curve::{self, Side};
use crate::error::EvalError;
use crate::map::Meridional;
use crate::piece::{Hull, Pieces};
use crate::scalar::{Scalar, Sens};
use crate::sens;
use crate::vector::{dot, length, sub};

/// The meridian and the curve of the `OnMap` node `id`, without building its map.
fn on_map_parts(graph: &Graph, id: NodeId) -> Result<(&Curve, &Curve), EvalError> {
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

/// An axis-aligned bounding box enclosing the path node `id` in space: for an `OnMap`, the
/// solid of revolution of its meridian's control points; for a `Curve3d`, the hull of its
/// 3D control points.
pub(crate) fn bounds(graph: &Graph, id: NodeId) -> Result<([f64; 3], [f64; 3]), EvalError> {
    match graph.get(id)? {
        Node::OnMap(_) => {
            let (meridian, _) = on_map_parts(graph, id)?;
            let (mut rho, mut z_min, mut z_max) = (0.0_f64, f64::INFINITY, f64::NEG_INFINITY);
            for &[r, z] in meridian.points() {
                rho = rho.max(r);
                z_min = z_min.min(z);
                z_max = z_max.max(z);
            }
            Ok(([-rho, -rho, z_min], [rho, rho, z_max]))
        }
        Node::Curve3d(c) => {
            let Hull([lo, hi]) = Hull::of(c.points().iter().copied());
            Ok((lo, hi))
        }
        Node::Cylinder(_)
        | Node::Union(_)
        | Node::Extrusion(_)
        | Node::Revolution(_)
        | Node::CircularPattern(_)
        | Node::LinearPattern(_)
        | Node::Curve(_)
        | Node::Law(_)
        | Node::MeridionalMap(_)
        | Node::Ruled(_)
        | Node::Thickening(_)
        | Node::Parameter(_)
        | Node::Formula(_)
        | Node::Composite(_)
        | Node::Difference(_)
        | Node::Intersection(_)
        | Node::Transform(_)
        | Node::Scroll(_)
        | Node::Sweep(_)
        | Node::Loft(_)
        | Node::Tpms(_)
        | Node::Lattice(_)
        | Node::Blend(_)
        | Node::Chamfer(_)
        | Node::Shell(_)
        | Node::Offset(_)
        | Node::Opening(_)
        | Node::Closing(_) => Err(EvalError::WrongKind { node: id, expected: Kind::Path }),
    }
}

/// A path's point nearest a given point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nearest {
    /// Its parameter.
    pub t: f64,
    /// The point.
    pub point: [f64; 3],
    /// Its distance from the given point.
    pub distance: f64,
}

/// The representation behind a [`Path`].
#[derive(Debug, Clone)]
enum PathKind<'a> {
    /// The curve on the map, and its cells, made when it is first searched.
    OnMap { map: Box<Meridional<'a>>, curve: &'a Curve, ready: OnceLock<Result<Ready, EvalError>> },
    /// The curve, and its spans, made when it is first searched: none where its parts do not
    /// fit together.
    Curve3d(&'a Curve3d, OnceLock<Option<Pieces<3>>>),
}

/// A curve in space: either a plane curve on a meridional map or a 3D NURBS curve.
#[derive(Debug, Clone)]
pub struct Path<'a> {
    kind: PathKind<'a>,
    /// The speed under which it may stand still at a knot ([`curve::standing`]), by its narrowest
    /// span, found when first asked for.
    still: OnceLock<f64>,
}

impl<'a> Path<'a> {
    /// `curve`, in (m′, θ), on the map about `meridian`.
    ///
    /// # Errors
    ///
    /// Those of [`Meridional::new`].
    pub fn new(meridian: &'a Curve, curve: &'a Curve) -> Result<Self, EvalError> {
        let map = Box::new(Meridional::new(meridian)?);
        let kind = PathKind::OnMap { map, curve, ready: OnceLock::new() };
        Ok(Self { kind, still: OnceLock::new() })
    }

    /// A 3D NURBS curve directly in space.
    #[must_use]
    pub const fn from_curve3d(curve: &'a Curve3d) -> Self {
        Self { kind: PathKind::Curve3d(curve, OnceLock::new()), still: OnceLock::new() }
    }

    /// The path node `id` of `graph` makes (`OnMap` or `Curve3d`).
    ///
    /// # Errors
    ///
    /// [`EvalError::WrongKind`] if `id` is neither an `OnMap` nor a `Curve3d`, or an `OnMap`'s
    /// operands are not what it takes; those of [`Path::new`].
    pub fn of(graph: &'a Graph, id: NodeId) -> Result<Self, EvalError> {
        match graph.get(id)? {
            Node::OnMap(_) => {
                let (meridian, curve) = on_map_parts(graph, id)?;
                Self::new(meridian, curve)
            }
            Node::Curve3d(curve) => Ok(Self::from_curve3d(curve)),
            Node::Cylinder(_)
            | Node::Union(_)
            | Node::Extrusion(_)
            | Node::Revolution(_)
            | Node::CircularPattern(_)
            | Node::LinearPattern(_)
            | Node::Curve(_)
            | Node::Law(_)
            | Node::MeridionalMap(_)
            | Node::Ruled(_)
            | Node::Thickening(_)
            | Node::Parameter(_)
            | Node::Formula(_)
            | Node::Composite(_)
            | Node::Difference(_)
            | Node::Intersection(_)
            | Node::Transform(_)
            | Node::Scroll(_)
            | Node::Sweep(_)
            | Node::Loft(_)
            | Node::Tpms(_)
            | Node::Lattice(_)
            | Node::Blend(_)
            | Node::Chamfer(_)
            | Node::Shell(_)
            | Node::Offset(_)
            | Node::Opening(_)
            | Node::Closing(_) => Err(EvalError::WrongKind { node: id, expected: Kind::Path }),
        }
    }

    /// The curve's knots, which break its parameter into spans.
    #[must_use]
    pub fn knots(&self) -> &[f64] {
        match &self.kind {
            PathKind::OnMap { curve, .. } => curve.knots(),
            PathKind::Curve3d(curve, _) => curve.knots(),
        }
    }

    /// The curve's first and last parameter.
    #[must_use]
    pub fn domain(&self) -> [f64; 2] {
        let knots = self.knots();
        [knots.first().copied().unwrap_or(0.0), knots.last().copied().unwrap_or(0.0)]
    }

    /// The point at `t`, clamped to the curve's domain.
    ///
    /// # Errors
    ///
    /// Those of [`Meridional::point`] or [`curve::point_3d`].
    pub fn point(&self, t: f64) -> Result<[f64; 3], EvalError> {
        match &self.kind {
            PathKind::OnMap { map, curve, .. } => {
                let [m, theta]: [f64; 2] = curve::point(curve, t)?;
                map.point(m, theta)
            }
            PathKind::Curve3d(curve, _) => curve::point_3d(curve, t),
        }
    }

    /// Whether the path closes on itself: a `Curve3d` whose ends meet; an `OnMap` never,
    /// though its ends may meet in space.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        match &self.kind {
            PathKind::OnMap { .. } => false,
            PathKind::Curve3d(curve, _) => curve.is_closed(),
        }
    }

    /// The point of the path nearest `p`, none missed: its parameter, the point and its
    /// distance. A `Curve3d`'s is found as [`curve::nearest_3d`] finds it; an `OnMap`'s by a
    /// lower bound of the distance over each piece of the parameter, no farther than the
    /// nearest by more than 10⁻¹⁰ of the path's size (ADR-0012).
    ///
    /// # Errors
    ///
    /// Those of [`Path::point`]; [`EvalError::NotConverged`] for an `OnMap` whose pieces that
    /// may hold the nearest point are more than are halved; [`EvalError::NotFinite`] as
    /// [`curve::nearest`].
    pub fn nearest(&self, p: [f64; 3]) -> Result<Nearest, EvalError> {
        self.within_reach(p)?;
        let squared = |t: f64| -> Result<f64, EvalError> {
            let [x, y, z] = self.point(t)?;
            Ok((x - p[0]).powi(2) + (y - p[1]).powi(2) + (z - p[2]).powi(2))
        };
        let (t, best) = match &self.kind {
            PathKind::Curve3d(curve, spans) => {
                let spans = spans.get_or_init(|| Pieces::of_3d(curve)).as_ref();
                spans.ok_or(EvalError::InvalidCurve)?.nearest(p, squared)?
            }
            PathKind::OnMap { ready, .. } => {
                let at = |t: f64| self.point(t).map(|q| [q, q]);
                let ready = ready.get_or_init(|| Ready::new(self.cells()?, at));
                let slope = |t: f64| -> Result<f64, EvalError> {
                    let side = if t >= self.domain()[1] { Side::Before } else { Side::After };
                    Ok(2.0 * dot(sub(self.point(t)?, p), self.tangent(t, side)?))
                };
                ready.as_ref().map_err(Clone::clone)?.nearest(p, &squared, &slope)?
            }
        };
        Ok(Nearest { t, point: self.point(t)?, distance: best.sqrt() })
    }

    /// The path's cells, over its parameter.
    ///
    /// # Errors
    ///
    /// [`EvalError::InvalidCurve`] as [`curve::point`]; those of [`Meridional::coordinate`].
    pub(crate) fn cells(&self) -> Result<Vec<Cell>, EvalError> {
        match &self.kind {
            PathKind::OnMap { map, curve, .. } => along::on_map(map, curve),
            PathKind::Curve3d(curve, _) => along::of_3d(curve).ok_or(EvalError::InvalidCurve),
        }
    }

    /// The point at `t` carrying its tangent (ADR-0055).
    ///
    /// # Errors
    ///
    /// Those of [`Path::point`].
    pub(crate) fn point_at(&self, t: Sens) -> Result<[Sens; 3], EvalError> {
        match &self.kind {
            PathKind::OnMap { map, curve, .. } => Ok(on_map_at(map, curve, t, Side::After)?.0),
            PathKind::Curve3d(curve, _) => curve::point_3d_at(curve, t, t.v),
        }
    }

    /// The derivative by `t` at `t` carrying its tangent, one-sided (ADR-0055).
    ///
    /// # Errors
    ///
    /// As [`Path::point_at`].
    pub(crate) fn tangent_at(&self, t: Sens, side: Side) -> Result<[Sens; 3], EvalError> {
        match &self.kind {
            PathKind::OnMap { map, curve, .. } => Ok(on_map_at(map, curve, t, side)?.1),
            PathKind::Curve3d(curve, _) => curve::tangent_3d_at(curve, t, t.v, side),
        }
    }

    /// The derivative by `t`, one-sided as [`curve::tangent`] is.
    ///
    /// # Errors
    ///
    /// Those of [`Meridional::parameter`] or [`curve::tangent_3d`].
    pub fn tangent(&self, t: f64, side: Side) -> Result<[f64; 3], EvalError> {
        match &self.kind {
            PathKind::OnMap { map, curve, .. } => {
                Ok(on_map_at(map, curve, sens::c(t), side)?.1.map(|c| c.v))
            }
            PathKind::Curve3d(curve, _) => curve::tangent_3d(curve, t, side),
        }
    }
}

/// The least width of the spans of positive length of `knots`.
fn narrowest(knots: &[f64]) -> f64 {
    let widths = knots.iter().zip(knots.iter().skip(1)).map(|(a, b)| b - a);
    widths.filter(|w| *w > 0.0).fold(f64::INFINITY, f64::min)
}

impl Path<'_> {
    /// Refuses `p`, or the path, past what [`curve::nearest`] takes: the meridian's points for one
    /// on a map.
    pub(crate) fn within_reach(&self, p: [f64; 3]) -> Result<(), EvalError> {
        curve::within_reach([&p])?;
        match &self.kind {
            PathKind::OnMap { map, .. } => curve::within_reach(map.meridian().points()),
            PathKind::Curve3d(curve, _) => curve::within_reach(curve.points()),
        }
    }

    /// Whether `rate`, its derivative, is no more than its points' rounding makes.
    pub(crate) fn stands(&self, rate: [f64; 3]) -> bool {
        let still = self.still.get_or_init(|| match &self.kind {
            PathKind::OnMap { map, curve, .. } => {
                let held = [map.meridian().points(), curve.points()].concat();
                curve::standing(held.as_flattened(), narrowest(curve.knots()))
            }
            PathKind::Curve3d(curve, _) => {
                curve::standing(curve.points().as_flattened(), narrowest(curve.knots()))
            }
        });
        length(rate) <= *still
    }

    /// The path's way at its knot `t`, one-sided, of no set length: its derivative, or its limit's
    /// way where control points repeated there make that zero ([`curve::way`]).
    ///
    /// # Errors
    ///
    /// Those of [`Path::tangent`].
    pub(crate) fn way(&self, t: f64, side: Side) -> Result<[f64; 3], EvalError> {
        match &self.kind {
            PathKind::OnMap { map, curve, .. } => {
                let rate = curve::way(curve, t, side)?.map(sens::c);
                Ok(moved_on_map(map, curve, (sens::c(t), rate), side)?.1.map(|c| c.v))
            }
            PathKind::Curve3d(curve, _) => curve::way_3d(curve, t, side),
        }
    }
}

/// An `OnMap` path's point at `t` and its derivative by `t`, one-sided, each carrying `t`'s
/// tangent.
fn on_map_at(
    map: &Meridional<'_>,
    curve: &Curve,
    t: Sens,
    side: Side,
) -> Result<([Sens; 3], [Sens; 3]), EvalError> {
    moved_on_map(map, curve, (t, curve::tangent_at(curve, t, t.v, side)?), side)
}

/// [`on_map_at`], the curve in (m′, θ) moving at `t` by `[dm, dtheta]`.
fn moved_on_map(
    map: &Meridional<'_>,
    curve: &Curve,
    (t, [dm, dtheta]): (Sens, [Sens; 2]),
    side: Side,
) -> Result<([Sens; 3], [Sens; 3]), EvalError> {
    let [a, b, w] = curve::de_boor_at(&curve.rows(), t, t.v)?;
    let (m, theta) = (a / w, b / w);
    let along = facing(side, dm.v);
    let u = map.parameter(m.v)?;
    let moving = (0.0..=map.length()).contains(&m.v);
    let [rho, _]: [f64; 2] = curve::point(map.meridian(), u)?;
    let [rho_u, z_u]: [f64; 2] = curve::tangent(map.meridian(), u, along)?;
    // Where m′ is clamped, the point does not move with it. du/dm′ = ρ/|C′| of that span.
    let u = sens::s(u, if moving { m.d * rho / rho_u.hypot(z_u) } else { 0.0 });
    let [a, b, w] = curve::de_boor_at(&map.meridian().rows(), u, u.v)?;
    let (rho, z) = (a / w, b / w);
    let [rho_u, z_u] = curve::tangent_at(map.meridian(), u, u.v, along)?;
    let du = if moving { dm * rho / rho_u.hypotenuse(z_u) } else { sens::c(0.0) };
    let (drho, dz) = (rho_u * du, z_u * du);
    let (sin, cos) = sens::sin_cos(theta);
    let rate = [drho * cos - rho * sin * dtheta, drho * sin + rho * cos * dtheta, dz];
    Ok(([rho * cos, rho * sin, z], rate))
}

/// The meridian's span on `side` of a path's parameter, m′ changing with it by `dm`: where
/// m′ falls, the other one.
const fn facing(side: Side, dm: f64) -> Side {
    match (side, dm < 0.0) {
        (Side::Before, true) | (Side::After, false) => Side::After,
        (Side::After, true) | (Side::Before, false) => Side::Before,
    }
}
