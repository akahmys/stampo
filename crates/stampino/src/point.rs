//! A graph's field at any point (ARCHITECTURE.md §5.4, ADR-0020): beside the grid joins, for
//! the points Hermite data needs and no grid holds.
//!
//! The instances the root reaches are walked in the order evaluation takes them, each shape's
//! field taken at the point turned back by its angle, a union's or a pattern's parts joined
//! by the smaller in their order, a difference by the larger of the first and the negation
//! of the second, as `csg` joins grids. Each shape's value clamped to the band and rounded
//! to `f32`, it is the SDF's value at a voxel's centre, bit for bit: clamping and rounding
//! keep order, so they commute with the smaller and the larger.

use std::collections::{BTreeMap, BTreeSet};

use stampino_param::{Blend, BlendOperation, Graph, GraphError, Node, NodeId};

use crate::csg::{self, Hard};
use crate::error::EvalError;
use crate::scalar::{Dual, Scalar};
use crate::settings::Settings;
use crate::shell::Hollow;
use crate::tpms::SheetField;
use crate::transform::Placement;
use crate::{Instance, Kept, Place, Placements, ShapeField, Sheets, parts, shape_field, uses};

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
    /// The two blended by an operation and the rolling ball of a radius, in world units, and
    /// the blend's path from the root (ADR-0035).
    Blend(BlendOperation, f64, [usize; 2], String),
    /// A shell of the solid at its place: the solid's value outside it, the wall's from the
    /// solid's surface as meshed inside, and the shell's path from the root (ADR-0036).
    Shell(usize, Box<Hollow>, String),
}

/// The places among the steps of the instances `parts`, each made a step before.
fn placed(
    places: &BTreeMap<Instance, usize>,
    parts: Vec<Instance>,
) -> Result<Vec<usize>, EvalError> {
    let place = |p: Instance| places.get(&p).copied().ok_or(GraphError::UnknownNode(p.0));
    Ok(parts.into_iter().map(place).collect::<Result<_, _>>()?)
}

/// The two parts of a difference, an intersection or a blend, the node `id`.
fn two(id: NodeId, parts: &[usize]) -> Result<[usize; 2], EvalError> {
    let &[a, b] = parts else {
        return Err(GraphError::UnknownNode(id).into());
    };
    Ok([a, b])
}

/// The step of `blend`, the node `id`, of its two parts, its radius scaled by its
/// placement's `scale`, and its `path`.
fn blended<'g>(
    graph: &Graph,
    (id, blend): (NodeId, &Blend),
    parts: &[usize],
    scale: f64,
    path: String,
) -> Result<Step<'g>, EvalError> {
    let pair = two(id, parts)?;
    let r = scale * graph.number(blend.radius())?;
    Ok(Step::Blend(blend.operation(), r, pair, path))
}

/// The field of a graph's root, ready to evaluate at any point.
pub(crate) struct Pointwise<'g> {
    /// The steps, each after those it joins, the root's last, each with its node.
    steps: Vec<(NodeId, Step<'g>)>,
    /// The root.
    root: NodeId,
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
    Shape(&'p ShapeField<'g>, Placement),
    /// A blend's rolling ball, both its operands within the radius (ADR-0035).
    Fillet,
    /// A shell's inner surface: its solid's surface as meshed, and its solid's place
    /// (ADR-0036).
    Inner(&'p Hollow, usize),
}

impl<'g> Pointwise<'g> {
    /// The field of `root` in `graph`, under `settings`.
    ///
    /// Each TPMS instance's sheet and each shell's surface, meshed, are taken from `sheets`,
    /// kept from evaluation; a TPMS with no sheet, its body having no regions, is its body.
    ///
    /// # Errors
    ///
    /// Those of [`crate::evaluate`] in finding the instances and the shapes' fields.
    pub(crate) fn new(
        graph: &'g Graph,
        root: NodeId,
        settings: &Settings,
        mut sheets: Sheets,
    ) -> Result<Self, EvalError> {
        let mut placements = Placements::new();
        let order = uses(graph, (root, Place::ROOT), settings, &mut placements)?;
        let mut paths = paths(graph, (root, Place::ROOT), &mut placements)?;
        let mut places: BTreeMap<Instance, usize> = BTreeMap::new();
        let mut steps = Vec::with_capacity(order.len());
        for (id, place) in order.into_keys() {
            let node = graph.get(id)?;
            let joined = placed(&places, parts(graph, id, node, place, &mut placements)?)?;
            let path = paths.remove(&(id, place)).unwrap_or_default();
            let placement = placements.placement(id, place)?;
            let step = match node {
                Node::Union(_)
                | Node::CircularPattern(_)
                | Node::LinearPattern(_)
                | Node::Composite(_)
                | Node::Transform(_) => Step::Union(joined),
                Node::Tpms(_) | Node::Shell(_) => {
                    let kept = sheets.remove(&(id, place));
                    mesh_step(&mut steps, (id, node), joined, kept, path)?
                }
                Node::Difference(_) => Step::Difference(two(id, &joined)?),
                Node::Intersection(_) => Step::Larger(two(id, &joined)?),
                Node::Blend(b) => blended(graph, (id, b), &joined, placement.scale(), path)?,
                Node::Cylinder(_)
                | Node::Extrusion(_)
                | Node::Revolution(_)
                | Node::Thickening(_)
                | Node::Scroll(_)
                | Node::Curve(_)
                | Node::Law(_)
                | Node::MeridionalMap(_)
                | Node::OnMap(_)
                | Node::Ruled(_)
                | Node::Parameter(_)
                | Node::Formula(_) => {
                    Step::Shape(shape_field(graph, id, node)?, Box::new(placement), path)
                }
            };
            places.insert((id, place), steps.len());
            steps.push((id, step));
        }
        #[cfg(test)]
        let wide = crate::band::widened(graph, root, settings)?.band_width();
        Ok(Self {
            steps,
            root,
            #[cfg(test)]
            wide,
        })
    }

    /// The field at `p` as the grids hold it, the SDF's value where `p` is a voxel's centre:
    /// each shape's value clamped to the band they were evaluated at and rounded to `f32`, a
    /// blend's taken in `f64` from its operands' `f32` and clamped so too, the root's
    /// clamped to `band`.
    #[cfg(test)]
    pub(crate) fn sampled(&self, p: [f64; 3], band: f64) -> Result<f32, EvalError> {
        let wide = self.wide;
        let clamped = |field: &ShapeField<'g>, placement: Placement| {
            let d = placement.scale() * field.at(placement.invert(p))?;
            Ok(<f32 as Scalar>::from_f64(d.clamp(-wide, wide)))
        };
        let blend = |operation, a: f32, b: f32, r| {
            let joined = csg::blended(operation, f64::from(a), f64::from(b), r);
            let wide = <f32 as Scalar>::from_f64(wide);
            <f32 as Scalar>::from_f64(joined).clamp(-wide, wide)
        };
        let wall = |_, hollow: &Hollow, solid: f32| {
            let (w, inner) = hollow.wall(f64::from(solid), p);
            Ok((<f32 as Scalar>::from_f64(w.clamp(-wide, wide)), inner))
        };
        let band = <f32 as Scalar>::from_f64(band);
        Ok(self.join(clamped, blend, wall)?.0.clamp(-band, band))
    }

    /// The field at `p`, unclamped.
    pub(crate) fn phi(&self, p: [f64; 3]) -> Result<f64, EvalError> {
        let shape = |field: &ShapeField<'g>, placement: Placement| value_at(field, placement, p);
        Ok(self.join(shape, csg::blended, |_, hollow: &Hollow, solid| Ok(hollow.wall(solid, p)))?.0)
    }

    /// Each shell's region at `p`, by its step's place: true where its inner surface decides
    /// the wall, d below −t/2, as [`Hollow::wall`] has it.
    pub(crate) fn regions(&self, p: [f64; 3]) -> Result<BTreeMap<usize, bool>, EvalError> {
        let regions = std::cell::RefCell::new(BTreeMap::new());
        let shape = |field: &ShapeField<'g>, placement: Placement| value_at(field, placement, p);
        self.join(shape, csg::blended, |k, hollow: &Hollow, solid| {
            let (wall, inner) = hollow.wall(solid, p);
            regions.borrow_mut().insert(k, inner);
            Ok((wall, inner))
        })?;
        Ok(regions.into_inner())
    }

    /// The field at `q`, unclamped, each shell taken in its region of `regions`: its wall
    /// where its inner surface decides there, its solid's φ elsewhere, so that a crossing's
    /// differences take the term deciding it, not the mesh's distance just inside a solid's
    /// surface (ADR-0036, Q25).
    pub(crate) fn phi_held(
        &self,
        regions: &BTreeMap<usize, bool>,
        q: [f64; 3],
    ) -> Result<f64, EvalError> {
        let shape = |field: &ShapeField<'g>, placement: Placement| value_at(field, placement, q);
        let wall = |k, hollow: &Hollow, solid| {
            Ok(if regions.get(&k) == Some(&true) { hollow.wall(solid, q) } else { (solid, false) })
        };
        Ok(self.join(shape, csg::blended, wall)?.0)
    }

    /// The value and gradient of the step at `place` alone at `p`: a shell's solid's, where
    /// its inner surface's normal is found (ADR-0036).
    pub(crate) fn step_dual(&self, place: usize, p: [f64; 3]) -> Result<Dual, EvalError> {
        let dual = |_, h: &Hollow, s| h.dual(s, p);
        let values = self.values(|f, g| dual_at(f, g, p), csg::blended, dual, place + 1)?;
        Ok(values.get(place).ok_or(GraphError::UnknownNode(self.root))?.0)
    }

    /// The field at `p` with its gradient, of the term the joins chose, and the shape whose
    /// term it is. A field found numerically has no gradient here: NaN, so that it is never
    /// taken for one.
    pub(crate) fn decided(&self, p: [f64; 3]) -> Result<(Dual, Decider<'_, 'g>), EvalError> {
        let shape = |field: &ShapeField<'g>, placement: Placement| dual_at(field, placement, p);
        let (value, place) =
            self.join(shape, csg::blended, |_, hollow: &Hollow, solid| hollow.dual(solid, p))?;
        let decider = match self.steps.get(place) {
            Some((node, Step::Shape(field, placement, path))) => {
                let by = Decided::Shape(field, **placement);
                Decider { place, node: *node, by, path }
            }
            Some((node, Step::Blend(.., path))) => {
                Decider { place, node: *node, by: Decided::Fillet, path }
            }
            Some((node, Step::Shell(solid, hollow, path))) => {
                let by = Decided::Inner(hollow, *solid);
                Decider { place, node: *node, by, path }
            }
            _ => return Err(GraphError::UnknownNode(self.root).into()),
        };
        Ok((value, decider))
    }

    /// The root's value, each shape's by `shape` and each blend's by `blend`, joined step by
    /// step, and the place of the shape that decides it: a union's operand strictly smaller
    /// than those before it, a difference's second where its negation is strictly larger,
    /// an intersection's second where it is strictly larger, as `csg` takes sources; a
    /// blend's as its hard Boolean's, but the blend itself where both its round union's
    /// operands lie within its radius.
    fn join<T: Scalar>(
        &self,
        shape: impl Fn(&ShapeField<'g>, Placement) -> Result<T, EvalError>,
        blend: impl Fn(BlendOperation, T, T, f64) -> T,
        wall: impl Fn(usize, &Hollow, T) -> Result<(T, bool), EvalError>,
    ) -> Result<(T, usize), EvalError> {
        let values = self.values(shape, blend, wall, self.steps.len())?;
        Ok(values.last().copied().ok_or(GraphError::UnknownNode(self.root))?)
    }

    /// The first `steps` steps' values, as [`Pointwise::join`] takes them, and the place
    /// deciding each; a shell's its inner surface where `wall` says so, its solid's
    /// otherwise.
    fn values<T: Scalar>(
        &self,
        shape: impl Fn(&ShapeField<'g>, Placement) -> Result<T, EvalError>,
        blend: impl Fn(BlendOperation, T, T, f64) -> T,
        wall: impl Fn(usize, &Hollow, T) -> Result<(T, bool), EvalError>,
        steps: usize,
    ) -> Result<Vec<(T, usize)>, EvalError> {
        let mut values: Vec<(T, usize)> = Vec::with_capacity(steps);
        for (k, (id, step)) in self.steps.iter().enumerate().take(steps) {
            let at = |k: &usize| values.get(*k).copied().ok_or(GraphError::UnknownNode(*id));
            let value = match step {
                Step::Shape(field, placement, _) => (shape(field, **placement)?, k),
                Step::Union(parts) => {
                    let mut parts = parts.iter();
                    let first = at(parts.next().ok_or(GraphError::UnknownNode(*id))?)?;
                    parts.try_fold(first, |(joined, by), k| {
                        at(k).map(|(v, from)| {
                            let takes = Hard::Union.takes_other(joined, v);
                            (joined.smaller(v), if takes { from } else { by })
                        })
                    })?
                }
                Step::Difference([from, minus]) => {
                    let ((a, by), (b, other)) = (at(from)?, at(minus)?);
                    (a.larger(-b), if Hard::Difference.takes_other(a, b) { other } else { by })
                }
                Step::Larger([first, second]) => {
                    let ((a, by), (b, other)) = (at(first)?, at(second)?);
                    (a.larger(b), if Hard::Intersection.takes_other(a, b) { other } else { by })
                }
                Step::Blend(operation, r, [first, second], _) => {
                    let ((a, by), (b, other)) = (at(first)?, at(second)?);
                    let decides = if csg::rounded(*operation, a, b, *r) {
                        k
                    } else if Hard::from(*operation).takes_other(a, b) {
                        other
                    } else {
                        by
                    };
                    (blend(*operation, a, b, *r), decides)
                }
                Step::Shell(solid, hollow, _) => {
                    let (s, by) = at(solid)?;
                    let (w, inner) = wall(k, hollow, s)?;
                    (w, if inner { k } else { by })
                }
            };
            values.push(value);
        }
        Ok(values)
    }
}

/// `field` placed by `placement` at `p`: s · φ(G⁻¹ p), G = s · Q · (·) + t.
fn value_at(field: &ShapeField<'_>, placement: Placement, p: [f64; 3]) -> Result<f64, EvalError> {
    Ok(placement.scale() * field.at(placement.invert(p))?)
}

/// `field` placed by `placement` at `p`, with its gradient: ∇(s · φ ∘ G⁻¹) = Q ∇φ,
/// G = s · Q · (·) + t.
fn dual_at(field: &ShapeField<'_>, placement: Placement, p: [f64; 3]) -> Result<Dual, EvalError> {
    let local = field.dual(placement.invert(p))?;
    let value = placement.scale() * local.value;
    Ok(Dual { value, gradient: placement.direction(local.gradient) })
}

/// A TPMS's or a shell's step, the node `id`, of its parts, from what evaluation `kept` of
/// its mesh.
fn mesh_step<'g>(
    steps: &mut Vec<(NodeId, Step<'g>)>,
    (id, node): (NodeId, &Node),
    parts: Vec<usize>,
    kept: Option<Kept>,
    path: String,
) -> Result<Step<'g>, EvalError> {
    if let Node::Tpms(_) = node {
        let sheet = match kept {
            Some(Kept::Sheet(field)) => Some((field, path)),
            Some(Kept::Hollow(_)) | None => None,
        };
        return Ok(cut(steps, id, parts, sheet));
    }
    let (Some(Kept::Hollow(hollow)), &[solid]) = (kept, &parts[..]) else {
        return Err(GraphError::UnknownNode(id).into());
    };
    Ok(Step::Shell(solid, hollow, path))
}

/// A TPMS's step, its body at the one place in `parts`: the larger of the body and its
/// sheet, whose shape is pushed onto `steps` first with its path; its body alone where it
/// has no sheet, its body having no regions.
fn cut<'g>(
    steps: &mut Vec<(NodeId, Step<'g>)>,
    id: NodeId,
    parts: Vec<usize>,
    sheet: Option<(SheetField, String)>,
) -> Step<'g> {
    match (sheet, &parts[..]) {
        (Some((field, path)), &[body]) => {
            let shape = ShapeField::Sheet(Box::new(field));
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

/// Each shape instance's path from `root`, the first a depth-first walk finds, operands in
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
/// Those of [`crate::evaluate`] in finding the instances; [`EvalError::PathTooLong`] for a
/// path past [`MAX_PATH`] bytes.
pub(crate) fn paths(
    graph: &Graph,
    root: Instance,
    placements: &mut Placements,
) -> Result<Paths, EvalError> {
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
        let below = parts(graph, id, node, place, placements)?;
        // A TPMS's sheet is a shape below its own node; a shell's inner surface and a
        // blend's rolling ball are named by their own.
        if below.is_empty() || matches!(node, Node::Tpms(_) | Node::Shell(_) | Node::Blend(_)) {
            paths.insert((id, place), path.clone());
        }
        for (k, part) in below.into_iter().enumerate().rev() {
            let step = match node {
                Node::Composite(c) => format!("{}{id}/", c.template()),
                Node::CircularPattern(_) | Node::LinearPattern(_) => format!("copy {k} of {id}/"),
                Node::Transform(_) => format!("moved by {id}/"),
                Node::Union(_)
                | Node::Difference(_)
                | Node::Intersection(_)
                | Node::Blend(_)
                | Node::Shell(_)
                | Node::Tpms(_)
                | Node::Cylinder(_)
                | Node::Extrusion(_)
                | Node::Revolution(_)
                | Node::Thickening(_)
                | Node::Scroll(_)
                | Node::Curve(_)
                | Node::Law(_)
                | Node::MeridionalMap(_)
                | Node::OnMap(_)
                | Node::Ruled(_)
                | Node::Parameter(_)
                | Node::Formula(_) => String::new(),
            };
            stack.push((part, path.len(), step));
        }
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use brodo::grid::Grid;
    use stampino_param::{
        Blend, BlendOperation, CircularPattern, Composite, Curve, Cylinder, Difference, Extrusion,
        Graph, Intersection, Law, MeridionalMap, Node, NodeId, OnMap, Parameter, Profile,
        Revolution, Ruled, Scroll, Shell, Thickening, Tpms, TpmsKind, Transform, Union, Value,
    };

    use super::Pointwise;
    use crate::{Settings, Sheets, Unit, layers};

    type BoxError = Box<dyn Error + Send + Sync>;

    /// The field at every leaf voxel's centre is the SDF's value there, bit for bit.
    fn matches_the_grid(graph: &Graph, root: NodeId, h: f64) -> Result<usize, BoxError> {
        let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
        let mut sheets = Sheets::new();
        let grid: Grid<f32> = layers(graph, root, &settings, false, Some(&mut sheets))?.0.sdf;
        let field = Pointwise::new(graph, root, &settings, sheets)?;
        let (t, f) = (grid.topology(), grid.field());
        let mut voxels = 0;
        for n in t.leaf_numbers() {
            for (v, want) in t.leaf_voxels(n)?.zip(f.leaf(t, n)?) {
                let got = field.sampled(settings.centre(v), settings.band_width())?;
                assert_eq!(got.to_bits(), want.to_bits(), "{v:?}: {got} instead of {want}");
                voxels += 1;
            }
        }
        Ok(voxels)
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
        let grid: Grid<f32> = layers(&graph, gyroid, &settings, false, Some(&mut sheets))?.0.sdf;
        let (sheet, body) = (
            Pointwise::new(&graph, gyroid, &settings, sheets)?,
            Pointwise::new(&graph, cube, &settings, Sheets::new())?,
        );
        let (t, mut decided) = (grid.topology(), 0);
        for n in t.leaf_numbers() {
            for v in t.leaf_voxels(n)? {
                let p = settings.centre(v);
                decided += usize::from(sheet.phi(p)? > body.phi(p)?);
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
        for root in [extruded, torus, scroll, blade] {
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
        let mut compared = 0;
        for k in 0..(40 * 40 * 20) {
            let p = [k % 40, k / 40 % 40, k / 1600].map(|i| -5.0 + 0.27 * f64::from(i) + 0.013);
            let got = field.decided(p)?.0;
            assert_eq!(got.value.to_bits(), field.phi(p)?.to_bits(), "{p:?}");
            let mut smooth = true;
            let mut central = [0.0; 3];
            for (axis, c) in central.iter_mut().enumerate() {
                let moved = |by: f64| {
                    let mut q = p;
                    if let Some(x) = q.get_mut(axis) {
                        *x += by;
                    }
                    field.phi(q)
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

    #[test]
    fn gradients_in_closed_form_are_the_field_s() -> Result<(), BoxError> {
        let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?;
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
            let compared = gradients_match_differences(&Pointwise::new(
                &graph,
                root,
                &settings,
                Sheets::new(),
            )?)?;
            assert!(compared > 20_000, "{compared} points compared");
        }
        Ok(())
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
        let side = Pointwise::new(&graph, cylinder, &settings, Sheets::new())?
            .decided([3.5 * c, 3.5 * s, 2.0])?
            .0;
        let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-12);
        assert!(near(side.gradient, [c, s, 0.0]), "{:?}", side.gradient);
        let (s, c) = (std::f64::consts::TAU / 3.0).sin_cos();
        let turn = |[x, y, z]: [f64; 3]| [c * x - s * y, s * x + c * y, z];
        let face = Pointwise::new(&graph, pattern, &settings, Sheets::new())?
            .decided(turn([5.5, 0.5, 1.5]))?
            .0;
        assert!(near(face.gradient, turn([1.0, 0.0, 0.0])), "{:?}", face.gradient);
        assert!((face.value - 0.5).abs() < 1e-12, "{}", face.value);
        Ok(())
    }
}
