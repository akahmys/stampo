//! Primitives built from the kinds of node there are (ARCHITECTURE.md §4.1): a box, a sphere,
//! a torus and a cone, each a function adding the nodes that make it and giving its root.
//! None is a kind of node of its own, so that a graph holding one is read by any stampo
//! that reads the nodes it is made of, a sphere by one that takes a curve meeting the axis
//! along one run of its spans (ADR-0012, amended 2026-11-09).

use crate::curve::Curve;
use crate::error::{GraphError, Requirement};
use crate::graph::{Graph, NodeId};
use crate::node::{Extrusion, Node, Profile, Revolution};

/// Refuses the primitive's length `parameter` unless finite and above zero, before a node of it
/// is added, naming the id its first would have had.
fn length(graph: &Graph, parameter: &'static str, value: f64) -> Result<(), GraphError> {
    let node = NodeId::from_index(u32::try_from(graph.len()).map_err(|_| GraphError::Full)?);
    if !value.is_finite() {
        return Err(GraphError::invalid(node, parameter, Requirement::Finite));
    }
    if value <= 0.0 {
        return Err(GraphError::invalid(node, parameter, Requirement::Positive));
    }
    Ok(())
}

/// A box of `size`, its edges along the axes and its centre at the origin: its rectangle in
/// the xy plane extruded from z = −size.z / 2 to size.z / 2.
///
/// # Errors
///
/// [`GraphError::InvalidParameter`], naming `size`, for one not finite or not above zero; the
/// graph's refusal of the extrusion.
pub fn cuboid(graph: &mut Graph, [x, y, z]: [f64; 3]) -> Result<NodeId, GraphError> {
    for side in [x, y, z] {
        length(graph, "size", side)?;
    }
    let (a, b) = (0.5 * x, 0.5 * y);
    let rectangle = vec![[-a, -b], [a, -b], [a, b], [-a, b]];
    graph.add(Node::Extrusion(Extrusion::new(rectangle, -0.5 * z, 0.5 * z)))
}

/// A sphere of `radius` about the origin: its half circle in the (ρ, z) half-plane from
/// (0, −radius) to (0, radius), two rational quadratic quarters, closed by a quadratic span
/// down the axis, the one run of its spans on it, turned a full turn.
///
/// # Errors
///
/// [`GraphError::InvalidParameter`], naming `radius`, for one not finite or not above zero; the
/// graph's refusal of the curve or its revolution. The curve stays added if its revolution is
/// refused.
pub fn sphere(graph: &mut Graph, radius: f64) -> Result<NodeId, GraphError> {
    length(graph, "radius", radius)?;
    let (r, w) = (radius, core::f64::consts::FRAC_1_SQRT_2);
    let half = Curve::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 3.0],
        vec![[0.0, -r], [r, -r], [r, 0.0], [r, r], [0.0, r], [0.0, 0.0], [0.0, -r]],
        vec![1.0, w, 1.0, w, 1.0, 1.0, 1.0],
    );
    let half = graph.add(Node::Curve(half))?;
    graph.add(Node::Revolution(Revolution::of(Profile::Curve(half))))
}

/// A torus about the z axis: its tube's circle of radius `minor` about (ρ, z) = (`major`, 0),
/// an exact circle (`Curve::circle`), turned a full turn.
///
/// # Errors
///
/// [`GraphError::InvalidParameter`], naming `major` or `minor`, for one not finite or not above
/// zero; the graph's refusal of the circle or its revolution, as for a tube meeting the axis,
/// `minor` not under `major`. The circle stays added if its revolution is refused.
pub fn torus(graph: &mut Graph, major: f64, minor: f64) -> Result<NodeId, GraphError> {
    length(graph, "major", major)?;
    length(graph, "minor", minor)?;
    let circle = graph.add(Node::Curve(Curve::circle([major, 0.0], minor)))?;
    graph.add(Node::Revolution(Revolution::of(Profile::Curve(circle))))
}

/// A cone about the z axis from z = 0 to `height`, of radius `bottom` there and `top` here:
/// a frustum, or a cone to its apex where a radius is zero. Its profile, the trapezoid
/// between the axis and its side, turned a full turn.
///
/// # Errors
///
/// [`GraphError::InvalidParameter`], naming `height`, for one not finite or not above zero; the
/// graph's refusal of the revolution, as for a radius not finite or below zero, or both zero.
pub fn cone(graph: &mut Graph, bottom: f64, top: f64, height: f64) -> Result<NodeId, GraphError> {
    length(graph, "height", height)?;
    let mut profile = vec![[0.0, 0.0]];
    if bottom != 0.0 {
        profile.push([bottom, 0.0]);
    }
    if top != 0.0 {
        profile.push([top, height]);
    }
    profile.push([0.0, height]);
    graph.add(Node::Revolution(Revolution::new(profile)))
}
