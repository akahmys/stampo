//! A cylinder as a solid, its faces exact (ARCHITECTURE.md §6): its circle swept up by its
//! height, arris's extrusion. Its faces, in the order of their names, are the bottom disc,
//! the side, a cylinder, and the top disc.

use arris::geom::ProfileLoop;
use arris::math::Point2;
use stampino_param::{Cylinder, Graph, NodeId};

use crate::error::BrepError;
use crate::extrusion;
use crate::kernel::Spec;

/// The cylinder `node` as a solid in millimetres, its lengths multiplied by `scale`.
pub(crate) fn solid(
    graph: &Graph,
    node: NodeId,
    cylinder: &Cylinder,
    scale: f64,
) -> Result<Spec, BrepError> {
    let [radius, z_min, z_max] = crate::lengths(
        graph,
        node,
        [cylinder.radius(), cylinder.z_min(), cylinder.z_max()],
        scale,
    )?;
    let circle = ProfileLoop::Circle { center: Point2::origin(), radius };
    extrusion::swept(node, circle, 1, [z_min, z_max])
}
