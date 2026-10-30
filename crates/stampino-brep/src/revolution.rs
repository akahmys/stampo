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
    if !polygon.iter().any(|p| p[0] == 0.0) {
        let vertices: Vec<Vertex> = polygon.iter().map(vertex).collect();
        let face = builder::try_attach_plane(&[profile::closed(&vertices)]).map_err(topology)?;
        return Ok(builder::rsweep(&face, Point3::origin(), Vector3::unit_z(), turn));
    }
    let vertices: Vec<Vertex> = off_axis(&polygon).map_err(refused)?.iter().map(vertex).collect();
    let wire: Wire = vertices
        .windows(2)
        .filter_map(|w| match w {
            [a, b] => Some(builder::line(a, b)),
            _ => None,
        })
        .collect();
    let mut shell: Shell = builder::rsweep(&wire, Point3::origin(), Vector3::unit_z(), turn);
    for end in shell.extract_boundaries() {
        // The open circle runs the way its neighbouring faces leave it; the disc closing it
        // runs the other way.
        shell.push(builder::try_attach_plane(&[end.inverse()]).map_err(topology)?);
    }
    Solid::try_new(vec![shell]).map_err(|e| topology(e.into()))
}

/// The polygon, which meets the axis, without its one run along it: the vertices from the
/// run's last on to its first, the edges from it perpendicular to the axis.
fn off_axis(polygon: &[[f64; 2]]) -> Result<Vec<[f64; 2]>, ProfileProblem> {
    let count = polygon.len();
    let on_axis: Vec<bool> = polygon.iter().map(|p| p[0] == 0.0).collect();
    // The run's first vertex: the one on the axis whose predecessor is not.
    let before = on_axis.iter().cycle().skip(count.saturating_sub(1));
    let starts: Vec<usize> = on_axis
        .iter()
        .zip(before)
        .enumerate()
        .filter(|&(_, (&here, &before))| here && !before)
        .map(|(k, _)| k)
        .collect();
    let &[start] = starts.as_slice() else { return Err(ProfileProblem::Touch) };
    // The polygon from the run's first vertex on.
    let turned: Vec<[f64; 2]> = polygon.iter().cycle().skip(start).take(count).copied().collect();
    let run = turned.iter().take_while(|p| p[0] == 0.0).count();
    if run < 2 {
        return Err(ProfileProblem::Touch);
    }
    let off: Vec<[f64; 2]> = turned.iter().skip(run).copied().collect();
    let (first, last) = (turned.get(run - 1), turned.first());
    if off.first().map(|p| p[1]) != first.map(|p| p[1])
        || off.last().map(|p| p[1]) != last.map(|p| p[1])
    {
        return Err(ProfileProblem::Apex);
    }
    Ok(off)
}
