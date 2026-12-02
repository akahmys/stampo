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

use stampino_param::{Curve, Graph, Kind, Law, Loft, Node, Profile, Sweep};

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

/// A profile and how its local distance is found: a sweep's one profile, or a loft's
/// sections, the profile at t blended from them.
enum Shape<'g> {
    Polygon(&'g [[f64; 2]]),
    Curve(&'g Curve, f64),
    Sections(Sections),
}

/// A loft's sections, ready to blend (ADR-0052): each one's fraction of the way, control
/// points and weights; the degree and knots they share, none where every section is a
/// polygon; and the way they turn.
struct Sections {
    at: Vec<f64>,
    points: Vec<Vec<[f64; 2]>>,
    weights: Vec<Vec<f64>>,
    curve: Option<(u32, Vec<f64>)>,
    turn: f64,
}

/// A loft's section at a fraction of the way (ADR-0052): a polygon where every section is
/// one, or a curve.
#[derive(Debug, Clone, PartialEq)]
pub enum Blended {
    /// The polygon's vertices.
    Polygon(Vec<[f64; 2]>),
    /// The curve, of the sections' degree and knots.
    Curve(Curve),
}

impl Sections {
    /// The sections of `loft`, a polygon read as a curve of degree 1 on uniform knots, its
    /// first vertex repeated last, where any section is a curve.
    fn new(graph: &Graph, loft: &Loft) -> Result<Self, EvalError> {
        let any_curve = loft.sections().iter().any(|s| matches!(s.profile(), Profile::Curve(_)));
        let (mut at, mut points, mut weights, mut turns) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut curve = None;
        for section in loft.sections() {
            at.push(graph.number(section.at())?);
            let (p, w, turn) = match section.profile() {
                Profile::Curve(c) => {
                    let Node::Curve(read) = graph.get(*c)? else {
                        return Err(EvalError::WrongKind { node: *c, expected: Kind::Curve });
                    };
                    curve.get_or_insert_with(|| (read.degree(), read.knots().to_vec()));
                    let turn = curve::orientation(*c, read)?;
                    (read.points().to_vec(), read.weights().to_vec(), turn)
                }
                Profile::Polygon(polygon) => {
                    let mut p = polygon.clone();
                    if any_curve {
                        p.extend(polygon.first().copied());
                    }
                    let w = vec![1.0; p.len()];
                    (p, w, turn_of(polygon))
                }
            };
            points.push(p);
            weights.push(w);
            turns.push(turn);
        }
        let turn = turns.first().copied().unwrap_or(1.0);
        if let Some(section) = turns.iter().position(|t| (*t > 0.0) != (turn > 0.0)) {
            return Err(EvalError::TurnsApart { section });
        }
        Ok(Self { at, points, weights, curve, turn })
    }

    /// The section at the fraction `t` of the way: its two neighbours' homogeneous control
    /// coordinates blended linearly, a section itself where `t` is its fraction.
    fn at(&self, t: f64) -> Blended {
        let i = self.at.partition_point(|a| *a <= t).clamp(1, self.at.len().saturating_sub(1));
        let (lo, hi) = (i - 1, i);
        let (a, b) =
            (self.at.get(lo).copied().unwrap_or(0.0), self.at.get(hi).copied().unwrap_or(1.0));
        let alpha = if b > a { ((t - a) / (b - a)).clamp(0.0, 1.0) } else { 0.0 };
        let pick = |k: usize| {
            (
                self.points.get(k).cloned().unwrap_or_default(),
                self.weights.get(k).cloned().unwrap_or_default(),
            )
        };
        let (points, weights) = if alpha <= 0.0 {
            pick(lo)
        } else if alpha >= 1.0 {
            pick(hi)
        } else {
            let (pa, wa) = pick(lo);
            let (pb, wb) = pick(hi);
            pa.iter()
                .zip(&wa)
                .zip(pb.iter().zip(&wb))
                .map(|((p, wp), (q, wq))| {
                    let (x, y) = ((1.0 - alpha) * wp, alpha * wq);
                    let w = x + y;
                    ([(x * p[0] + y * q[0]) / w, (x * p[1] + y * q[1]) / w], w)
                })
                .unzip()
        };
        match &self.curve {
            None => Blended::Polygon(points),
            Some((degree, knots)) => {
                Blended::Curve(Curve::new(*degree, knots.clone(), points, weights))
            }
        }
    }

    /// The signed distance of the section at `t` at its local point `q`.
    fn distance(&self, q: [f64; 2], t: f64, search: &Search) -> Result<f64, EvalError> {
        match self.at(t) {
            Blended::Polygon(polygon) => Ok(sdf::polygon(q, &polygon)),
            Blended::Curve(curve) => curve::signed_distance(&curve, q, self.turn, search),
        }
    }

    /// The signed distance of the section at `t` at `q`, and its edge or span nearest.
    fn nearest(&self, q: [f64; 2], t: f64, search: &Search) -> Result<(f64, usize), EvalError> {
        match self.at(t) {
            Blended::Polygon(polygon) => {
                let k = sdf::nearest_edge(q, &polygon, |_, _| true).map_or(0, |(k, _)| k);
                Ok((sdf::polygon(q, &polygon), k))
            }
            Blended::Curve(curve) => {
                let foot = curve::outward(&curve, q, self.turn, search)?;
                Ok((foot.distance, foot.span))
            }
        }
    }

    /// Their sides: a polygon's edges, or the curve's spans of positive length.
    fn sides(&self) -> usize {
        match &self.curve {
            None => self.points.first().map_or(0, Vec::len),
            Some((_, knots)) => knots.windows(2).filter(|pair| pair.first() < pair.last()).count(),
        }
    }

    /// The farthest any section's control point lies from the path: a section between two
    /// lies within their control points' blends, each a convex combination of the two.
    fn reach(&self) -> f64 {
        self.points.iter().flatten().map(|[a, b]| a.hypot(*b)).fold(0.0, f64::max)
    }
}

/// The way a polygon turns: +1 anticlockwise, −1 clockwise, by the sign of its area.
fn turn_of(polygon: &[[f64; 2]]) -> f64 {
    let area: f64 = polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|([x0, y0], [x1, y1])| x0 * y1 - x1 * y0)
        .sum();
    if area < 0.0 { -1.0 } else { 1.0 }
}

/// Where a point lies against a sweep: the fraction of the way and the scale at its path's
/// nearest point, the point in the profile's local plane, and the excess over the ends with
/// whether the start decides it.
struct Place {
    t: f64,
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

    /// The loft `l` of `graph`, its frames built: the sweep's, unscaled and untwisted, its
    /// profile at t blended from its sections (ADR-0052).
    ///
    /// # Errors
    ///
    /// [`EvalError::WrongKind`] for an operand of the wrong kind; those of evaluating its
    /// sections' curves and values and its path; [`EvalError::TurnsApart`] where a section
    /// turns the other way from the first; [`EvalError::NotFinite`] where the path's tangent
    /// or the frame is not.
    pub fn loft(graph: &'g Graph, l: &'g Loft) -> Result<Self, EvalError> {
        let path = Path::of(graph, l.path())?;
        let closed = path.is_closed();
        let frames = frames(&path, closed)?;
        Ok(Self {
            profile: Shape::Sections(Sections::new(graph, l)?),
            path,
            frames,
            scale: None,
            twist: None,
            closed,
            lipschitz: graph.number(l.lipschitz())?,
        })
    }

    /// A law's value at t, its domain taken as [0, 1]; `none` where there is no law.
    fn at(law: Option<&Law>, t: f64, none: f64) -> Result<f64, EvalError> {
        law.map_or(Ok(none), |law| law::at_fraction(law, t))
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

    /// The fractions of the way where it may bend, in order from 0 to 1: its ends, each
    /// knot inside its path's or its laws' domains, and a loft's sections' fractions.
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
        if let Shape::Sections(sections) = &self.profile {
            out.extend(sections.at.iter().filter(|a| 0.0 < **a && **a < 1.0));
        }
        out.sort_by(f64::total_cmp);
        out.dedup();
        out
    }

    /// A loft's section at the fraction `t` of the way, as its field blends it, and whether
    /// its sections run anticlockwise; none for a sweep.
    #[must_use]
    pub fn section(&self, t: f64) -> Option<(Blended, bool)> {
        match &self.profile {
            Shape::Sections(sections) => Some((sections.at(t), sections.turn > 0.0)),
            Shape::Polygon(_) | Shape::Curve(..) => None,
        }
    }

    /// The profile's signed distance at its local point `q`, at the fraction `t` of the way.
    fn profile_distance(&self, q: [f64; 2], t: f64, search: &Search) -> Result<f64, EvalError> {
        match &self.profile {
            Shape::Polygon(polygon) => Ok(sdf::polygon(q, polygon)),
            Shape::Curve(curve, turn) => curve::signed_distance(curve, q, *turn, search),
            Shape::Sections(sections) => sections.distance(q, t, search),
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
        let across = scale * self.profile_distance(q, self.fraction(u), search)?;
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
        Ok(Place { t: self.fraction(near.t), scale, local, excess, start })
    }

    /// The field at `p`.
    pub(crate) fn field(&self, p: [f64; 3], search: &Search) -> Result<f64, EvalError> {
        let place = self.place(p, search)?;
        let d = place.scale * self.profile_distance(place.local, place.t, search)?;
        Ok(sdf::extrude(d, place.excess))
    }

    /// The face deciding at `p`: the profile's edge or span as an extrusion's side, or the
    /// nearer end, `start` or `end`, where its excess is the larger, as an extrusion's ends
    /// are (ADR-0020). Its normal is not had here: NaN.
    pub(crate) fn face(&self, p: [f64; 3], search: &Search) -> Result<Face, EvalError> {
        let place = self.place(p, search)?;
        let (d, k) = match &self.profile {
            Shape::Polygon(polygon) => {
                let k = sdf::nearest_edge(place.local, polygon, |_, _| true).map_or(0, |(k, _)| k);
                (sdf::polygon(place.local, polygon), k)
            }
            Shape::Curve(curve, turn) => {
                let foot = curve::outward(curve, place.local, *turn, search)?;
                (foot.distance, foot.span)
            }
            Shape::Sections(sections) => sections.nearest(place.local, place.t, search)?,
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

    /// Its faces' kind (ADR-0020): `loft` for a loft's, `sweep` for a sweep's.
    pub(crate) const fn kind(&self) -> &'static str {
        match self.profile {
            Shape::Sections(_) => "loft",
            Shape::Polygon(_) | Shape::Curve(..) => "sweep",
        }
    }

    /// Its sides: its profile's edges or spans.
    pub(crate) fn sides(&self) -> usize {
        match &self.profile {
            Shape::Polygon(polygon) => polygon.len(),
            Shape::Curve(curve, _) => curve::spans(curve),
            Shape::Sections(sections) => sections.sides(),
        }
    }

    /// The farthest the solid reaches from its path: the largest scale times the profile's
    /// farthest point, its control points' for a curve, a law within its control values.
    pub(crate) fn reach(&self) -> f64 {
        let points: &[[f64; 2]] = match &self.profile {
            Shape::Polygon(polygon) => polygon,
            Shape::Curve(curve, _) => curve.points(),
            Shape::Sections(sections) => return sections.reach(),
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
    if vector::finite(t) { Ok(t) } else { Err(EvalError::NotFinite) }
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
    if vector::finite(r) { Ok(r) } else { Err(EvalError::NotFinite) }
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
    if vector::finite(r) { Ok(r) } else { Err(EvalError::NotFinite) }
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
    let r = if length(r).is_finite() && vector::finite(r) { r } else { ra };
    Ok(Frame { point, tangent: t, u: r, v: vector::cross(t, r) })
}
