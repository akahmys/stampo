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

use brodo::field::Field;
use brodo::grid::Grid;
use brodo::hermite::{Crossing as BrodoCrossing, Crossings, Hermite, NORMAL_TOLERANCE};
use brodo::topology::{LeafNumber, Topology};
use brodo::tree::Coord;
use stampino_param::{Graph, NodeId};

use crate::error::EvalError;
use crate::point::{Decided, Pointwise};
use crate::scalar::Scalar;
use crate::settings::Settings;
use crate::{ShapeField, Sheets};

/// Hermite data asked for: the root's field at any point, and the bisection's steps.
pub(crate) struct Asked<'g> {
    field: Pointwise<'g>,
    steps: u32,
    root: NodeId,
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
    leaf: LeafNumber,
    index: usize,
    axis: usize,
    fraction: f32,
    normal: [f32; 3],
    group: (usize, usize),
}

impl Asked<'_> {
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
        let (mut found, mut names) = (Vec::new(), BTreeMap::new());
        for leaf in t.leaf_numbers() {
            for (index, v) in t.leaf_voxels(leaf)?.enumerate() {
                let inside = signs.value_at(&t, v)? == 1;
                for axis in 0..3 {
                    let w = self.next(v, axis)?;
                    if (signs.value_at(&t, w)? == 1) == inside {
                        continue;
                    }
                    let Found { fraction, normal, group, name } =
                        self.cross(settings, v, axis, inside)?;
                    names.entry(group).or_insert(name);
                    found.push(Crossing { leaf, index, axis, fraction, normal, group });
                }
            }
        }
        // Groups numbered from 1 in the order of the shapes' steps, then of their faces.
        let ids: BTreeMap<(usize, usize), u32> = names.keys().copied().zip(1..).collect();
        // Found in leaf order, then place, then axis: each leaf's crossings given to brodo's
        // builder on its axes, places ascending, a leaf with none given none.
        let mut builder = Crossings::builder(&t);
        let mut found = found.into_iter().peekable();
        for leaf in t.leaf_numbers() {
            let mut axes: [Vec<(usize, BrodoCrossing)>; 3] = Default::default();
            while let Some(c) = found.next_if(|c| c.leaf == leaf) {
                let missing = EvalError::NoNormal { node: self.root, at: [0; 3], axis: c.axis };
                let group = ids.get(&c.group).copied().ok_or(missing.clone())?;
                let crossing = BrodoCrossing { fraction: c.fraction, normal: c.normal, group };
                axes.get_mut(c.axis).ok_or(missing)?.push((c.index, crossing));
            }
            let [x, y, z] = &axes;
            builder.leaf(leaf, [x, y, z])?;
        }
        let table = std::iter::once(String::new()).chain(names.into_values()).collect();
        Ok(Hermite::new(t, signs, builder.build()?, table)?)
    }

    /// The signs: a leaf point's φ's at its corner, a tile's its value's, the background's
    /// outside.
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
        for n in t.leaf_numbers() {
            let voxels: Vec<Coord> = t.leaf_voxels(n)?.collect();
            for (v, sign) in voxels.into_iter().zip(signs.leaf_mut(t, n)?.iter_mut()) {
                *sign = u8::from(self.field.phi(settings.corner(v))? < 0.0);
            }
        }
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
    /// normal, its group's key and name.
    fn cross(
        &self,
        settings: &Settings,
        v: Coord,
        axis: usize,
        inside: bool,
    ) -> Result<Found, EvalError> {
        let (h, p) = (settings.voxel_size(), settings.corner(v));
        let at = |f: f64| {
            let mut m = p;
            if let Some(c) = m.get_mut(axis) {
                *c += f * h;
            }
            m
        };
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
            if (self.field.phi(at(mid))? < 0.0) == inside {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        if !narrow(lo, hi) {
            return Err(EvalError::NotConverged { steps: self.steps });
        }
        let mid = 0.5 * (lo + hi);
        let (value, decider) = self.field.decided(at(mid))?;
        let no_normal = EvalError::NoNormal { node: decider.node, at: v, axis };
        let fraction = <f32 as Scalar>::from_f64(mid);
        let Decided::Shape(field, placement) = decider.by else {
            // A blend's rolling ball: its gradient, which is no unit where the operands'
            // gradients are not at right angles, made one, its own face (ADR-0035).
            let normal = pointing(value.gradient, axis, inside).ok_or(no_normal)?;
            let name = format!("{}blend{}:fillet", decider.path, decider.node);
            return Ok(Found { fraction, normal, group: (decider.place, 0), name });
        };
        let local = placement.invert(at(mid));
        let (kind, face) = field.face(local)?.ok_or(no_normal.clone())?;
        let mut normal = unit_along(value.gradient, axis, inside)
            .or_else(|| unit_along(placement.direction(face.normal), axis, inside));
        // A field found numerically has its gradient by central differences (ADR-0020).
        for step in DIFFERENCE_STEPS.iter().filter(|_| field.numeric()) {
            if normal.is_none() {
                let g = differences(field, local, step * h)?;
                normal = pointing(placement.direction(g), axis, inside);
            }
        }
        let normal = normal.ok_or(no_normal)?;
        let name = format!("{}{kind}{}:{}", decider.path, decider.node, face.name);
        Ok(Found { fraction, normal, group: (decider.place, face.ordinal), name })
    }
}

/// The steps of the central differences giving a numerical field's gradient, in voxels, the
/// second where the first's points the wrong way: measured on a plate and a scroll, the first
/// errs by at most 10⁻⁵ rad where the field is smooth (ADR-0020).
const DIFFERENCE_STEPS: [f64; 2] = [1e-3, 1e-2];

/// The gradient of `field` at `p` by central differences of step `step`.
fn differences(field: &ShapeField<'_>, p: [f64; 3], step: f64) -> Result<[f64; 3], EvalError> {
    let mut g = [0.0; 3];
    for (axis, c) in g.iter_mut().enumerate() {
        let (mut ahead, mut behind) = (p, p);
        if let (Some(a), Some(b)) = (ahead.get_mut(axis), behind.get_mut(axis)) {
            *a += step;
            *b -= step;
        }
        *c = (field.at(ahead)? - field.at(behind)?) / (2.0 * step);
    }
    Ok(g)
}

/// `g` made a unit `f32` normal, if its length is within brodo's tolerance of 1 and it
/// points from the inside end of an edge along `axis` to the outside end: along the axis
/// where the lower end is inside, against it where outside.
fn unit_along(g: [f64; 3], axis: usize, inside: bool) -> Option<[f32; 3]> {
    let length = g.iter().map(|c| c * c).sum::<f64>().sqrt();
    // A NaN length fails the comparison, so is refused too.
    ((length - 1.0).abs() <= NORMAL_TOLERANCE).then_some(())?;
    pointing(g, axis, inside)
}

/// `g` made a unit `f32` normal, if it has a length and points as [`unit_along`] asks: a
/// numerical field's gradient, which changes faster than the distance, so is longer than 1
/// (ADR-0028).
fn pointing(g: [f64; 3], axis: usize, inside: bool) -> Option<[f32; 3]> {
    let length = g.iter().map(|c| c * c).sum::<f64>().sqrt();
    (length.is_finite() && length > 0.0).then_some(())?;
    let along = g.get(axis).copied()?;
    if (inside && along < 0.0) || (!inside && along > 0.0) {
        return None;
    }
    Some(g.map(|c| <f32 as Scalar>::from_f64(c / length)))
}
