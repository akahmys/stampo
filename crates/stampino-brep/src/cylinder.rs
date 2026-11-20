//! A cylinder as a solid, its faces exact (ARCHITECTURE.md §6): its circle swept up by its
//! height, arris's extrusion. Its faces, in the order of their names, are the bottom disc,
//! the side, a cylinder, and the top disc.

use arris::geom::ProfileLoop;
use arris::math::Point2;
use stampino_param::{Cylinder, Graph, NodeId};

use crate::Numbered;
use crate::error::BrepError;
use crate::extrusion;

/// The cylinder `node` as a solid in millimetres, its lengths multiplied by `scale`, each
/// face with its number among the shape's faces as the SDF numbers them: the side 0, the
/// bottom 1 and the top 2.
pub(crate) fn solid(
    graph: &Graph,
    node: NodeId,
    cylinder: &Cylinder,
    scale: f64,
) -> Result<Numbered, BrepError> {
    let [radius, z_min, z_max] = crate::lengths(
        graph,
        node,
        [cylinder.radius(), cylinder.z_min(), cylinder.z_max()],
        scale,
    )?;
    let circle = ProfileLoop::Circle { center: Point2::origin(), radius };
    Ok((extrusion::swept(node, circle, 1, [z_min, z_max])?, vec![1, 0, 2]))
}
