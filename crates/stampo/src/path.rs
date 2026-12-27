//! Curves in space (ARCHITECTURE.md §4.1, ADR-0050): either a plane curve read as
//! meridional coordinates (m′, θ) carried into space by a meridional map, or a 3D NURBS curve
//! directly in space.
//!
//! For an `OnMap` path, its point at t is the map's at c(t) = (m′, θ). Its derivative, by
//! the chain rule: with u the meridian's parameter at m′, du/dm′ = 1/(dm′/du) = ρ/|C′(u)|,
//! so dρ/dt = ρ_u·(du/dm′)·m′_t and dz/dt alike, and
//! dP/dt = (ρ′ cos θ − ρ sin θ·θ′, ρ′ sin θ + ρ cos θ·θ′, z′).

use stampo_param::{Curve, Curve3d, Graph, Kind, Node, NodeId};

use crate::curve::{self, Side};
use crate::error::EvalError;
use crate::map::Meridional;
use crate::scalar::{Scalar, Sens};
use crate::sens;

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
        Node::Curve3d(c) => Ok(boxed(c.points())),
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

/// The axis-aligned box of `points`: empty, each low end +∞ and high end −∞, for none.
fn boxed(points: &[[f64; 3]]) -> ([f64; 3], [f64; 3]) {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in points {
        for ((l, h), &v) in lo.iter_mut().zip(hi.iter_mut()).zip(p) {
            *l = l.min(v);
            *h = h.max(v);
        }
    }
    (lo, hi)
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
    OnMap { map: Meridional<'a>, curve: &'a Curve },
    Curve3d(&'a Curve3d),
}

/// A curve in space: either a plane curve on a meridional map or a 3D NURBS curve.
#[derive(Debug, Clone)]
pub struct Path<'a> {
    kind: PathKind<'a>,
}

impl<'a> Path<'a> {
    /// `curve`, in (m′, θ), on the map about `meridian`.
    ///
    /// # Errors
    ///
    /// Those of [`Meridional::new`].
    pub fn new(meridian: &'a Curve, curve: &'a Curve) -> Result<Self, EvalError> {
        Ok(Self { kind: PathKind::OnMap { map: Meridional::new(meridian)?, curve } })
    }

    /// A 3D NURBS curve directly in space.
    #[must_use]
    pub const fn from_curve3d(curve: &'a Curve3d) -> Self {
        Self { kind: PathKind::Curve3d(curve) }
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
            PathKind::Curve3d(curve) => curve.knots(),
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
            PathKind::OnMap { map, curve } => {
                let [m, theta]: [f64; 2] = curve::point(curve, t)?;
                map.point(m, theta)
            }
            PathKind::Curve3d(curve) => curve::point_3d(curve, t),
        }
    }

    /// Whether the path closes on itself: a `Curve3d` whose ends meet; an `OnMap` never,
    /// though its ends may meet in space.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        match &self.kind {
            PathKind::OnMap { .. } => false,
            PathKind::Curve3d(curve) => curve.is_closed(),
        }
    }

    /// The point of the path nearest `p`: its parameter, the point and its distance, by the
    /// search [`curve::nearest`] makes, of the squared distance over the path's knot spans;
    /// for a `Curve3d`, over the spans whose control points' box lies no farther than the
    /// nearest of its knots' points alone (ADR-0050).
    ///
    /// # Errors
    ///
    /// Those of [`Path::point`]; [`EvalError::NotConverged`] as [`curve::nearest`].
    pub fn nearest(&self, p: [f64; 3], search: &curve::Search) -> Result<Nearest, EvalError> {
        let squared = |t: f64| -> Result<f64, EvalError> {
            let [x, y, z] = self.point(t)?;
            Ok((x - p[0]).powi(2) + (y - p[1]).powi(2) + (z - p[2]).powi(2))
        };
        let (t, best) = match &self.kind {
            PathKind::Curve3d(curve) => near_spans(curve, p, search, &squared)?,
            PathKind::OnMap { .. } => curve::minimum(self.knots(), search, &squared)?,
        };
        Ok(Nearest { t, point: self.point(t)?, distance: best.sqrt() })
    }

    /// The point at `t` carrying its tangent (ADR-0055).
    ///
    /// # Errors
    ///
    /// Those of [`Path::point`].
    pub(crate) fn point_at(&self, t: Sens) -> Result<[Sens; 3], EvalError> {
        match &self.kind {
            PathKind::OnMap { map, curve } => Ok(on_map_at(map, curve, t, Side::After)?.0),
            PathKind::Curve3d(curve) => curve::point_3d_at(curve, t, t.v),
        }
    }

    /// The derivative by `t` at `t` carrying its tangent, one-sided (ADR-0055).
    ///
    /// # Errors
    ///
    /// As [`Path::point_at`].
    pub(crate) fn tangent_at(&self, t: Sens, side: Side) -> Result<[Sens; 3], EvalError> {
        match &self.kind {
            PathKind::OnMap { map, curve } => Ok(on_map_at(map, curve, t, side)?.1),
            PathKind::Curve3d(curve) => curve::tangent_3d_at(curve, t, t.v, side),
        }
    }

    /// The derivative by `t`, one-sided as [`curve::tangent`] is.
    ///
    /// # Errors
    ///
    /// Those of [`Meridional::parameter`] or [`curve::tangent_3d`].
    pub fn tangent(&self, t: f64, side: Side) -> Result<[f64; 3], EvalError> {
        match &self.kind {
            PathKind::OnMap { map, curve } => {
                Ok(on_map_at(map, curve, sens::c(t), side)?.1.map(|c| c.v))
            }
            PathKind::Curve3d(curve) => curve::tangent_3d(curve, t, side),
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
    let [a, b, w] = curve::de_boor_at(&curve.rows(), t, t.v)?;
    let (m, theta) = (a / w, b / w);
    let [dm, dtheta] = curve::tangent_at(curve, t, t.v, side)?;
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

/// The least squared distance from `p` to the box of the control points that shape the
/// span between `knots[window]` and the next knot: no point of the span is nearer, a NURBS
/// span lying in its control points' convex hull where its weights are positive, as a
/// checked curve's are. A window before the curve's first span or past its last, sampled
/// at the end it is clamped to, takes that span's box.
fn below(curve: &Curve3d, window: usize, p: [f64; 3]) -> f64 {
    let degree = usize::try_from(curve.degree()).unwrap_or(usize::MAX);
    let last = curve.points().len().saturating_sub(1);
    let span = window.clamp(degree, last.max(degree));
    let points = curve.points().get(span.saturating_sub(degree)..=span.min(last)).unwrap_or(&[]);
    let (lo, hi) = boxed(points);
    let mut sum = 0.0;
    for ((l, h), v) in lo.iter().zip(&hi).zip(p) {
        let d = (l - v).max(v - h).max(0.0);
        sum += d * d;
    }
    sum
}

/// The parameter and squared distance of the point of `curve` nearest `p`, `squared` giving
/// the squared distance at a parameter: [`curve::minimum`] over each run of the spans that
/// may hold it, in the parameter's order, the first of equal least ones taken. A span is
/// left out where its box ([`below`]) lies farther than the nearest of the knots' points, an
/// upper bound of the least; a span of no length is never left out, so that a run is broken
/// only by a span that cannot hold the point. The bound is widened by a billionth, so that
/// a distance evaluated a rounding below the box's is not left out. A path's every span
/// was searched at each point, 52.76 s for `xtask boundary w1 256` (ADR-0043).
fn near_spans(
    curve: &Curve3d,
    p: [f64; 3],
    search: &curve::Search,
    squared: &impl Fn(f64) -> Result<f64, EvalError>,
) -> Result<(f64, f64), EvalError> {
    let knots = curve.knots();
    let mut upper = f64::INFINITY;
    let mut last = None;
    for pair in knots.windows(2) {
        if let [a, b] = *pair
            && a < b
        {
            for u in [a, b] {
                if last != Some(u.to_bits()) {
                    upper = upper.min(squared(u)?);
                    last = Some(u.to_bits());
                }
            }
        }
    }
    let bound = upper * (1.0 + 1e-9);
    let kept: Vec<bool> = knots
        .windows(2)
        .enumerate()
        .map(|(w, pair)| matches!(*pair, [a, b] if a >= b) || below(curve, w, p) <= bound)
        .collect();
    let (mut best, mut at) = (f64::INFINITY, 0.0);
    let mut w = 0;
    while w < kept.len() {
        if kept.get(w) != Some(&true) {
            w += 1;
            continue;
        }
        let start = w;
        while kept.get(w) == Some(&true) {
            w += 1;
        }
        let (t, e) = curve::minimum(knots.get(start..=w).unwrap_or(&[]), search, squared)?;
        if e < best {
            (best, at) = (e, t);
        }
    }
    Ok((at, best))
}
