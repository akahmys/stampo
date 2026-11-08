//! Primitives built from the kinds of node there are (ARCHITECTURE.md §4.1): a box, a torus
//! and a cone, each a function adding the nodes that make it and giving its root. None is a
//! kind of node of its own, so that a graph holding one is read by any stampino that reads
//! the nodes it is made of. A sphere is not here: its profile, a half circle, meets the axis,
//! which a curve's may not (ROADMAP.md, Q17).

use crate::curve::Curve;
use crate::error::GraphError;
use crate::graph::{Graph, NodeId};
use crate::node::{Extrusion, Node, Profile, Revolution};

/// A box of `size`, its edges along the axes and its centre at the origin: its rectangle in
/// the xy plane extruded from z = −size.z / 2 to size.z / 2.
///
/// # Errors
///
/// The graph's refusal of the extrusion, as for a size not finite or not above zero.
pub fn cuboid(graph: &mut Graph, [x, y, z]: [f64; 3]) -> Result<NodeId, GraphError> {
    let (a, b) = (0.5 * x, 0.5 * y);
    let rectangle = vec![[-a, -b], [a, -b], [a, b], [-a, b]];
    graph.add(Node::Extrusion(Extrusion::new(rectangle, -0.5 * z, 0.5 * z)))
}

/// A torus about the z axis: its tube's circle of radius `minor` about (ρ, z) = (`major`, 0),
/// an exact circle (`Curve::circle`), turned a full turn.
///
/// # Errors
///
/// The graph's refusal of the circle or its revolution, as for a tube meeting the axis,
/// `minor` not under `major`. The circle stays added if its revolution is refused.
pub fn torus(graph: &mut Graph, major: f64, minor: f64) -> Result<NodeId, GraphError> {
    let circle = graph.add(Node::Curve(Curve::circle([major, 0.0], minor)))?;
    graph.add(Node::Revolution(Revolution::of(Profile::Curve(circle))))
}

/// A cone about the z axis from z = 0 to `height`, of radius `bottom` there and `top` here:
/// a frustum, or a cone to its apex where a radius is zero. Its profile, the trapezoid
/// between the axis and its side, turned a full turn.
///
/// # Errors
///
/// The graph's refusal of the revolution, as for a radius or the height not finite, a
/// radius below zero, both zero, or a height not above zero.
pub fn cone(graph: &mut Graph, bottom: f64, top: f64, height: f64) -> Result<NodeId, GraphError> {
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
