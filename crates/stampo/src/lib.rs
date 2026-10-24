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

/// brodo, at the revision stampo is built with, so that its types are the ones `evaluate`
/// returns.
pub use brodo;

mod csg;
pub mod curve;
pub mod error;
mod layers;
pub mod mesh;
mod raster;
pub mod scalar;
pub mod sdf;
pub mod settings;
pub mod source;
pub mod stl;
pub mod thickness;
mod transform;
pub mod unit;

pub use error::EvalError;
pub use mesh::{Mesh, surface_nets};
pub use scalar::Scalar;
pub use settings::Settings;
pub use source::{Source, Sourced, evaluate_with_sources};
pub use stl::write_stl;
pub use thickness::thin_walls;
pub use unit::Unit;

use std::collections::{BTreeMap, BTreeSet};

use brodo::grid::Grid;
use brodo::meta::GridMeta;
use stampo_param::{FORMAT, Graph, GraphError, Node, NodeId, graph_hash};

use crate::layers::{Layers, Tag};
use crate::transform::Rotation;

/// A node to evaluate, turned about the z axis by an angle: the node, and the angle's bits.
pub(crate) type Instance = (NodeId, u64);

/// An SDF evaluated, and its metadata.
#[derive(Debug, Clone)]
pub struct Sdf {
    /// The narrow-band SDF: leaves within the band, tiles inside it, the background outside.
    pub grid: Grid<f32>,
    /// Its metadata: named `sdf`, in the settings' unit and voxel size, voxel `i` at its
    /// centre, and in its free pairs the graph's hash (`stampo.graph_hash`, hex) and the
    /// canonical format's version (`stampo.format`).
    pub meta: GridMeta,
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
    Ok(Sdf { grid: layers(graph, root, settings, false)?.0.sdf, meta })
}

/// The metadata of the SDF of `root`: the settings', with the graph's hash and format.
fn meta(graph: &Graph, root: NodeId, settings: &Settings) -> Result<GridMeta, EvalError> {
    let hash: String = graph_hash(graph, root)?.iter().map(|b| format!("{b:02x}")).collect();
    let extra = BTreeMap::from([
        ("stampo.format".to_owned(), FORMAT.to_string()),
        ("stampo.graph_hash".to_owned(), hash),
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
) -> Result<(Layers, Vec<Instance>), EvalError> {
    let root = (root, 0.0_f64.to_bits());
    let mut uses = uses(graph, root, settings)?;
    within_budget(graph, &uses, settings)?;
    let (mut grids, mut table) = (BTreeMap::new(), Vec::new());
    let order: Vec<Instance> = uses.keys().copied().collect();
    for (id, bits) in order {
        let angle = f64::from_bits(bits);
        let node = graph.get(id)?;
        let tag = tag(node, (id, bits), sourced, &mut table)?;
        let grid = match node {
            Node::Curve(_) => return Err(EvalError::NotASolid { node: id }),
            Node::Cylinder(c) => {
                let (r, z_min, z_max) = (c.radius(), c.z_min(), c.z_max());
                rasterize_turned(id, node, angle, settings, tag, |p| {
                    sdf::cylinder(p, r, z_min, z_max)
                })?
            }
            Node::Extrusion(e) => {
                let (profile, z_min, z_max) = (e.profile(), e.z_min(), e.z_max());
                let phi = |p| sdf::extrusion(p, profile, z_min, z_max);
                rasterize_turned(id, node, angle, settings, tag, phi)?
            }
            Node::Revolution(r) => {
                let profile = r.profile();
                rasterize_turned(id, node, angle, settings, tag, |p| sdf::revolution(p, profile))?
            }
            Node::Union(_) | Node::CircularPattern(_) => {
                let mut parts = parts(node, angle).into_iter();
                let first = parts.next().ok_or(GraphError::UnknownNode(id))?;
                let mut grid = take(&mut grids, &mut uses, first)?;
                for part in parts {
                    grid = csg::union(grid, &take(&mut grids, &mut uses, part)?)?;
                }
                grid
            }
        };
        grids.insert((id, bits), grid);
    }
    Ok((take(&mut grids, &mut uses, root)?, table))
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
        Node::Union(_) | Node::CircularPattern(_) | Node::Curve(_) => Ok(Tag::Off),
        Node::Cylinder(_) | Node::Extrusion(_) | Node::Revolution(_) if sourced => {
            table.push(instance);
            Ok(Tag::On(u32::try_from(table.len()).map_err(|_| EvalError::MeshTooLarge)?))
        }
        Node::Cylinder(_) | Node::Extrusion(_) | Node::Revolution(_) => Ok(Tag::Off),
    }
}

/// The instances a node turned by `angle` is the union of: its operands at the same angle,
/// or a pattern's copies of its operand.
fn parts(node: &Node, angle: f64) -> Vec<Instance> {
    match node {
        Node::Cylinder(_) | Node::Extrusion(_) | Node::Revolution(_) | Node::Curve(_) => Vec::new(),
        Node::Union(union) => union.operands().iter().map(|id| (*id, angle.to_bits())).collect(),
        Node::CircularPattern(pattern) => (0..pattern.count())
            .map(|k| {
                (pattern.operand(), transform::copy_angle(angle, k, pattern.count()).to_bits())
            })
            .collect(),
    }
}

/// How many times each instance `root` reaches is used: once by `root`'s caller, and once
/// per place it appears among the parts of an instance reached. Walked with a stack.
///
/// Patterns nest, so instances multiply; each costs at least one region, so the walk stops
/// as soon as there are more than the settings' budget, before it is finished (TESTING.md
/// T10).
fn uses(
    graph: &Graph,
    root: Instance,
    settings: &Settings,
) -> Result<BTreeMap<Instance, usize>, EvalError> {
    let mut uses = BTreeMap::from([(root, 1)]);
    let mut seen = BTreeSet::from([root]);
    let mut stack = vec![root];
    while let Some((id, bits)) = stack.pop() {
        for part in parts(graph.get(id)?, f64::from_bits(bits)) {
            *uses.entry(part).or_insert(0) += 1;
            if seen.insert(part) {
                stack.push(part);
            }
        }
        let instances = u64::try_from(seen.len()).unwrap_or(u64::MAX);
        if instances > settings.max_regions() {
            let most = settings.max_regions();
            return Err(EvalError::OverBudget { node: id, regions: instances, most });
        }
    }
    Ok(uses)
}

/// The grid of `instance` for one of its uses: moved out at its last use, copied before.
fn take(
    grids: &mut BTreeMap<Instance, Layers>,
    uses: &mut BTreeMap<Instance, usize>,
    instance: Instance,
) -> Result<Layers, EvalError> {
    let missing = GraphError::UnknownNode(instance.0);
    let left = uses.get_mut(&instance).ok_or(missing.clone())?;
    *left = left.saturating_sub(1);
    let grid = if *left == 0 { grids.remove(&instance) } else { grids.get(&instance).cloned() };
    Ok(grid.ok_or(missing)?)
}

/// Refuses, before anything is allocated, an evaluation whose shapes would consider more
/// leaf-sized regions in all than the settings allow: each shape instance counted once, in
/// its turned box, as rasterizing it would.
fn within_budget(
    graph: &Graph,
    uses: &BTreeMap<Instance, usize>,
    settings: &Settings,
) -> Result<(), EvalError> {
    let mut regions = 0_u64;
    for (id, bits) in uses.keys() {
        let Some(bounds) = shape_bounds(graph.get(*id)?, settings) else {
            continue;
        };
        let turned = Rotation::about_z(f64::from_bits(*bits)).bounds(&bounds);
        regions = regions.saturating_add(raster::region_count(*id, &turned, settings)?);
        if regions > settings.max_regions() {
            return Err(EvalError::OverBudget { node: *id, regions, most: settings.max_regions() });
        }
    }
    Ok(())
}

/// The box outside which a shape's distance is at least the band's half-width, unturned;
/// none for a union or a pattern, which rasterize nothing of their own.
fn shape_bounds(node: &Node, settings: &Settings) -> Option<raster::Bounds> {
    let band = settings.band_width();
    let (lo, hi, z_min, z_max) = match node {
        Node::Cylinder(c) => ([-c.radius(); 2], [c.radius(); 2], c.z_min(), c.z_max()),
        Node::Extrusion(e) => {
            let (lo, hi) = profile_box(e.profile());
            (lo, hi, e.z_min(), e.z_max())
        }
        Node::Revolution(r) => {
            let ([_, z_min], [rho, z_max]) = profile_box(r.profile());
            let rho = rho.max(0.0);
            ([-rho; 2], [rho; 2], z_min, z_max)
        }
        Node::Union(_) | Node::CircularPattern(_) | Node::Curve(_) => return None,
    };
    Some(raster::Bounds {
        lo: [lo[0] - band, lo[1] - band, z_min - band],
        hi: [hi[0] + band, hi[1] + band, z_max + band],
    })
}

/// The smallest and largest of a profile's coordinates, each axis apart.
fn profile_box(profile: &[[f64; 2]]) -> ([f64; 2], [f64; 2]) {
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for vertex in profile {
        for ((l, h), c) in lo.iter_mut().zip(hi.iter_mut()).zip(vertex) {
            *l = l.min(*c);
            *h = h.max(*c);
        }
    }
    (lo, hi)
}

/// Rasterizes `phi`, the signed distance of the shape `node`, in its box, both turned by
/// `angle`.
fn rasterize_turned(
    id: NodeId,
    node: &Node,
    angle: f64,
    settings: &Settings,
    tag: Tag,
    phi: impl Fn([f64; 3]) -> f64 + Sync,
) -> Result<Layers, EvalError> {
    let bounds = shape_bounds(node, settings).ok_or(GraphError::UnknownNode(id))?;
    let rotation = Rotation::about_z(angle);
    raster::rasterize(id, &rotation.bounds(&bounds), settings, |p| phi(rotation.invert(p)), tag)
}
