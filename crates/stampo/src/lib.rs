//! Evaluation of `stampo-param` shape graphs into SDFs, meshes and reports
//! (ARCHITECTURE.md §5).

pub mod error;
mod raster;
pub mod scalar;
pub mod sdf;
pub mod settings;

pub use error::EvalError;
pub use scalar::Scalar;
pub use settings::Settings;

use brodo::grid::Grid;
use stampo_param::{Graph, Node, NodeId};

/// Evaluates the node `root` of `graph` into a narrow-band SDF (ARCHITECTURE.md §5.1,
/// ADR-0016): leaves within the band, tiles inside it, the background outside.
///
/// # Errors
///
/// [`EvalError::Graph`] if `graph` holds no node `root`; [`EvalError::OutOfRange`] if the
/// node's band reaches beyond brodo's voxel coordinates; brodo's errors from building the
/// grid.
pub fn evaluate(graph: &Graph, root: NodeId, settings: &Settings) -> Result<Grid<f32>, EvalError> {
    let band = settings.band_width();
    match graph.get(root)? {
        Node::Cylinder(cylinder) => {
            let (r, z_min, z_max) = (cylinder.radius(), cylinder.z_min(), cylinder.z_max());
            let reach = r + band;
            let bounds = raster::Bounds {
                lo: [-reach, -reach, z_min - band],
                hi: [reach, reach, z_max + band],
            };
            raster::rasterize(root, &bounds, settings, |p| sdf::cylinder(p, r, z_min, z_max))
        }
    }
}
