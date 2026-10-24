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
pub mod error;
mod raster;
pub mod scalar;
pub mod sdf;
pub mod settings;
mod transform;
pub mod unit;

pub use error::EvalError;
pub use scalar::Scalar;
pub use settings::Settings;
pub use unit::Unit;

use std::collections::{BTreeMap, BTreeSet};

use brodo::grid::Grid;
use brodo::meta::GridMeta;
use stampo_param::{
    Cylinder, Extrusion, FORMAT, Graph, GraphError, Node, NodeId, Revolution, graph_hash,
};

use crate::transform::Rotation;

/// A node to evaluate, turned about the z axis by an angle: the node, and the angle's bits.
type Instance = (NodeId, u64);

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
    let hash: String = graph_hash(graph, root)?.iter().map(|b| format!("{b:02x}")).collect();
    let extra = BTreeMap::from([
        ("stampo.format".to_owned(), FORMAT.to_string()),
        ("stampo.graph_hash".to_owned(), hash),
    ]);
    let meta = settings.meta(extra)?;
    Ok(Sdf { grid: sdf_grid(graph, root, settings)?, meta })
}

/// The narrow-band SDF of the node `root` of `graph`.
///
/// What is evaluated is a node turned by an angle: a pattern turns its operand once per
/// copy, a union passes its angle to its operands (ADR-0017). The instances `root` reaches
/// are evaluated in the order of their ids, each before every one that uses it; an
/// instance's grid is handed to its last user and copied for the others.
///
/// It fails as [`evaluate`] does, but for the metadata.
fn sdf_grid(graph: &Graph, root: NodeId, settings: &Settings) -> Result<Grid<f32>, EvalError> {
    let root = (root, 0.0_f64.to_bits());
    let mut uses = uses(graph, root)?;
    let mut grids = BTreeMap::new();
    let order: Vec<Instance> = uses.keys().copied().collect();
    for (id, bits) in order {
        let angle = f64::from_bits(bits);
        let node = graph.get(id)?;
        let grid = match node {
            Node::Cylinder(cylinder) => rasterize_cylinder(id, cylinder, angle, settings)?,
            Node::Extrusion(extrusion) => rasterize_extrusion(id, extrusion, angle, settings)?,
            Node::Revolution(revolution) => rasterize_revolution(id, revolution, angle, settings)?,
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
    take(&mut grids, &mut uses, root)
}

/// The instances a node turned by `angle` is the union of: its operands at the same angle,
/// or a pattern's copies of its operand.
fn parts(node: &Node, angle: f64) -> Vec<Instance> {
    match node {
        Node::Cylinder(_) | Node::Extrusion(_) | Node::Revolution(_) => Vec::new(),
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
fn uses(graph: &Graph, root: Instance) -> Result<BTreeMap<Instance, usize>, EvalError> {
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
    }
    Ok(uses)
}

/// The grid of `instance` for one of its uses: moved out at its last use, copied before.
fn take(
    grids: &mut BTreeMap<Instance, Grid<f32>>,
    uses: &mut BTreeMap<Instance, usize>,
    instance: Instance,
) -> Result<Grid<f32>, EvalError> {
    let missing = GraphError::UnknownNode(instance.0);
    let left = uses.get_mut(&instance).ok_or(missing.clone())?;
    *left = left.saturating_sub(1);
    let grid = if *left == 0 { grids.remove(&instance) } else { grids.get(&instance).cloned() };
    Ok(grid.ok_or(missing)?)
}

/// Rasterizes `phi`, a node's signed distance, with its box `bounds`, both turned by
/// `angle`.
fn rasterize_turned(
    id: NodeId,
    bounds: &raster::Bounds,
    angle: f64,
    settings: &Settings,
    phi: impl Fn([f64; 3]) -> f64 + Sync,
) -> Result<Grid<f32>, EvalError> {
    let rotation = Rotation::about_z(angle);
    raster::rasterize(id, &rotation.bounds(bounds), settings, |p| phi(rotation.invert(p)))
}

/// A cylinder turned by `angle`, rasterized into its band.
fn rasterize_cylinder(
    id: NodeId,
    cylinder: &Cylinder,
    angle: f64,
    settings: &Settings,
) -> Result<Grid<f32>, EvalError> {
    let band = settings.band_width();
    let (r, z_min, z_max) = (cylinder.radius(), cylinder.z_min(), cylinder.z_max());
    let reach = r + band;
    let bounds =
        raster::Bounds { lo: [-reach, -reach, z_min - band], hi: [reach, reach, z_max + band] };
    rasterize_turned(id, &bounds, angle, settings, |p| sdf::cylinder(p, r, z_min, z_max))
}

/// An extrusion turned by `angle`, rasterized into its band: its box is the profile's,
/// grown by the band.
fn rasterize_extrusion(
    id: NodeId,
    extrusion: &Extrusion,
    angle: f64,
    settings: &Settings,
) -> Result<Grid<f32>, EvalError> {
    let band = settings.band_width();
    let (profile, z_min, z_max) = (extrusion.profile(), extrusion.z_min(), extrusion.z_max());
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for vertex in profile {
        for ((l, h), c) in lo.iter_mut().zip(hi.iter_mut()).zip(vertex) {
            *l = l.min(*c);
            *h = h.max(*c);
        }
    }
    let bounds = raster::Bounds {
        lo: [lo[0] - band, lo[1] - band, z_min - band],
        hi: [hi[0] + band, hi[1] + band, z_max + band],
    };
    rasterize_turned(id, &bounds, angle, settings, |p| sdf::extrusion(p, profile, z_min, z_max))
}

/// A revolution turned by `angle`, rasterized into its band: its box reaches the profile's
/// largest ρ about the axis, and its range in z, grown by the band.
fn rasterize_revolution(
    id: NodeId,
    revolution: &Revolution,
    angle: f64,
    settings: &Settings,
) -> Result<Grid<f32>, EvalError> {
    let band = settings.band_width();
    let profile = revolution.profile();
    let (mut rho, mut z_min, mut z_max) = (0.0_f64, f64::INFINITY, f64::NEG_INFINITY);
    for [r, z] in profile {
        rho = rho.max(*r);
        z_min = z_min.min(*z);
        z_max = z_max.max(*z);
    }
    let reach = rho + band;
    let bounds =
        raster::Bounds { lo: [-reach, -reach, z_min - band], hi: [reach, reach, z_max + band] };
    rasterize_turned(id, &bounds, angle, settings, |p| sdf::revolution(p, profile))
}
