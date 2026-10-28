//! An extrusion as a solid, its faces exact (ARCHITECTURE.md §6): a plane attached to its
//! profile, a polygon or a closed curve, anticlockwise at its lower end, and swept up by its
//! height. Its faces, in its shell's order, are the bottom, the sides, one for each edge, a
//! polygon's or a curve's, and the top.

use stampino_param::{Extrusion, Graph, NodeId, Profile};
use truck_modeling::{Point3, Solid, Vector3, Vertex, builder};

use crate::error::BrepError;
use crate::{curve, profile};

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
    let place = |[x, y]: [f64; 2]| Point3::new(x, y, z_min);
    let wire = match extrusion.profile() {
        Profile::Polygon(points) => {
            let polygon = profile::polygon(node, points, scale, true)?;
            let vertices: Vec<Vertex> =
                polygon.iter().map(|p| builder::vertex(place(*p))).collect();
            profile::closed(&vertices)
        }
        Profile::Curve(id) => curve::wire(graph, node, *id, scale, place, true)?,
    };
    let base = builder::try_attach_plane(&[wire])
        .map_err(|source| BrepError::Topology { node, source })?;
    Ok(builder::tsweep(&base, Vector3::new(0.0, 0.0, z_max - z_min)))
}
