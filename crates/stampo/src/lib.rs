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

mod band;
mod bounds;
pub mod curve;
pub mod error;
mod field;
mod foot;
mod grid;
mod hermite;
mod instance;
mod lattice;
pub mod law;
pub mod map;
pub mod mass;
pub mod mesh;
pub mod named;
pub mod path;
mod point;
mod qef;
mod raster;
mod reach;
mod scroll;
pub mod sdf;
mod sens;
pub mod settings;
pub mod slope;
pub mod source;
pub mod stl;
pub mod surface;
pub mod sweep;
pub mod thickness;
mod tpms;
mod transform;
pub mod visibility;
pub mod voids;

pub use grid::{scalar, vector};

pub use error::EvalError;
pub use instance::{MAX_PLACEMENTS, Placements};
pub use mass::{MassProperties, mass_properties, surface_area};
pub use mesh::{Mesh, surface_nets};
pub use named::{FaceNames, NamedMesh, faces_at, named_mesh};
pub use point::MAX_PATH;
pub use qef::{dual_contouring, redistance};
pub use scalar::Scalar;
pub use settings::Settings;
pub use slope::{Facet, area_between, facets};
pub use source::{Source, Sourced, evaluate_with_sources};
pub use stampo_param::Unit;
pub use stl::write_stl;
pub use thickness::{ThicknessField, thickness_field, thin_walls};
pub use transform::{Affine, copy_angle, sin_cos};
pub use visibility::Visibility;
pub use voids::{Void, closed_voids};

use std::collections::BTreeMap;
use std::sync::Arc;

use brodo::grid::Grid;
use brodo::meta::GridMeta;
use stampo_param::{
    BlendOperation, FORMAT, Graph, GraphError, Joined, Lattice, Meshed, Node, NodeId, Requirement,
    Role, Shape, Tangents, Tpms, graph_hash,
};

use crate::bounds::shape_box;
use crate::grid::csg::{self, Hard, Join};
use crate::grid::layers::{Layers, Tag};
use crate::grid::{offset, shell};
use crate::instance::{take, walked};
use crate::transform::Placement;

pub(crate) use field::{Face, ShapeField, shape_field, shape_field_by};
pub(crate) use instance::{Instance, Place, parts, uses};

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
    let grid = layers(graph, root, settings, false, keep.then_some(&mut sheets))?.0.sdf;
    let asked = hermite::asked(graph, root, settings, sheets)?;
    let hermite = asked.map(|asked| asked.make(&grid, settings)).transpose()?;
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
/// or moves a part it is not carried through, naming the part;
/// [`EvalError::PointNotFinite`] for the first point with a coordinate not finite, before
/// anything is evaluated.
pub fn sensitivity(
    graph: &Graph,
    root: NodeId,
    settings: &Settings,
    parameter: NodeId,
    points: &[[f64; 3]],
) -> Result<Vec<Sensitivity>, EvalError> {
    finite_points(points)?;
    let tangents = Arc::new(graph.tangents(parameter)?);
    let sheets = kept_meshes(graph, root, settings)?;
    let field = point::Pointwise::by(graph, root, settings, sheets, tangents)?;
    points
        .iter()
        .map(|p| Ok(Sensitivity { value: field.plain(*p)?, derivative: field.sensitivity(*p)? }))
        .collect()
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

/// The narrow-band SDF of the node `root` of `graph`.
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
pub(crate) fn layers(
    graph: &Graph,
    root: NodeId,
    settings: &Settings,
    sourced: bool,
    sheets: Option<&mut Sheets>,
) -> Result<(Layers, Vec<Instance>, Placements), EvalError> {
    let wide = band::widened(graph, root, settings)?;
    let (layers, table, placements) = joined_layers(graph, root, &wide, sourced, sheets)?;
    if wide.band() == settings.band() {
        return Ok((layers, table, placements));
    }
    Ok((band::narrowed(&layers, settings)?, table, placements))
}

/// The layers of `root` at the band of `settings`, as [`layers`] describes.
fn joined_layers(
    graph: &Graph,
    root: NodeId,
    settings: &Settings,
    sourced: bool,
    sheets: Option<&mut Sheets>,
) -> Result<(Layers, Vec<Instance>, Placements), EvalError> {
    let (uses, mut placements) = walked(graph, (root, Place::ROOT), settings)?;
    let order: Vec<Instance> = uses.keys().copied().collect();
    lattice_points(graph, &order, sheets.is_some())?;
    let needs_sheets = needs_kept_sheets(graph, &order);
    let mut local_sheets = Sheets::new();
    let mut sheets = match sheets {
        Some(ext) => Some(ext),
        None if needs_sheets => Some(&mut local_sheets),
        None => None,
    };
    let mut made = Made { grids: BTreeMap::new(), uses };
    let mut table = Vec::new();
    for (id, place) in order {
        let node = graph.get(id)?;
        let tag = tag(node, (id, place), sourced, &mut table)?;
        let placement = placements.placement(id, place)?;
        let grid = match node.role() {
            Role::Other(_) => return Err(EvalError::NotASolid { node: id }),
            Role::Shape(shape) => rasterize_shape(graph, (id, shape), placement, settings, tag)?,
            Role::Placed(_) => {
                let parts = parts(graph, id, node, place, &mut placements)?;
                made.joined(id, csg::Boolean::Union, parts)?
            }
            Role::Joined(joined @ (Joined::Blend(_) | Joined::Chamfer(_))) => {
                let at = (id, place, placement.scale());
                let sheets = sheets.as_deref_mut();
                blend_grid(graph, joined, at, &placements, &mut made, settings, sheets)?
            }
            Role::Joined(joined) => {
                let parts = parts(graph, id, node, place, &mut placements)?;
                made.joined(id, boolean(graph, joined, placement.scale())?, parts)?
            }
            Role::Meshed(meshed) => {
                let at = (id, place, placement.scale());
                meshed_grid(
                    graph,
                    meshed,
                    at,
                    &placements,
                    &mut made,
                    (settings, tag),
                    sheets.as_deref_mut(),
                )?
            }
        };
        made.grids.insert((id, place), grid);
    }
    Ok((made.handed((root, Place::ROOT))?, table, placements))
}

/// The meshes the pointwise field of `root` is valued from: a TPMS's sheet, a shell's, an
/// offset's, an opening's or a closing's surface, a blend's or a chamfer's redistanced
/// operand. The budgets are checked first, as evaluation checks them; the grid, which the
/// pointwise field never reads, is evaluated only where an instance needs a mesh kept
/// (ADR-0055): a pattern of 10 000 cylinders took 3.85 s and 2.23 GB for one point with it,
/// 0.24 s and 0.03 GB without (`boundary.py d3 10000`, 2026-12-10).
pub(crate) fn kept_meshes(
    graph: &Graph,
    root: NodeId,
    settings: &Settings,
) -> Result<Sheets, EvalError> {
    let wide = band::widened(graph, root, settings)?;
    let (uses, _) = walked(graph, (root, Place::ROOT), &wide)?;
    let order: Vec<Instance> = uses.keys().copied().collect();
    let meshed =
        order.iter().any(|(id, _)| matches!(graph.get(*id).map(Node::role), Ok(Role::Meshed(_))));
    let mut sheets = Sheets::new();
    if meshed || needs_kept_sheets(graph, &order) {
        layers(graph, root, settings, false, Some(&mut sheets))?;
    }
    Ok(sheets)
}

/// Refuses, before any grid is made, an evaluation that would ask a point of a field through
/// a lattice (ADR-0059): of the root's where `asked`, its sheets kept for its points, and of
/// each operand whose Hermite data a shell, an offset, an opening, a closing, a blend or a
/// chamfer takes. The lattice's grid had been made first, near the budget's most (ADR-0043).
fn lattice_points(graph: &Graph, order: &[Instance], asked: bool) -> Result<(), EvalError> {
    // Each node's lattice at or below it, its operands having lower ids.
    let mut through: BTreeMap<NodeId, NodeId> = BTreeMap::new();
    for (id, _) in order {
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

/// Whether any instance in `order` needs `Sheets` populated during evaluation.
fn needs_kept_sheets(graph: &Graph, order: &[Instance]) -> bool {
    order.iter().any(|(id, _)| match graph.get(*id) {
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
    graph: &Graph,
    joined: Joined<'_>,
    (id, place, scale): (NodeId, Place, f64),
    placements: &Placements,
    made: &mut Made,
    settings: &Settings,
    sheets: Option<&mut Sheets>,
) -> Result<Layers, EvalError> {
    let mut kept_ops: [Option<Arc<offset::Shifted>>; 2] = [None, None];
    let mut layers_pair = Vec::with_capacity(2);
    let Some((_, operands)) = joined.smooth() else {
        return Err(GraphError::UnknownNode(id).into());
    };
    for (slot, op_id) in operands.into_iter().enumerate() {
        let op = (op_id, place);
        let solid = made.handed(op)?;
        if graph.is_exact_distance(op_id) {
            layers_pair.push(solid);
        } else {
            let hermite =
                operand_hermite(graph, op, &solid.sdf, placements, settings, sheets.as_deref())?;
            let (dist, shifted) = offset::shift_blend(solid, &hermite, &settings.lattice())?;
            kept_ops[slot] = Some(Arc::new(shifted));
            layers_pair.push(dist);
        }
    }
    if let Some(sheets) = sheets
        && kept_ops.iter().any(Option::is_some)
    {
        sheets.insert((id, place), Kept::BlendOperands(kept_ops));
    }
    let boolean = boolean(graph, joined, scale)?;
    let mut iter = layers_pair.into_iter();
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
fn boolean(graph: &Graph, joined: Joined<'_>, scale: f64) -> Result<csg::Boolean, EvalError> {
    Ok(match smooth(graph, joined, scale)? {
        Some((operation, join)) => csg::Boolean::Blend(operation, join),
        None if matches!(joined, Joined::Difference(_)) => csg::Boolean::Difference,
        None => csg::Boolean::Intersection,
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

/// A TPMS's or a shell's grid, the node `node` at the instance and scale `at`, from its
/// operand's in `made`; its mesh kept in `sheets` where they are asked for.
fn meshed_grid(
    graph: &Graph,
    meshed: Meshed<'_>,
    (id, place, scale): (NodeId, Place, f64),
    placements: &Placements,
    made: &mut Made,
    (settings, tag): (&Settings, Tag),
    sheets: Option<&mut Sheets>,
) -> Result<Layers, EvalError> {
    let sref = sheets.as_deref();
    let (grid, kept) = match meshed {
        Meshed::Tpms(t) => {
            let body = made.handed((t.body(), place))?;
            let (cut, field) =
                tpms::cut(id, body, (sheet(graph, t)?, place.angle()), settings, tag)?;
            (cut, field.map(|f| Kept::Sheet(Arc::new(f))))
        }
        Meshed::Lattice(l) => {
            let body = made.handed((l.body(), place))?;
            (lattice::cut(id, body, &beams(graph, id, l)?, settings, tag)?, None)
        }
        Meshed::Shell(s) => {
            let thickness = scale * graph.number(s.thickness())?;
            let op = (s.operand(), place);
            let solid = made.handed(op)?;
            let hermite = operand_hermite(graph, op, &solid.sdf, placements, settings, sref)?;
            let (wall, hollow) =
                shell::hollow(solid, &hermite, thickness, &settings.lattice(), tag)?;
            (wall, Some(Kept::Hollow(Arc::new(hollow))))
        }
        Meshed::Offset(o) => {
            let distance = scale * graph.number(o.distance())?;
            let op = (o.operand(), place);
            let solid = made.handed(op)?;
            let hermite = operand_hermite(graph, op, &solid.sdf, placements, settings, sref)?;
            let (out, shifted) =
                offset::shift(solid, &hermite, distance, &settings.lattice(), tag)?;
            (out, Some(Kept::Offset(Arc::new(shifted))))
        }
        Meshed::Opening(o) => {
            let r = scale * graph.number(o.radius())?;
            let args = ((id, (o.operand(), place)), (-r, r, "opening"));
            two_step_offset(graph, args, placements, made, (settings, tag), sref)?
        }
        Meshed::Closing(c) => {
            let r = scale * graph.number(c.radius())?;
            let args = ((id, (c.operand(), place)), (r, -r, "closing"));
            two_step_offset(graph, args, placements, made, (settings, tag), sref)?
        }
    };
    if let (Some(sheets), Some(kept)) = (sheets, kept) {
        sheets.insert((id, place), kept);
    }
    Ok(grid)
}

/// Builds the Hermite data of `operand` on `grid` using `placements` and `sheets`.
fn operand_hermite(
    graph: &Graph,
    operand: Instance,
    grid: &Grid<f32>,
    placements: &Placements,
    settings: &Settings,
    sheets: Option<&Sheets>,
) -> Result<brodo::hermite::Hermite, EvalError> {
    let empty = Sheets::new();
    let kept_ref = sheets.unwrap_or(&empty);
    let field = point::Pointwise::for_instance(graph, operand, placements, settings, kept_ref)?;
    hermite::for_field(field, operand.0, Settings::DEFAULT_HERMITE_STEPS).make(grid, settings)
}

/// Evaluates a two-step morphological operation (`Opening` or `Closing`): first offset by `d1`,
/// rebuild Hermite-QEF on the intermediate result, then offset by `d2`.
fn two_step_offset(
    graph: &Graph,
    ((id, operand), (d1, d2, kind)): ((NodeId, Instance), (f64, f64, &'static str)),
    placements: &Placements,
    made: &mut Made,
    (settings, tag): (&Settings, Tag),
    sheets: Option<&Sheets>,
) -> Result<(Layers, Option<Kept>), EvalError> {
    let solid = made.handed(operand)?;
    let empty = Sheets::new();
    let kept_ref = sheets.unwrap_or(&empty);
    let field1 = point::Pointwise::for_instance(graph, operand, placements, settings, kept_ref)?;
    let h1 = hermite::for_field(field1, operand.0, Settings::DEFAULT_HERMITE_STEPS)
        .make(&solid.sdf, settings)?;
    let (mid, shifted1) = offset::shift(solid, &h1, d1, &settings.lattice(), tag)?;
    let shifted1 = Arc::new(shifted1);
    let field2 = point::Pointwise::for_instance(graph, operand, placements, settings, kept_ref)?
        .with_offset(id, Arc::clone(&shifted1), kind, String::new());
    let h2 =
        hermite::for_field(field2, id, Settings::DEFAULT_HERMITE_STEPS).make(&mid.sdf, settings)?;
    let (out, shifted2) = offset::shift(mid, &h2, d2, &settings.lattice(), tag)?;
    Ok((out, Some(Kept::TwoStep(shifted1, Arc::new(shifted2)))))
}

/// The grids made so far, and each instance's users left.
struct Made {
    grids: BTreeMap<Instance, Layers>,
    uses: BTreeMap<Instance, usize>,
}

impl Made {
    /// The grid of `instance` for one of its users.
    fn handed(&mut self, instance: Instance) -> Result<Layers, EvalError> {
        take(&mut self.grids, &mut self.uses, instance)
    }

    /// The parts of the node `id` joined by `boolean`, in their order: each part joined with
    /// the last one held while both join as many parts, then what is held from the first
    /// on, so that each voxel is joined about log₂ n times.
    fn joined(
        &mut self,
        id: NodeId,
        boolean: csg::Boolean,
        parts: Vec<Instance>,
    ) -> Result<Layers, EvalError> {
        let mut held: Vec<(Layers, u32)> = Vec::new();
        for part in parts {
            let mut item = (self.handed(part)?, 0);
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

/// Whether the shape `node`, as `instance`, keeps its source, and under which number: its
/// place in `table`, from 1. Unions and patterns rasterize nothing of their own.
fn tag(
    node: &Node,
    instance: Instance,
    sourced: bool,
    table: &mut Vec<Instance>,
) -> Result<Tag, EvalError> {
    match node.role() {
        Role::Shape(_) | Role::Meshed(_) if sourced => {
            table.push(instance);
            Ok(Some(u32::try_from(table.len()).map_err(|_| EvalError::MeshTooLarge)?))
        }
        Role::Shape(_) | Role::Meshed(_) | Role::Placed(_) | Role::Joined(_) | Role::Other(_) => {
            Ok(None)
        }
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
    tag: Tag,
) -> Result<Layers, EvalError> {
    let field = shape_field(graph, shape)?;
    let bounds = shape_box(shape, graph, settings)?;
    let placed = placement.bounds(&bounds, settings.band_width());
    let phi = (|p| point::value_at(&field, placement, p), field.lipschitz());
    raster::rasterize(id, &placed, settings, phi, tag)
}
