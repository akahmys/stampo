//! Evaluation of `stampino-param` shape graphs into SDFs, meshes and reports
//! (ARCHITECTURE.md §5).
//!
//! A graph is built of `stampino-param`'s nodes and evaluated with settings into an SDF and
//! its metadata (ARCHITECTURE.md §7):
//!
//! ```
//! use stampino::{Settings, Unit, evaluate};
//! use stampino_param::{Cylinder, Graph, Node};
//!
//! let mut graph = Graph::new();
//! let root = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
//! let settings = Settings::new(0.5, Settings::DEFAULT_BAND, Unit::Millimetre)?;
//! let sdf = evaluate(&graph, root, &settings)?;
//! assert_eq!(sdf.meta.unit, "mm");
//! // Voxel (0, 0, 10) has its centre at (0.25, 0.25, 5.25) mm, deep inside: the band's
//! // inner value, −3 voxels of 0.5 mm.
//! assert_eq!(sdf.grid.value_at([0, 0, 10])?, -1.5);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

/// brodo, at the revision stampino is built with, so that its types are the ones `evaluate`
/// returns.
pub use brodo;

mod bounds;
mod csg;
pub mod curve;
pub mod error;
mod field;
mod hermite;
mod instance;
pub mod law;
mod layers;
pub mod map;
pub mod mesh;
pub mod offset;
pub mod path;
mod point;
mod raster;
pub mod scalar;
mod scroll;
pub mod sdf;
pub mod settings;
pub mod source;
pub mod stl;
pub mod surface;
pub mod thickness;
mod tpms;
mod transform;
pub mod unit;

pub use error::EvalError;
pub use instance::{MAX_PLACEMENTS, Placements};
pub use mesh::{Mesh, surface_nets};
pub use offset::{closing, offset, opening};
pub use scalar::Scalar;
pub use settings::Settings;
pub use source::{Source, Sourced, evaluate_with_sources};
pub use stl::write_stl;
pub use thickness::thin_walls;
pub use transform::{Affine, copy_angle};
pub use unit::Unit;

use std::collections::BTreeMap;

use brodo::grid::Grid;
use brodo::meta::GridMeta;
use stampino_param::{FORMAT, Graph, GraphError, Node, NodeId, Tpms, graph_hash};

use crate::bounds::shape_bounds;
use crate::instance::{take, walked};
use crate::layers::{Layers, Tag};
use crate::transform::Placement;

pub(crate) use field::{Face, ShapeField, shape_field};
pub(crate) use instance::{Instance, Place, parts, uses};

/// Each TPMS instance's sheet field, kept from evaluation for Hermite data (ADR-0020).
pub(crate) type Sheets = BTreeMap<Instance, tpms::SheetField>;

/// An SDF evaluated, and its metadata.
#[derive(Debug, Clone)]
pub struct Sdf {
    /// The narrow-band SDF: leaves within the band, tiles inside it, the background outside.
    pub grid: Grid<f32>,
    /// Its metadata: named `sdf`, in the settings' unit and voxel size, voxel `i` at its
    /// centre, and in its free pairs the graph's hash (`stampino.graph_hash`, hex) and the
    /// canonical format's version (`stampino.format`).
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

/// The metadata of the SDF of `root`: the settings', with the graph's hash and format.
fn meta(graph: &Graph, root: NodeId, settings: &Settings) -> Result<GridMeta, EvalError> {
    let hash: String = graph_hash(graph, root)?.iter().map(|b| format!("{b:02x}")).collect();
    let extra = BTreeMap::from([
        ("stampino.format".to_owned(), FORMAT.to_string()),
        ("stampino.graph_hash".to_owned(), hash),
    ]);
    settings.meta(extra)
}

/// The narrow-band SDF of the node `root` of `graph`.
///
/// What is evaluated is a node turned by an angle: a pattern turns its operand once per
/// copy, a union passes its angle to its operands (ADR-0017). The instances `root` reaches
/// are evaluated in the order of their ids, each before every one that uses it; an
/// instance's grid is handed to its last user and copied for the others.
///
/// It fails as [`evaluate`] does, but for the metadata.
pub(crate) fn layers(
    graph: &Graph,
    root: NodeId,
    settings: &Settings,
    sourced: bool,
    mut sheets: Option<&mut Sheets>,
) -> Result<(Layers, Vec<Instance>, Placements), EvalError> {
    let (mut uses, mut placements) = walked(graph, (root, Place::ROOT), settings)?;
    let (mut grids, mut table) = (BTreeMap::new(), Vec::new());
    let order: Vec<Instance> = uses.keys().copied().collect();
    for (id, place) in order {
        let node = graph.get(id)?;
        let tag = tag(node, (id, place), sourced, &mut table)?;
        let grid = match node {
            Node::Curve(_)
            | Node::Law(_)
            | Node::MeridionalMap(_)
            | Node::OnMap(_)
            | Node::Ruled(_)
            | Node::Parameter(_)
            | Node::Formula(_) => return Err(EvalError::NotASolid { node: id }),
            Node::Cylinder(_)
            | Node::Extrusion(_)
            | Node::Revolution(_)
            | Node::Thickening(_)
            | Node::Scroll(_) => {
                rasterize_shape(graph, id, node, placements.placement(id, place)?, settings, tag)?
            }
            Node::Union(_)
            | Node::CircularPattern(_)
            | Node::LinearPattern(_)
            | Node::Composite(_)
            | Node::Difference(_)
            | Node::Intersection(_)
            | Node::Transform(_) => {
                let mut parts = parts(graph, id, node, place, &mut placements)?.into_iter();
                let first = parts.next().ok_or(GraphError::UnknownNode(id))?;
                let mut grid = take(&mut grids, &mut uses, first)?;
                for part in parts {
                    grid = csg::join(node, grid, &take(&mut grids, &mut uses, part)?)?;
                }
                grid
            }
            Node::Tpms(t) => {
                let body = take(&mut grids, &mut uses, (t.body(), place))?;
                let sheet = (sheet(graph, t)?, place.angle());
                let (cut, field) = tpms::cut(id, body, sheet, settings, tag)?;
                if let (Some(sheets), Some(field)) = (sheets.as_deref_mut(), field) {
                    sheets.insert((id, place), field);
                }
                cut
            }
        };
        grids.insert((id, place), grid);
    }
    Ok((take(&mut grids, &mut uses, (root, Place::ROOT))?, table, placements))
}

/// Whether the shape `node`, as `instance`, keeps its source, and under which number: its
/// place in `table`, from 1. Unions and patterns rasterize nothing of their own.
fn tag(
    node: &Node,
    instance: Instance,
    sourced: bool,
    table: &mut Vec<Instance>,
) -> Result<Tag, EvalError> {
    match node {
        Node::Union(_)
        | Node::CircularPattern(_)
        | Node::LinearPattern(_)
        | Node::Curve(_)
        | Node::Law(_)
        | Node::MeridionalMap(_)
        | Node::OnMap(_)
        | Node::Ruled(_)
        | Node::Parameter(_)
        | Node::Formula(_)
        | Node::Composite(_)
        | Node::Difference(_)
        | Node::Intersection(_)
        | Node::Transform(_) => Ok(Tag::Off),
        Node::Cylinder(_)
        | Node::Extrusion(_)
        | Node::Revolution(_)
        | Node::Thickening(_)
        | Node::Scroll(_)
        | Node::Tpms(_)
            if sourced =>
        {
            table.push(instance);
            Ok(Tag::On(u32::try_from(table.len()).map_err(|_| EvalError::MeshTooLarge)?))
        }
        Node::Cylinder(_)
        | Node::Extrusion(_)
        | Node::Revolution(_)
        | Node::Thickening(_)
        | Node::Scroll(_)
        | Node::Tpms(_) => Ok(Tag::Off),
    }
}

/// A TPMS's parameters, as `graph`'s values come to.
pub(crate) fn sheet(graph: &Graph, t: &Tpms) -> Result<tpms::Sheet, EvalError> {
    let (period, thickness) = (graph.number(t.period())?, graph.number(t.thickness())?);
    Ok(tpms::Sheet { kind: t.kind(), period, thickness })
}

/// The shape `node`, placed by `placement`, rasterized into its band: its distance at the
/// point mapped back, times the placement's scale.
fn rasterize_shape(
    graph: &Graph,
    id: NodeId,
    node: &Node,
    placement: Placement,
    settings: &Settings,
    tag: Tag,
) -> Result<Layers, EvalError> {
    let field = shape_field(graph, id, node)?;
    let bounds = shape_bounds(node, graph, settings)?.ok_or(GraphError::UnknownNode(id))?;
    let placed = placement.bounds(&bounds, settings.band_width());
    let scale = placement.scale();
    let phi = (|p| field.at(placement.invert(p)).map(|d| scale * d), field.lipschitz());
    raster::rasterize(id, &placed, settings, phi, tag)
}
