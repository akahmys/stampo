//! Each shape's field in its own frame, shared by rasterizing and by the field at a point
//! (ADR-0020).

use std::collections::BTreeMap;
use std::sync::Arc;

use stampo_param::{Graph, Law, NodeId, Profile, Shape, Tangents, Thickening, Value};

use crate::error::EvalError;
use crate::region::{Edges, Normal, Region, Spans};
use crate::scalar::{Dual, Probe, Sens};
use crate::surface::Ruled;
use crate::vector::{dot, sub};
use crate::{Scalar, curve, law, scroll, sdf, sweep, tpms};

/// A shape's field in its own frame, unturned: the one both rasterizing and evaluating at a
/// point use (ADR-0020).
pub(crate) enum ShapeField<'g> {
    /// A cylinder.
    Cylinder(Round),
    /// A polygon extruded, told from the kinds below once for the shape, by type.
    Extruded(Box<Profiled<Edges<'g, false>>>),
    /// A polygon turned.
    Turned(Box<Profiled<Edges<'g, true>>>),
    /// A closed curve extruded or turned.
    Curved(Box<Profiled<Spans<'g>>>),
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
            let [a, b] = self.surface.ends_s(crate::sens::c(end))?;
            let (_, point) = crate::surface::foot_s(crate::sens::lift3(at), a, b);
            let d = crate::sens::length3(crate::sens::sub3(crate::sens::lift3(at), point)).v;
            if d <= near.distance {
                near.t = end;
                near.distance = d;
            }
        }
        let g = |t: Sens, x: [Sens; 3]| -> Result<Sens, EvalError> {
            let [a, b] = self.surface.ends_s(t)?;
            let (s, point) = crate::surface::foot_s(x, a, b);
            Ok(crate::sens::dot3(crate::sens::sub3(point, x), self.surface.along_s(s, t)?))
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
        let [a, b] = self.surface.ends_s(t)?;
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

/// The cylinder of `radius` on the z axis, z in `z`, `d_radius` and `d_z` their tangents by a
/// parameter.
pub(crate) struct Round {
    radius: f64,
    z: [f64; 2],
    d_radius: f64,
    d_z: [f64; 2],
}

impl Round {
    /// The signed distance at `p`.
    fn at<T: Scalar>(&self, p: [T; 3]) -> T {
        let ([lo, hi], [d_lo, d_hi]) = (self.z, self.d_z);
        sdf::cylinder(
            p,
            T::constant(self.radius, self.d_radius),
            T::constant(lo, d_lo),
            T::constant(hi, d_hi),
        )
    }

    /// The face that decides the distance at `p`, and its outward normal there, by hand
    /// (ADR-0020): the side or an end, whichever of the distances in the plane and along z is
    /// the larger, the side on a tie.
    fn face(&self, [x, y, z]: [f64; 3]) -> Face {
        let rho = x.hypot(y);
        if rho - self.radius >= sdf::axial(z, self.z[0], self.z[1]) {
            let normal = if rho > 0.0 { [x / rho, y / rho, 0.0] } else { [1.0, 0.0, 0.0] };
            Face { ordinal: 0, normal }
        } else {
            end_face(1, self.z, z)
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

/// A profile's region extruded along z, from `z`'s first to its second, or turned about z in
/// the (ρ, z) half-plane where `z` is none, which holds the solid's nearest point.
pub(crate) struct Profiled<R> {
    region: R,
    z: Option<[f64; 2]>,
    /// The tangents of `z`'s ends by a parameter.
    d_z: [f64; 2],
    /// Distances in the plane already found, where they are searched for: a column of voxels,
    /// or voxels at one (ρ, z) by the lattice's symmetries, share one.
    memo: Option<Memo>,
}

impl<R: Region> Profiled<R> {
    fn new(region: R, z: Option<[f64; 2]>, d_z: [f64; 2]) -> Box<Self> {
        let memo = region.searched().then(Memo::default);
        Box::new(Self { region, z, d_z, memo })
    }

    /// The point of the profile's plane `p` lies on: (x, y) for an extrusion, (ρ, z) for a
    /// revolution.
    fn plane<T: Scalar>(&self, [x, y, z]: [T; 3]) -> [T; 2] {
        if self.z.is_some() { [x, y] } else { [x.hypotenuse(y), z] }
    }

    /// The signed distance at `p`.
    fn at(&self, p: [f64; 3]) -> Result<f64, EvalError> {
        let q = self.plane(p);
        let d = match &self.memo {
            Some(memo) => memo.get(q, || self.region.distance(q))?,
            None => self.region.distance(q)?,
        };
        Ok(self.z.map_or(d, |[lo, hi]| sdf::extruded(d, p[2], lo, hi)))
    }

    /// The signed distance at `p`, whose value is `v`, in any scalar, by the region's.
    fn at_in<T: Scalar>(&self, p: [T; 3], v: [f64; 3], normal: Normal) -> Result<T, EvalError> {
        let d = self.region.distance_in(self.plane(p), self.plane(v), normal)?;
        let [d_lo, d_hi] = self.d_z;
        Ok(self.z.map_or(d, |[lo, hi]| {
            sdf::extruded(d, p[2], T::constant(lo, d_lo), T::constant(hi, d_hi))
        }))
    }

    /// The signed distance at `p`, its gradient and its slopes along `probe`.
    fn dual(&self, p: [f64; 3], probe: &Probe) -> Result<Dual, EvalError> {
        self.at_in(variables(p, probe), p, Normal::Found)
    }

    /// The signed distance at `p`, a point carrying its tangent, and its tangent.
    fn sens(&self, p: [Sens; 3]) -> Result<Sens, EvalError> {
        self.at_in(p, p.map(|e| e.v), Normal::Exact)
    }

    /// The face deciding at `p` and its outward normal there (ADR-0020): an extrusion's side
    /// or its end, whichever of the distances in the plane and along z is the larger, the side
    /// on a tie; a revolution's edge. None for a revolution with no side off the axis.
    fn face(&self, p: [f64; 3]) -> Result<Option<Face>, EvalError> {
        let q = self.plane(p);
        let Some(near) = self.region.nearest(q)? else { return Ok(None) };
        let [a, b] = near.normal;
        let normal = match self.z {
            Some([lo, hi]) if near.distance < sdf::axial(p[2], lo, hi) => {
                return Ok(Some(end_face(self.region.sides(), [lo, hi], p[2])));
            }
            Some(_) => [a, b, 0.0],
            None => {
                let [x, y, _] = p;
                let [cx, cy] = if q[0] > 0.0 { [x / q[0], y / q[0]] } else { [1.0, 0.0] };
                [a * cx, a * cy, b]
            }
        };
        Ok(Some(Face { ordinal: near.side, normal }))
    }

    /// The kind of node, as a group's name gives it.
    const fn kind(&self) -> &'static str {
        if self.z.is_some() { "extrusion" } else { "revolution" }
    }

    /// The name of face `k`: an extrusion's `side <k>`, then `bottom` and `top`; a
    /// revolution's `edge <k>`.
    fn face_name(&self, k: usize) -> Option<String> {
        let sides = self.region.sides();
        if self.z.is_some() { sided(sides, k, ["bottom", "top"]) } else { edge(sides, k) }
    }
}

/// `p`'s coordinates, each a variable along `probe`.
fn variables([x, y, z]: [f64; 3], probe: &Probe) -> [Dual; 3] {
    let v = |value, axis| Dual::variable(value, axis, probe);
    [v(x, 0), v(y, 1), v(z, 2)]
}

/// A face of a shape: its number among the shape's faces, named by
/// [`ShapeField::face_name`], and its outward unit normal at a point, in the shape's frame.
pub(crate) struct Face {
    /// Its number among its shape's faces, as [`ShapeField::face_name`] lists them.
    pub(crate) ordinal: usize,
    /// Its outward unit normal.
    pub(crate) normal: [f64; 3],
}

/// The face deciding the field of a profile carried along, `d` its distance to the profile and
/// `side` the profile's side nearest: that side where `d` is no less than `excess`, the excess
/// over the ends, else the nearer end, the start or not, numbered after the `sides` sides
/// (ADR-0020). Its normal is not had here: NaN.
pub(crate) fn side_or_end(
    (d, side): (f64, usize),
    (excess, start): (f64, bool),
    sides: usize,
) -> Face {
    let ordinal = if d >= excess { side } else { sides + usize::from(!start) };
    Face { ordinal, normal: [f64::NAN; 3] }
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
            Self::Cylinder(cylinder) => Ok(cylinder.at(p)),
            Self::Extruded(profiled) => profiled.at(p),
            Self::Turned(profiled) => profiled.at(p),
            Self::Curved(profiled) => profiled.at(p),
            Self::Thickened(thickened) => thickened.at(p),
            Self::Scrolled(scrolled) => scrolled.field(p),
            Self::Swept(swept) => swept.field(p, &curve::Search::DEFAULT),
            Self::Sheet(sheet) => Ok(sheet.at(p)),
        }
    }

    /// Whether the field is found numerically, changing faster than the distance, its
    /// gradient not had in closed form (ADR-0020).
    pub(crate) const fn numeric(&self) -> bool {
        match self {
            Self::Cylinder(_)
            | Self::Extruded(_)
            | Self::Turned(_)
            | Self::Curved(_)
            | Self::Sheet(_) => false,
            Self::Thickened(_) | Self::Scrolled(_) | Self::Swept(_) => true,
        }
    }

    /// How many times as fast as the distance the field changes at most.
    pub(crate) const fn lipschitz(&self) -> f64 {
        match self {
            Self::Cylinder(_)
            | Self::Extruded(_)
            | Self::Turned(_)
            | Self::Curved(_)
            | Self::Sheet(_) => 1.0,
            Self::Thickened(thickened) => thickened.lipschitz,
            Self::Scrolled(scrolled) => scrolled.lipschitz,
            Self::Swept(swept) => swept.lipschitz,
        }
    }

    /// The gradient at `p` of a field found numerically, the shape `node`'s, by its tangents
    /// along the axes, each a nearest point's by the implicit function (ADR-0055); NaN where
    /// that point's condition is flat, the field having no one gradient.
    pub(crate) fn gradient(&self, node: NodeId, p: [f64; 3]) -> Result<[f64; 3], EvalError> {
        let mut out = [f64::NAN; 3];
        for (axis, c) in out.iter_mut().enumerate() {
            let mut q = crate::sens::lift3(p);
            if let Some(e) = q.get_mut(axis) {
                e.d = 1.0;
            }
            match self.sens(node, q) {
                Ok(s) => *c = s.d,
                Err(EvalError::NotDifferentiable { .. }) => return Ok([f64::NAN; 3]),
                Err(other) => return Err(other),
            }
        }
        Ok(out)
    }

    /// The field at `p`, its gradient and its slopes along `probe`, in the shape's frame;
    /// NaN for a field found numerically, which breaks no tie by a slope and whose gradient
    /// is [`ShapeField::gradient`]'s.
    pub(crate) fn dual(&self, p: [f64; 3], probe: &Probe) -> Result<Dual, EvalError> {
        Ok(match self {
            Self::Cylinder(cylinder) => cylinder.at(variables(p, probe)),
            Self::Extruded(profiled) => profiled.dual(p, probe)?,
            Self::Turned(profiled) => profiled.dual(p, probe)?,
            Self::Curved(profiled) => profiled.dual(p, probe)?,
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
            Self::Cylinder(cylinder) => Ok(cylinder.at(p)),
            Self::Extruded(profiled) => profiled.sens(p),
            Self::Turned(profiled) => profiled.sens(p),
            Self::Curved(profiled) => profiled.sens(p),
            Self::Thickened(thickened) => thickened.sens(node, p),
            Self::Scrolled(scrolled) => scrolled.sens(p),
            Self::Swept(swept) => swept.sens(node, p, &curve::Search::DEFAULT),
            Self::Sheet(_) => Ok(Sens { v: self.at(p.map(|e| e.v))?, d: 0.0 }),
        }
    }

    /// The kind of shape and its face deciding at `p`, in the shape's frame; none for a
    /// revolution with no edge off the axis.
    pub(crate) fn face(&self, p: [f64; 3]) -> Result<Option<(&'static str, Face)>, EvalError> {
        let face = match self {
            Self::Cylinder(cylinder) => Some(cylinder.face(p)),
            Self::Extruded(profiled) => profiled.face(p)?,
            Self::Turned(profiled) => profiled.face(p)?,
            Self::Curved(profiled) => profiled.face(p)?,
            Self::Thickened(thickened) => Some(thickened.face(p)?),
            Self::Scrolled(scrolled) => Some(scrolled.face(p)?),
            Self::Swept(swept) => Some(swept.face(p, &curve::Search::DEFAULT)?),
            Self::Sheet(sheet) => Some(sheet.face(p)),
        };
        Ok(face.map(|face| (self.kind(), face)))
    }

    /// The kind of shape, as a face's name gives it.
    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Self::Cylinder(_) => "cylinder",
            Self::Extruded(profiled) => profiled.kind(),
            Self::Turned(profiled) => profiled.kind(),
            Self::Curved(profiled) => profiled.kind(),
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
            Self::Cylinder(_) => named(&["side", "bottom", "top"]),
            Self::Extruded(profiled) => profiled.face_name(k),
            Self::Turned(profiled) => profiled.face_name(k),
            Self::Curved(profiled) => profiled.face_name(k),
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
            ShapeField::Cylinder(Round {
                radius: r?,
                z: [z_min?, z_max?],
                d_radius: dr?,
                d_z: [dz0?, dz1?],
            })
        }
        Shape::Extrusion(e) => {
            let (z_min, z_max) = (graph.number(e.z_min())?, graph.number(e.z_max())?);
            let d_z = [tangent(e.z_min())?, tangent(e.z_max())?];
            let z = Some([z_min, z_max]);
            match e.profile() {
                Profile::Polygon(polygon) => {
                    ShapeField::Extruded(Profiled::new(Edges(polygon), z, d_z))
                }
                Profile::Curve(c) => {
                    ShapeField::Curved(Profiled::new(spans(graph, *c, false)?, z, d_z))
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
            Profile::Polygon(polygon) => {
                ShapeField::Turned(Profiled::new(Edges(polygon), None, [0.0; 2]))
            }
            Profile::Curve(c) => {
                ShapeField::Curved(Profiled::new(spans(graph, *c, true)?, None, [0.0; 2]))
            }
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

/// The region of the closed curve node `id`, turned about z if `turned`.
fn spans(graph: &Graph, id: NodeId, turned: bool) -> Result<Spans<'_>, EvalError> {
    let curve = curve::of(graph, id)?;
    Spans::new(curve, curve::orientation(curve)?, turned)
}

/// The thickening node `t`'s surface and law.
pub(crate) fn thickening<'g>(
    graph: &'g Graph,
    t: &Thickening,
) -> Result<(Ruled<'g>, &'g Law), EvalError> {
    Ok((Ruled::of(graph, t.surface())?, law::of(graph, t.law())?))
}
