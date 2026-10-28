//! A polygon's extrusion as a solid, its faces exact (ARCHITECTURE.md §6): a plane attached
//! to the polygon, anticlockwise at its lower end, and swept up by its height. Its faces, in
//! its shell's order, are the bottom, the sides, one for each edge, and the top.

use stampino_param::{Extrusion, Graph, NodeId};
use truck_modeling::{Point3, Solid, Vector3, Vertex, builder};

use crate::error::BrepError;
use crate::profile;

/// The extrusion `node` as a solid in millimetres, its lengths multiplied by `scale`.
pub(crate) fn solid(
    graph: &Graph,
    node: NodeId,
    extrusion: &Extrusion,
    scale: f64,
) -> Result<Solid, BrepError> {
    let [z_min, z_max] =
        [extrusion.z_min(), extrusion.z_max()].map(|value| graph.number(value).map(|n| n * scale));
    let (z_min, z_max) = (z_min?, z_max?);
    if !z_min.is_finite() || !z_max.is_finite() {
        return Err(BrepError::NotFinite { node });
    }
    // Anticlockwise seen from +z, so that the plane's normal is +z and the sweep up along it
    // turns the faces out; clockwise, the solid is turned inside out.
    let polygon = profile::polygon(node, extrusion.profile(), scale, true)?;
    let vertices: Vec<Vertex> =
        polygon.iter().map(|&[x, y]| builder::vertex(Point3::new(x, y, z_min))).collect();
    let base = builder::try_attach_plane(&[profile::closed(&vertices)])
        .map_err(|source| BrepError::Topology { node, source })?;
    Ok(builder::tsweep(&base, Vector3::new(0.0, 0.0, z_max - z_min)))
}
