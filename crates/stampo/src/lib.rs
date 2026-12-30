//! Evaluation of `stampo-param` shape graphs into SDFs, meshes and reports
//! (ARCHITECTURE.md §5).
//!
//! A graph is built of `stampo-param`'s nodes and evaluated with settings into an SDF and
//! its metadata (ARCHITECTURE.md §7):
//!
//! ```
//! use stampo::{Settings, Unit, evaluate};
//! use stampo_param::{Cylinder, Graph, Node};
//!
//! let mut graph = Graph::new(Unit::Millimetre);
//! let root = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
//! let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?;
//! let sdf = evaluate(&graph, root, &settings)?;
//! assert_eq!(sdf.meta.unit, "mm");
//! // Voxel (0, 0, 10) has its centre at (0.25, 0.25, 5.25) mm, deep inside: the band's
//! // inner value, −3 voxels of 0.5 mm.
//! assert_eq!(sdf.grid.value_at([0, 0, 10])?, -1.5);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

/// brodo, at the revision stampo is built with, so that its types are the ones `evaluate`
/// returns.
pub use brodo;

mod along;
mod band;
mod bounds;
pub mod curve;
pub mod error;
mod field;
mod foot;
mod grid;
mod hermite;
mod instance;
#[doc(hidden)]
pub mod internal;
mod lattice;
pub mod law;
pub mod map;
pub mod mass;
pub mod mesh;
pub mod named;
pub mod path;
mod piece;
mod point;
mod qef;
mod raster;
mod reach;
mod region;
mod scroll;
mod sdf;
mod sens;
pub mod settings;
pub mod slope;
pub mod stl;
pub mod surface;
mod sweep;
pub mod thickness;
mod tpms;
mod transform;
pub mod visibility;
pub mod voids;
mod walked;

pub(crate) use grid::{scalar, vector};

pub use error::EvalError;
pub use mass::{MassProperties, mass_properties, surface_area};
pub use mesh::{Mesh, surface_nets};
pub use named::{NamedMesh, faces_at, named_mesh};
pub use point::MAX_PATH;
pub use qef::{dual_contouring, redistance};
pub use settings::Settings;
pub use slope::{Facet, area_between, facets};
pub use stampo_param::Unit;
pub use stl::write_stl;
pub use thickness::{ThicknessField, thickness_field, thin_walls};
pub use visibility::Visibility;
pub use voids::{Void, closed_voids};

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use brodo::grid::Grid;
use brodo::meta::GridMeta;
use pentola::sdf::Sdf as LevelSet;
use stampo_param::internal::{Joined, Meshed, Role, Shape};
use stampo_param::{
    BlendOperation, FORMAT, Graph, GraphError, Lattice, Node, NodeId, Requirement, Tangents, Tpms,
    Value, graph_hash,
};

use crate::bounds::shape_box;
use crate::grid::csg::{self, Hard, Join};
use crate::grid::{OpError, offset, shell};
use crate::instance::{Place, take, within_budget};
use crate::transform::Placement;
use crate::walked::Walked;

pub(crate) use field::{Face, ShapeField, shape_field, shape_field_by};
pub(crate) use instance::Instance;
pub(crate) use scalar::Scalar;

/// What evaluation keeps of each TPMS's and shell's mesh, by instance, for Hermite data
/// (ADR-0020, ADR-0036).
pub(crate) type Sheets = BTreeMap<Instance, Kept>;

/// What evaluation keeps of an instance's mesh for Hermite data: a TPMS's sheet, a shell's
/// surface, an offset's surface, or a two-step opening/closing (ADR-0032, ADR-0036, ADR-0045).
#[derive(Clone)]
pub(crate) enum Kept {
    /// A TPMS's sheet's field.
    Sheet(Arc<tpms::SheetField>),
    /// A shell's solid's surface, meshed.
    Hollow(Arc<shell::Hollow>),
    /// An offset's operand's QEF surface.
    Offset(Arc<offset::Shifted>),
    /// A two-step opening or closing: first offset, then second offset.
    TwoStep(Arc<offset::Shifted>, Arc<offset::Shifted>),
    /// Redistanced QEF surfaces for non-exact-distance `Blend` operands (ADR-0035, Q31).
    BlendOperands([Option<Arc<offset::Shifted>>; 2]),
}

/// An SDF evaluated, and its metadata.
#[derive(Debug, Clone)]
pub struct Sdf {
    /// The narrow-band SDF: leaves within the band, tiles inside it, the background outside.
    pub grid: Grid<f32>,
    /// Its metadata: named `sdf`, in the settings' unit and voxel size, voxel `i` at its
    /// centre, and in its free pairs the graph's hash (`stampo.graph_hash`, hex) and the
    /// canonical format's version (`stampo.format`).
    pub meta: GridMeta,
    /// Hermite data on the SDF's topology, if the settings ask for it (ADR-0020): to write,
    /// `Hermite::entries` with [`Sdf::hermite_meta`] and `brodo::cache::write`.
    pub hermite: Option<brodo::hermite::Hermite>,
}

impl Sdf {
    /// The metadata Hermite data on this SDF is written with (ADR-0020): the SDF's, named
    /// `hermite`, without `brodo.sdf.version`, which brodo refuses on a Hermite set's entries
    /// (`HermiteError::ClaimsSdf`). Its transform, the SDF's, takes point v to the corner
    /// of voxel v, as brodo's Hermite format has it.
    #[must_use]
    pub fn hermite_meta(&self) -> GridMeta {
        let mut meta = self.meta.clone();
        "hermite".clone_into(&mut meta.name);
        meta.extra.remove(brodo::meta::SDF_KEY);
        meta
    }

    /// The SDF's Hermite data and its voxel size, as the meshes and measurements taken from
    /// Hermite data read them.
    ///
    /// # Errors
    ///
    /// [`EvalError::NoHermite`] if the SDF holds no Hermite data.
    pub(crate) fn hermite_at_voxel(&self) -> Result<(&brodo::hermite::Hermite, f64), EvalError> {
        let hermite = self.hermite.as_ref().ok_or(EvalError::NoHermite)?;
        Ok((hermite, self.meta.transform[0][0]))
    }

    /// A copy of the grid and its metadata as pentola's SDF, which its measurements take
    /// (ADR-0060).
    ///
    /// # Errors
    ///
    /// Those of pentola's checks, which no SDF as evaluated meets: [`EvalError::NotFinite`]
    /// for a value not finite or a tile not below zero, [`EvalError::SdfRefused`] for
    /// metadata not one voxel size along each axis or not marked as brodo's SDF convention.
    pub(crate) fn level_set(&self) -> Result<LevelSet, EvalError> {
        Ok(LevelSet::from_parts(self.grid.clone(), self.meta.clone()).map_err(OpError::from)?)
    }
}

/// Evaluates the node `root` of `graph` into a narrow-band SDF and its metadata
/// (ARCHITECTURE.md §5.1, §7, ADR-0016).
///
/// # Errors
///
/// [`EvalError::Graph`] if `graph` holds no node `root`; [`EvalError::OutOfRange`] if a
/// node's band reaches beyond brodo's voxel coordinates; brodo's errors from building the
/// grids and their metadata.
pub fn evaluate(graph: &Graph, root: NodeId, settings: &Settings) -> Result<Sdf, EvalError> {
    let meta = meta(graph, root, settings)?;
    let mut sheets = Sheets::new();
    let keep = settings.hermite_steps().is_some();
    let walked = Walked::new(graph, root, settings, None)?;
    let grid = sdf_grid(&walked, keep.then_some(&mut sheets))?;
    let hermite =
        if keep { Some(hermite::asked(&walked, &sheets)?.make(&grid, settings)?) } else { None };
    Ok(Sdf { grid, meta, hermite })
}

/// The field of a graph's root at a point, and its derivative by a parameter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sensitivity {
    /// The field's value, every step taken.
    pub value: f64,
    /// Its derivative by the parameter, ∂φ/∂p; one-sided towards a larger p where two
    /// terms tie (ADR-0055).
    pub derivative: f64,
}

/// The field of `root` at each of `points`, and its sensitivity ∂φ/∂p to the parameter
/// node `parameter` (ADR-0055): the field as the pointwise field evaluates it, every step
/// taken, the meshes its shells, offsets, TPMS sheets and redistanced blend operands are
/// valued from made as [`evaluate`] makes them, under `settings`, the grid evaluated only
/// where such a part is reached; the derivative carried beside each number by a dual
/// number, a formula's by its expression differentiated.
///
/// # Errors
///
/// Those of [`evaluate`] in walking the instances and making the shapes' fields, and in
/// evaluating the grid where a part valued from a mesh is reached;
/// [`GraphError::NotAParameter`], naming `parameter` as both, for a
/// node that is no parameter; [`EvalError::NotDifferentiable`] where the parameter reaches
/// or moves a part it is not carried through, naming the part, or gives a shape's number a
/// derivative that is not finite, naming the scalar;
/// [`EvalError::PointNotFinite`] for the first point with a coordinate not finite, before
/// anything is evaluated; [`EvalError::NotFinite`] where a derivative is not, as of a shape below
/// some 10⁻¹³⁰, whose lengths' squares are no floats, or a point past 10¹⁵⁰ from a curve.
pub fn sensitivity(
    graph: &Graph,
    root: NodeId,
    settings: &Settings,
    parameter: NodeId,
    points: &[[f64; 3]],
) -> Result<Vec<Sensitivity>, EvalError> {
    finite_points(points)?;
    let tangents = Arc::new(graph.tangents(parameter)?);
    finite_tangents(graph, root, &tangents)?;
    // One walk for the meshes kept and the field: a part is found by its place in it, and
    // two parts alike but for their tangents have places apart.
    let walked = Walked::new(graph, root, settings, Some(Arc::clone(&tangents)))?;
    let sheets = kept_meshes(&walked)?;
    let field = point::Pointwise::new(&walked, walked.root(), &sheets, Some(&tangents))?;
    points
        .iter()
        .map(|p| {
            let (value, derivative) = (field.plain(*p)?, field.sensitivity(*p)?);
            if value.is_nan() || !derivative.is_finite() {
                return Err(EvalError::NotFinite);
            }
            Ok(Sensitivity { value, derivative })
        })
        .collect()
}

/// Refuses a scalar that a node `root` reaches takes a number from, its tangent not finite: a
/// derivative made of it would be no number, or a tie decided by one (ADR-0055). A formula
/// whose operands' alone are not finite is judged by its own.
fn finite_tangents(graph: &Graph, root: NodeId, by: &Tangents) -> Result<(), EvalError> {
    let mut seen = BTreeSet::from([root]);
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        for node in graph.get(id)?.operands() {
            if graph.get(node)?.scalar_name().is_none() {
                if seen.insert(node) {
                    stack.push(node);
                }
            } else if !by.of(Value::Scalar(node)).is_finite() {
                let kind = "scalar whose derivative is not finite";
                return Err(EvalError::NotDifferentiable { node, kind });
            }
        }
    }
    Ok(())
}

/// Refuses the first of `points` with a coordinate that is not finite, whose field no step
/// answers (ADR-0055).
pub(crate) fn finite_points(points: &[[f64; 3]]) -> Result<(), EvalError> {
    match points.iter().position(|p| !p.iter().all(|c| c.is_finite())) {
        Some(index) => Err(EvalError::PointNotFinite { index }),
        None => Ok(()),
    }
}

/// The metadata of the SDF of `root`: the settings', with the graph's hash and format.
fn meta(graph: &Graph, root: NodeId, settings: &Settings) -> Result<GridMeta, EvalError> {
    let hash: String = graph_hash(graph, root)?.iter().map(|b| format!("{b:02x}")).collect();
    let extra = BTreeMap::from([
        ("stampo.format".to_owned(), FORMAT.to_string()),
        ("stampo.graph_hash".to_owned(), hash),
    ]);
    settings.meta(graph.unit(), extra)
}

/// The narrow-band SDF of the root `walked` from.
///
/// What is evaluated is a node turned by an angle: a pattern turns its operand once per
/// copy, a union passes its angle to its operands (ADR-0017). The instances `root` reaches
/// are evaluated in the order of their ids, each before every one that uses it; an
/// instance's grid is handed to its last user and copied for the others. A node's parts are
/// joined in pairs, then pairs of pairs, so that joining n parts costs about n·log n, not n²
/// (ADR-0024, M3's review); their order is kept, a part deciding a tie with every part after
/// it.
///
/// A graph holding a blend is evaluated at the band its blends need and narrowed back at
/// the root (ADR-0035, [`band`]).
///
/// It fails as [`evaluate`] does, but for the metadata.
pub(crate) fn sdf_grid(
    walked: &Walked<'_>,
    sheets: Option<&mut Sheets>,
) -> Result<Grid<f32>, EvalError> {
    let grid = joined_grid(walked, sheets)?;
    if walked.wide.band() == walked.settings.band() {
        return Ok(grid);
    }
    band::narrowed(&grid, &walked.settings)
}

/// The grid of the root `walked` from at the walk's wider band, as [`sdf_grid`] describes.
fn joined_grid(walked: &Walked<'_>, sheets: Option<&mut Sheets>) -> Result<Grid<f32>, EvalError> {
    within_budget(walked)?;
    let (graph, settings) = (walked.graph, &walked.wide);
    lattice_points(walked, sheets.is_some())?;
    let needs_sheets = needs_kept_sheets(walked);
    let mut local_sheets = Sheets::new();
    let mut sheets = match sheets {
        Some(ext) => Some(ext),
        None if needs_sheets => Some(&mut local_sheets),
        None => None,
    };
    let meta = settings.meta(graph.unit(), BTreeMap::new())?;
    let mut made = Made { grids: BTreeMap::new(), uses: walked.uses() };
    for (&(id, place), parts) in walked.parts() {
        let node = graph.get(id)?;
        let placement = walked.placement((id, place))?;
        let grid = match node.role() {
            Role::Other(_) => return Err(EvalError::NotASolid { node: id }),
            Role::Shape(shape) => {
                let shape = rasterize_shape(graph, (id, shape), placement, settings)?;
                LevelSet::from_parts(shape, meta.clone()).map_err(OpError::from)?
            }
            Role::Placed(_) => made.joined(id, (Hard::Union, None), parts)?,
            Role::Joined(joined @ (Joined::Blend(_) | Joined::Chamfer(_))) => {
                let at = (id, place, placement.scale());
                let sheets = sheets.as_deref_mut();
                blend_grid(walked, joined, at, &mut made, sheets)?
            }
            Role::Joined(joined) => {
                made.joined(id, boolean(graph, joined, placement.scale())?, parts)?
            }
            Role::Meshed(meshed) => {
                let at = (id, place, placement.scale());
                meshed_grid(walked, meshed, at, &mut made, sheets.as_deref_mut())?
            }
        };
        made.grids.insert((id, place), grid);
    }
    Ok(made.handed(walked.root())?.into_parts().0)
}

/// The meshes the pointwise field of the root `walked` from is valued from: a TPMS's sheet, a shell's, an
/// offset's, an opening's or a closing's surface, a blend's or a chamfer's redistanced
/// operand. The budgets are checked first, as evaluation checks them; the grid, which the
/// pointwise field never reads, is evaluated only where an instance needs a mesh kept
/// (ADR-0055): a pattern of 10 000 cylinders took 3.85 s and 2.23 GB for one point with it,
/// 0.24 s and 0.03 GB without (`boundary.py d3 10000`, 2026-12-10).
pub(crate) fn kept_meshes(walked: &Walked<'_>) -> Result<Sheets, EvalError> {
    let graph = walked.graph;
    let meshed = walked
        .parts()
        .keys()
        .any(|(id, _)| matches!(graph.get(*id).map(Node::role), Ok(Role::Meshed(_))));
    let mut sheets = Sheets::new();
    if meshed || needs_kept_sheets(walked) {
        joined_grid(walked, Some(&mut sheets))?;
    } else {
        within_budget(walked)?;
    }
    Ok(sheets)
}

/// Refuses, before any grid is made, an evaluation that would ask a point of a field through
/// a lattice (ADR-0059): of the root's where `asked`, its sheets kept for its points, and of
/// each operand whose Hermite data a shell, an offset, an opening, a closing, a blend or a
/// chamfer takes. The lattice's grid had been made first, near the budget's most (ADR-0043).
fn lattice_points(walked: &Walked<'_>, asked: bool) -> Result<(), EvalError> {
    let graph = walked.graph;
    // Each node's lattice at or below it, its operands having lower ids.
    let mut through: BTreeMap<NodeId, NodeId> = BTreeMap::new();
    for (id, _) in walked.parts().keys() {
        let node = graph.get(*id)?;
        let taken = match node.role() {
            Role::Meshed(
                Meshed::Shell(_) | Meshed::Offset(_) | Meshed::Opening(_) | Meshed::Closing(_),
            ) => node.operands(),
            Role::Joined(joined) => joined.smooth().map_or_else(Vec::new, |(_, operands)| {
                operands.into_iter().filter(|op| !graph.is_exact_distance(*op)).collect()
            }),
            Role::Meshed(Meshed::Tpms(_) | Meshed::Lattice(_))
            | Role::Shape(_)
            | Role::Placed(_)
            | Role::Other(_) => Vec::new(),
        };
        if let Some(&node) = taken.iter().find_map(|op| through.get(op)) {
            return Err(EvalError::LatticePoint { node });
        }
        let found = if matches!(node, Node::Lattice(_)) {
            Some(*id)
        } else {
            node.operands().iter().find_map(|op| through.get(op)).copied()
        };
        if let Some(lattice) = found {
            if asked {
                return Err(EvalError::LatticePoint { node: lattice });
            }
            through.insert(*id, lattice);
        }
    }
    Ok(())
}

/// Whether any instance `walked` needs `Sheets` populated during evaluation.
fn needs_kept_sheets(walked: &Walked<'_>) -> bool {
    let graph = walked.graph;
    walked.parts().keys().any(|(id, _)| match graph.get(*id) {
        Ok(Node::Shell(_) | Node::Offset(_) | Node::Opening(_) | Node::Closing(_)) => true,
        Ok(node) => match node.role() {
            Role::Joined(joined) => joined.smooth().is_some_and(|(_, operands)| {
                operands.into_iter().any(|op| !graph.is_exact_distance(op))
            }),
            Role::Shape(_) | Role::Placed(_) | Role::Meshed(_) | Role::Other(_) => false,
        },
        Err(_) => false,
    })
}

/// Evaluates a `Blend` or a `Chamfer` node at `(id, place, scale)`, redistancing any
/// non-exact-distance operand via its Hermite-QEF surface (ADR-0035, Q31, ADR-0054).
fn blend_grid(
    walked: &Walked<'_>,
    joined: Joined<'_>,
    (id, place, scale): (NodeId, Place, f64),
    made: &mut Made,
    sheets: Option<&mut Sheets>,
) -> Result<LevelSet, EvalError> {
    let (graph, settings) = (walked.graph, &walked.wide);
    let mut kept_ops: [Option<Arc<offset::Shifted>>; 2] = [None, None];
    let mut pair = Vec::with_capacity(2);
    let Some((_, operands)) = joined.smooth() else {
        return Err(GraphError::UnknownNode(id).into());
    };
    for (slot, op_id) in operands.into_iter().enumerate() {
        let op = (op_id, place);
        let solid = made.handed(op)?;
        if graph.is_exact_distance(op_id) {
            pair.push(solid);
        } else {
            let hermite = operand_hermite(walked, op, solid.grid(), sheets.as_deref())?;
            let (dist, shifted) = offset::shift_blend(solid, &hermite, &settings.lattice())?;
            kept_ops[slot] = Some(Arc::new(shifted));
            pair.push(dist);
        }
    }
    if let Some(sheets) = sheets
        && kept_ops.iter().any(Option::is_some)
    {
        sheets.insert((id, place), Kept::BlendOperands(kept_ops));
    }
    let boolean = boolean(graph, joined, scale)?;
    let mut iter = pair.into_iter();
    let first = iter.next().ok_or(GraphError::UnknownNode(id))?;
    let second = iter.next().ok_or(GraphError::UnknownNode(id))?;
    Ok(csg::join(boolean, first, &second)?)
}

/// How `joined`, placed at `scale`, joins its parts: a difference's second taken out of
/// its first, an intersection's two intersected, a blend's and a chamfer's by [`smooth`].
///
/// # Errors
///
/// The graph's, finding a blend's radius or a chamfer's distances.
fn boolean(
    graph: &Graph,
    joined: Joined<'_>,
    scale: f64,
) -> Result<(Hard, Option<Join>), EvalError> {
    Ok(match smooth(graph, joined, scale)? {
        Some((operation, join)) => (operation, Some(join)),
        None if matches!(joined, Joined::Difference(_)) => (Hard::Difference, None),
        None => (Hard::Intersection, None),
    })
}

/// The tangents by a parameter, `by`, of [`smooth`]'s join's lengths, times the scale of
/// `placement`, which carries its own: a radius's and zero, or a bevel's c1's and c2's
/// (ADR-0055).
///
/// # Errors
///
/// The graph's.
pub(crate) fn smooth_tangent(
    graph: &Graph,
    joined: Joined<'_>,
    placement: &Placement,
    by: &Tangents,
) -> Result<[f64; 2], EvalError> {
    let scale = placement.scale_sens();
    let of = |v| -> Result<f64, EvalError> { Ok(scale.d * graph.number(v)? + scale.v * by.of(v)) };
    Ok(match joined {
        Joined::Difference(_) | Joined::Intersection(_) => [0.0; 2],
        Joined::Blend(b) => [of(b.radius())?, 0.0],
        Joined::Chamfer(c) => {
            let [c1, c2] = c.distances();
            [of(c1)?, of(c2)?]
        }
    })
}

/// A blend's or a chamfer's operation and join, its lengths times `scale`, as its operands'
/// distances are: a blend's rolling ball of its radius, a chamfer's bevel at its distances
/// (ADR-0035, ADR-0054); none for another join.
///
/// # Errors
///
/// The graph's, finding a blend's radius or a chamfer's distances.
pub(crate) fn smooth(
    graph: &Graph,
    joined: Joined<'_>,
    scale: f64,
) -> Result<Option<(Hard, Join)>, EvalError> {
    Ok(match joined {
        Joined::Difference(_) | Joined::Intersection(_) => None,
        Joined::Blend(b) => {
            Some((hard(b.operation()), Join::Round(scale * graph.number(b.radius())?)))
        }
        Joined::Chamfer(c) => {
            let [c1, c2] = c.distances();
            let bevel = Join::Bevel(scale * graph.number(c1)?, scale * graph.number(c2)?);
            Some((hard(c.operation()), bevel))
        }
    })
}

/// A blend's operation, as the grid operations take it.
pub(crate) const fn hard(operation: BlendOperation) -> Hard {
    match operation {
        BlendOperation::Union => Hard::Union,
        BlendOperation::Difference => Hard::Difference,
        BlendOperation::Intersection => Hard::Intersection,
    }
}

/// The grid of `meshed`, a TPMS's, a lattice's, a shell's, an offset's, an opening's or a
/// closing's, at the instance `(id, place)` and its scale, from its operand's in `made`; the
/// meshes it is valued from, a lattice having none, kept in `sheets` where they are asked for.
fn meshed_grid(
    walked: &Walked<'_>,
    meshed: Meshed<'_>,
    (id, place, scale): (NodeId, Place, f64),
    made: &mut Made,
    sheets: Option<&mut Sheets>,
) -> Result<LevelSet, EvalError> {
    let (graph, settings) = (walked.graph, &walked.wide);
    let sref = sheets.as_deref();
    let (grid, kept) = match meshed {
        Meshed::Tpms(t) => {
            let body = made.handed((t.body(), place))?;
            let (cut, field) =
                tpms::cut(id, body, (sheet(graph, t)?, walked.placement((id, place))?), settings)?;
            (cut, field.map(|f| Kept::Sheet(Arc::new(f))))
        }
        Meshed::Lattice(l) => {
            let body = made.handed((l.body(), place))?;
            (lattice::cut(id, body, &beams(graph, id, l)?, settings)?, None)
        }
        Meshed::Shell(s) => {
            let thickness = scale * graph.number(s.thickness())?;
            let op = (s.operand(), place);
            let solid = made.handed(op)?;
            let hermite = operand_hermite(walked, op, solid.grid(), sref)?;
            let (wall, hollow) = shell::hollow(solid, &hermite, thickness, &settings.lattice())?;
            (wall, Some(Kept::Hollow(Arc::new(hollow))))
        }
        Meshed::Offset(o) => {
            let distance = scale * graph.number(o.distance())?;
            let op = (o.operand(), place);
            let solid = made.handed(op)?;
            let hermite = operand_hermite(walked, op, solid.grid(), sref)?;
            let (out, shifted) = offset::shift(solid, &hermite, distance, &settings.lattice())?;
            (out, Some(Kept::Offset(Arc::new(shifted))))
        }
        Meshed::Opening(o) => {
            let r = scale * graph.number(o.radius())?;
            let args = ((id, (o.operand(), place)), (-r, r, "opening"));
            two_step_offset(walked, args, made, sref)?
        }
        Meshed::Closing(c) => {
            let r = scale * graph.number(c.radius())?;
            let args = ((id, (c.operand(), place)), (r, -r, "closing"));
            two_step_offset(walked, args, made, sref)?
        }
    };
    if let (Some(sheets), Some(kept)) = (sheets, kept) {
        sheets.insert((id, place), kept);
    }
    Ok(grid)
}

/// Builds the Hermite data of `operand`, an instance `walked`, on `grid` using `sheets`.
fn operand_hermite(
    walked: &Walked<'_>,
    operand: Instance,
    grid: &Grid<f32>,
    sheets: Option<&Sheets>,
) -> Result<brodo::hermite::Hermite, EvalError> {
    let empty = Sheets::new();
    let kept_ref = sheets.unwrap_or(&empty);
    let field = point::Pointwise::new(walked, operand, kept_ref, None)?;
    hermite::for_field(field, operand.0, Settings::DEFAULT_HERMITE_STEPS).make(grid, &walked.wide)
}

/// Evaluates a two-step morphological operation (`Opening` or `Closing`): first offset by `d1`,
/// rebuild Hermite-QEF on the intermediate result, then offset by `d2`.
fn two_step_offset(
    walked: &Walked<'_>,
    ((id, operand), (d1, d2, kind)): ((NodeId, Instance), (f64, f64, &'static str)),
    made: &mut Made,
    sheets: Option<&Sheets>,
) -> Result<(LevelSet, Option<Kept>), EvalError> {
    let settings = &walked.wide;
    let solid = made.handed(operand)?;
    let h1 = operand_hermite(walked, operand, solid.grid(), sheets)?;
    let (mid, shifted1) = offset::shift(solid, &h1, d1, &settings.lattice())?;
    let shifted1 = Arc::new(shifted1);
    let empty = Sheets::new();
    let kept_ref = sheets.unwrap_or(&empty);
    let field2 = point::Pointwise::new(walked, operand, kept_ref, None)?.with_offset(
        id,
        Arc::clone(&shifted1),
        kind,
        String::new(),
    );
    let h2 = hermite::for_field(field2, id, Settings::DEFAULT_HERMITE_STEPS)
        .make(mid.grid(), settings)?;
    let (out, shifted2) = offset::shift(mid, &h2, d2, &settings.lattice())?;
    Ok((out, Some(Kept::TwoStep(shifted1, Arc::new(shifted2)))))
}

/// The grids made so far, and each instance's users left.
struct Made {
    grids: BTreeMap<Instance, LevelSet>,
    uses: BTreeMap<Instance, usize>,
}

impl Made {
    /// The grid of `instance` for one of its users.
    fn handed(&mut self, instance: Instance) -> Result<LevelSet, EvalError> {
        take(&mut self.grids, &mut self.uses, instance)
    }

    /// The parts of the node `id` joined by `boolean`, in their order: each part joined with
    /// the last one held while both join as many parts, then what is held from the first
    /// on, so that each voxel is joined about log₂ n times.
    fn joined(
        &mut self,
        id: NodeId,
        boolean: (Hard, Option<Join>),
        parts: &[Instance],
    ) -> Result<LevelSet, EvalError> {
        let mut held: Vec<(LevelSet, u32)> = Vec::new();
        for part in parts {
            let mut item = (self.handed(*part)?, 0);
            while let Some((left, level)) = held.pop_if(|(_, level)| *level == item.1) {
                item = (csg::join(boolean, left, &item.0)?, level + 1);
            }
            held.push(item);
        }
        let mut held = held.into_iter().map(|(grid, _)| grid);
        let first = held.next().ok_or(GraphError::UnknownNode(id))?;
        Ok(held.try_fold(first, |grid, next| csg::join(boolean, grid, &next))?)
    }
}

/// A TPMS's parameters, as `graph`'s values come to.
pub(crate) fn sheet(graph: &Graph, t: &Tpms) -> Result<tpms::Sheet, EvalError> {
    let (period, thickness) = (graph.number(t.period())?, graph.number(t.thickness())?);
    Ok(tpms::Sheet { kind: t.kind(), period, thickness })
}

/// A lattice's parameters, the node `id`, as `graph`'s values come to.
pub(crate) fn beams<'g>(
    graph: &'g Graph,
    id: NodeId,
    l: &Lattice,
) -> Result<lattice::Beams<'g>, EvalError> {
    let radius = law::of(graph, l.radius())?;
    let slope = radius.slope_bound().ok_or(GraphError::InvalidParameter {
        node: id,
        parameter: "radius",
        requirement: Requirement::BoundedSlope,
    })?;
    let size = graph.number(l.size())?;
    Ok(lattice::Beams { cell: l.cell(), size, radius, lipschitz: 1.0 + slope })
}

/// The shape `node`, placed by `placement`, rasterized into its band: its distance at the
/// point mapped back, times the placement's scale.
fn rasterize_shape(
    graph: &Graph,
    (id, shape): (NodeId, Shape<'_>),
    placement: Placement,
    settings: &Settings,
) -> Result<Grid<f32>, EvalError> {
    let field = shape_field(graph, shape)?;
    let bounds = shape_box(shape, graph)?;
    let placed = placement.bounds(&bounds, settings.band_width());
    let phi = (|p| point::value_at(&field, placement, p), field.lipschitz());
    raster::rasterize(id, &placed, settings, phi)
}
