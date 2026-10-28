//! A revolution as a solid, its faces exact (ARCHITECTURE.md §6), its profile, a polygon or
//! a closed curve, clockwise in (ρ, z), set in the xz plane, so that its faces point out.
//!
//! A profile clear of the z axis, as a curve's always is, is a plane attached to it and
//! turned a full turn, three faces for each edge, a polygon's or a curve's. One that lies along the axis for a run of edges is turned without
//! that run and the two edges from it, which must be perpendicular to the axis: those edges'
//! discs are planes attached to the two circles the turn leaves open, the faces in that
//! order. truck has no edge from a vertex to itself, so a face meeting the axis at a point
//! is written with a point for its edge there, which OpenCASCADE reads short in area
//! (docs/tools/opencascade.md); a polygon whose faces would is refused.

use std::f64::consts::TAU;

use stampino_param::{Graph, NodeId, Profile, Revolution};
use truck_modeling::{EuclideanSpace, Point3, Rad, Shell, Solid, Vector3, Vertex, Wire, builder};

use crate::error::{BrepError, ProfileProblem};
use crate::{curve, profile};

/// The revolution `node` as a solid in millimetres, its lengths multiplied by `scale`.
pub(crate) fn solid(
    graph: &Graph,
    node: NodeId,
    revolution: &Revolution,
    scale: f64,
) -> Result<Solid, BrepError> {
    let topology = |source: truck_modeling::errors::Error| BrepError::Topology { node, source };
    let refused = |problem| BrepError::Profile { node, problem };
    let turn = Rad(TAU);
    let place = |[rho, z]: [f64; 2]| Point3::new(rho, 0.0, z);
    let points = match revolution.profile() {
        Profile::Polygon(points) => points,
        Profile::Curve(id) => {
            let wire = curve::wire(graph, node, *id, scale, place, false)?;
            let face = builder::try_attach_plane(&[wire]).map_err(topology)?;
            return Ok(builder::rsweep(&face, Point3::origin(), Vector3::unit_z(), turn));
        }
    };
    let polygon = profile::polygon(node, points, scale, false)?;
    let vertex = |p: &[f64; 2]| builder::vertex(place(*p));
    let count = polygon.len();
    let on_axis: Vec<bool> = polygon.iter().map(|p| p[0] == 0.0).collect();
    if !on_axis.contains(&true) {
        let vertices: Vec<Vertex> = polygon.iter().map(vertex).collect();
        let face = builder::try_attach_plane(&[profile::closed(&vertices)]).map_err(topology)?;
        return Ok(builder::rsweep(&face, Point3::origin(), Vector3::unit_z(), turn));
    }
    // The run along the axis: its first vertex, the one on it whose predecessor is not.
    let starts: Vec<usize> =
        (0..count).filter(|&k| on_axis[k] && !on_axis[(k + count - 1) % count]).collect();
    let &[start] = starts.as_slice() else { return Err(refused(ProfileProblem::Touch)) };
    let run = (start..start + count).take_while(|k| on_axis[k % count]).count();
    if run < 2 {
        return Err(refused(ProfileProblem::Touch));
    }
    let off: Vec<[f64; 2]> = (start + run..start + count).map(|k| polygon[k % count]).collect();
    let (first, last) = (polygon[(start + run - 1) % count], polygon[start]);
    if off.first().map(|p| p[1]) != Some(first[1]) || off.last().map(|p| p[1]) != Some(last[1]) {
        return Err(refused(ProfileProblem::Apex));
    }
    let vertices: Vec<Vertex> = off.iter().map(vertex).collect();
    let wire: Wire = vertices.windows(2).map(|w| builder::line(&w[0], &w[1])).collect();
    let mut shell: Shell = builder::rsweep(&wire, Point3::origin(), Vector3::unit_z(), turn);
    for end in shell.extract_boundaries() {
        // The open circle runs the way its neighbouring faces leave it; the disc closing it
        // runs the other way.
        shell.push(builder::try_attach_plane(&[end.inverse()]).map_err(topology)?);
    }
    Solid::try_new(vec![shell]).map_err(|e| topology(e.into()))
}
