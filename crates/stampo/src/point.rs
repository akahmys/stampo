//! A graph's field at any point (ARCHITECTURE.md §5.4, ADR-0020): beside the grid joins, for
//! the points Hermite data needs and no grid holds.
//!
//! The instances the root reaches are walked in the order evaluation takes them, each shape's
//! field taken at the point turned back by its angle, a union's or a pattern's parts joined
//! by the smaller in their order, a difference by the larger of the first and the negation
//! of the second, as `csg` joins grids. Each shape's value clamped to the band and rounded
//! to `f32`, it is the SDF's value at a voxel's centre, bit for bit: clamping and rounding
//! keep order, so they commute with the smaller and the larger.
//!
//! A point is evaluated by walking down from the root and leaving out each step whose reach
//! does not hold it (`reach`): its value is then at least the widened band, which the grids
//! clamp to, and +∞ stands for it. Where the field lies within the band, its value and the
//! step deciding it are those of every step's, bit for bit; beyond, it lies beyond on the
//! same side.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use stampo_param::internal::{Joined, Meshed, Placed, Role, Shape};
use stampo_param::{Graph, GraphError, Node, NodeId, Section, Tangents, Value};

use crate::bounds::shape_bounds;
use crate::error::EvalError;
use crate::foot;
use crate::grid::csg::{self, Hard, Join};
use crate::grid::nearest::{Nearest, sided};
use crate::grid::offset::Shifted;
use crate::grid::shell::Hollow;
use crate::reach::{Held, Kind, Reaches, Walk};
use crate::scalar::{Dual, Probe, Scalar, Sens, probe, signed};
use crate::settings::Settings;
use crate::tpms::SheetField;
use crate::transform::Placement;
use crate::vector::{dot, length, sub, unit};
use crate::walked::{Parts, Walked};
use crate::{Instance, Kept, ShapeField, Sheets, shape_field_by};

/// One instance's part in the field, its parts by their places among the steps.
enum Step<'g> {
    /// A shape's field, placed, and its path from the root.
    Shape(ShapeField<'g>, Box<Placement>, String),
    /// The smaller of the parts, in their order.
    Union(Vec<usize>),
    /// The larger of the first and the negation of the second.
    Difference([usize; 2]),
    /// The larger of the two: an intersection's operands, in their order, or a TPMS's body
    /// and its sheet, as `csg::join`'s difference takes the sheet's negation out of the body.
    Larger([usize; 2]),
    /// The two joined by an operation and a blend's rolling ball or a chamfer's bevel, in
    /// world units, and the node's path from the root (ADR-0035, ADR-0054).
    Blend(Hard, Join, [usize; 2], String),
    /// A shell of the solid at its place: its wall from the solid's Hermite-QEF surface,
    /// and the shell's path from the root (ADR-0036, ADR-0045).
    Shell(usize, Arc<Hollow>, String),
    /// An offset of the solid at its place by `Shifted::distance` from its Hermite-QEF surface,
    /// its kind (`"offset"`, `"opening"`, or `"closing"`), and its path from the root
    /// (ADR-0032, ADR-0045).
    Offset(usize, Arc<Shifted>, &'static str, String),
}

/// The places among the steps of the instances `parts`, each made a step before.
fn placed(places: &BTreeMap<Instance, usize>, parts: &[Instance]) -> Result<Vec<usize>, EvalError> {
    let place = |p: &Instance| places.get(p).copied().ok_or(GraphError::UnknownNode(p.0));
    Ok(parts.iter().map(place).collect::<Result<_, _>>()?)
}

/// The two parts of a difference, an intersection or a blend, the node `id`.
fn two(id: NodeId, parts: &[usize]) -> Result<[usize; 2], EvalError> {
    let &[a, b] = parts else {
        return Err(GraphError::UnknownNode(id).into());
    };
    Ok([a, b])
}

/// The step of a blend or a chamfer, the node `id`, of its two parts, its lengths scaled by
/// its placement's `scale`, and its `path`.
fn blended<'g>(
    graph: &Graph,
    (id, joined): (NodeId, Joined<'_>),
    parts: &[usize],
    scale: f64,
    path: String,
) -> Result<Step<'g>, EvalError> {
    let pair = two(id, parts)?;
    let (operation, join) =
        crate::smooth(graph, joined, scale)?.ok_or(GraphError::UnknownNode(id))?;
    Ok(Step::Blend(operation, join, pair, path))
}

/// The kind and the face a join's own term is named by: a blend's fillet, a chamfer's bevel
/// (ADR-0035, ADR-0054).
pub(crate) const fn join_face(join: Join) -> (&'static str, &'static str) {
    match join {
        Join::Round(_) => ("blend", "fillet"),
        Join::Bevel(..) => ("chamfer", "bevel"),
    }
}

/// The meshes made of meshes through which a gradient is taken by feet: an opening's or a
/// closing's two offsets, or a shell's of an offset. Each more takes about 8 times as long, an
/// offset four deep on a torus 15 s where two take 0.3 s (2026-12-28), and a graph nests
/// offsets without a limit; past it, the direction from the mesh's nearest point is taken.
const LEVELS: usize = 2;

/// The field of a graph's root, ready to evaluate at any point.
pub(crate) struct Pointwise<'g> {
    /// The steps, each after those it joins, the root's last, each with its node.
    steps: Vec<(NodeId, Step<'g>)>,
    /// Each step's reach, and the trees of the unions' parts.
    reaches: Reaches,
    /// The root.
    root: NodeId,
    /// Each blend's or chamfer's step's lengths' tangents by the parameter, by its place;
    /// none without one (ADR-0055).
    join_tangents: BTreeMap<usize, [f64; 2]>,
    /// The band the grids were evaluated at, a blend's operands' (ADR-0035), in world units,
    /// which `sampled`, a test's, clamps to.
    #[cfg(test)]
    wide: f64,
}

/// The shape or the blend whose term decides the field at a point.
pub(crate) struct Decider<'p, 'g> {
    /// Its place among the steps, the order its groups are numbered in.
    pub(crate) place: usize,
    /// Its node.
    pub(crate) node: NodeId,
    /// What it is.
    pub(crate) by: Decided<'p, 'g>,
    /// Its path from the root: a composite as its template and node, a pattern's copy as
    /// its number and node, a transform as its node, each followed by `/` (ADR-0020).
    pub(crate) path: &'p str,
}

/// What decides the field at a point.
pub(crate) enum Decided<'p, 'g> {
    /// A shape's face: its field, and where it is placed.
    Shape(&'p ShapeField<'g>, &'p Placement),
    /// A blend's rolling ball, both its operands within the radius, or a chamfer's bevel,
    /// below both (ADR-0035, ADR-0054); its join.
    Fillet(Join),
    /// A shell's inner surface (ADR-0036).
    Inner,
    /// An offset, opening or closing surface, by its kind (`"offset"`, `"opening"`, or
    /// `"closing"`).
    Offset(&'static str),
}

impl<'g> Pointwise<'g> {
    /// The field of `root`, one of the instances `walked`, at its wider band.
    ///
    /// Each TPMS instance's sheet and each shell's surface, meshed, are taken from `sheets`,
    /// kept from evaluating the same walk, whose places they are by; a TPMS with no sheet,
    /// its body having no regions, is its body. With `by`, the tangents the walk's
    /// placements were made with, each number's tangent is kept beside it (ADR-0055).
    ///
    /// # Errors
    ///
    /// Those of [`crate::evaluate`] in finding the shapes' fields; [`EvalError::PathTooLong`]
    /// for a path past [`MAX_PATH`] bytes.
    pub(crate) fn new(
        walked: &Walked<'g>,
        root: Instance,
        sheets: &Sheets,
        by: Option<&Tangents>,
    ) -> Result<Self, EvalError> {
        let (graph, widened) = (walked.graph, &walked.wide);
        let order = walked.below(root);
        let mut paths = paths(graph, walked.parts(), root)?;
        let mut places: BTreeMap<Instance, usize> = BTreeMap::new();
        let mut join_tangents = BTreeMap::new();
        let mut steps = Vec::with_capacity(order.len());
        for (id, place) in order {
            let node = graph.get(id)?;
            let joined = placed(&places, walked.parts_of((id, place))?)?;
            let path = paths.remove(&(id, place)).unwrap_or_default();
            let placement = walked.placement((id, place))?;
            let kept = sheets.get(&(id, place));
            let carried = (by, placement);
            check_differentiable(graph, (id, node.role()), &joined, (&steps, kept), carried)?;
            let step = match node.role() {
                Role::Placed(_) => Step::Union(joined),
                Role::Meshed(meshed) => {
                    mesh_step(&mut steps, (id, meshed), joined, kept.cloned(), path)?
                }
                Role::Joined(Joined::Difference(_)) => Step::Difference(two(id, &joined)?),
                Role::Joined(Joined::Intersection(_)) => Step::Larger(two(id, &joined)?),
                Role::Joined(smooth @ (Joined::Blend(_) | Joined::Chamfer(_))) => {
                    let pair = redistanced(id, two(id, &joined)?, kept, &mut steps);
                    if let Some(by) = by {
                        let tangent = crate::smooth_tangent(graph, smooth, &placement, by)?;
                        join_tangents.insert(steps.len(), tangent);
                    }
                    blended(graph, (id, smooth), &pair, placement.scale(), path)?
                }
                Role::Shape(shape) => {
                    let field = shape_field_by(graph, shape, by)?;
                    Step::Shape(field, Box::new(placement), path)
                }
                Role::Other(_) => return Err(EvalError::NotASolid { node: id }),
            };
            places.insert((id, place), steps.len());
            steps.push((id, step));
        }
        let reaches = Reaches::new(&kinds(graph, &steps, widened)?);
        Ok(Self {
            steps,
            reaches,
            root: root.0,
            join_tangents,
            #[cfg(test)]
            wide: widened.band_width(),
        })
    }

    /// Appends an offset step on top of the current root step (used for the intermediate
    /// Hermite reconstruction of two-step `Opening` and `Closing`).
    pub(crate) fn with_offset(
        mut self,
        id: NodeId,
        shifted: Arc<Shifted>,
        kind: &'static str,
        path: String,
    ) -> Self {
        let solid = self.steps.len().saturating_sub(1);
        let distance = shifted.distance;
        self.steps.push((id, Step::Offset(solid, shifted, kind, path)));
        self.reaches.push_offset(solid, distance);
        self.root = id;
        self
    }

    /// The field at `p` as the grids hold it, the SDF's value where `p` is a voxel's centre:
    /// each shape's value clamped to the band they were evaluated at and rounded to `f32`, a
    /// blend's taken in `f64` from its operands' `f32` and clamped so too, the root's
    /// clamped to `band`.
    #[cfg(test)]
    pub(crate) fn sampled(
        &self,
        walk: &mut Walk,
        p: [f64; 3],
        band: f64,
    ) -> Result<f32, EvalError> {
        let wide = self.wide;
        let clamped = |field: &ShapeField<'g>, placement: Placement| {
            let d = value_at(field, placement, p)?;
            Ok(<f32 as Scalar>::from_f64(d.clamp(-wide, wide)))
        };
        let blend = |operation, a: f32, b: f32, join| {
            let joined = csg::blended(operation, f64::from(a), f64::from(b), join);
            let wide = <f32 as Scalar>::from_f64(wide);
            <f32 as Scalar>::from_f64(joined).clamp(-wide, wide)
        };
        let wall = |_, hollow: &Hollow, solid: f32| {
            let (w, inner) = hollow.wall(f64::from(solid), p);
            Ok((<f32 as Scalar>::from_f64(w.clamp(-wide, wide)), inner))
        };
        let shifted = |s: &Shifted, solid: f32| {
            let v = s.value(f64::from(solid), p);
            (<f32 as Scalar>::from_f64(v.clamp(-wide, wide)), s.distance != 0.0)
        };
        let band = <f32 as Scalar>::from_f64(band);
        let terms = Closures { shape: clamped, blend, wall, shifted };
        Ok(self.join(walk, p, &terms)?.0.clamp(-band, band))
    }

    /// The field at `p`, unclamped within the band.
    pub(crate) fn phi(&self, walk: &mut Walk, p: [f64; 3]) -> Result<f64, EvalError> {
        Ok(self.join(walk, p, &Plain(p))?.0)
    }

    /// The value and gradient of the step at `place` alone at `p`, a mesh's distance's
    /// gradient the direction from the mesh's nearest point.
    pub(crate) fn step_dual(
        &self,
        walk: &mut Walk,
        place: usize,
        p: [f64; 3],
    ) -> Result<Dual, EvalError> {
        Ok(self.reached(walk, p, place, &Duals(p, probe()))?.0)
    }

    /// The value and gradient at `p` of the step at `place`, as [`Pointwise::step_dual`] but
    /// where an offset, a shell's inner surface or a blend of such decides it: the distance to
    /// the operand's own nearest point, its foot, in place of its mesh's (ADR-0020), that
    /// foot found on the operand's own such values where it is made so too, through
    /// [`LEVELS`] of them.
    pub(crate) fn exact(
        &self,
        walk: &mut Walk,
        place: usize,
        p: [f64; 3],
    ) -> Result<Dual, EvalError> {
        self.by_feet(walk, place, LEVELS, p)
    }

    /// [`Pointwise::exact`] through `levels` meshes.
    // Bounded recursion: `LEVELS` meshes, and a blend's operands at each, which are no
    // blends, one being redistanced.
    fn by_feet(
        &self,
        walk: &mut Walk,
        place: usize,
        levels: usize,
        p: [f64; 3],
    ) -> Result<Dual, EvalError> {
        let missing = GraphError::UnknownNode(self.root);
        let (joined, by) = self.reached(walk, p, place, &Duals(p, probe()))?;
        // A blend's operand redistanced decides nothing itself, its solid's face named.
        let redistanced =
            matches!(self.steps.get(place), Some((_, Step::Offset(_, s, ..))) if s.for_blend);
        let by = if redistanced { place } else { by };
        let own = match self.steps.get(by).ok_or(missing)?.1 {
            Step::Blend(operation, join, [a, b], _) => {
                let mut at = |k| self.by_feet(walk, k, levels, p);
                let (a, b) = (at(a)?, at(b)?);
                csg::blended(operation, a, b, join)
            }
            _ if levels == 0 => return Ok(joined),
            Step::Offset(solid, ref s, ..) if s.distance != 0.0 || s.for_blend => {
                let d = self.footed(walk, (solid, levels), (&s.nearest, s.reach), p)?;
                d - Dual::from_f64(s.distance)
            }
            Step::Shell(solid, ref hollow, _) => {
                let d = self.footed(walk, (solid, levels), (&hollow.nearest, hollow.reach), p)?;
                -d - Dual::from_f64(hollow.thickness)
            }
            Step::Offset(..)
            | Step::Shape(..)
            | Step::Union(_)
            | Step::Difference(_)
            | Step::Larger(_) => return Ok(joined),
        };
        let turned = by != place && {
            let g = self.step_dual(walk, by, p)?.gradient;
            dot(joined.gradient, g) < 0.0
        };
        Ok(if turned { -own } else { own })
    }

    /// The signed distance at `p` to the surface of the step at `solid` and its gradient, the
    /// surface's own at its point nearest `p`, found from `nearest`, its mesh's nearest point
    /// within `reach`; to the mesh, and from it, where none is found, as at a concave edge;
    /// with no gradient past the reach.
    fn footed(
        &self,
        walk: &mut Walk,
        (solid, levels): (usize, usize),
        (nearest, reach): (&Nearest, f64),
        p: [f64; 3],
    ) -> Result<Dual, EvalError> {
        let side = self.step_dual(walk, solid, p)?.value;
        let (distance, start) = nearest.nearest(p, reach);
        let Some(q) = start else {
            return Ok(Dual::new(sided(side, distance), [f64::NAN; 3], &probe()));
        };
        let surface = |s: [f64; 3]| -> Result<Option<(f64, [f64; 3])>, EvalError> {
            let d = self.by_feet(walk, solid, levels.saturating_sub(1), s)?;
            Ok(d.gradient.iter().all(|c| c.is_finite()).then_some((d.value, d.gradient)))
        };
        let (distance, outward) = match foot::foot(surface, p, q, reach)? {
            Some((x, g)) => (length(sub(p, x)), unit(g)),
            None => (distance, unit(sub(p, q)).map(|c| if side < 0.0 { -c } else { c })),
        };
        Ok(Dual::new(sided(side, distance), outward, &probe()))
    }

    /// The field at `p` with its gradient, of the term the joins chose, and the shape whose
    /// term it is.
    pub(crate) fn decided(
        &self,
        walk: &mut Walk,
        p: [f64; 3],
    ) -> Result<(Dual, Decider<'_, 'g>), EvalError> {
        let (value, place) = self.join(walk, p, &Duals(p, probe()))?;
        let decider = match self.steps.get(place) {
            Some((node, Step::Shape(field, placement, path))) => {
                let by = Decided::Shape(field, placement);
                Decider { place, node: *node, by, path }
            }
            Some((node, Step::Blend(_, join, _, path))) => {
                Decider { place, node: *node, by: Decided::Fillet(*join), path }
            }
            Some((node, Step::Shell(.., path))) => {
                Decider { place, node: *node, by: Decided::Inner, path }
            }
            Some((node, Step::Offset(_, _, kind, path))) => {
                Decider { place, node: *node, by: Decided::Offset(kind), path }
            }
            _ => return Err(GraphError::UnknownNode(self.root).into()),
        };
        Ok((value, decider))
    }

    /// The root's value at `p`, each shape's by `terms.shape` and each blend's by
    /// `terms.blend`, joined step by step, and the place of the shape that decides it: a
    /// union's operand strictly smaller than those before it, a difference's second where
    /// its negation is strictly larger, an intersection's second where it is strictly
    /// larger, values tying compared as `T` compares them; a blend's as its hard Boolean's,
    /// but the blend itself where both its round union's operands lie within its radius.
    fn join<T: Held>(
        &self,
        walk: &mut Walk,
        p: [f64; 3],
        terms: &impl Terms<'g, T>,
    ) -> Result<(T, usize), EvalError> {
        let top = self.steps.len().checked_sub(1).ok_or(GraphError::UnknownNode(self.root))?;
        self.reached(walk, p, top, terms)
    }

    /// The value at `p` of the step at `top`, as [`Pointwise::join`] takes it, walking down
    /// from it and leaving out each step whose reach does not hold `p`, +∞, decided by its
    /// first part (`reach`).
    fn reached<T: Held>(
        &self,
        walk: &mut Walk,
        p: [f64; 3],
        top: usize,
        terms: &impl Terms<'g, T>,
    ) -> Result<(T, usize), EvalError> {
        walk.walk(self.steps.len(), top, |k, joined, nodes| self.visit(k, p, joined, nodes));
        let order = std::mem::take(&mut walk.order);
        let mut lists = (std::mem::take(&mut walk.contained), std::mem::take(&mut walk.nodes));
        let mut values = std::mem::take(T::held(walk));
        values.clear();
        let found = self.evaluate(&order, p, &mut lists, &mut values, terms);
        let far = (T::from_f64(f64::INFINITY), self.reaches.first(top));
        let value = values.last().filter(|e| e.0 == top).map_or(far, |e| e.1);
        (walk.order, walk.contained, walk.nodes) = (order, lists.0, lists.1);
        *T::held(walk) = values;
        found.map(|()| value)
    }

    /// Whether the step at `k` is kept at `p`, its reach holding it, and if so, the steps it
    /// joins there pushed onto `joined`: a union's by its tree, which walks on `nodes`.
    fn visit(
        &self,
        k: usize,
        p: [f64; 3],
        joined: &mut Vec<usize>,
        nodes: &mut Vec<usize>,
    ) -> bool {
        if !self.reaches.holds(k, p) {
            return false;
        }
        match self.steps.get(k).map(|s| &s.1) {
            Some(Step::Union(parts)) => match self.reaches.tree(k) {
                Some(tree) => tree.query(p, nodes, |i| joined.extend(tree.parts().get(i))),
                None => joined.extend_from_slice(parts),
            },
            Some(Step::Difference(two) | Step::Larger(two) | Step::Blend(_, _, two, _)) => {
                joined.extend(two);
            }
            Some(Step::Shell(solid, ..) | Step::Offset(solid, ..)) => joined.push(*solid),
            Some(Step::Shape(..)) | None => {}
        }
        true
    }

    /// The values at `p` of the steps in `order`, ascending, pushed onto `values`: those
    /// not among them +∞; a union with a tree of the parts it finds, in their order, on the
    /// lists `contained` and `nodes`.
    fn evaluate<T: Scalar>(
        &self,
        order: &[usize],
        p: [f64; 3],
        (contained, nodes): &mut (Vec<usize>, Vec<usize>),
        values: &mut Vec<(usize, (T, usize))>,
        terms: &impl Terms<'g, T>,
    ) -> Result<(), EvalError> {
        for &k in order {
            let (_, step) = self.steps.get(k).ok_or(GraphError::UnknownNode(self.root))?;
            let at = |i: usize| match values.binary_search_by_key(&i, |e| e.0) {
                Ok(j) => values.get(j).map_or((T::from_f64(f64::INFINITY), i), |e| e.1),
                Err(_) => (T::from_f64(f64::INFINITY), self.reaches.first(i)),
            };
            let value = match (step, self.reaches.tree(k)) {
                (Step::Union(_), Some(tree)) => {
                    contained.clear();
                    tree.query(p, nodes, |i| contained.push(i));
                    contained.sort_unstable();
                    let parts = contained.iter().filter_map(|i| tree.parts().get(*i).copied());
                    self.union(k, parts, at)
                }
                _ => self.step(k, step, at, terms)?,
            };
            values.push((k, value));
        }
        Ok(())
    }

    /// The value of `step`, the step at `k`, its parts' values and the steps deciding them
    /// given by `at`; a shell's its inner surface where `terms.wall` says so, its solid's
    /// otherwise.
    fn step<T: Scalar>(
        &self,
        k: usize,
        step: &Step<'g>,
        at: impl Fn(usize) -> (T, usize),
        terms: &impl Terms<'g, T>,
    ) -> Result<(T, usize), EvalError> {
        let node = self.steps.get(k).map_or(self.root, |(id, _)| *id);
        Ok(match step {
            Step::Shape(field, placement, _) => (terms.shape(node, field, **placement)?, k),
            Step::Union(parts) => self.union(k, parts.iter().copied(), at),
            Step::Difference([from, minus]) => {
                let ((a, by), (b, other)) = (at(*from), at(*minus));
                (a.larger(-b), if Hard::Difference.takes_other(a, b) { other } else { by })
            }
            Step::Larger([first, second]) => {
                let ((a, by), (b, other)) = (at(*first), at(*second));
                (a.larger(b), if Hard::Intersection.takes_other(a, b) { other } else { by })
            }
            Step::Blend(operation, join, [first, second], _) => {
                let ((a, by), (b, other)) = (at(*first), at(*second));
                let decides = if csg::rounded(*operation, a, b, *join) {
                    k
                } else if operation.takes_other(a, b) {
                    other
                } else {
                    by
                };
                let tangent = self.join_tangents.get(&k).copied().unwrap_or([0.0; 2]);
                (terms.blend_with(*operation, a, b, *join, tangent), decides)
            }
            Step::Shell(solid, hollow, _) => {
                let (s, by) = at(*solid);
                let (w, inner) = terms.wall(k, hollow, s)?;
                (w, if inner { k } else { by })
            }
            Step::Offset(solid, shifted, ..) => {
                let (s, by) = at(*solid);
                let (v, own) = terms.shifted(shifted, s);
                (v, if own { k } else { by })
            }
        })
    }

    /// The smaller of `parts`, the union at `k`'s, in their order, and the step deciding
    /// it: a part strictly smaller than those before it; +∞ where there are none.
    fn union<T: Scalar>(
        &self,
        k: usize,
        mut parts: impl Iterator<Item = usize>,
        at: impl Fn(usize) -> (T, usize),
    ) -> (T, usize) {
        let Some(first) = parts.next() else {
            return (T::from_f64(f64::INFINITY), self.reaches.first(k));
        };
        parts.fold(at(first), |(joined, by), i| {
            let (v, from) = at(i);
            let takes = Hard::Union.takes_other(joined, v);
            (joined.smaller(v), if takes { from } else { by })
        })
    }

    /// The first `steps` steps' values at `p`, every step taken, none left out: the
    /// reference the walk is checked against.
    #[cfg(test)]
    fn every<T: Scalar>(
        &self,
        terms: &impl Terms<'g, T>,
        steps: usize,
    ) -> Result<Vec<(T, usize)>, EvalError> {
        let mut values: Vec<(T, usize)> = Vec::with_capacity(steps);
        for (k, (_, step)) in self.steps.iter().enumerate().take(steps) {
            let at = |i: usize| values.get(i).copied().unwrap_or((T::from_f64(f64::INFINITY), i));
            let value = self.step(k, step, at, terms)?;
            values.push(value);
        }
        Ok(values)
    }

    /// The root's value at `p` and the step deciding it, every step taken, in `f64` and
    /// with its gradient.
    #[cfg(test)]
    fn everywhere(&self, p: [f64; 3]) -> Result<(Valued<f64>, Valued<Dual>), EvalError> {
        let n = self.steps.len();
        let missing = GraphError::UnknownNode(self.root);
        let plain = self.every(&Plain(p), n)?.last().copied().ok_or(missing.clone())?;
        let dual = self.every(&Duals(p, probe()), n)?.last().copied().ok_or(missing)?;
        Ok((plain, dual))
    }
}

/// A value and the step deciding it.
#[cfg(test)]
type Valued<T> = (T, usize);

/// How a walk takes a shape's value, a blend's and a shell's wall, in `T`.
trait Terms<'g, T> {
    /// A shape's value, by its node, field and placement.
    fn shape(
        &self,
        node: NodeId,
        field: &ShapeField<'g>,
        placement: Placement,
    ) -> Result<T, EvalError>;
    /// A blend's or a chamfer's, by its operation, operands and join.
    fn blend(&self, operation: Hard, a: T, b: T, join: Join) -> T;
    /// A blend's, its join's lengths' tangents by a parameter `tangent`; `blend`'s but for
    /// terms that carry a tangent.
    fn blend_with(&self, operation: Hard, a: T, b: T, join: Join, tangent: [f64; 2]) -> T {
        let _ = tangent;
        self.blend(operation, a, b, join)
    }
    /// A shell's wall and whether its inner surface decides it, by its place, its surface
    /// and its solid's value.
    fn wall(&self, k: usize, hollow: &Hollow, solid: T) -> Result<(T, bool), EvalError>;
    /// An offset's value and whether the offset surface decides it (false when distance == 0).
    fn shifted(&self, shifted: &Shifted, solid: T) -> (T, bool);
}

/// The terms of the field's value at a point, in `f64`.
struct Plain([f64; 3]);

impl<'g> Terms<'g, f64> for Plain {
    fn shape(
        &self,
        _: NodeId,
        field: &ShapeField<'g>,
        placement: Placement,
    ) -> Result<f64, EvalError> {
        value_at(field, placement, self.0)
    }
    fn blend(&self, operation: Hard, a: f64, b: f64, join: Join) -> f64 {
        csg::blended(operation, a, b, join)
    }
    fn wall(&self, _: usize, hollow: &Hollow, solid: f64) -> Result<(f64, bool), EvalError> {
        Ok(hollow.wall(solid, self.0))
    }
    fn shifted(&self, shifted: &Shifted, solid: f64) -> (f64, bool) {
        (shifted.value(solid, self.0), shifted.distance != 0.0)
    }
}

/// The terms of the field's value at a point with its gradient and its slopes along a
/// probe, in the world's frame.
struct Duals([f64; 3], Probe);

impl<'g> Terms<'g, Dual> for Duals {
    fn shape(
        &self,
        node: NodeId,
        field: &ShapeField<'g>,
        placement: Placement,
    ) -> Result<Dual, EvalError> {
        let d = dual_at(field, placement, self.0, &self.1)?;
        if !field.numeric() {
            return Ok(d);
        }
        let gradient = field.gradient(node, placement.invert(self.0))?;
        Ok(Dual { gradient: placement.direction(gradient), ..d })
    }
    fn blend(&self, operation: Hard, a: Dual, b: Dual, join: Join) -> Dual {
        csg::blended(operation, a, b, join)
    }
    fn wall(&self, _: usize, hollow: &Hollow, solid: Dual) -> Result<(Dual, bool), EvalError> {
        Ok(hollow.dual(solid, self.0, &self.1)?)
    }
    fn shifted(&self, shifted: &Shifted, solid: Dual) -> (Dual, bool) {
        shifted.dual(solid, self.0, &self.1)
    }
}

/// The terms of the field's value at a point and its derivative by a parameter (ADR-0055).
struct Sensitive([f64; 3]);

impl<'g> Terms<'g, Sens> for Sensitive {
    fn shape(
        &self,
        node: NodeId,
        field: &ShapeField<'g>,
        placement: Placement,
    ) -> Result<Sens, EvalError> {
        let local = placement.invert_sens(self.0);
        Ok(placement.scale_sens() * field.sens(node, local)?)
    }
    fn blend(&self, operation: Hard, a: Sens, b: Sens, join: Join) -> Sens {
        csg::blended_with(operation, a, b, join, [0.0; 2])
    }
    fn blend_with(&self, operation: Hard, a: Sens, b: Sens, join: Join, t: [f64; 2]) -> Sens {
        csg::blended_with(operation, a, b, join, t)
    }
    /// A wall the parameter neither reaches nor moves, the others refused as the field is
    /// made: its value, a tangent of zero.
    fn wall(&self, _: usize, hollow: &Hollow, solid: Sens) -> Result<(Sens, bool), EvalError> {
        let (v, inner) = hollow.wall(solid.v, self.0);
        Ok((Sens { v, d: 0.0 }, inner))
    }
    /// A surface the parameter neither reaches nor moves, as [`Sensitive::wall`].
    fn shifted(&self, shifted: &Shifted, solid: Sens) -> (Sens, bool) {
        let v = shifted.value(solid.v, self.0);
        (Sens { v, d: 0.0 }, shifted.distance != 0.0)
    }
}

impl Pointwise<'_> {
    /// The root's derivative at `p` by the parameter the field was made with, every step
    /// taken (ADR-0055); zero without one.
    ///
    /// # Errors
    ///
    /// Those of evaluating a shape.
    pub(crate) fn sensitivity(&self, p: [f64; 3]) -> Result<f64, EvalError> {
        let terms = Sensitive(p);
        let mut values: Vec<(Sens, usize)> = Vec::with_capacity(self.steps.len());
        for (k, (_, step)) in self.steps.iter().enumerate() {
            let at =
                |i: usize| values.get(i).copied().unwrap_or((Sens::from_f64(f64::INFINITY), i));
            let value = self.step(k, step, at, &terms)?;
            values.push(value);
        }
        values.last().map(|v| v.0.d).ok_or(GraphError::UnknownNode(self.root).into())
    }

    /// The root's value at `p` in `f64`, every step taken.
    ///
    /// # Errors
    ///
    /// Those of evaluating a shape.
    pub(crate) fn plain(&self, p: [f64; 3]) -> Result<f64, EvalError> {
        let terms = Plain(p);
        let mut values: Vec<(f64, usize)> = Vec::with_capacity(self.steps.len());
        for (k, (_, step)) in self.steps.iter().enumerate() {
            let at = |i: usize| values.get(i).copied().unwrap_or((f64::INFINITY, i));
            let value = self.step(k, step, at, &terms)?;
            values.push(value);
        }
        values.last().map(|v| v.0).ok_or(GraphError::UnknownNode(self.root).into())
    }
}

#[cfg(test)]
/// Terms by closures, a shape's, a blend's, a shell's wall and an offset's surface.
struct Closures<S, B, W, O> {
    /// A shape's value.
    shape: S,
    /// A blend's.
    blend: B,
    /// A shell's wall.
    wall: W,
    /// An offset's value.
    shifted: O,
}

#[cfg(test)]
impl<'g, T, S, B, W, O> Terms<'g, T> for Closures<S, B, W, O>
where
    S: Fn(&ShapeField<'g>, Placement) -> Result<T, EvalError>,
    B: Fn(Hard, T, T, Join) -> T,
    W: Fn(usize, &Hollow, T) -> Result<(T, bool), EvalError>,
    O: Fn(&Shifted, T) -> (T, bool),
{
    fn shape(
        &self,
        _: NodeId,
        field: &ShapeField<'g>,
        placement: Placement,
    ) -> Result<T, EvalError> {
        (self.shape)(field, placement)
    }
    fn blend(&self, operation: Hard, a: T, b: T, join: Join) -> T {
        (self.blend)(operation, a, b, join)
    }
    fn wall(&self, k: usize, hollow: &Hollow, solid: T) -> Result<(T, bool), EvalError> {
        (self.wall)(k, hollow, solid)
    }
    fn shifted(&self, shifted: &Shifted, solid: T) -> (T, bool) {
        (self.shifted)(shifted, solid)
    }
}

/// `field` placed by `placement` at `p`: s · φ(G⁻¹ p), G = s · Q · (·) + t; where that is
/// zero, `dual_at`'s, ±ε by its slope along the probe (ADR-0044 item 1). Every path taking
/// a shape's value takes it here.
pub(crate) fn value_at(
    field: &ShapeField<'_>,
    placement: Placement,
    p: [f64; 3],
) -> Result<f64, EvalError> {
    let value = placement.scale() * field.at(placement.invert(p))?;
    if value != 0.0 {
        return Ok(value);
    }
    Ok(dual_at(field, placement, p, &probe())?.value)
}

/// `field` placed by `placement` at `p`, with its gradient: ∇(s · φ ∘ G⁻¹) = Q ∇φ,
/// G = s · Q · (·) + t; and its slopes along `probe`, evaluated along the probe turned
/// back, Qᵀ d, the slope ∇φ · Qᵀ d being s · φ ∘ G⁻¹'s along d (ADR-0044 item 3).
fn dual_at(
    field: &ShapeField<'_>,
    placement: Placement,
    p: [f64; 3],
    probe: &Probe,
) -> Result<Dual, EvalError> {
    let local = field.dual(placement.invert(p), &probe.map(|d| placement.back(d)))?;
    let value = signed(placement.scale() * local.value, local.slopes);
    Ok(Dual { value, gradient: placement.direction(local.gradient), slopes: local.slopes })
}

/// Each step's kind, as its reach is found from its parts', a shape's with its box grown by
/// the band of `widened`, placed: none for a TPMS's sheet, its node's.
fn kinds<'s>(
    graph: &Graph,
    steps: &'s [(NodeId, Step<'_>)],
    widened: &Settings,
) -> Result<Vec<Kind<'s>>, EvalError> {
    let kind = |(id, step): &'s (NodeId, Step<'_>)| -> Result<Kind<'s>, EvalError> {
        Ok(match step {
            Step::Shape(_, placement, _) => {
                let b = shape_bounds(graph.get(*id)?, graph)?;
                Kind::Shape(b.map(|b| placement.bounds(&b, widened.band_width())))
            }
            Step::Union(parts) => Kind::Union(parts),
            Step::Difference(two) => Kind::Difference(*two),
            Step::Larger(two) => Kind::Larger(*two),
            Step::Blend(operation, _, two, _) => Kind::Blend(*operation, *two),
            Step::Shell(solid, ..) => Kind::Shell(*solid),
            Step::Offset(solid, shifted, ..) => Kind::Offset(*solid, shifted.distance),
        })
    };
    steps.iter().map(kind).collect()
}

/// A blend's or a chamfer's operands `pair`, the node `id`: each its evaluation `kept`
/// redistanced pushed onto `steps` as an offset of it, and taken in its place.
fn redistanced(
    id: NodeId,
    mut pair: [usize; 2],
    kept: Option<&Kept>,
    steps: &mut Vec<(NodeId, Step<'_>)>,
) -> [usize; 2] {
    if let Some(Kept::BlendOperands(ops)) = kept {
        for (slot, shifted) in pair.iter_mut().zip(ops) {
            if let Some(s) = shifted {
                steps.push((id, Step::Offset(*slot, Arc::clone(s), "blend", String::new())));
                *slot = steps.len() - 1;
            }
        }
    }
    pair
}

/// Refuses a step whose sensitivity is not carried through (ADR-0055): a part valued from a
/// mesh, a blend's or a chamfer's operand redistanced, or a shape whose path lies on a
/// meridional map, moving; `Ok(())` otherwise.
fn check_differentiable(
    graph: &Graph,
    (id, role): (NodeId, Role<'_>),
    parts: &[usize],
    (steps, kept): (&[(NodeId, Step<'_>)], Option<&Kept>),
    (by, placement): (Option<&Tangents>, Placement),
) -> Result<(), EvalError> {
    let Some(by) = by else { return Ok(()) };
    let moving = |node| by.reaches(node) || placement.moves();
    let step_moving = |part: &usize| steps.get(*part).is_some_and(|(node, _)| moving(*node));
    let kind = match role {
        Role::Meshed(meshed) => moving(id).then_some(meshed_kind(meshed)),
        Role::Shape(shape) => (has_map_path(graph, shape)
            && (placement.moves() || searched_reached(shape, by)))
        .then_some("path on a map"),
        Role::Joined(Joined::Blend(_) | Joined::Chamfer(_)) => {
            let Some(Kept::BlendOperands(ops)) = kept else { return Ok(()) };
            let operands = ops.iter().zip(parts).filter(|(shifted, _)| shifted.is_some());
            operands.map(|(_, part)| part).any(step_moving).then_some("redistanced blend operand")
        }
        Role::Joined(Joined::Difference(_) | Joined::Intersection(_))
        | Role::Placed(_)
        | Role::Other(_) => None,
    };
    kind.map_or(Ok(()), |kind| Err(EvalError::NotDifferentiable { node: id, kind }))
}

/// Whether `shape` takes a path on a meridional map (`OnMap`).
fn has_map_path(graph: &Graph, shape: Shape<'_>) -> bool {
    let is_map = |id: NodeId| matches!(graph.get(id), Ok(Node::OnMap(_)));
    match shape {
        Shape::Thickening(t) => matches!(
            graph.get(t.surface()),
            Ok(Node::Ruled(r)) if is_map(r.from()) || is_map(r.to())
        ),
        Shape::Sweep(s) => is_map(s.path()),
        Shape::Loft(l) => is_map(l.path()),
        Shape::Scroll(_) | Shape::Cylinder(_) | Shape::Extrusion(_) | Shape::Revolution(_) => false,
    }
}

/// Whether a tangent by `by` of a number a shape found numerically reaches its field
/// through is not zero: a scroll's angles and its centre's z, a loft's sections' fractions.
fn searched_reached(shape: Shape<'_>, by: &Tangents) -> bool {
    let reached = |v: Value| by.of(v) != 0.0;
    match shape {
        Shape::Scroll(s) => s.angles().into_iter().chain([s.centre_z()]).any(reached),
        Shape::Loft(l) => l.sections().iter().map(Section::at).any(reached),
        Shape::Thickening(_)
        | Shape::Sweep(_)
        | Shape::Cylinder(_)
        | Shape::Extrusion(_)
        | Shape::Revolution(_) => false,
    }
}

/// The kind of a part valued from a mesh, as a sensitivity refused through it names it.
const fn meshed_kind(meshed: Meshed<'_>) -> &'static str {
    match meshed {
        Meshed::Tpms(_) => "tpms",
        Meshed::Lattice(_) => "lattice",
        Meshed::Shell(_) => "shell",
        Meshed::Offset(_) => "offset",
        Meshed::Opening(_) => "opening",
        Meshed::Closing(_) => "closing",
    }
}

/// A TPMS's or a shell's step, the node `id`, of its parts, from what evaluation `kept` of
/// its mesh.
fn mesh_step<'g>(
    steps: &mut Vec<(NodeId, Step<'g>)>,
    (id, meshed): (NodeId, Meshed<'_>),
    parts: Vec<usize>,
    kept: Option<Kept>,
    path: String,
) -> Result<Step<'g>, EvalError> {
    match meshed {
        Meshed::Tpms(_) => {
            let sheet = match kept {
                Some(Kept::Sheet(field)) => Some((field, path)),
                _ => None,
            };
            Ok(cut(steps, id, parts, sheet))
        }
        Meshed::Lattice(_) => Err(EvalError::LatticePoint { node: id }),
        Meshed::Shell(_) => {
            let (Some(Kept::Hollow(hollow)), &[solid]) = (kept, &parts[..]) else {
                return Err(GraphError::UnknownNode(id).into());
            };
            Ok(Step::Shell(solid, hollow, path))
        }
        Meshed::Offset(_) => {
            let (Some(Kept::Offset(shifted)), &[solid]) = (kept, &parts[..]) else {
                return Err(GraphError::UnknownNode(id).into());
            };
            Ok(Step::Offset(solid, shifted, "offset", path))
        }
        Meshed::Opening(_) | Meshed::Closing(_) => {
            let kind = if matches!(meshed, Meshed::Opening(_)) { "opening" } else { "closing" };
            let (Some(Kept::TwoStep(first, second)), &[solid]) = (kept, &parts[..]) else {
                return Err(GraphError::UnknownNode(id).into());
            };
            steps.push((id, Step::Offset(solid, first, kind, path.clone())));
            Ok(Step::Offset(steps.len() - 1, second, kind, path))
        }
    }
}

/// A TPMS's step, its body at the one place in `parts`: the larger of the body and its
/// sheet, whose shape is pushed onto `steps` first with its path; its body alone where it
/// has no sheet, its body having no regions.
fn cut<'g>(
    steps: &mut Vec<(NodeId, Step<'g>)>,
    id: NodeId,
    parts: Vec<usize>,
    sheet: Option<(Arc<SheetField>, String)>,
) -> Step<'g> {
    match (sheet, &parts[..]) {
        (Some((field, path)), &[body]) => {
            let shape = ShapeField::Sheet(field);
            // The mesh was made turned: the sheet's field is in place.
            steps.push((id, Step::Shape(shape, Box::new(Placement::about_z(0.0)), path)));
            Step::Larger([body, steps.len() - 1])
        }
        _ => Step::Union(parts),
    }
}

/// Each instance's path from the root, by the instance.
type Paths = BTreeMap<Instance, String>;

/// The most bytes an instance's path from the root holds, which every name of its faces
/// carries (ADR-0043): the longest of the golden parts' face names is 57 bytes, and a path
/// grows by about 15 a transform, so that a chain of 100 000, multiplied by 2^16 faces,
/// would name a B-rep's faces in about 100 GB. At most 2^16 faces, a STEP's names then
/// hold at most 64 MiB of paths.
pub const MAX_PATH: usize = 1024;

/// Each shape instance's path from `root`, one of `parts`' instances, the first a
/// depth-first walk finds, operands in
/// their order (ADR-0020): a composite adds its template and node, a pattern's copy its
/// number and node, a transform its node.
///
/// The walk keeps one path, cut back to an instance's parent's and extended by its step as
/// the instance is reached, and keeps a copy of it for shapes, TPMSs, shells and blends
/// alone, the instances that name a crossing's group: a chain of nodes, as
/// deep as a graph read holds, then holds one path, not one per node (TESTING.md T10).
///
/// # Errors
///
/// [`EvalError::PathTooLong`] for a path past [`MAX_PATH`] bytes; the graph's.
pub(crate) fn paths(graph: &Graph, parts: &Parts, root: Instance) -> Result<Paths, EvalError> {
    let (mut paths, mut seen, mut path) = (BTreeMap::new(), BTreeSet::new(), String::new());
    let mut stack = vec![(root, 0, String::new())];
    while let Some(((id, place), parent, step)) = stack.pop() {
        path.truncate(parent);
        path.push_str(&step);
        if path.len() > MAX_PATH {
            return Err(EvalError::PathTooLong { node: id, most: MAX_PATH });
        }
        if !seen.insert((id, place)) {
            continue;
        }
        let node = graph.get(id)?;
        let below = parts.get(&(id, place)).ok_or(GraphError::UnknownNode(id))?;
        // A TPMS's sheet is a shape below its own node; a shell's inner surface and a
        // blend's rolling ball are named by their own.
        if below.is_empty()
            || matches!(
                node.role(),
                Role::Meshed(_) | Role::Joined(Joined::Blend(_) | Joined::Chamfer(_))
            )
        {
            paths.insert((id, place), path.clone());
        }
        for (k, part) in below.iter().enumerate().rev() {
            let step = match node.role() {
                Role::Placed(Placed::Composite(c)) => format!("{}{id}/", c.template()),
                Role::Placed(Placed::CircularPattern(_) | Placed::LinearPattern(_)) => {
                    format!("copy {k} of {id}/")
                }
                Role::Placed(Placed::Transform(_)) => format!("moved by {id}/"),
                Role::Placed(Placed::Union(_))
                | Role::Joined(_)
                | Role::Meshed(_)
                | Role::Shape(_)
                | Role::Other(_) => String::new(),
            };
            stack.push((*part, path.len(), step));
        }
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use stampo_param::{
        Blend, BlendOperation, Chamfer, CircularPattern, Composite, Curve, Curve3d, Cylinder,
        Difference, Extrusion, Graph, Intersection, Law, Loft, MeridionalMap, Node, NodeId, OnMap,
        Parameter, Profile, Revolution, Ruled, Scroll, Section, Shell, Sweep, Thickening, Tpms,
        TpmsKind, Transform, Union, Value,
    };

    use super::{Duals, Plain, Pointwise};
    use crate::reach::Walk;
    use crate::scalar::{EPSILON, probe};
    use crate::walked::Walked;
    use crate::{Settings, Sheets, Unit, sdf_grid};

    type BoxError = Box<dyn Error + Send + Sync>;

    /// The field of `root`, its meshes `sheets`.
    fn pointwise<'g>(
        graph: &'g Graph,
        root: NodeId,
        settings: &Settings,
        sheets: &Sheets,
    ) -> Result<Pointwise<'g>, crate::EvalError> {
        let walked = Walked::new(graph, root, settings, None)?;
        Pointwise::new(&walked, walked.root(), sheets, None)
    }

    /// The field at every leaf voxel's centre is the SDF's value there, bit for bit.
    fn matches_the_grid(graph: &Graph, root: NodeId, h: f64) -> Result<usize, BoxError> {
        let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
        let mut sheets = Sheets::new();
        let grid = sdf_grid(&Walked::new(graph, root, &settings, None)?, Some(&mut sheets))?;
        let field = pointwise(graph, root, &settings, &sheets)?;
        let (t, f) = (grid.topology(), grid.field());
        let (mut voxels, mut walk) = (0, Walk::default());
        for n in t.leaf_numbers() {
            for (v, want) in t.leaf_voxels(n)?.zip(f.leaf(t, n)?) {
                let got = field.sampled(&mut walk, settings.centre(v), settings.band_width())?;
                assert_eq!(got.to_bits(), want.to_bits(), "{v:?}: {got} instead of {want}");
                voxels += 1;
            }
        }
        Ok(voxels)
    }

    /// At the points of a lattice from `lo`, `step` apart and `n` along each axis, off the
    /// grid's, the walk's value and the step deciding it, in `f64` and with its gradient,
    /// are every step's, bit for bit, where every step's lies within the widened band; and
    /// lie beyond it on the same side elsewhere. The points within the band, those beyond
    /// and those where the walk left steps out, counted.
    fn walks_match_every_step(
        graph: &Graph,
        root: NodeId,
        (lo, step, n): ([f64; 3], f64, [u32; 3]),
    ) -> Result<[usize; 3], BoxError> {
        let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?;
        let mut sheets = Sheets::new();
        sdf_grid(&Walked::new(graph, root, &settings, None)?, Some(&mut sheets))?;
        let field = pointwise(graph, root, &settings, &sheets)?;
        let (wide, mut walk, mut counts) = (field.wide, Walk::default(), [0; 3]);
        let side = |v: f64| {
            if v >= wide {
                1
            } else if v <= -wide {
                -1
            } else {
                0
            }
        };
        let bits = |d: super::Dual| (d.value.to_bits(), d.gradient.map(f64::to_bits));
        let [nx, ny, nz] = n;
        for k in 0..nx * ny * nz {
            let i = [k % nx, k / nx % ny, k / (nx * ny)];
            let p = [0, 1, 2].map(|a| lo[a] + step * (f64::from(i[a]) + 0.0113));
            let ((value, place), (dual, dual_place)) = field.everywhere(p)?;
            let (got, by) = field.join(&mut walk, p, &Plain(p))?;
            let (got_dual, dual_by) =
                field.join(&mut walk, p, &Duals(p, crate::scalar::probe()))?;
            counts[2] += usize::from(walk.order.len() < field.steps.len());
            if value.abs() < wide {
                assert_eq!((got.to_bits(), by), (value.to_bits(), place), "{p:?}: {got}, {value}");
                assert_eq!((bits(got_dual), dual_by), (bits(dual), dual_place), "{p:?}");
                counts[0] += 1;
            } else {
                assert!(side(value) != 0, "{p:?}: {value}");
                assert_eq!((side(got), side(got_dual.value)), (side(value), side(value)), "{p:?}");
                counts[1] += 1;
            }
        }
        Ok(counts)
    }

    /// A graph of each step: a row of cubes in nested unions, one cube twice; a difference
    /// and an intersection; blends of each operation; a shell; a TPMS in a box; a pattern; a
    /// transform; a composite; those [`found_numerically`]; and the union of them all.
    /// Faces and radii off the lattice of 0.5.
    fn every_kind(graph: &mut Graph) -> Result<Vec<NodeId>, BoxError> {
        let mut cubes = Vec::new();
        for i in 0..10 {
            let x = 0.13 + 1.61 * f64::from(i);
            let square = vec![[x, 0.13], [x + 1.21, 0.13], [x + 1.21, 1.37], [x, 1.37]];
            cubes.push(graph.add(Node::Extrusion(Extrusion::new(square, 0.21, 1.43)))?);
        }
        let (left, right) = cubes.split_at(5);
        let left = graph.add(Node::Union(Union::new(left.to_vec())))?;
        let right = graph.add(Node::Union(Union::new(right.to_vec())))?;
        let again = *cubes.get(3).ok_or("no cube")?;
        let row = graph.add(Node::Union(Union::new(vec![left, right, again])))?;
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(2.13, 0.31, 4.23)))?;
        let block =
            graph.add(Node::Extrusion(Extrusion::new(square([2.07, 1.03], 2.43), 1.11, 3.29)))?;
        let mut roots = vec![row];
        roots.push(graph.add(Node::Difference(Difference::new(row, cylinder)))?);
        roots.push(graph.add(Node::Intersection(Intersection::new(cylinder, block)))?);
        for operation in
            [BlendOperation::Union, BlendOperation::Difference, BlendOperation::Intersection]
        {
            roots.push(graph.add(Node::Blend(Blend::new(operation, cylinder, block, 1.33)))?);
        }
        roots.push(graph.add(Node::Shell(Shell::new(cylinder, 0.91)))?);
        let cell = square([-3.03, -3.03], 2.97);
        let body = graph.add(Node::Extrusion(Extrusion::new(cell, -4.93, 0.07)))?;
        roots.push(graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, body, 4.07, 0.83)))?);
        let pin = square([4.03, 0.51], 0.97);
        let pin = graph.add(Node::Extrusion(Extrusion::new(pin, 0.03, 2.93)))?;
        let pattern = graph.add(Node::CircularPattern(CircularPattern::new(pin, 3)))?;
        roots.push(pattern);
        let t = Transform::new(block).turned([1.0, 2.0, 3.0], 0.7).moved([1.03, -2.07, 0.51]);
        roots.push(graph.add(Node::Transform(t.scaled(1.37)))?);
        let r = graph.add(Node::Parameter(Parameter::new("r", 1.0)))?;
        let hub = graph.add(Node::Union(Union::new(vec![pattern, cylinder])))?;
        roots.push(graph.add(Node::Composite(Composite::new("ring", vec![r, hub])))?);
        roots.extend(found_numerically(graph)?);
        let all = roots.clone();
        roots.push(graph.add(Node::Union(Union::new(all)))?);
        Ok(roots)
    }

    /// A thickening, a scroll, a sweep and a loft, found numerically, faces off the lattice
    /// of 0.5.
    fn found_numerically(graph: &mut Graph) -> Result<[NodeId; 4], BoxError> {
        let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [1.4, 1.0]])))?;
        let mut paths = Vec::new();
        for z in [-3.03, -0.07] {
            let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.53, z], [6.03, z]])))?;
            let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
            paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
        }
        let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
        let law = graph.add(Node::Law(Law::linear(0.41, 1.23)))?;
        let blade = graph.add(Node::Thickening(Thickening::new(surface, law, 1.31)))?;
        let circle = graph.add(Node::Curve(Curve::circle([1.03, 0.51], 1.97)))?;
        let [rho, scale] =
            [Law::linear(6.03, 7.07), Law::linear(1.0, 1.5)].map(|l| graph.add(Node::Law(l)));
        let scroll = graph.add(Node::Scroll(Scroll::new(
            Profile::Curve(circle),
            [rho?, scale?],
            -2.03,
            [Value::Number(0.0), Value::Number(4.0)],
            1.53,
        )))?;
        // A sweep along a bent path, scaled and twisted, its square off the lattice.
        let path = graph.add(Node::Curve3d(Curve3d::new(
            3,
            vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            vec![
                [-6.03, -5.07, -2.03],
                [-2.03, -5.07, 0.97],
                [1.97, -1.03, 0.97],
                [4.97, 2.03, -1.03],
            ],
            vec![1.0; 4],
        )))?;
        let [scale, twist] =
            [Law::linear(1.0, 0.61), Law::linear(0.0, 1.57)].map(|l| graph.add(Node::Law(l)));
        let square = vec![[-0.83, -0.71], [0.79, -0.71], [0.79, 0.87], [-0.83, 0.87]];
        let sweep = graph.add(Node::Sweep(
            Sweep::new(Profile::Polygon(square), path, 1.53).scaled(scale?).twisted(twist?),
        ))?;
        Ok([blade, scroll, sweep, bent_loft(graph)?])
    }

    /// A loft along a bent path through three squares, its middle one, a third of the way,
    /// the widest and turned, all off the lattice of 0.5.
    fn bent_loft(graph: &mut Graph) -> Result<NodeId, BoxError> {
        let bent = graph.add(Node::Curve3d(Curve3d::new(
            2,
            vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            vec![[5.03, -6.07, -3.03], [5.97, 1.03, -0.97], [-1.03, 5.03, 2.03]],
            vec![1.0, 0.83, 1.0],
        )))?;
        let squares = [
            (0.0, [[-0.61, -0.53], [0.67, -0.53], [0.67, 0.59], [-0.61, 0.59]]),
            (0.37, [[-0.29, -1.43], [1.41, -0.31], [0.33, 1.37], [-1.39, 0.27]]),
            (1.0, [[-0.43, -0.41], [0.47, -0.41], [0.47, 0.39], [-0.43, 0.39]]),
        ];
        let sections =
            squares.map(|(at, square)| Section::new(at, Profile::Polygon(square.to_vec())));
        Ok(graph.add(Node::Loft(Loft::new(bent, sections.to_vec(), 2.03)))?)
    }

    /// Each step's reach leaves it out only where its value lies beyond the band: the walk
    /// is every step's within it, on a graph of every kind of step (ADR-0020, Q28).
    #[test]
    fn reaches_leave_out_only_steps_beyond_the_band() -> Result<(), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        for root in every_kind(&mut graph)? {
            let lattice = ([-9.0, -9.0, -6.0], 0.61, [42, 30, 22]);
            let [within, beyond, left_out] = walks_match_every_step(&graph, root, lattice)?;
            assert!(within > 300 && beyond > 10_000, "node {root}: {within}, {beyond}");
            assert!(left_out > 5000, "node {root}: steps left out at {left_out} points");
        }
        Ok(())
    }

    /// Nested unions are opened into one list, each part once: a chain of 10 000 unions,
    /// each of the last and of a row's next cube and one cube taken by every union, gives
    /// its root's tree each cube once, and the walk is every step's.
    #[test]
    fn nested_unions_open_each_part_once() -> Result<(), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let cube = |graph: &mut Graph, x: f64| {
            let square = vec![[x, 0.13], [x + 1.21, 0.13], [x + 1.21, 1.37], [x, 1.37]];
            graph.add(Node::Extrusion(Extrusion::new(square, 0.21, 1.43)))
        };
        let every = cube(&mut graph, -2.03)?;
        let mut last = cube(&mut graph, 0.13)?;
        for i in 1..10_000 {
            let next = cube(&mut graph, 0.13 + 1.61 * f64::from(i))?;
            last = graph.add(Node::Union(Union::new(vec![last, next, every])))?;
        }
        let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?;
        let field = pointwise(&graph, last, &settings, &Sheets::new())?;
        let top = field.steps.len() - 1;
        let tree = field.reaches.tree(top).ok_or("the root has no tree")?;
        let mut parts = tree.parts().to_vec();
        assert_eq!(parts.len(), 10_001, "the root's parts");
        parts.sort_unstable();
        parts.dedup();
        assert_eq!(parts.len(), 10_001, "the root's parts, each once");
        let (mut walk, mut within) = (Walk::default(), 0);
        for k in 0..400 {
            let p = [-3.0 + 0.0413 * f64::from(k), 0.71, 0.83 + 0.0037 * f64::from(k % 7)];
            let ((value, place), _) = field.everywhere(p)?;
            let (got, by) = field.join(&mut walk, p, &Plain(p))?;
            if value.abs() < field.wide {
                assert_eq!((got.to_bits(), by), (value.to_bits(), place), "{p:?}");
                within += 1;
            }
        }
        assert!(within > 300, "{within} points within the band");
        Ok(())
    }

    fn square(c: [f64; 2], s: f64) -> Vec<[f64; 2]> {
        let [x, y] = c;
        vec![[x - s, y - s], [x + s, y - s], [x + s, y + s], [x - s, y + s]]
    }

    #[test]
    fn shapes_in_closed_form_match_the_grid() -> Result<(), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
        let triangle = vec![[0.0, 0.0], [4.0, 1.0], [1.0, 3.5]];
        let extrusion = graph.add(Node::Extrusion(Extrusion::new(triangle, -1.0, 2.0)))?;
        let ring = vec![[2.0, 0.0], [4.0, 0.0], [4.0, 2.0], [2.0, 2.0]];
        let revolution = graph.add(Node::Revolution(Revolution::new(ring)))?;
        for root in [cylinder, extrusion, revolution] {
            assert!(matches_the_grid(&graph, root, 0.5)? > 1000);
        }
        Ok(())
    }

    #[test]
    fn joins_match_the_grid() -> Result<(), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
        let block =
            graph.add(Node::Extrusion(Extrusion::new(square([2.0, 1.0], 2.5), 1.0, 7.0)))?;
        let union = graph.add(Node::Union(Union::new(vec![block, cylinder, block])))?;
        let difference = graph.add(Node::Difference(Difference::new(block, cylinder)))?;
        let common = graph.add(Node::Intersection(Intersection::new(block, cylinder)))?;
        let t = Transform::new(block).turned([1.0, 2.0, 3.0], 0.7).mirrored([0.0, 1.0, 1.0]);
        let moved = graph.add(Node::Transform(t.scaled(1.5)))?;
        let pin = graph.add(Node::Extrusion(Extrusion::new(square([4.0, 0.5], 1.0), 0.0, 3.0)))?;
        let pattern = graph.add(Node::CircularPattern(CircularPattern::new(pin, 3)))?;
        let hub = graph.add(Node::Union(Union::new(vec![pattern, cylinder])))?;
        let nested = graph.add(Node::CircularPattern(CircularPattern::new(hub, 2)))?;
        let r = graph.add(Node::Parameter(Parameter::new("r", 1.0)))?;
        let composite = graph.add(Node::Composite(Composite::new("ring", vec![r, nested])))?;
        for root in [union, difference, common, moved, pattern, composite] {
            assert!(matches_the_grid(&graph, root, 0.5)? > 1000);
        }
        Ok(())
    }

    /// A sheet's field, from the mesh kept from evaluation, is the grid's: alone, turned by
    /// a pattern's copies, and joined with another shape; and it decides voxels the cube
    /// alone would not.
    /// Blends of each operation, as wide as the band and twice as wide, so that the grids
    /// are evaluated at a wider band and narrowed; a blend of a blend; one scaled; one among
    /// a union's operands (ADR-0035).
    #[test]
    fn blends_match_the_grid() -> Result<(), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
        let block =
            graph.add(Node::Extrusion(Extrusion::new(square([2.0, 1.0], 2.5), 1.0, 4.0)))?;
        let mut roots = Vec::new();
        for operation in
            [BlendOperation::Union, BlendOperation::Difference, BlendOperation::Intersection]
        {
            for r in [1.5, 3.0] {
                let blend = Blend::new(operation, cylinder, block, r);
                roots.push(graph.add(Node::Blend(blend))?);
            }
        }
        let inner = roots[1];
        let nested = Blend::new(BlendOperation::Difference, inner, cylinder, 1.0);
        roots.push(graph.add(Node::Blend(nested))?);
        roots.push(graph.add(Node::Transform(Transform::new(inner).scaled(1.5)))?);
        let beside = graph.add(Node::Cylinder(Cylinder::new(1.0, -2.0, 0.5)))?;
        roots.push(graph.add(Node::Union(Union::new(vec![beside, inner])))?);
        for root in roots {
            assert!(matches_the_grid(&graph, root, 0.5)? > 1000, "node {root}");
        }
        Ok(())
    }

    /// Chamfers of each operation, their reach as wide as the band and twice as wide, so that
    /// the grids are evaluated at a wider band and narrowed; one with its distances apart; a
    /// chamfer of a blend and a blend of a chamfer; one scaled; one among a union's operands
    /// (ADR-0054).
    #[test]
    fn chamfers_match_the_grid() -> Result<(), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
        let block =
            graph.add(Node::Extrusion(Extrusion::new(square([2.0, 1.0], 2.5), 1.0, 4.0)))?;
        let mut roots = Vec::new();
        for operation in
            [BlendOperation::Union, BlendOperation::Difference, BlendOperation::Intersection]
        {
            for c in [0.9, 1.8] {
                roots.push(graph.add(Node::Chamfer(Chamfer::new(operation, cylinder, block, c)))?);
            }
        }
        let apart = Chamfer::asymmetric(BlendOperation::Union, [cylinder, block], [0.6, 1.5]);
        roots.push(graph.add(Node::Chamfer(apart))?);
        let inner = roots[1];
        let blend =
            graph.add(Node::Blend(Blend::new(BlendOperation::Union, cylinder, block, 1.0)))?;
        let of_blend = Chamfer::new(BlendOperation::Difference, blend, cylinder, 0.5);
        roots.push(graph.add(Node::Chamfer(of_blend))?);
        let of_chamfer = Blend::new(BlendOperation::Difference, inner, cylinder, 1.0);
        roots.push(graph.add(Node::Blend(of_chamfer))?);
        roots.push(graph.add(Node::Transform(Transform::new(inner).scaled(1.5)))?);
        let beside = graph.add(Node::Cylinder(Cylinder::new(1.0, -2.0, 0.5)))?;
        roots.push(graph.add(Node::Union(Union::new(vec![beside, inner])))?);
        for root in roots {
            assert!(matches_the_grid(&graph, root, 0.5)? > 1000, "node {root}");
        }
        Ok(())
    }

    /// Shells of a cylinder and of a union with a seam, one scaled and one blended, so that
    /// their walls come from their meshes, and a blend's band widens them (ADR-0036).
    #[test]
    fn shells_match_the_grid() -> Result<(), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
        let block =
            graph.add(Node::Extrusion(Extrusion::new(square([2.0, 1.0], 2.5), 1.0, 4.0)))?;
        let union = graph.add(Node::Union(Union::new(vec![cylinder, block])))?;
        let mut roots = Vec::new();
        for solid in [cylinder, union] {
            roots.push(graph.add(Node::Shell(Shell::new(solid, 1.0)))?);
        }
        // A wall thicker than twice the band, whose values the band clamps.
        let thick = graph.add(Node::Shell(Shell::new(cylinder, 4.0)))?;
        roots.push(graph.add(Node::Transform(Transform::new(roots[0]).scaled(1.5)))?);
        let blend = Blend::new(BlendOperation::Union, roots[1], cylinder, 2.0);
        roots.push(graph.add(Node::Blend(blend))?);
        roots.push(thick);
        for root in roots {
            assert!(matches_the_grid(&graph, root, 0.5)? > 1000, "node {root}");
        }
        Ok(())
    }

    #[test]
    fn sheets_match_the_grid() -> Result<(), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let cube =
            graph.add(Node::Extrusion(Extrusion::new(square([5.0, 5.0], 5.0), 0.0, 10.0)))?;
        let mut roots = Vec::new();
        for kind in [TpmsKind::Gyroid, TpmsKind::SchwarzP, TpmsKind::Diamond] {
            roots.push(graph.add(Node::Tpms(Tpms::new(kind, cube, 10.0, 1.0)))?);
        }
        let gyroid = *roots.first().ok_or("no sheet")?;
        let pattern = graph.add(Node::CircularPattern(CircularPattern::new(gyroid, 3)))?;
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(2.0, -2.0, 12.0)))?;
        let union = graph.add(Node::Union(Union::new(vec![gyroid, cylinder])))?;
        for root in roots.iter().copied().chain([pattern, union]) {
            assert!(matches_the_grid(&graph, root, 0.5)? > 1000);
        }
        let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?;
        let mut sheets = Sheets::new();
        let grid = sdf_grid(&Walked::new(&graph, gyroid, &settings, None)?, Some(&mut sheets))?;
        let (sheet, body) = (
            pointwise(&graph, gyroid, &settings, &sheets)?,
            pointwise(&graph, cube, &settings, &Sheets::new())?,
        );
        let (t, mut decided, mut walk) = (grid.topology(), 0, Walk::default());
        for n in t.leaf_numbers() {
            for v in t.leaf_voxels(n)? {
                let p = settings.centre(v);
                decided += usize::from(sheet.phi(&mut walk, p)? > body.phi(&mut walk, p)?);
            }
        }
        assert!(decided > 1000, "the sheet decides {decided} voxels");
        Ok(())
    }

    #[test]
    fn fields_found_numerically_match_the_grid() -> Result<(), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let circle = graph.add(Node::Curve(Curve::circle([1.0, 0.5], 2.0)))?;
        let extruded =
            graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(circle), 0.0, 2.0)))?;
        let section = graph.add(Node::Curve(Curve::circle([4.0, 1.0], 1.0)))?;
        let torus = graph.add(Node::Revolution(Revolution::of(Profile::Curve(section))))?;
        let [rho, scale] =
            [Law::linear(6.0, 7.0), Law::linear(1.0, 1.5)].map(|l| graph.add(Node::Law(l)));
        let scroll = graph.add(Node::Scroll(Scroll::new(
            Profile::Curve(circle),
            [rho?, scale?],
            0.0,
            [Value::Number(0.0), Value::Number(4.0)],
            1.5,
        )))?;
        let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [1.4, 1.0]])))?;
        let mut paths = Vec::new();
        for z in [0.0, 3.0] {
            let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
            let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
            paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
        }
        let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
        let law = graph.add(Node::Law(Law::linear(0.4, 1.2)))?;
        let blade = graph.add(Node::Thickening(Thickening::new(surface, law, 1.3)))?;
        let arc = graph.add(Node::Curve3d(Curve3d::new(
            2,
            vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            vec![[6.0, 0.0, 1.0], [6.0, 6.0, 1.0], [0.0, 6.0, 1.0]],
            vec![1.0, core::f64::consts::FRAC_1_SQRT_2, 1.0],
        )))?;
        let sweep = graph.add(Node::Sweep(Sweep::new(Profile::Curve(circle), arc, 1.0)))?;
        // A loft along the same arc from that circle to a wider one about another centre.
        let wider = graph.add(Node::Curve(Curve::circle([0.5, 0.0], 2.5)))?;
        let sections = vec![
            Section::new(0.0, Profile::Curve(circle)),
            Section::new(1.0, Profile::Curve(wider)),
        ];
        let loft = graph.add(Node::Loft(Loft::new(arc, sections, 1.5)))?;
        for root in [extruded, torus, scroll, blade, sweep, loft] {
            assert!(matches_the_grid(&graph, root, 1.0)? > 1000);
        }
        Ok(())
    }

    /// How far a gradient may be from central differences of step 10⁻⁶: their error, of
    /// the second order in the step, and their rounding, about 10⁻¹⁶/10⁻⁶.
    const DIFFERENCES: f64 = 1e-6;

    /// At points of a lattice through the shapes, off its planes, the gradient's value is
    /// the field's, bit for bit, and its gradient the field's central differences, wherever
    /// the one-sided differences agree: away from the edges, corners and the medial axis,
    /// where the field has no gradient.
    fn gradients_match_differences(field: &Pointwise<'_>) -> Result<usize, BoxError> {
        let e = 1e-6;
        let (mut compared, mut walk) = (0, Walk::default());
        for k in 0..(40 * 40 * 20) {
            let p = [k % 40, k / 40 % 40, k / 1600].map(|i| -5.0 + 0.27 * f64::from(i) + 0.013);
            let got = field.decided(&mut walk, p)?.0;
            assert_eq!(got.value.to_bits(), field.phi(&mut walk, p)?.to_bits(), "{p:?}");
            let mut smooth = true;
            let mut central = [0.0; 3];
            for (axis, c) in central.iter_mut().enumerate() {
                let mut moved = |by: f64| {
                    let mut q = p;
                    if let Some(x) = q.get_mut(axis) {
                        *x += by;
                    }
                    field.phi(&mut walk, q)
                };
                let (ahead, here, behind) = (moved(e)?, moved(0.0)?, moved(-e)?);
                smooth &= ((ahead - here) - (here - behind)).abs() < 0.1 * e;
                *c = (ahead - behind) / (2.0 * e);
            }
            if smooth {
                for (g, c) in got.gradient.iter().zip(central) {
                    assert!(
                        (g - c).abs() < DIFFERENCES,
                        "{p:?}: {:?} against {central:?}",
                        got.gradient
                    );
                }
                compared += 1;
            }
        }
        Ok(compared)
    }

    /// At a band of 12 voxels: the walk leaves out a shape whose value lies beyond the band,
    /// where the field's differences are not its gradient's: at 12 voxels each root has all
    /// 32 000 of the lattice's points compared, at 3 voxels one 8092 (Q28's copy,
    /// 2026-11-25).
    #[test]
    fn gradients_in_closed_form_are_the_field_s() -> Result<(), BoxError> {
        let settings = Settings::new(0.5, 12)?;
        let mut graph = Graph::new(Unit::Millimetre);
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 4.0)))?;
        let block =
            graph.add(Node::Extrusion(Extrusion::new(square([2.0, 1.0], 2.5), 1.0, 3.0)))?;
        let ring = vec![[1.0, -1.0], [4.0, 0.0], [3.0, 2.0], [1.5, 1.0]];
        let revolution = graph.add(Node::Revolution(Revolution::new(ring)))?;
        let union = graph.add(Node::Union(Union::new(vec![block, cylinder])))?;
        let difference = graph.add(Node::Difference(Difference::new(cylinder, block)))?;
        let common = graph.add(Node::Intersection(Intersection::new(cylinder, block)))?;
        let pattern = graph.add(Node::CircularPattern(CircularPattern::new(block, 3)))?;
        let t = Transform::new(block).turned([1.0, 2.0, 3.0], 0.7).moved([1.0, -2.0, 0.5]);
        let moved = graph.add(Node::Transform(t.scaled(1.5)))?;
        for root in [cylinder, block, revolution, union, difference, common, pattern, moved] {
            let compared =
                gradients_match_differences(&pointwise(&graph, root, &settings, &Sheets::new())?)?;
            assert!(compared > 20_000, "{compared} points compared");
        }
        Ok(())
    }

    /// The field's gradient at `p`, as the field has it along the probe: its central
    /// differences of step 10⁻⁹ at `p` moved 10⁻⁶ along the probe's first direction, where
    /// one term decides on both sides; none where the one-sided differences there disagree.
    fn along_the_probe(
        field: &Pointwise<'_>,
        walk: &mut Walk,
        p: [f64; 3],
    ) -> Result<Option<[f64; 3]>, BoxError> {
        let (d, e) = (crate::scalar::probe()[0], 1e-9);
        let q = [0, 1, 2].map(|a| p[a] + 1e-6 * d[a]);
        let mut central = [0.0; 3];
        for (axis, c) in central.iter_mut().enumerate() {
            let mut moved = |by: f64| {
                let mut r = q;
                if let Some(x) = r.get_mut(axis) {
                    *x += by;
                }
                field.phi(walk, r)
            };
            let (ahead, here, behind) = (moved(e)?, moved(0.0)?, moved(-e)?);
            if ((ahead - here) - (here - behind)).abs() > 0.1 * e {
                return Ok(None);
            }
            *c = (ahead - behind) / (2.0 * e);
        }
        Ok(Some(central))
    }

    /// Where terms tie or a distance is zero, on a box's faces, edges and corners, a
    /// cylinder's rim, two boxes' shared face and a pattern's turned copy, the gradient is
    /// the one-sided derivative along the probe (ADR-0044 items 2 and 3): the field's
    /// differences there, and its value the field's, bit for bit. Each point is asserted on
    /// the tie: its value exactly zero, or, on the turned copy, its point turned back
    /// exactly the copy's.
    #[test]
    fn ties_take_the_derivative_along_the_probe() -> Result<(), BoxError> {
        let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?;
        let mut graph = Graph::new(Unit::Millimetre);
        let block =
            graph.add(Node::Extrusion(Extrusion::new(square([2.0, 1.0], 2.5), 1.0, 3.0)))?;
        let next = graph.add(Node::Extrusion(Extrusion::new(square([7.0, 1.0], 2.5), 1.0, 3.0)))?;
        let pair = graph.add(Node::Union(Union::new(vec![block, next])))?;
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 4.0)))?;
        let pattern = graph.add(Node::CircularPattern(CircularPattern::new(block, 3)))?;
        let circle = graph.add(Node::Curve(Curve::circle([1.0, 0.5], 2.0)))?;
        let disc = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(circle), 0.0, 2.0)))?;
        // The block's faces, edges and corners, each on x = 4.5, y = 3.5 or z = 3.
        let on_block = [
            [4.5, 1.0, 2.0],
            [4.5, 3.5, 2.0],
            [4.5, 1.0, 3.0],
            [2.0, 3.5, 3.0],
            [4.5, 3.5, 3.0],
            [3.0, 2.0, 3.0],
        ];
        let rim = [[3.0, 0.0, 4.0], [0.0, -3.0, 0.0], [-3.0, 0.0, 2.0]];
        let shared = [[4.5, 1.0, 2.0], [4.5, -1.5, 2.0], [4.5, 1.0, 3.0]];
        let mut compared = 0;
        for (root, points, turned) in [
            (block, &on_block[..], false),
            (pair, &shared[..], false),
            (cylinder, &rim[..], false),
            (pattern, &on_block[..], true),
            (disc, &[[1.0, 0.5, 2.0], [1.0, -0.5, 0.0]][..], false),
        ] {
            let field = pointwise(&graph, root, &settings, &Sheets::new())?;
            compared += on_the_tie(&field, points, turned)?;
        }
        assert_eq!(compared, 20);
        Ok(())
    }

    /// At each of `points`, the field's gradient as `along_the_probe` has it, and its
    /// value the field's, bit for bit: each point asserted on its tie, the field ±ε there,
    /// a shape's value exactly zero, or, `turned`, the point turned by the field's third step's placement and
    /// asserted to turn back to it exactly. The points compared, counted.
    fn on_the_tie(
        field: &Pointwise<'_>,
        points: &[[f64; 3]],
        turned: bool,
    ) -> Result<usize, BoxError> {
        let mut walk = Walk::default();
        for &local in points {
            let p = if turned {
                let Some((_, super::Step::Shape(_, placement, _))) = field.steps.get(2) else {
                    return Err("no third copy".into());
                };
                let p = placement.direction(local);
                let back = placement.invert(p).map(f64::to_bits);
                assert_eq!(back, local.map(f64::to_bits), "{local:?} turned is not on the tie");
                p
            } else {
                let zero = field.phi(&mut walk, local)?.abs().to_bits();
                assert_eq!(zero, f64::from(EPSILON).to_bits(), "{local:?} is not on the tie");
                local
            };
            let got = field.decided(&mut walk, p)?.0;
            assert_eq!(got.value.to_bits(), field.phi(&mut walk, p)?.to_bits(), "{p:?}");
            let want = along_the_probe(field, &mut walk, p)?.ok_or("not smooth")?;
            let close = got.gradient.iter().zip(want).all(|(g, w)| (g - w).abs() < DIFFERENCES);
            assert!(close, "{p:?}: {:?} against {want:?}", got.gradient);
        }
        Ok(points.len())
    }

    /// Where a shape's value is exactly zero, at a grid's voxels of 1 whose centres lie on a
    /// block's side faces, every path takes it as ±ε by its slope along the probe (ADR-0044
    /// item 1): the grid, the field in `f64`, with its gradient and as sampled, the sign the
    /// field takes 10⁻⁶ along the probe's first direction. The block, x from −0.5 to 4.5, y
    /// from −1.5 to 3.5 and z from 1 to 3, has 40 centres on those faces, 12 on each of four,
    /// less two on each of its four vertical edges counted twice; and so has it turned a
    /// quarter about z by a transform, its centres turned to centres (item 5). A pattern of
    /// four copies of a block from x 5.5 to 8.5 and y −0.5 to 2.5, apart, has 24 each.
    #[test]
    fn a_zero_is_signed_along_the_probe() -> Result<(), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let block =
            graph.add(Node::Extrusion(Extrusion::new(square([2.0, 1.0], 2.5), 1.0, 3.0)))?;
        let quarter = Transform::new(block).turned([0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2);
        let turned = graph.add(Node::Transform(quarter))?;
        let apart =
            graph.add(Node::Extrusion(Extrusion::new(square([7.0, 1.0], 1.5), 1.0, 3.0)))?;
        let pattern = graph.add(Node::CircularPattern(CircularPattern::new(apart, 4)))?;
        for (root, signed) in [(block, 40), (turned, 40), (pattern, 96)] {
            assert_eq!(signed_on_the_grid(&graph, root)?, signed, "{root}");
            assert!(matches_the_grid(&graph, root, 1.0)? > 0);
        }
        Ok(())
    }

    /// The voxels of `root`'s grid at a voxel of 1 whose value is ±ε, counted, each asserted
    /// the field's sign 10⁻⁶ along the probe, in `f64` and with its gradient; and no voxel
    /// asserted zero.
    fn signed_on_the_grid(graph: &Graph, root: NodeId) -> Result<usize, BoxError> {
        let settings = Settings::new(1.0, Settings::DEFAULT_BAND)?;
        let mut sheets = Sheets::new();
        let grid = sdf_grid(&Walked::new(graph, root, &settings, None)?, Some(&mut sheets))?;
        let field = pointwise(graph, root, &settings, &sheets)?;
        let (t, f, d) = (grid.topology(), grid.field(), probe()[0]);
        let (mut signed, mut walk) = (0, Walk::default());
        for n in t.leaf_numbers() {
            for (v, got) in t.leaf_voxels(n)?.zip(f.leaf(t, n)?) {
                assert!(got.abs().to_bits() != 0, "{v:?} is zero");
                if got.abs().to_bits() != EPSILON.to_bits() {
                    continue;
                }
                let p = settings.centre(v);
                let ahead = field.phi(&mut walk, [0, 1, 2].map(|a| p[a] + 1e-6 * d[a]))?;
                let phi = field.phi(&mut walk, p)?;
                assert_eq!(phi.to_bits(), f64::from(EPSILON).copysign(ahead).to_bits(), "{p:?}");
                assert_eq!(f64::from(*got).to_bits(), phi.to_bits(), "{p:?}");
                assert_eq!(field.decided(&mut walk, p)?.0.value.to_bits(), phi.to_bits(), "{p:?}");
                signed += 1;
            }
        }
        Ok(signed)
    }

    /// Worked out by hand: on a cylinder's side the gradient is (x, y, 0)/ρ; outside the
    /// face x = 5 of a pin it is (1, 0, 0), and turned by a pattern's third copy, 2π/3, the
    /// point and the gradient turn with it.
    #[test]
    fn gradients_worked_out_by_hand() -> Result<(), BoxError> {
        let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?;
        let mut graph = Graph::new(Unit::Millimetre);
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
        let pin = graph.add(Node::Extrusion(Extrusion::new(square([4.0, 0.5], 1.0), 0.0, 3.0)))?;
        let pattern = graph.add(Node::CircularPattern(CircularPattern::new(pin, 3)))?;
        let (s, c) = 0.7_f64.sin_cos();
        let mut walk = Walk::default();
        let side = pointwise(&graph, cylinder, &settings, &Sheets::new())?
            .decided(&mut walk, [3.5 * c, 3.5 * s, 2.0])?
            .0;
        let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-12);
        assert!(near(side.gradient, [c, s, 0.0]), "{:?}", side.gradient);
        let (s, c) = (std::f64::consts::TAU / 3.0).sin_cos();
        let turn = |[x, y, z]: [f64; 3]| [c * x - s * y, s * x + c * y, z];
        let face = pointwise(&graph, pattern, &settings, &Sheets::new())?
            .decided(&mut walk, turn([5.5, 0.5, 1.5]))?
            .0;
        assert!(near(face.gradient, turn([1.0, 0.0, 0.0])), "{:?}", face.gradient);
        assert!((face.value - 0.5).abs() < 1e-12, "{}", face.value);
        Ok(())
    }
}
