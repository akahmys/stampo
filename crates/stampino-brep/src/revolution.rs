//! A revolution as a solid, its faces exact (ARCHITECTURE.md §6), its profile, a polygon or
//! a closed curve, in the xz plane, turned a full turn about z.
//!
//! A polygon's is arris's revolution: a face for each edge off the axis, a plane, a cylinder
//! or a cone, each a full turn with its seam, a run of edges along the axis turned to
//! nothing, an edge leaving the run slanted a cone with its apex on the axis. A curve's is a
//! NURBS face for each span off the axis turned, its profile anticlockwise in (ρ, z) so
//! that its faces point out, a side on the axis a degenerate edge at the pole, and a run of
//! spans on the axis turned to nothing (ADR-0012, amended 2026-11-09). A polygon meeting the axis other
//! than along one run of edges is refused.

use std::f64::consts::TAU;

use arris::geom::{NurbsCurve, NurbsSurface, Profile as Sketch, ProfileLoop, ProfileSegment};
use arris::math::{Axis, Control, Frame, Interval, Point2, Point3, Vec3};
use arris::topo::Model;
use arris::topo::provenance::{Role, SweepPart};
use stampino_param::{Graph, NodeId, Profile, Revolution};

use crate::Numbered;
use crate::error::{BrepError, ProfileProblem};
use crate::kernel::{self, Spec};
use crate::nurbs::{Net, Patch};
use crate::{curve, profile};

/// The revolution `node` as a solid in millimetres, its lengths multiplied by `scale`, each
/// face with its number among the shape's faces as the SDF numbers them, the edge or span
/// it is turned from: a polygon's by the edge arris records it was made from.
pub(crate) fn solid(
    graph: &Graph,
    node: NodeId,
    revolution: &Revolution,
    scale: f64,
) -> Result<Numbered, BrepError> {
    let points = match revolution.profile() {
        Profile::Polygon(points) => points,
        Profile::Curve(id) => {
            let place = |[rho, z]: [f64; 2]| Point3::new(rho, 0.0, z);
            let (rows, spans) = curve::spans_of(graph, node, *id, scale, place, true)?;
            return of_curve(node, &rows, &spans);
        }
    };
    let (polygon, edges) = profile::polygon(node, points, scale, false)?;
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
    let (body, provenance) =
        arris::ops::revolve(&mut m, &sketch, Axis::z_at(Point3::origin()), TAU, &Control::NONE)
            .map_err(|e| kernel::refused(node, e))?;
    let spec = Spec::of_body(node, &m, body)?;
    // Each face by the edge it was turned from, as arris records it.
    let handles = m.faces(body).map_err(|e| kernel::refused(node, e))?;
    let mut numbers = vec![None; handles.len()];
    for (segment, edge) in edges.iter().enumerate() {
        let made =
            provenance.generated_from(Role::Revolve(SweepPart::Side { loop_index: 0, segment }));
        for (number, handle) in numbers.iter_mut().zip(&handles) {
            if made.iter().any(|s| s.id == handle.id.into()) {
                *number = Some(*edge);
            }
        }
    }
    let numbers = numbers.into_iter().collect::<Option<Vec<_>>>();
    let numbers = numbers.ok_or_else(|| kernel::refused(node, "a face of no edge"))?;
    if numbers.len() != spec.faces.len() {
        return Err(kernel::refused(node, "faces not each one edge's"));
    }
    Ok((spec, numbers))
}

/// A closed curve's spans in the xz plane, anticlockwise in (ρ, z), each turned a full turn:
/// arris's surface of revolution, u the turn and v the span, whose normal S_u × S_v then
/// points out; each face numbered by its span's number among `spans`.
fn of_curve(
    node: NodeId,
    rows: &[crate::nurbs::Row],
    spans: &[usize],
) -> Result<Numbered, BrepError> {
    let mut net = Net::default();
    let mut numbers = Vec::new();
    // A span on the axis sweeps nothing and makes no face (ADR-0012, amended 2026-11-09).
    let off = rows.iter().zip(spans).filter(|(row, _)| row.points.iter().any(|p| p.x != 0.0));
    for (row, number) in off {
        numbers.push(*number);
        let span =
            NurbsCurve::new(row.degree, row.knots.clone(), row.points.clone(), row.weights.clone())
                .map_err(|e| kernel::refused(node, e))?;
        let surface =
            NurbsSurface::revolution(&span, Point3::origin(), Vec3::z_axis(), Interval::TURN)
                .map_err(|e| kernel::refused(node, e))?;
        net.patch(node, &Patch::of(&surface), true)?;
    }
    Ok((net.finish(), numbers))
}

/// The polygon, which meets the axis, checked to lie along it for one run of edges; an edge
/// from it may leave the axis slanted, a cone's apex, which arris writes (ADR-0030).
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
    Ok(())
}
