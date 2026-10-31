//! A revolution as a solid, its faces exact (ARCHITECTURE.md §6), its profile, a polygon or
//! a closed curve, in the xz plane, turned a full turn about z.
//!
//! A polygon's is arris's revolution: a face for each edge off the axis, a plane, a cylinder
//! or a cone, each a full turn with its seam, a run of edges along the axis turned to
//! nothing. A curve's, always clear of the axis, is a NURBS face for each span turned, its
//! profile anticlockwise in (ρ, z) so that its faces point out. A polygon meeting the axis
//! other than along one run of edges, both edges from it perpendicular to the axis, would
//! leave a face meeting the axis at a point, a cone's apex, and is refused.

use std::f64::consts::TAU;

use arris::geom::{NurbsCurve, NurbsSurface, Profile as Sketch, ProfileLoop, ProfileSegment};
use arris::math::{Axis, Control, Frame, Interval, Point2, Point3, Vec3};
use arris::topo::Model;
use stampino_param::{Graph, NodeId, Profile, Revolution};

use crate::error::{BrepError, ProfileProblem};
use crate::kernel::{self, Spec};
use crate::nurbs::{Net, Patch};
use crate::{curve, profile};

/// The revolution `node` as a solid in millimetres, its lengths multiplied by `scale`.
pub(crate) fn solid(
    graph: &Graph,
    node: NodeId,
    revolution: &Revolution,
    scale: f64,
) -> Result<Spec, BrepError> {
    let points = match revolution.profile() {
        Profile::Polygon(points) => points,
        Profile::Curve(id) => {
            let place = |[rho, z]: [f64; 2]| Point3::new(rho, 0.0, z);
            let rows = curve::spans_of(graph, node, *id, scale, place, true)?;
            return of_curve(node, &rows);
        }
    };
    let polygon = profile::polygon(node, points, scale, false)?;
    if polygon.iter().any(|p| p[0] == 0.0) {
        off_axis(&polygon).map_err(|problem| BrepError::Profile { node, problem })?;
    }
    let point = |p: &[f64; 2]| Point2::new(p[0], p[1]);
    let first = polygon.first().map(point).ok_or_else(|| kernel::refused(node, "no edge"))?;
    let segments =
        polygon.iter().skip(1).chain(polygon.first()).map(|p| ProfileSegment::LineTo(point(p)));
    // The xz plane, (u, v) = (ρ, z).
    let plane = Frame::new(Point3::origin(), -Vec3::y(), Vec3::x())
        .map_err(|e| kernel::refused(node, e))?;
    let outer = ProfileLoop::Path { start: first, segments: segments.collect() };
    let sketch = Sketch { plane, outer, holes: Vec::new() };
    let mut m = Model::default();
    let (body, _) =
        arris::ops::revolve(&mut m, &sketch, Axis::z_at(Point3::origin()), TAU, &Control::NONE)
            .map_err(|e| kernel::refused(node, e))?;
    Spec::of_body(node, &m, body)
}

/// A closed curve's spans in the xz plane, anticlockwise in (ρ, z), each turned a full turn:
/// arris's surface of revolution, u the turn and v the span, whose normal S_u × S_v then
/// points out.
fn of_curve(node: NodeId, rows: &[crate::nurbs::Row]) -> Result<Spec, BrepError> {
    let mut net = Net::default();
    for row in rows {
        let span =
            NurbsCurve::new(row.degree, row.knots.clone(), row.points.clone(), row.weights.clone())
                .map_err(|e| kernel::refused(node, e))?;
        let surface =
            NurbsSurface::revolution(&span, Point3::origin(), Vec3::z_axis(), Interval::TURN)
                .map_err(|e| kernel::refused(node, e))?;
        net.patch(node, &Patch::of(&surface), true)?;
    }
    Ok(net.finish())
}

/// The polygon, which meets the axis, checked to lie along it for one run of edges, the edges
/// from it perpendicular to the axis.
fn off_axis(polygon: &[[f64; 2]]) -> Result<(), ProfileProblem> {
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
    Ok(())
}
