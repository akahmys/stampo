//! Evaluation of `stampo-param` shape graphs into SDFs, meshes and reports
//! (ARCHITECTURE.md §5).

mod csg;
pub mod error;
mod raster;
pub mod scalar;
pub mod sdf;
pub mod settings;

pub use error::EvalError;
pub use scalar::Scalar;
pub use settings::Settings;

use std::collections::{BTreeMap, BTreeSet};

use brodo::grid::Grid;
use stampo_param::{Cylinder, Extrusion, Graph, GraphError, Node, NodeId};

/// Evaluates the node `root` of `graph` into a narrow-band SDF (ARCHITECTURE.md §5.1,
/// ADR-0016): leaves within the band, tiles inside it, the background outside.
///
/// The nodes `root` reaches are evaluated in the order of their ids, each before every node
/// that refers to it; a node's grid is handed to its last user and copied for the others.
///
/// # Errors
///
/// [`EvalError::Graph`] if `graph` holds no node `root`; [`EvalError::OutOfRange`] if a
/// node's band reaches beyond brodo's voxel coordinates; brodo's errors from building the
/// grids.
pub fn evaluate(graph: &Graph, root: NodeId, settings: &Settings) -> Result<Grid<f32>, EvalError> {
    let mut uses = uses(graph, root)?;
    let mut grids = BTreeMap::new();
    let order: Vec<NodeId> = uses.keys().copied().collect();
    for id in order {
        let grid = match graph.get(id)? {
            Node::Cylinder(cylinder) => rasterize_cylinder(id, cylinder, settings)?,
            Node::Extrusion(extrusion) => rasterize_extrusion(id, extrusion, settings)?,
            Node::Union(union) => {
                let mut operands = union.operands().iter();
                let first = operands.next().ok_or(GraphError::UnknownNode(id))?;
                let mut grid = take(&mut grids, &mut uses, *first)?;
                for operand in operands {
                    grid = csg::union(grid, &take(&mut grids, &mut uses, *operand)?)?;
                }
                grid
            }
        };
        grids.insert(id, grid);
    }
    take(&mut grids, &mut uses, root)
}

/// How many times each node `root` reaches is used: once by `root`'s caller, and once per
/// place it appears among the operands of a node reached. Walked with a stack.
fn uses(graph: &Graph, root: NodeId) -> Result<BTreeMap<NodeId, usize>, EvalError> {
    let mut uses = BTreeMap::from([(root, 1)]);
    let mut seen = BTreeSet::from([root]);
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        for operand in graph.get(id)?.operands() {
            *uses.entry(*operand).or_insert(0) += 1;
            if seen.insert(*operand) {
                stack.push(*operand);
            }
        }
    }
    Ok(uses)
}

/// The grid of `id` for one of its uses: moved out at its last use, copied before.
fn take(
    grids: &mut BTreeMap<NodeId, Grid<f32>>,
    uses: &mut BTreeMap<NodeId, usize>,
    id: NodeId,
) -> Result<Grid<f32>, EvalError> {
    let left = uses.get_mut(&id).ok_or(GraphError::UnknownNode(id))?;
    *left = left.saturating_sub(1);
    let grid = if *left == 0 { grids.remove(&id) } else { grids.get(&id).cloned() };
    Ok(grid.ok_or(GraphError::UnknownNode(id))?)
}

/// A cylinder rasterized into its band.
fn rasterize_cylinder(
    id: NodeId,
    cylinder: &Cylinder,
    settings: &Settings,
) -> Result<Grid<f32>, EvalError> {
    let band = settings.band_width();
    let (r, z_min, z_max) = (cylinder.radius(), cylinder.z_min(), cylinder.z_max());
    let reach = r + band;
    let bounds =
        raster::Bounds { lo: [-reach, -reach, z_min - band], hi: [reach, reach, z_max + band] };
    raster::rasterize(id, &bounds, settings, |p| sdf::cylinder(p, r, z_min, z_max))
}

/// An extrusion rasterized into its band: its box is the profile's, grown by the band.
fn rasterize_extrusion(
    id: NodeId,
    extrusion: &Extrusion,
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
    raster::rasterize(id, &bounds, settings, |p| sdf::extrusion(p, profile, z_min, z_max))
}
