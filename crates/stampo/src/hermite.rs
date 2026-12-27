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
use stampo_param::NodeId;

use crate::Sheets;
use crate::error::EvalError;
use crate::point::{Decided, Decider, Pointwise, join_face};
use crate::reach::Walk;
use crate::scalar::{Dual, Scalar};
use crate::settings::Settings;
use crate::vector::{dot, length};
use crate::walked::Walked;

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

/// The field of the root `walked` from, kept for its Hermite data and for naming a mesh's
/// faces (ADR-0038), its bisection's steps the settings' or the default.
///
/// # Errors
///
/// Those of [`Pointwise::new`].
pub(crate) fn asked<'g>(walked: &Walked<'g>, sheets: &Sheets) -> Result<Asked<'g>, EvalError> {
    let steps = walked.settings.hermite_steps().unwrap_or(Settings::DEFAULT_HERMITE_STEPS);
    let (id, place) = walked.root();
    Ok(for_field(Pointwise::new(walked, (id, place), sheets, None)?, id, steps))
}

/// Where an edge crosses the surface: the bracket holding the crossing, its fractions; the
/// fraction its face and normal are taken at; and the term deciding there, with its value
/// and gradient.
struct Bracketed<'p, 'g> {
    bracket: (f64, f64),
    taken: f64,
    value: Dual,
    decider: Decider<'p, 'g>,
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
        let found = self.crossing(walk, &at, (axis, inside))?;
        let ((lo, hi), node) = (found.bracket, found.decider.node);
        let no_normal = EvalError::NoNormal { node, at: v, axis };
        let normal = self.oriented(walk, &found, &at, (axis, inside))?.ok_or(no_normal.clone())?;
        let (group, name) = group(&found.decider, at(found.taken))?.ok_or(no_normal)?;
        let fraction = <f32 as Scalar>::from_f64(0.5 * (lo + hi));
        Ok(Found { fraction, normal, group, name })
    }

    /// The normal of the crossing `found` along `at`, an edge along `axis` from an end
    /// `inside` or not (ADR-0020): the gradient of the term deciding it, less its component
    /// along the edge where that is rounding's. Where it points against the edge's change of
    /// sign, that of the term deciding at either end of the bracket, the outside one first:
    /// the field rises through the bracket, so a larger's term deciding at the outside end,
    /// no larger at the inside one, rises, as does a smaller's deciding at the inside end.
    /// Where neither points along it, the gradient with its component against the edge taken
    /// out; none where it then has no length, or had none.
    fn oriented(
        &self,
        walk: &mut Walk,
        found: &Bracketed<'_, 'g>,
        at: &dyn Fn(f64) -> [f64; 3],
        (axis, inside): (usize, bool),
    ) -> Result<Option<[f32; 3]>, EvalError> {
        let g = self.term(walk, &found.decider, found.value.gradient, at(found.taken))?;
        let mut flat = g;
        if let Some(c) = flat.get_mut(axis) {
            *c = 0.0;
        }
        if let Some(n) = pointing(g, axis, inside) {
            return Ok(Some(n));
        }
        let size = length(g);
        if size > 0.0 && g.get(axis).is_some_and(|c| c.abs() <= AXIS_SNAP * size) {
            return Ok(pointing(flat, axis, inside));
        }
        let (lo, hi) = found.bracket;
        for f in if inside { [hi, lo] } else { [lo, hi] } {
            let (value, decider) = self.field.decided(walk, at(f))?;
            let g = self.term(walk, &decider, value.gradient, at(f))?;
            if let Some(n) = pointing(g, axis, inside) {
                return Ok(Some(n));
            }
        }
        Ok(pointing(flat, axis, inside))
    }

    /// The gradient at `q` of the term `decider` decides by, `joined` as the joins have it: a
    /// shape's own; its face's normal where a distance's is no unit, at a corner, or none, or
    /// points into the face, within rounding of which its sign is rounding's; a blend's, an offset's or a shell's inner surface's by its operands' feet
    /// ([`Pointwise::exact`]). Turned where the joins turn the term, a difference's second.
    fn term(
        &self,
        walk: &mut Walk,
        decider: &Decider<'_, 'g>,
        joined: [f64; 3],
        q: [f64; 3],
    ) -> Result<[f64; 3], EvalError> {
        let unturned = self.field.step_dual(walk, decider.place, q)?.gradient;
        let own = match decider.by {
            Decided::Shape(field, _) if field.numeric() => return Ok(joined),
            Decided::Shape(field, placement) => {
                let Some((_, face)) = field.face(placement.invert(q))? else {
                    return Ok(joined);
                };
                let normal = placement.direction(face.normal);
                let unit = (length(joined) - 1.0).abs() <= NORMAL_TOLERANCE;
                if unit && dot(normal, unturned) >= 0.0 {
                    return Ok(joined);
                }
                normal
            }
            Decided::Fillet(_) | Decided::Inner | Decided::Offset(_) => {
                self.field.exact(walk, decider.place, q)?.gradient
            }
        };
        Ok(if dot(joined, unturned) < 0.0 { own.map(|c| -c) } else { own })
    }

    /// The crossing along `at`, an edge along `axis` from an end `inside` or not, its face
    /// and normal taken where [`Bracketed::taken`] says (ADR-0044 item 4): at the bracket's
    /// middle, but where the term deciding there is flat along the edge, φ zero there on a
    /// face of its own inside the solid, at the bracket's outside end, past which it rises.
    fn crossing(
        &self,
        walk: &mut Walk,
        at: &dyn Fn(f64) -> [f64; 3],
        (axis, inside): (usize, bool),
    ) -> Result<Bracketed<'_, 'g>, EvalError> {
        let (lo, hi) = self.bracket(walk, at, inside)?;
        let mut taken = 0.5 * (lo + hi);
        let (mut value, mut decider) = self.field.decided(walk, at(taken))?;
        if value.gradient.get(axis).is_some_and(|g| g.abs() < f64::MIN_POSITIVE) {
            taken = if inside { hi } else { lo };
            (value, decider) = self.field.decided(walk, at(taken))?;
        }
        Ok(Bracketed { bracket: (lo, hi), taken, value, decider })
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
        let Bracketed { taken, decider, .. } = self.crossing(walk, &at, (axis, inside))?;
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
        Decided::Inner => Some(((place, 0), group_name(decider, "shell", "inner"))),
        Decided::Offset(kind) => Some(((place, 0), group_name(decider, kind, "surface"))),
        Decided::Fillet(join) => {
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

/// The component of a normal along its edge, as a part of its length, taken for rounding on a
/// face the edge runs along: an `f32`'s rounding at 1, as the places of the crossings a mesh
/// is made from are, and as the normal is stored, which one within it turns by about its
/// rounding (ADR-0032).
const AXIS_SNAP: f64 = f32::EPSILON as f64;

/// `g` made a unit `f32` normal, if it has a length, a numerical field's not 1 (ADR-0028),
/// and points from the inside end of an edge along `axis` to the outside end: along the axis
/// where the lower end is inside, against it where outside.
fn pointing(g: [f64; 3], axis: usize, inside: bool) -> Option<[f32; 3]> {
    let length = length(g);
    (length.is_finite() && length > 0.0).then_some(())?;
    let along = g.get(axis).copied()?;
    if (inside && along < 0.0) || (!inside && along > 0.0) {
        return None;
    }
    Some(g.map(|c| <f32 as Scalar>::from_f64(c / length)))
}
