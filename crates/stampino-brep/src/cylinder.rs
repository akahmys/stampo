//! A cylinder as a solid, its faces exact (ARCHITECTURE.md §6): its rim turned a full turn
//! about z, a plane attached to the circle, and the disc swept up by its height. Its faces,
//! in its shell's order, are the bottom disc, the side in three thirds, and the top disc.

use std::f64::consts::TAU;

use stampino_param::{Cylinder, Graph, NodeId};
use truck_modeling::{Point3, Rad, Solid, Vector3, builder};

use crate::error::BrepError;

/// The cylinder `node` as a solid in millimetres, its lengths multiplied by `scale`.
pub(crate) fn solid(
    graph: &Graph,
    node: NodeId,
    cylinder: &Cylinder,
    scale: f64,
) -> Result<Solid, BrepError> {
    let [radius, z_min, z_max] = [cylinder.radius(), cylinder.z_min(), cylinder.z_max()]
        .map(|value| graph.number(value).map(|n| n * scale));
    let (radius, z_min, z_max) = (radius?, z_min?, z_max?);
    if ![radius, z_min, z_max].iter().all(|n| n.is_finite()) {
        return Err(BrepError::NotFinite { node });
    }
    let rim = builder::vertex(Point3::new(radius, 0.0, z_min));
    let circle = builder::rsweep(&rim, Point3::new(0.0, 0.0, z_min), Vector3::unit_z(), Rad(TAU));
    let disc = builder::try_attach_plane(&[circle])
        .map_err(|source| BrepError::Topology { node, source })?;
    // Swept up, along the disc's normal +z, so that the faces point out; swept down, the
    // solid is turned inside out.
    Ok(builder::tsweep(&disc, Vector3::new(0.0, 0.0, z_max - z_min)))
}
