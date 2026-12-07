//! Each shape's field in its own frame, shared by rasterizing and by the field at a point
//! (ADR-0020).

use std::collections::BTreeMap;
use std::sync::Arc;

use stampino_param::{
    Curve, Graph, Law, Node, NodeId, Profile, Shape, Tangents, Thickening, Value,
};

use crate::error::EvalError;
use crate::scalar::{Dual, Probe, Sens};
use crate::surface::Ruled;
use crate::vector::{dot, sub};
use crate::{Scalar, curve, law, scroll, sdf, sweep, tpms};

/// A shape's field in its own frame, unturned: the one both rasterizing and evaluating at a
/// point use (ADR-0020).
pub(crate) enum ShapeField<'g> {
    /// A signed distance in closed form.
    Closed(Closed<'g>),
    /// A closed curve extruded or turned, its distance by the curve's nearest point.
    Profiled(Profiled<'g>),
    /// A thickening's field, changing faster than the distance (ADR-0028).
    Thickened(Box<Thickened<'g>>),
    /// A scroll's field, changing faster than the distance (ADR-0028).
    Scrolled(Box<scroll::Scrolled<'g>>),
    /// A sweep's field, changing faster than the distance (ADR-0028, ADR-0051).
    Swept(Box<sweep::Swept<'g>>),
    /// A TPMS sheet's field, from the mesh its voxels were valued from (ADR-0020).
    Sheet(Arc<tpms::SheetField>),
}

/// A thickening ready to evaluate: its field d − τ(t*)/2, d the distance to the surface and
/// t* its nearest point's t, and its declared Lipschitz constant (ADR-0028).
pub(crate) struct Thickened<'g> {
    surface: Ruled<'g>,
    law: &'g Law,
    lipschitz: f64,
}

impl Thickened<'_> {
    const SEARCH: curve::Search = curve::Search::DEFAULT;

    /// The field at `p`.
    fn at(&self, p: [f64; 3]) -> Result<f64, EvalError> {
        let near = self.surface.nearest(p, &Self::SEARCH)?;
        Ok(near.distance - 0.5 * law::value::<f64>(self.law, near.t)?)
    }

    /// The field at `p`, a point carrying its tangent by a parameter, and its tangent
    /// (ADR-0055): the nearest `t` found as the field finds it, polished by one Newton step
    /// on `g(t) = (S − p)·S_t = 0` at the nearest `s`, carrying its implicit tangent.
    fn sens(&self, node: NodeId, p: [Sens; 3]) -> Result<Sens, EvalError> {
        let at = crate::sens::values3(p);
        if p.iter().all(|e| e.d == 0.0) {
            return Ok(crate::sens::c(self.at(at)?));
        }
        let mut near = self.surface.nearest(at, &Self::SEARCH)?;
        for end in [0.0, 1.0] {
            let [a, b] = self.surface.ends_s(node, crate::sens::c(end))?;
            let (_, point) = crate::surface::foot_s(crate::sens::lift3(at), a, b);
            let d = crate::sens::length3(crate::sens::sub3(crate::sens::lift3(at), point)).v;
            if d <= near.distance {
                near.t = end;
                near.distance = d;
            }
        }
        let g = |t: Sens, x: [Sens; 3]| -> Result<Sens, EvalError> {
            let [a, b] = self.surface.ends_s(node, t)?;
            let (s, point) = crate::surface::foot_s(x, a, b);
            Ok(crate::sens::dot3(crate::sens::sub3(point, x), self.surface.along_s(node, s, t)?))
        };
        let (value, rate) = if near.t <= 0.0 || near.t >= 1.0 {
            (near.t, 0.0)
        } else {
            let seeded = g(crate::sens::s(near.t, 1.0), crate::sens::lift3(at))?;
            let g_p = g(crate::sens::c(near.t), p)?.d;
            let rate = crate::sens::implicit(g_p, seeded.d)
                .ok_or(EvalError::NotDifferentiable { node, kind: "flat foot on a surface" })?;
            let polished = near.t - seeded.v / seeded.d;
            let inside = 0.0 < polished && polished < 1.0;
            (if inside { polished } else { near.t }, rate)
        };
        let t = crate::sens::s(value, rate);
        let [a, b] = self.surface.ends_s(node, t)?;
        let (_, point) = crate::surface::foot_s(p, a, b);
        let distance = crate::sens::length3(crate::sens::sub3(p, point));
        Ok(distance - Sens::from_f64(0.5) * law::value_at(self.law, t, t.v)?)
    }

    /// The face deciding at `p` (ADR-0020): the surface's side `p` lies on, `side +` along
    /// S_s × S_t, `side −` against it, where its nearest point is within the surface; where
    /// that point is on its edge, the edge, `edge s0`, `edge s1`, `edge t0` or `edge t1`.
    /// Its normal is not had here: NaN.
    fn face(&self, p: [f64; 3]) -> Result<Face, EvalError> {
        let near = self.surface.nearest(p, &Self::SEARCH)?;
        let ordinal = match (near.s, near.t) {
            (s, _) if s <= 0.0 => 2,
            (s, _) if s >= 1.0 => 3,
            (_, t) if t <= 0.0 => 4,
            (_, t) if t >= 1.0 => 5,
            (s, t) => {
                let n = self.surface.normal(s, t)?;
                let side = dot(sub(p, near.point), n);
                if side >= 0.0 { 0 } else { 1 }
            }
        };
        Ok(Face { ordinal, normal: [f64::NAN; 3] })
    }
}

/// A signed distance in closed form, generic over the scalar (ARCHITECTURE.md §4.5).
pub(crate) enum Closed<'g> {
    /// The cylinder of `radius` on the z axis, z in `z`, `d_radius` and `d_z` their
    /// tangents by a parameter.
    Cylinder { radius: f64, z: [f64; 2], d_radius: f64, d_z: [f64; 2] },
    /// The extrusion of `polygon`, z in `z`.
    Extrusion { polygon: &'g [[f64; 2]], z: [f64; 2], d_z: [f64; 2] },
    /// The full turn about z of `polygon`, in the (ρ, z) half-plane.
    Revolution { polygon: &'g [[f64; 2]] },
}

impl Closed<'_> {
    /// The signed distance at `p`.
    pub(crate) fn at<T: Scalar>(&self, p: [T; 3]) -> T {
        match *self {
            Self::Cylinder { radius, z: [lo, hi], d_radius, d_z: [d_lo, d_hi] } => sdf::cylinder(
                p,
                T::constant(radius, d_radius),
                T::constant(lo, d_lo),
                T::constant(hi, d_hi),
            ),
            Self::Extrusion { polygon, z: [lo, hi], d_z: [d_lo, d_hi] } => {
                sdf::extrusion(p, polygon, T::constant(lo, d_lo), T::constant(hi, d_hi))
            }
            Self::Revolution { polygon } => sdf::revolution(p, polygon),
        }
    }

    /// The face that decides the distance at `p`, and its outward normal there, by hand
    /// (ADR-0020): the side or an end of a cylinder or an extrusion, whichever of the
    /// distances in the plane and along z is the larger, the side on a tie; the polygon's
    /// nearest edge, or a revolution's nearest edge off the axis. None for a revolution
    /// with no edge off the axis.
    pub(crate) fn face(&self, [x, y, z]: [f64; 3]) -> Option<Face> {
        let end = |count: usize, range: [f64; 2]| end_face(count, range, z);
        Some(match *self {
            Self::Cylinder { radius, z: range, .. } => {
                let rho = x.hypot(y);
                if rho - radius >= sdf::axial(z, range[0], range[1]) {
                    let normal = if rho > 0.0 { [x / rho, y / rho, 0.0] } else { [1.0, 0.0, 0.0] };
                    Face { ordinal: 0, normal }
                } else {
                    end(1, range)
                }
            }
            Self::Extrusion { polygon, z: range, .. } => {
                if sdf::polygon([x, y], polygon) >= sdf::axial(z, range[0], range[1]) {
                    let (k, t) = sdf::nearest_edge([x, y], polygon, |_, _| true)?;
                    let [nx, ny] = sdf::outward_normal(polygon, k, t);
                    Face { ordinal: k, normal: [nx, ny, 0.0] }
                } else {
                    end(polygon.len(), range)
                }
            }
            Self::Revolution { polygon } => {
                let rho = x.hypot(y);
                let (k, t) = sdf::nearest_edge([rho, z], polygon, sdf::off_axis)?;
                let [n_rho, nz] = sdf::outward_normal(polygon, k, t);
                let [cx, cy] = if rho > 0.0 { [x / rho, y / rho] } else { [1.0, 0.0] };
                Face { ordinal: k, normal: [n_rho * cx, n_rho * cy, nz] }
            }
        })
    }

    /// The kind of node, as a group's name gives it.
    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Self::Cylinder { .. } => "cylinder",
            Self::Extrusion { .. } => "extrusion",
            Self::Revolution { .. } => "revolution",
        }
    }
}

/// An extrusion's end nearer `z` in `range`, numbered after its `count` sides: its bottom,
/// then its top.
fn end_face(count: usize, [lo, hi]: [f64; 2], z: f64) -> Face {
    let top = z >= 0.5 * (lo + hi);
    let (ordinal, normal) = if top { (count + 1, 1.0) } else { (count, -1.0) };
    Face { ordinal, normal: [0.0, 0.0, normal] }
}

/// A closed curve extruded along z, from `z`'s first to its second, or turned about z in the
/// (ρ, z) half-plane where `z` is none: its distance in the plane by the curve's nearest
/// point, the sign by its pseudo-normal (`curve::signed_distance`).
pub(crate) struct Profiled<'g> {
    curve: &'g Curve,
    turn: f64,
    z: Option<[f64; 2]>,
    /// The tangents of `z`'s ends by a parameter.
    d_z: [f64; 2],
    /// Whether each span of a revolution's curve lies on the axis, sweeping nothing, left out
    /// of the nearest point (ADR-0012, amended 2026-11-09); none for an extrusion.
    on_axis: Vec<bool>,
    /// Distances in the plane already found: a column of voxels, or voxels at one (ρ, z) by
    /// the lattice's symmetries, share one.
    memo: Memo,
}

impl Profiled<'_> {
    const SEARCH: curve::Search = curve::Search::DEFAULT;

    /// The point of the curve's plane `p` lies on: (x, y) for an extrusion, (ρ, z) for a
    /// revolution.
    fn plane(&self, [x, y, z]: [f64; 3]) -> [f64; 2] {
        if self.z.is_some() { [x, y] } else { [x.hypot(y), z] }
    }

    /// A vector of the curve's plane at `p`, in space: as it is for an extrusion, turned
    /// into `p`'s half-plane for a revolution.
    fn lift(&self, [a, b]: [f64; 2], [x, y, _]: [f64; 3]) -> [f64; 3] {
        if self.z.is_some() {
            return [a, b, 0.0];
        }
        let rho = x.hypot(y);
        if rho > 0.0 { [a * x / rho, a * y / rho, b] } else { [a, 0.0, b] }
    }

    /// The field of the closed curve `c` extruded from z = `z`'s first to its last, or turned
    /// about z if none.
    fn new<'a>(
        graph: &'a Graph,
        c: NodeId,
        z: Option<[f64; 2]>,
        d_z: [f64; 2],
    ) -> Result<Profiled<'a>, EvalError> {
        let (curve, turn) = closed_curve(graph, c)?;
        let on_axis = if z.is_some() { Vec::new() } else { curve.spans_on_axis() };
        Ok(Profiled { curve, turn, z, d_z, on_axis, memo: Memo::default() })
    }

    /// The signed distance at `p`, a point carrying its tangent, and its tangent:
    /// the distance in the plane's by its gradient, the lifted polished outward normal.
    fn sens(&self, p: [Sens; 3]) -> Result<Sens, EvalError> {
        let at = p.map(|e| e.v);
        let q = self.plane(at);
        let foot = self.off_axis_foot(q)?;
        let (normal, _) = curve::polished_normal(self.curve, q, &foot)?;
        let g = self.lift(normal, at);
        let d = Sens { v: foot.distance, d: g[0] * p[0].d + g[1] * p[1].d + g[2] * p[2].d };
        Ok(self.z.map_or(d, |[lo, hi]| {
            let [d_lo, d_hi] = self.d_z;
            sdf::extruded(d, p[2], Sens::constant(lo, d_lo), Sens::constant(hi, d_hi))
        }))
    }

    /// The curve's point nearest `q`, in its plane, among its spans off the axis.
    fn off_axis_foot(&self, q: [f64; 2]) -> Result<curve::Foot, EvalError> {
        curve::outward_off_axis(self.curve, q, self.turn, &Self::SEARCH, &self.on_axis)
    }

    /// The signed distance at `p`.
    fn at(&self, p: [f64; 3]) -> Result<f64, EvalError> {
        let q = self.plane(p);
        let find = || self.off_axis_foot(q).map(|f| f.distance);
        let d = self.memo.get(q, find)?;
        Ok(self.z.map_or(d, |[lo, hi]| sdf::extruded(d, p[2], lo, hi)))
    }

    /// The signed distance at `p` and its gradient: in the plane the curve's outward normal
    /// at its nearest point, the distance's gradient where that point is smooth; the
    /// derivative through the moving point, which the search finds only within its
    /// tolerance, points nowhere at a crossing (ADR-0020).
    fn dual(&self, p: [f64; 3], probe: &Probe) -> Result<Dual, EvalError> {
        let foot = self.off_axis_foot(self.plane(p))?;
        let d = Dual::new(foot.distance, self.lift(foot.normal, p), probe);
        Ok(self.z.map_or(d, |[lo, hi]| {
            let z = Dual::variable(p[2], 2, probe);
            sdf::extruded(d, z, Dual::from_f64(lo), Dual::from_f64(hi))
        }))
    }

    /// The face deciding at `p`: an extrusion's side by the span of the curve's nearest
    /// point, or its end, as a polygon's; a revolution's edge by that span.
    fn face(&self, p: [f64; 3]) -> Result<Face, EvalError> {
        let foot = self.off_axis_foot(self.plane(p))?;
        let k = foot.span;
        let normal = self.lift(foot.normal, p);
        Ok(match self.z {
            Some([lo, hi]) if foot.distance < sdf::axial(p[2], lo, hi) => {
                end_face(curve::spans(self.curve), [lo, hi], p[2])
            }
            Some(_) | None => Face { ordinal: k, normal },
        })
    }

    /// The kind of node, as a group's name gives it.
    const fn kind(&self) -> &'static str {
        if self.z.is_some() { "extrusion" } else { "revolution" }
    }
}

/// A face of a shape: its number among the shape's faces, named by
/// [`ShapeField::face_name`], and its outward unit normal at a point, in the shape's frame.
pub(crate) struct Face {
    /// Its number among its shape's faces, as [`ShapeField::face_name`] lists them.
    pub(crate) ordinal: usize,
    /// Its outward unit normal.
    pub(crate) normal: [f64; 3],
}

/// A thickening's faces' names, by number: its surface's two sides, along S_s × S_t and
/// against it, and its four edges.
const THICKENING: [&str; 6] = ["side +", "side −", "edge s0", "edge s1", "edge t0", "edge t1"];

/// A TPMS sheet's faces' names, by number: where its field is positive, and where not.
const SHEET: [&str; 2] = ["side +", "side −"];

/// Face `k` of a shape of `sides` sides, numbered first, and its two ends, named `ends`.
fn sided(sides: usize, k: usize, ends: [&str; 2]) -> Option<String> {
    match k.checked_sub(sides) {
        None => Some(format!("side {k}")),
        Some(end) => ends.get(end).map(|name| (*name).to_owned()),
    }
}

/// Face `k` of a revolution of `edges` edges: an edge's.
fn edge(edges: usize, k: usize) -> Option<String> {
    (k < edges).then(|| format!("edge {k}"))
}

impl ShapeField<'_> {
    /// The field at `p`, in the shape's frame.
    pub(crate) fn at(&self, p: [f64; 3]) -> Result<f64, EvalError> {
        match self {
            Self::Closed(closed) => Ok(closed.at(p)),
            Self::Profiled(profiled) => profiled.at(p),
            Self::Thickened(thickened) => thickened.at(p),
            Self::Scrolled(scrolled) => scrolled.field(p, &curve::Search::DEFAULT),
            Self::Swept(swept) => swept.field(p, &curve::Search::DEFAULT),
            Self::Sheet(sheet) => Ok(sheet.at(p)),
        }
    }

    /// Whether the field is found numerically, changing faster than the distance, its
    /// gradient not had in closed form (ADR-0020).
    pub(crate) const fn numeric(&self) -> bool {
        match self {
            Self::Closed(_) | Self::Profiled(_) | Self::Sheet(_) => false,
            Self::Thickened(_) | Self::Scrolled(_) | Self::Swept(_) => true,
        }
    }

    /// How many times as fast as the distance the field changes at most.
    pub(crate) const fn lipschitz(&self) -> f64 {
        match self {
            Self::Closed(_) | Self::Profiled(_) | Self::Sheet(_) => 1.0,
            Self::Thickened(thickened) => thickened.lipschitz,
            Self::Scrolled(scrolled) => scrolled.lipschitz,
            Self::Swept(swept) => swept.lipschitz,
        }
    }

    /// The field at `p`, its gradient and its slopes along `probe`, in the shape's frame;
    /// NaN for a field found numerically, so that it is never taken for one.
    pub(crate) fn dual(&self, p: [f64; 3], probe: &Probe) -> Result<Dual, EvalError> {
        Ok(match self {
            Self::Closed(closed) => {
                let [x, y, z] = p;
                let v = |value, axis| Dual::variable(value, axis, probe);
                closed.at([v(x, 0), v(y, 1), v(z, 2)])
            }
            Self::Profiled(profiled) => profiled.dual(p, probe)?,
            Self::Sheet(sheet) => sheet.dual(p, probe),
            Self::Thickened(_) | Self::Scrolled(_) | Self::Swept(_) => {
                Dual::new(self.at(p)?, [f64::NAN; 3], probe)
            }
        })
    }

    /// The field at `p`, a point in the shape's frame carrying its tangent by a parameter,
    /// and its tangent (ADR-0055). A part valued from a mesh takes its value with a tangent
    /// of zero: one its parameter reaches or moves is refused before, by its step.
    pub(crate) fn sens(&self, node: NodeId, p: [Sens; 3]) -> Result<Sens, EvalError> {
        match self {
            Self::Closed(closed) => Ok(closed.at(p)),
            Self::Profiled(profiled) => profiled.sens(p),
            Self::Thickened(thickened) => thickened.sens(node, p),
            Self::Scrolled(scrolled) => scrolled.sens(p, &curve::Search::DEFAULT),
            Self::Swept(swept) => swept.sens(node, p, &curve::Search::DEFAULT),
            Self::Sheet(_) => Ok(Sens { v: self.at(p.map(|e| e.v))?, d: 0.0 }),
        }
    }

    /// The kind of shape and its face deciding at `p`, in the shape's frame; none for a
    /// revolution with no edge off the axis.
    pub(crate) fn face(&self, p: [f64; 3]) -> Result<Option<(&'static str, Face)>, EvalError> {
        let face = match self {
            Self::Closed(closed) => closed.face(p),
            Self::Profiled(profiled) => Some(profiled.face(p)?),
            Self::Thickened(thickened) => Some(thickened.face(p)?),
            Self::Scrolled(scrolled) => Some(scrolled.face(p, &curve::Search::DEFAULT)?),
            Self::Swept(swept) => Some(swept.face(p, &curve::Search::DEFAULT)?),
            Self::Sheet(sheet) => Some(sheet.face(p)),
        };
        Ok(face.map(|face| (self.kind(), face)))
    }

    /// The kind of shape, as a face's name gives it.
    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Self::Closed(closed) => closed.kind(),
            Self::Profiled(profiled) => profiled.kind(),
            Self::Thickened(_) => "thickening",
            Self::Scrolled(_) => "scroll",
            Self::Swept(swept) => swept.kind(),
            Self::Sheet(_) => "tpms",
        }
    }

    /// The name of face `k` within its shape (ADR-0020): a cylinder's `side`, `bottom` and
    /// `top`; an extrusion's `side <k>` for each edge or span, then `bottom` and `top`; a
    /// revolution's `edge <k>`, an edge on the axis numbered though it makes no face; a
    /// thickening's [`THICKENING`]; a scroll's `side <k>`, then `start` and `end`; a TPMS
    /// sheet's [`SHEET`]. None past its faces.
    pub(crate) fn face_name(&self, k: usize) -> Option<String> {
        let named = |names: &[&str]| names.get(k).map(|name| (*name).to_owned());
        match self {
            Self::Closed(Closed::Cylinder { .. }) => named(&["side", "bottom", "top"]),
            Self::Closed(Closed::Extrusion { polygon, .. }) => {
                sided(polygon.len(), k, ["bottom", "top"])
            }
            Self::Closed(Closed::Revolution { polygon }) => edge(polygon.len(), k),
            Self::Profiled(profiled) => match profiled.z {
                Some(_) => sided(curve::spans(profiled.curve), k, ["bottom", "top"]),
                None => edge(curve::spans(profiled.curve), k),
            },
            Self::Thickened(_) => named(&THICKENING),
            Self::Scrolled(scrolled) => sided(scrolled.sides(), k, ["start", "end"]),
            Self::Swept(swept) => sided(swept.sides(), k, ["start", "end"]),
            Self::Sheet(_) => named(&SHEET),
        }
    }
}

/// The field of `shape`, a node of `graph`.
pub(crate) fn shape_field<'g>(
    graph: &'g Graph,
    shape: Shape<'g>,
) -> Result<ShapeField<'g>, EvalError> {
    shape_field_by(graph, shape, None)
}

/// The field of `shape`, a node of `graph`, its constants' tangents by the parameter `by`
/// beside them, none for none (ADR-0055).
///
/// # Errors
///
/// Those of [`shape_field`].
pub(crate) fn shape_field_by<'g>(
    graph: &'g Graph,
    shape: Shape<'g>,
    by: Option<&Tangents>,
) -> Result<ShapeField<'g>, EvalError> {
    let tangent = |v: Value| -> Result<f64, EvalError> { Ok(by.map_or(0.0, |t| t.of(v))) };
    Ok(match shape {
        Shape::Cylinder(c) => {
            let [r, z_min, z_max] = [c.radius(), c.z_min(), c.z_max()].map(|v| graph.number(v));
            let [dr, dz0, dz1] = [c.radius(), c.z_min(), c.z_max()].map(tangent);
            ShapeField::Closed(Closed::Cylinder {
                radius: r?,
                z: [z_min?, z_max?],
                d_radius: dr?,
                d_z: [dz0?, dz1?],
            })
        }
        Shape::Extrusion(e) => {
            let (z_min, z_max) = (graph.number(e.z_min())?, graph.number(e.z_max())?);
            let d_z = [tangent(e.z_min())?, tangent(e.z_max())?];
            match e.profile() {
                Profile::Polygon(polygon) => {
                    ShapeField::Closed(Closed::Extrusion { polygon, z: [z_min, z_max], d_z })
                }
                Profile::Curve(c) => {
                    ShapeField::Profiled(Profiled::new(graph, *c, Some([z_min, z_max]), d_z)?)
                }
            }
        }
        Shape::Thickening(t) => {
            let (surface, law) = thickening(graph, t)?;
            let lipschitz = graph.number(t.lipschitz())?;
            ShapeField::Thickened(Box::new(Thickened { surface, law, lipschitz }))
        }
        Shape::Scroll(s) => ShapeField::Scrolled(Box::new(scroll::Scrolled::new(graph, s, by)?)),
        Shape::Sweep(s) => ShapeField::Swept(Box::new(sweep::Swept::new(graph, s)?)),
        Shape::Loft(l) => ShapeField::Swept(Box::new(sweep::Swept::loft_by(graph, l, by)?)),
        Shape::Revolution(r) => match r.profile() {
            Profile::Polygon(polygon) => ShapeField::Closed(Closed::Revolution { polygon }),
            Profile::Curve(c) => ShapeField::Profiled(Profiled::new(graph, *c, None, [0.0; 2])?),
        },
    })
}

/// Distances already found, by the bits of the plane point they were found at, shared by
/// the threads rasterizing: a value is the same whichever thread finds it first.
#[derive(Default)]
struct Memo(std::sync::Mutex<BTreeMap<[u64; 2], f64>>);

impl Memo {
    /// The distance at `at`, found by `find` unless already known.
    fn get(
        &self,
        at: [f64; 2],
        find: impl FnOnce() -> Result<f64, EvalError>,
    ) -> Result<f64, EvalError> {
        let key = at.map(f64::to_bits);
        let lock = || self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(d) = lock().get(&key) {
            return Ok(*d);
        }
        let d = find()?;
        lock().insert(key, d);
        Ok(d)
    }
}

/// The curve node `id`, and its turn: +1 anticlockwise, −1 clockwise.
pub(crate) fn closed_curve(graph: &Graph, id: NodeId) -> Result<(&Curve, f64), EvalError> {
    let Node::Curve(c) = graph.get(id)? else {
        return Err(EvalError::NotASolid { node: id });
    };
    Ok((c, curve::orientation(id, c)?))
}

/// The thickening node `t`'s surface and law.
pub(crate) fn thickening<'g>(
    graph: &'g Graph,
    t: &Thickening,
) -> Result<(Ruled<'g>, &'g Law), EvalError> {
    Ok((Ruled::of(graph, t.surface())?, law::of(graph, t.law())?))
}
