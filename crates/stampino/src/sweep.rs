//! A sweep's field (ARCHITECTURE.md §4.1, ADR-0051): a closed profile carried along a path in
//! its rotation-minimizing frame, at the path's parameter's fraction t of the way scaled by
//! s(t) and turned by τ(t) about the path's tangent.
//!
//! The frame is Wang et al.'s (2008) double reflection on 64 stations (`STATIONS`) evenly along
//! the path's parameter, its first normal the axis least along the first tangent made
//! normal to it; between two stations it is the mean of the two carried there by the same
//! reflections. On a closed path the frame's turn about the tangent once round, its
//! holonomy Δθ, is undone by turning the frame at t by −Δθ·t, so that it meets itself.
//!
//! At a point p, the path's nearest point at t gives the frame; p's offset in its normal
//! plane, turned back by τ(t) and scaled down by s(t), is the profile's local point, and s(t)
//! times the profile's distance there is the distance in the plane. On an open path it is
//! joined, as an extrusion's is, with the excess over the ends: past an end, where that end
//! is as near as the point the search found, the distance beyond its plane; within the path,
//! less the distance to the nearer of the two end faces, each the profile at its end in its
//! plane. A closed path has no ends. The field changes faster than the distance where the
//! profile changes with t, so the node declares its Lipschitz constant (ADR-0028).

use stampino_param::{Curve, Graph, Kind, Law, Node, Profile, Sweep};

use crate::curve::{self, Search, Side};
use crate::error::EvalError;
use crate::field::Face;
use crate::law;
use crate::path::Path;
use crate::sdf;
use crate::vector::{self, blend, dot, length, sub, unit};

/// The stations the frame is built on, evenly along the path's parameter (ADR-0051).
pub(crate) const STATIONS: u32 = 64;

/// A frame along the path: its point, its unit tangent and two unit normals, `u` × `v`
/// along the tangent.
#[derive(Debug, Clone, Copy)]
struct Frame {
    point: [f64; 3],
    tangent: [f64; 3],
    u: [f64; 3],
    v: [f64; 3],
}

/// The profile's plane at a fraction t of the way along a sweep, in the graph's unit: its
/// origin on the path, the path's unit tangent, the two unit axes the profile's local u and
/// v lie along, turned by the twist there, and the scale there. A local point q lies at
/// `origin + scale·(q₀·u + q₁·v)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Station {
    /// The path's point.
    pub origin: [f64; 3],
    /// The path's unit tangent.
    pub tangent: [f64; 3],
    /// The profile's local u axis, a unit normal to the tangent.
    pub u: [f64; 3],
    /// The profile's local v axis, the tangent × `u`.
    pub v: [f64; 3],
    /// The scale.
    pub scale: f64,
    /// The twist, in radians.
    pub twist: f64,
}

impl Station {
    /// The point of the profile's local point `q` here.
    #[must_use]
    pub fn place(&self, [a, b]: [f64; 2]) -> [f64; 3] {
        blend(1.0, self.origin, self.scale, blend(a, self.u, b, self.v))
    }
}

/// A sweep ready to evaluate (ADR-0051): its profile, path, frames, laws and numbers found,
/// shared by its field and, through [`Swept::station`], its B-rep.
pub struct Swept<'g> {
    profile: Shape<'g>,
    path: Path<'g>,
    /// The frame at each station, at the parameter given with it.
    frames: Vec<(f64, Frame)>,
    scale: Option<&'g Law>,
    twist: Option<&'g Law>,
    closed: bool,
    /// The declared Lipschitz constant.
    pub(crate) lipschitz: f64,
}

/// A profile and how its local distance is found.
enum Shape<'g> {
    Polygon(&'g [[f64; 2]]),
    Curve(&'g Curve, f64),
}

/// Where a point lies against a sweep: the scale at its path's nearest point, the point in
/// the profile's local plane, and the excess over the ends with whether the start decides it.
struct Place {
    scale: f64,
    local: [f64; 2],
    excess: f64,
    start: bool,
}

impl<'g> Swept<'g> {
    /// The sweep `s` of `graph`, its frames built.
    ///
    /// # Errors
    ///
    /// [`EvalError::WrongKind`] for an operand of the wrong kind; those of evaluating its
    /// profile's curve, its path and its laws; [`EvalError::NotFinite`] where the path's
    /// tangent or the frame is not.
    pub fn new(graph: &'g Graph, s: &'g Sweep) -> Result<Self, EvalError> {
        let profile = match s.profile() {
            Profile::Polygon(polygon) => Shape::Polygon(polygon),
            Profile::Curve(c) => {
                let Node::Curve(curve) = graph.get(*c)? else {
                    return Err(EvalError::WrongKind { node: *c, expected: Kind::Curve });
                };
                Shape::Curve(curve, curve::orientation(*c, curve)?)
            }
        };
        let path = Path::of(graph, s.path())?;
        let closed = path.is_closed();
        let frames = frames(&path, closed)?;
        let law = |id: Option<_>| id.map(|id| law::of(graph, id)).transpose();
        Ok(Self {
            profile,
            path,
            frames,
            scale: law(s.scale())?,
            twist: law(s.twist())?,
            closed,
            lipschitz: graph.number(s.lipschitz())?,
        })
    }

    /// A law's value at t, its domain taken as [0, 1]; `none` where there is no law.
    fn at(law: Option<&Law>, t: f64, none: f64) -> Result<f64, EvalError> {
        let Some(law) = law else { return Ok(none) };
        let knots = law.knots();
        let (a, b) = (knots.first().copied().unwrap_or(0.0), knots.last().copied().unwrap_or(1.0));
        law::value(law, a + t * (b - a))
    }

    /// The path's parameter's fraction of the way at `u`.
    fn fraction(&self, u: f64) -> f64 {
        let [a, b] = self.path.domain();
        if b > a { ((u - a) / (b - a)).clamp(0.0, 1.0) } else { 0.0 }
    }

    /// The frame at the path's parameter `u`, turned by the twist there, and the scale.
    fn twisted(&self, u: f64) -> Result<(Frame, f64), EvalError> {
        let t = self.fraction(u);
        let f = frame_at(&self.path, &self.frames, u)?;
        let (sin, cos) = Self::at(self.twist, t, 0.0)?.sin_cos();
        let u_axis = blend(cos, f.u, sin, f.v);
        let v_axis = blend(-sin, f.u, cos, f.v);
        Ok((Frame { u: u_axis, v: v_axis, ..f }, Self::at(self.scale, t, 1.0)?))
    }

    /// The profile's plane at the fraction `t` of the way, as the field places it.
    ///
    /// # Errors
    ///
    /// Those of evaluating the path and the laws; [`EvalError::NotFinite`] where the
    /// path's tangent or the frame is not.
    pub fn station(&self, t: f64) -> Result<Station, EvalError> {
        let [a, b] = self.path.domain();
        let u = a + (b - a) * t.clamp(0.0, 1.0);
        let (f, scale) = self.twisted(u)?;
        let twist = Self::at(self.twist, self.fraction(u), 0.0)?;
        Ok(Station { origin: f.point, tangent: f.tangent, u: f.u, v: f.v, scale, twist })
    }

    /// Whether its path closes on itself, its ends meeting with no faces at them.
    #[must_use]
    pub const fn is_closed(&self) -> bool {
        self.closed
    }

    /// The fractions of the way where it may bend, in order from 0 to 1: its ends and each
    /// knot inside its path's or its laws' domains.
    #[must_use]
    pub fn breaks(&self) -> Vec<f64> {
        let inside = |knots: &[f64]| -> Vec<f64> {
            let (a, b) =
                (knots.first().copied().unwrap_or(0.0), knots.last().copied().unwrap_or(1.0));
            knots.iter().filter(|k| a < **k && **k < b).map(|k| (k - a) / (b - a)).collect()
        };
        let mut out = vec![0.0, 1.0];
        out.extend(inside(self.path.knots()));
        for law in self.scale.iter().chain(&self.twist) {
            out.extend(inside(law.knots()));
        }
        out.sort_by(f64::total_cmp);
        out.dedup();
        out
    }

    /// The profile's signed distance at its local point `q`.
    fn profile_distance(&self, q: [f64; 2], search: &Search) -> Result<f64, EvalError> {
        match self.profile {
            Shape::Polygon(polygon) => Ok(sdf::polygon(q, polygon)),
            Shape::Curve(curve, turn) => curve::signed_distance(curve, q, turn, search),
        }
    }

    /// `p` in the frame `f`: its offset along the tangent and its point in the normal plane,
    /// scaled down by `scale`.
    fn local(p: [f64; 3], f: &Frame, scale: f64) -> (f64, [f64; 2]) {
        let d = sub(p, f.point);
        (dot(d, f.tangent), [dot(d, f.u) / scale, dot(d, f.v) / scale])
    }

    /// The distance from `p` to the end face at the path's parameter `u`: the profile there
    /// in its plane.
    fn to_end(&self, p: [f64; 3], u: f64, search: &Search) -> Result<f64, EvalError> {
        let (f, scale) = self.twisted(u)?;
        let (along, q) = Self::local(p, &f, scale);
        let across = scale * self.profile_distance(q, search)?;
        Ok(along.hypot(across.max(0.0)))
    }

    /// Where `p` lies against the sweep.
    fn place(&self, p: [f64; 3], search: &Search) -> Result<Place, EvalError> {
        let mut near = self.path.nearest(p, search)?;
        let [first, last] = self.path.domain();
        // The search stops within its tolerance of an end where the end itself is the
        // nearest: an end as near as the point found is taken for it.
        for end in [first, last] {
            let at = self.path.point(end)?;
            if length(sub(p, at)) <= near.distance {
                near.t = end;
                near.distance = length(sub(p, at));
            }
        }
        let (f, scale) = self.twisted(near.t)?;
        let (along, local) = Self::local(p, &f, scale);
        let (excess, start) = if self.closed {
            (f64::NEG_INFINITY, true)
        } else if near.t <= first && along < 0.0 {
            (-along, true)
        } else if near.t >= last && along > 0.0 {
            (along, false)
        } else {
            let (to_start, to_end) =
                (self.to_end(p, first, search)?, self.to_end(p, last, search)?);
            (-to_start.min(to_end), to_start <= to_end)
        };
        Ok(Place { scale, local, excess, start })
    }

    /// The field at `p`.
    pub(crate) fn field(&self, p: [f64; 3], search: &Search) -> Result<f64, EvalError> {
        let place = self.place(p, search)?;
        let d = place.scale * self.profile_distance(place.local, search)?;
        Ok(sdf::extrude(d, place.excess))
    }

    /// The face deciding at `p`: the profile's edge or span as an extrusion's side, or the
    /// nearer end, `start` or `end`, where its excess is the larger, as an extrusion's ends
    /// are (ADR-0020). Its normal is not had here: NaN.
    pub(crate) fn face(&self, p: [f64; 3], search: &Search) -> Result<Face, EvalError> {
        let place = self.place(p, search)?;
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

    /// The farthest the solid reaches from its path: the largest scale times the profile's
    /// farthest point, its control points' for a curve, a law within its control values.
    pub(crate) fn reach(&self) -> f64 {
        let points: &[[f64; 2]] = match self.profile {
            Shape::Polygon(polygon) => polygon,
            Shape::Curve(curve, _) => curve.points(),
        };
        let far = points.iter().map(|[a, b]| a.hypot(*b)).fold(0.0, f64::max);
        let largest =
            self.scale.map_or(1.0, |law| law.values().iter().map(|v| v.abs()).fold(0.0, f64::max));
        largest * far
    }
}

/// The unit tangent of `path` at `u`, from the span after it but at the last parameter.
fn tangent(path: &Path<'_>, u: f64) -> Result<[f64; 3], EvalError> {
    let [_, last] = path.domain();
    let side = if u >= last { Side::Before } else { Side::After };
    let t = unit(path.tangent(u, side)?);
    if t.iter().all(|c| c.is_finite()) { Ok(t) } else { Err(EvalError::NotFinite) }
}

/// `r` reflected in the plane through the origin normal to `n`; `r` itself for a zero `n`.
fn reflect(r: [f64; 3], n: [f64; 3]) -> [f64; 3] {
    let nn = dot(n, n);
    if nn > 0.0 { blend(1.0, r, -2.0 * dot(n, r) / nn, n) } else { r }
}

/// The normal `r` at `from` carried to the point `to` of tangent `t` by double reflection:
/// in the plane bisecting the step, then in the one taking the reflected tangent to `t`.
fn carry(from: &Frame, to: [f64; 3], t: [f64; 3]) -> Result<[f64; 3], EvalError> {
    let step = sub(to, from.point);
    let (r, tangent) = (reflect(from.u, step), reflect(from.tangent, step));
    let r = reflect(r, sub(t, tangent));
    let r = unit(blend(1.0, r, -dot(r, t), t));
    if r.iter().all(|c| c.is_finite()) { Ok(r) } else { Err(EvalError::NotFinite) }
}

/// The frames at [`STATIONS`] + 1 stations evenly along the path's parameter, the holonomy
/// undone on a closed path.
fn frames(path: &Path<'_>, closed: bool) -> Result<Vec<(f64, Frame)>, EvalError> {
    let [first, last] = path.domain();
    let fraction = |i: u32| f64::from(i) / f64::from(STATIONS);
    let mut out: Vec<(f64, Frame)> = Vec::new();
    for i in 0..=STATIONS {
        let u = first + (last - first) * fraction(i);
        let (point, t) = (path.point(u)?, tangent(path, u)?);
        let u_axis = match out.last() {
            Some((_, previous)) => carry(previous, point, t)?,
            None => first_normal(t)?,
        };
        out.push((u, Frame { point, tangent: t, u: u_axis, v: vector::cross(t, u_axis) }));
    }
    if closed && let (Some((_, a)), Some((_, b))) = (out.first(), out.last()) {
        let holonomy = dot(b.u, a.v).atan2(dot(b.u, a.u));
        for (i, (_, f)) in (0..=STATIONS).zip(out.iter_mut()) {
            let (sin, cos) = (-holonomy * fraction(i)).sin_cos();
            (f.u, f.v) = (blend(cos, f.u, sin, f.v), blend(-sin, f.u, cos, f.v));
        }
    }
    Ok(out)
}

/// The axis least along `t`, made normal to it.
fn first_normal(t: [f64; 3]) -> Result<[f64; 3], EvalError> {
    let [x, y, z] = t.map(f64::abs);
    let axis = if x <= y && x <= z {
        [1.0, 0.0, 0.0]
    } else if y <= z {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let r = unit(blend(1.0, axis, -dot(axis, t), t));
    if r.iter().all(|c| c.is_finite()) { Ok(r) } else { Err(EvalError::NotFinite) }
}

/// The frame at the path's parameter `u`: the mean of the normals carried there from the
/// two stations about it, made normal to the tangent.
fn frame_at(path: &Path<'_>, frames: &[(f64, Frame)], u: f64) -> Result<Frame, EvalError> {
    let point = path.point(u)?;
    let t = tangent(path, u)?;
    let i = frames.partition_point(|(at, _)| *at <= u).clamp(1, frames.len().saturating_sub(1));
    let (Some((ua, a)), Some((ub, b))) = (frames.get(i - 1), frames.get(i)) else {
        return Err(EvalError::NotFinite);
    };
    let alpha = if ub > ua { ((u - ua) / (ub - ua)).clamp(0.0, 1.0) } else { 0.0 };
    let (ra, rb) = (carry(a, point, t)?, carry(b, point, t)?);
    let mean = blend(1.0 - alpha, ra, alpha, rb);
    let r = unit(blend(1.0, mean, -dot(mean, t), t));
    let r = if length(r).is_finite() && r.iter().all(|c| c.is_finite()) { r } else { ra };
    Ok(Frame { point, tangent: t, u: r, v: vector::cross(t, r) })
}
