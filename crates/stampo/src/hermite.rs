//! Hermite data beside the SDF (ARCHITECTURE.md §5.4, ADR-0020), in brodo's format, its
//! `docs/formats.md` §4, version 3, its crossings held on the edges holding one.
//!
//! On the SDF's topology, point v at the corner of voxel v, v·h. A leaf point's sign is φ's
//! there, inside where φ < 0, from the pointwise evaluator, the SDF's own φ; a tile's is its
//! value's, the background's outside. On each edge a leaf point owns whose ends' signs differ,
//! the crossing is found by bisection until its bracket is below the spacing of an `f32` at
//! its fraction; the fraction, the normal and the group are taken at the bracket's middle.
//! The normal is the gradient of the term the joins chose; where it is not of unit length or
//! points against the edge's change of sign, as within rounding of a polygon's surface, it is
//! the deciding face's own normal (ADR-0020). The group is that face, named by its path.

use std::collections::BTreeMap;

use brodo::accessor::ValueAccessor;
use brodo::field::{Field, LEAF_VOXELS};
use brodo::grid::Grid;
use brodo::hermite::{Crossing as BrodoCrossing, Crossings, Hermite, NORMAL_TOLERANCE};
use brodo::parallel::{par_reduce, par_update};
use brodo::topology::{LeafNumber, Topology};
use brodo::tree::Coord;
use stampo_param::{Graph, NodeId};

use crate::Sheets;
use crate::error::EvalError;
use crate::foot;
use crate::grid::offset::Shifted;
use crate::grid::shell::Hollow;
use crate::point::{Decided, Decider, FilletGradient, Pointwise, join_face};
use crate::reach::Walk;
use crate::scalar::{Dual, Scalar};
use crate::settings::Settings;
use crate::vector::{length, sub};

/// Hermite data asked for: the root's field at any point, and the bisection's steps.
pub(crate) struct Asked<'g> {
    field: Pointwise<'g>,
    steps: u32,
    root: NodeId,
}

/// Hermite data for an already constructed pointwise field (used internally by `Shell`).
pub(crate) fn for_field<'g>(field: Pointwise<'g>, root: NodeId, steps: u32) -> Asked<'g> {
    Asked { field, steps, root }
}

/// The Hermite data the settings ask for, ready to make once the SDF is: none if they ask
/// for none.
///
/// # Errors
///
/// Those of [`Pointwise::new`].
pub(crate) fn asked<'g>(
    graph: &'g Graph,
    root: NodeId,
    settings: &Settings,
    sheets: Sheets,
) -> Result<Option<Asked<'g>>, EvalError> {
    let Some(steps) = settings.hermite_steps() else {
        return Ok(None);
    };
    Ok(Some(Asked { field: Pointwise::new(graph, root, settings, sheets)?, steps, root }))
}

/// How [`Asked::differenced`] computes fallback normals by central differences.
#[derive(Clone, Copy)]
enum Difference {
    /// No central-difference fallback.
    Off,
    /// Central differences on the operand's own field (outside blend fillets).
    Field,
    /// Central differences including QEF-redistanced blend operands (on blend fillets/offsets).
    BlendQef,
}

/// A crossing found on an edge: its fraction, its normal, and its group's key, the deciding
/// shape's place and its face's number, and name.
struct Found {
    fraction: f32,
    normal: [f32; 3],
    group: (usize, usize),
    name: String,
}

/// A crossing found, its group by the deciding shape's place and its face's number.
struct Crossing {
    fraction: f32,
    normal: [f32; 3],
    group: (usize, usize),
}

/// A leaf's crossings on each axis, each with its point's place in the leaf, places
/// ascending; and their groups' names, in the order of its points, then of the axes.
struct Leaf {
    axes: [Vec<(usize, Crossing)>; 3],
    names: Vec<((usize, usize), String)>,
}

impl<'g> Asked<'g> {
    /// The Hermite data on `sdf`'s topology.
    ///
    /// # Errors
    ///
    /// [`EvalError::NotConverged`] past the bisection's steps; [`EvalError::NoNormal`] where
    /// no normal points the way the edge's signs change; [`EvalError::HermiteRefused`] if
    /// brodo refuses the set; brodo's errors from reading the grid.
    pub(crate) fn make(&self, sdf: &Grid<f32>, settings: &Settings) -> Result<Hermite, EvalError> {
        let t = sdf.topology().clone();
        let signs = self.signs(sdf, &t, settings)?;
        // Each leaf's crossings found in parallel and joined in leaf order, so that they and
        // the first error, the lowest leaf's, are those of a walk of the leaves in turn.
        let each = |leaf, own: &[u8; LEAF_VOXELS]| {
            self.leaf(&t, &signs, settings, leaf, own).map(|found| vec![found])
        };
        let joined = |a: Result<Vec<_>, EvalError>, b: Result<Vec<_>, EvalError>| {
            let mut a = a?;
            a.extend(b?);
            Ok(a)
        };
        let leaves = par_reduce(&t, &signs, Ok(Vec::new()), each, joined)??;
        let mut names = BTreeMap::new();
        let leaves: Vec<_> = leaves
            .into_iter()
            .map(|Leaf { axes, names: found }| {
                for (group, name) in found {
                    names.entry(group).or_insert(name);
                }
                axes
            })
            .collect();
        // Groups numbered from 1 in the order of the shapes' steps, then of their faces.
        let ids: BTreeMap<(usize, usize), u32> = names.keys().copied().zip(1..).collect();
        // Each leaf's crossings given to brodo's builder on its axes, a leaf with none given
        // none.
        let mut builder = Crossings::builder(&t);
        for (leaf, axes) in t.leaf_numbers().zip(leaves) {
            let mut given: [Vec<(usize, BrodoCrossing)>; 3] = Default::default();
            for (axis, (found, list)) in axes.into_iter().zip(given.iter_mut()).enumerate() {
                for (index, c) in found {
                    // Every crossing's group is among the names found, so this never fails.
                    let missing = EvalError::NoNormal { node: self.root, at: [0; 3], axis };
                    let group = ids.get(&c.group).copied().ok_or(missing)?;
                    let crossing = BrodoCrossing::new(c.fraction, c.normal, group);
                    list.push((index, crossing));
                }
            }
            let [x, y, z] = &given;
            builder.leaf(leaf, [x, y, z])?;
        }
        let table = std::iter::once(String::new()).chain(names.into_values()).collect();
        Ok(Hermite::new(t, signs, builder.build()?, table)?)
    }

    /// The crossings on the edges the points of `leaf` own, whose signs are `own`; a
    /// neighbour's sign read from `signs`, another leaf's, a tile's or the background's.
    fn leaf(
        &self,
        t: &Topology,
        signs: &Field<u8>,
        settings: &Settings,
        leaf: LeafNumber,
        own: &[u8; LEAF_VOXELS],
    ) -> Result<Leaf, EvalError> {
        let mut at = ValueAccessor::new(t, signs)?;
        let mut out = Leaf { axes: Default::default(), names: Vec::new() };
        let mut walk = Walk::default();
        for ((index, v), sign) in t.leaf_voxels(leaf)?.enumerate().zip(own) {
            let inside = *sign == 1;
            for (axis, list) in out.axes.iter_mut().enumerate() {
                let w = self.next(v, axis)?;
                if (at.get(w) == 1) == inside {
                    continue;
                }
                let Found { fraction, normal, group, name } =
                    self.cross(&mut walk, settings, v, axis, inside)?;
                list.push((index, Crossing { fraction, normal, group }));
                out.names.push((group, name));
            }
        }
        Ok(out)
    }

    /// The signs: a leaf point's φ's at its corner, a tile's its value's, the background's
    /// outside, the leaves' found in parallel.
    fn signs(
        &self,
        sdf: &Grid<f32>,
        t: &Topology,
        settings: &Settings,
    ) -> Result<Field<u8>, EvalError> {
        let mut signs = Field::new(t, 0);
        for n in t.tile_numbers() {
            signs.set_tile(t, n, u8::from(sdf.field().tile(t, n)? < 0.0))?;
        }
        par_update(t, &mut signs, |n, out| -> Result<(), EvalError> {
            let mut walk = Walk::default();
            for (v, sign) in t.leaf_voxels(n)?.zip(out.iter_mut()) {
                *sign = u8::from(self.field.phi(&mut walk, settings.corner(v))? < 0.0);
            }
            Ok(())
        })?;
        Ok(signs)
    }

    /// The point after `v` along `axis`.
    fn next(&self, v: Coord, axis: usize) -> Result<Coord, EvalError> {
        let mut w = v;
        let c = w.get_mut(axis).ok_or(EvalError::OutOfRange { node: self.root })?;
        *c = c.checked_add(1).ok_or(EvalError::OutOfRange { node: self.root })?;
        Ok(w)
    }

    /// The crossing on the edge from `v` along `axis`, `v` inside or not: its fraction, its
    /// normal, its group's key and name, on the lists of `walk`.
    fn cross(
        &self,
        walk: &mut Walk,
        settings: &Settings,
        v: Coord,
        axis: usize,
        inside: bool,
    ) -> Result<Found, EvalError> {
        let (h, p) = (settings.voxel_size(), settings.corner(v));
        let at = along(p, axis, h);
        let (mid, taken, value, decider) = self.crossing(walk, &at, (axis, inside))?;
        let no_normal = EvalError::NoNormal { node: decider.node, at: v, axis };
        let fraction = <f32 as Scalar>::from_f64(mid);
        let q = at(taken);
        let Decided::Shape(field, placement) = decider.by else {
            let (own, name) = self.own_face(walk, &decider, value.gradient, q, (axis, inside))?;
            // A fillet of an operand redistanced by QEF (ADR-0035) takes central differences
            // of the whole field first, its gradient through the operand's mesh less sure;
            // its own gradient where they find none, at a crossing whose differences straddle
            // a face lying in the lattice's plane.
            let redistanced = matches!(decider.by, Decided::Fillet(FilletGradient::Redistanced, _));
            let mode = match decider.by {
                Decided::Fillet(..) | Decided::Offset(..) => Difference::BlendQef,
                Decided::Inner(..) | Decided::Shape(..) => Difference::Off,
            };
            let first = if redistanced { None } else { own };
            let normal = self.differenced(walk, first, mode, q, h, (axis, inside))?;
            let normal = normal.or(if redistanced { own } else { None }).ok_or(no_normal)?;
            return Ok(Found { fraction, normal, group: (decider.place, 0), name });
        };
        let local = placement.invert(q);
        let (kind, face) = field.face(local)?.ok_or(no_normal.clone())?;
        let normal = unit_along(value.gradient, axis, inside)
            .or_else(|| unit_along(placement.direction(face.normal), axis, inside));
        let mode = if field.numeric() { Difference::Field } else { Difference::Off };
        let normal = self.differenced(walk, normal, mode, q, h, (axis, inside))?;
        let name = field.face_name(face.ordinal).map(|f| group_name(&decider, kind, &f));
        let (normal, name) = normal.zip(name).ok_or(no_normal)?;
        Ok(Found { fraction, normal, group: (decider.place, face.ordinal), name })
    }

    /// The crossing along `at`, an edge along `axis` from an end `inside` or not: its
    /// fraction, the bracket's middle; the fraction its face and normal are taken at; and the
    /// term deciding there, with its value and gradient (ADR-0044 item 4). That is the
    /// middle, but where the term deciding there is flat along the edge, φ zero there on a
    /// face of its own inside the solid, the bracket's outside end, past which it rises.
    fn crossing(
        &self,
        walk: &mut Walk,
        at: &dyn Fn(f64) -> [f64; 3],
        (axis, inside): (usize, bool),
    ) -> Result<(f64, f64, Dual, Decider<'_, 'g>), EvalError> {
        let (lo, hi) = self.bracket(walk, at, inside)?;
        let mid = 0.5 * (lo + hi);
        let (value, decider) = self.field.decided(walk, at(mid))?;
        // A gradient found numerically, NaN here, is not flat: the middle's, its differences
        // taken there.
        if value.gradient.get(axis).is_some_and(|g| g.abs() < f64::MIN_POSITIVE) {
            let out = if inside { hi } else { lo };
            let (value, decider) = self.field.decided(walk, at(out))?;
            return Ok((mid, out, value, decider));
        }
        Ok((mid, mid, value, decider))
    }

    /// The bracket along `at`, from 0 to 1, holding the field's crossing of zero, the end at
    /// 0 `inside` or not: bisection until it is below an `f32`'s spacing there.
    fn bracket(
        &self,
        walk: &mut Walk,
        at: &dyn Fn(f64) -> [f64; 3],
        inside: bool,
    ) -> Result<(f64, f64), EvalError> {
        let narrow = |lo: f64, hi: f64| {
            let f = <f32 as Scalar>::from_f64(lo);
            hi - lo <= f64::from(f.next_up() - f)
        };
        let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
        for _ in 0..self.steps {
            if narrow(lo, hi) {
                break;
            }
            let mid = 0.5 * (lo + hi);
            if (self.field.phi(walk, at(mid))? < 0.0) == inside {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        if !narrow(lo, hi) {
            return Err(EvalError::NotConverged { steps: self.steps });
        }
        Ok((lo, hi))
    }

    /// The group of the crossing on the edge from `p` along `axis`, a voxel `h` long, from
    /// voxel `v`, `p` inside or not: its key and name, found and decided as a crossing's
    /// group is, with no normal (ADR-0038), on the lists of `walk`.
    pub(crate) fn face(
        &self,
        walk: &mut Walk,
        p: [f64; 3],
        (axis, h): (usize, f64),
        inside: bool,
        v: Coord,
    ) -> Result<Group, EvalError> {
        let at = along(p, axis, h);
        let (_, taken, _, decider) = self.crossing(walk, &at, (axis, inside))?;
        let q = at(taken);
        group(&decider, q)?.ok_or(EvalError::NoNormal { node: decider.node, at: v, axis })
    }
}

/// A crossing's group: its key, the deciding step's place and its face's number, and its
/// name.
pub(crate) type Group = ((usize, usize), String);

/// The group of a crossing at `q` that `decider` decides; none where a shape names no face
/// there.
pub(crate) fn group(decider: &Decider<'_, '_>, q: [f64; 3]) -> Result<Option<Group>, EvalError> {
    let place = decider.place;
    Ok(match decider.by {
        Decided::Shape(field, placement) => {
            field.face(placement.invert(q))?.and_then(|(kind, face)| {
                let name = field.face_name(face.ordinal)?;
                Some(((place, face.ordinal), group_name(decider, kind, &name)))
            })
        }
        Decided::Inner(..) => Some(((place, 0), group_name(decider, "shell", "inner"))),
        Decided::Offset(_, _, kind) => Some(((place, 0), group_name(decider, kind, "surface"))),
        Decided::Fillet(_, join) => {
            let (kind, face) = join_face(join);
            Some(((place, 0), group_name(decider, kind, face)))
        }
    })
}

/// The name of the group of the crossings `decider` decides on its face `face`, the shape
/// of `kind`, as [`crate::named::face_name`] makes it.
fn group_name(decider: &Decider<'_, '_>, kind: &str, face: &str) -> String {
    crate::named::face_name(decider.path, kind, decider.node, face)
}

/// The point at fraction `f` along `axis` from `p`, a step `h` long.
fn along(p: [f64; 3], axis: usize, h: f64) -> impl Fn(f64) -> [f64; 3] {
    move |f: f64| {
        let mut m = p;
        if let Some(c) = m.get_mut(axis) {
            *c += f * h;
        }
        m
    }
}

/// The root's field kept for naming a mesh's faces (ADR-0038), its bisection's steps the
/// settings' or the default.
///
/// # Errors
///
/// Those of [`Pointwise::new`].
pub(crate) fn kept<'g>(
    graph: &'g Graph,
    root: NodeId,
    settings: &Settings,
    sheets: Sheets,
) -> Result<Asked<'g>, EvalError> {
    let steps = settings.hermite_steps().unwrap_or(Settings::DEFAULT_HERMITE_STEPS);
    Ok(Asked { field: Pointwise::new(graph, root, settings, sheets)?, steps, root })
}

impl Asked<'_> {
    /// `normal`, or where it is none and the field is found `numeric`ally, the whole
    /// field's gradient at `p` by central differences, of 10⁻³ of the voxel `h`, then 10⁻²,
    /// pointing the right way along the edge `axis` whose lower end is `inside` or not: the
    /// whole field's, which a difference or a blend later in the tree turns (ADR-0020,
    /// amended 2026-11-13), each shell held in its region at `p`, so that an outer crossing
    /// differences its solid's φ, not the mesh's distance just inside it (ADR-0036).
    fn differenced(
        &self,
        walk: &mut Walk,
        mut normal: Option<[f32; 3]>,
        mode: Difference,
        p: [f64; 3],
        h: f64,
        (axis, inside): (usize, bool),
    ) -> Result<Option<[f32; 3]>, EvalError> {
        let enabled = !matches!(mode, Difference::Off);
        let use_blend_qef = matches!(mode, Difference::BlendQef);
        let regions = if enabled && normal.is_none() {
            self.field.regions(walk, p)?
        } else {
            BTreeMap::new()
        };
        for step in DIFFERENCE_STEPS.iter().filter(|_| enabled) {
            if normal.is_none() {
                let g = differences(
                    |q| self.field.phi_held(walk, &regions, use_blend_qef, q),
                    p,
                    step * h,
                )?;
                normal = pointing(g, axis, inside);
            }
        }
        Ok(normal)
    }

    /// The normal and group name of a crossing at `p` a blend's rolling ball or a shell's
    /// inner surface decides, a face of their own: the blend's gradient, which is no unit
    /// where the operands' gradients are not at right angles, made one (ADR-0035); the
    /// shell's direction into its cavity (ADR-0036). The normal is none where it points the
    /// wrong way along the edge `axis` whose lower end is `inside` or not.
    fn own_face(
        &self,
        walk: &mut Walk,
        decider: &Decider<'_, '_>,
        gradient: [f64; 3],
        p: [f64; 3],
        (axis, inside): (usize, bool),
    ) -> Result<(Option<[f32; 3]>, String), EvalError> {
        Ok(match decider.by {
            Decided::Inner(hollow, solid) => {
                let away = self.inner_normal(walk, hollow, solid, p, axis)?;
                let name = group_name(decider, "shell", "inner");
                let normal = away.and_then(|g| pointing(g, axis, inside)).or_else(|| {
                    let (dist, q) = hollow.nearest.nearest(p, hollow.reach);
                    q.filter(|_| dist > 0.0).and_then(|q| {
                        let mut g = sub(p, q);
                        snap_axis(&mut g, axis, dist);
                        pointing(g, axis, inside)
                    })
                });
                (normal, name)
            }
            Decided::Offset(shifted, _solid, kind) => {
                let outward = self.offset_normal(shifted, p, axis);
                let name = group_name(decider, kind, "surface");
                (outward.and_then(|g| pointing(g, axis, inside)), name)
            }
            Decided::Fillet(_, join) => {
                let (kind, face) = join_face(join);
                (pointing(gradient, axis, inside), group_name(decider, kind, face))
            }
            Decided::Shape(..) => {
                let name = group_name(decider, "blend", "fillet");
                (pointing(gradient, axis, inside), name)
            }
        })
    }

    /// A shell's inner surface's normal at `p`, pointing into its cavity: the direction to
    /// `p` from its foot on the solid's surface, the place `solid` among the steps, found
    /// from the mesh's nearest point by [`foot::foot`], its stop a part of the search's
    /// reach; the direction from the mesh's nearest point where it finds none, as at a
    /// concave edge, whose foot the moves do not settle on, or where the solid's gradient is
    /// none or zero (ADR-0036). None where `p` has no nearest point within the reach.
    fn inner_normal(
        &self,
        walk: &mut Walk,
        hollow: &Hollow,
        solid: usize,
        p: [f64; 3],
        axis: usize,
    ) -> Result<Option<[f64; 3]>, EvalError> {
        let (dist, Some(q)) = hollow.nearest.nearest(p, hollow.reach) else {
            return Ok(None);
        };
        // The solid's field and gradient; none where its gradient is none, a field found
        // numerically.
        let surface = |s: [f64; 3]| -> Result<Option<(f64, [f64; 3])>, EvalError> {
            let g = self.field.step_dual(walk, solid, s)?;
            Ok(g.gradient.iter().all(|c| c.is_finite()).then_some((g.value, g.gradient)))
        };
        let mut away = match foot::foot(surface, p, q, hollow.reach)? {
            Some(s) => {
                // At the settled foot, p − s is along −∇φ(s); taking −∇φ(s) avoids the
                // ~1e-16 tangential residual of p − s on a flat face parallel to an edge.
                let g = self.field.step_dual(walk, solid, s)?.gradient;
                if g.iter().all(|c| c.is_finite()) && length(g) > 0.0 {
                    g.map(|c| -c)
                } else {
                    sub(p, s)
                }
            }
            None => sub(p, q),
        };
        let scale = dist.max(length(away));
        snap_axis(&mut away, axis, scale);
        Ok(Some(away))
    }

    /// An offset surface's outward normal at `p`: the exact gradient of `d_QEF(S) − r`,
    /// `p − q` for outward offsets (`r > 0`) and `q − p` for inward offsets (`r < 0`), where
    /// `q` is the nearest point on the operand's QEF mesh. This gives exact radial normals on
    /// rounded convex/concave rims and exact face normals on flat/curved faces. A tangential
    /// rounding residual along `axis` below `AXIS_SNAP` of the length is zeroed so flat faces
    /// on lattice planes do not fail sign consistency.
    fn offset_normal(&self, shifted: &Shifted, p: [f64; 3], axis: usize) -> Option<[f64; 3]> {
        let (dist, Some(q)) = shifted.nearest.nearest(p, shifted.reach) else {
            return None;
        };
        if dist <= 0.0 || !dist.is_finite() {
            return None;
        }
        let mut g = if shifted.distance > 0.0 { sub(p, q) } else { sub(q, p) };
        snap_axis(&mut g, axis, dist);
        Some(g)
    }
}

/// Relative threshold below which a mesh-derived normal's component along an edge axis is
/// treated as zero (tangential rounding residual on faces an edge runs along): an `f32`'s
/// rounding at 1, as the places of the operand's crossings the mesh is made from are, and as
/// the normal is stored, which a snap within it turns by about its rounding (ADR-0032).
const AXIS_SNAP: f64 = f32::EPSILON as f64;

/// Zeroes `g[axis]` when its magnitude is within `AXIS_SNAP * scale`.
fn snap_axis(g: &mut [f64; 3], axis: usize, scale: f64) {
    if let Some(c) = g.get_mut(axis)
        && c.abs() <= AXIS_SNAP * scale
    {
        *c = 0.0;
    }
}

/// The steps of the central differences giving a numerical field's gradient, in voxels, the
/// second where the first's points the wrong way: measured on a plate and a scroll, the first
/// errs by at most 10⁻⁵ rad where the field is smooth (ADR-0020).
const DIFFERENCE_STEPS: [f64; 2] = [1e-3, 1e-2];

/// The gradient of `field` at `p` by central differences of step `step`.
fn differences(
    mut field: impl FnMut([f64; 3]) -> Result<f64, EvalError>,
    p: [f64; 3],
    step: f64,
) -> Result<[f64; 3], EvalError> {
    let mut g = [0.0; 3];
    for (axis, c) in g.iter_mut().enumerate() {
        let (mut ahead, mut behind) = (p, p);
        if let (Some(a), Some(b)) = (ahead.get_mut(axis), behind.get_mut(axis)) {
            *a += step;
            *b -= step;
        }
        *c = (field(ahead)? - field(behind)?) / (2.0 * step);
    }
    Ok(g)
}

/// `g` made a unit `f32` normal, if its length is within brodo's tolerance of 1 and it
/// points from the inside end of an edge along `axis` to the outside end: along the axis
/// where the lower end is inside, against it where outside.
fn unit_along(g: [f64; 3], axis: usize, inside: bool) -> Option<[f32; 3]> {
    let length = length(g);
    // A NaN length fails the comparison, so is refused too.
    ((length - 1.0).abs() <= NORMAL_TOLERANCE).then_some(())?;
    pointing(g, axis, inside)
}

/// `g` made a unit `f32` normal, if it has a length and points as [`unit_along`] asks: a
/// numerical field's gradient, which changes faster than the distance, so is longer than 1
/// (ADR-0028).
fn pointing(g: [f64; 3], axis: usize, inside: bool) -> Option<[f32; 3]> {
    let length = length(g);
    (length.is_finite() && length > 0.0).then_some(())?;
    let along = g.get(axis).copied()?;
    if (inside && along < 0.0) || (!inside && along > 0.0) {
        return None;
    }
    Some(g.map(|c| <f32 as Scalar>::from_f64(c / length)))
}
