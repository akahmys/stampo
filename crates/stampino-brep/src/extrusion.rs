//! An extrusion as a solid, its faces exact (ARCHITECTURE.md §6): its profile, a polygon or a
//! closed curve, anticlockwise at its lower end, swept up by its height. A polygon's is
//! arris's extrusion, its faces planes; a curve's, a NURBS face for each span swept, the
//! curve's span and a straight line across, and a plane at each end. Its faces, in the order
//! of their names, are the bottom, the sides, one for each edge, a polygon's or a curve's,
//! and the top.

use arris::geom::{Profile as Sketch, ProfileLoop, ProfileSegment};
use arris::math::{Control, Frame, Point2, Point3, Vec3};
use arris::topo::Model;
use arris::topo::provenance::{Role, SweepPart};
use stampino_param::{Extrusion, Graph, NodeId, Profile};

use crate::Numbered;
use crate::error::BrepError;
use crate::kernel::{self, Spec};
use crate::nurbs::{Net, Patch};
use crate::{curve, profile};

/// The extrusion `node` as a solid in millimetres, its lengths multiplied by `scale`, each
/// face with its number among the shape's faces as the SDF numbers them.
pub(crate) fn solid(
    graph: &Graph,
    node: NodeId,
    extrusion: &Extrusion,
    scale: f64,
) -> Result<Numbered, BrepError> {
    let [z_min, z_max] =
        crate::lengths(graph, node, [extrusion.z_min(), extrusion.z_max()], scale)?;
    match extrusion.profile() {
        Profile::Polygon(points) => {
            let (polygon, edges) = profile::polygon(node, points, scale, true)?;
            let point = |p: &[f64; 2]| Point2::new(p[0], p[1]);
            let first =
                polygon.first().map(point).ok_or_else(|| kernel::refused(node, "no edge"))?;
            let segments = polygon
                .iter()
                .skip(1)
                .chain(polygon.first())
                .map(|p| ProfileSegment::LineTo(point(p)));
            let outline = ProfileLoop::Path { start: first, segments: segments.collect() };
            let spec = swept(node, outline, polygon.len(), [z_min, z_max])?;
            Ok((spec, ends(edges)))
        }
        Profile::Curve(id) => {
            let place = |[x, y]: [f64; 2]| Point3::new(x, y, z_min);
            let (rows, spans) = curve::spans_of(graph, node, *id, scale, place, true)?;
            Ok((of_curve(node, &rows, z_max - z_min)?, ends(spans)))
        }
    }
}

/// The SDF's numbers of an extrusion's faces in the order they are made, the bottom, the
/// sides, numbered `sides`, and the top: the SDF numbers the sides first, then the bottom
/// and the top.
pub(crate) fn ends(sides: Vec<usize>) -> Vec<usize> {
    let n = sides.len();
    std::iter::once(n).chain(sides).chain([n + 1]).collect()
}

/// arris's extrusion of `outline` in the plane z = `z_min` up to `z_max`, of `edges` edges:
/// its faces taken as the bottom, the sides in the outline's order, and the top.
pub(crate) fn swept(
    node: NodeId,
    outline: ProfileLoop,
    edges: usize,
    [z_min, z_max]: [f64; 2],
) -> Result<Spec, BrepError> {
    let plane = Frame::new(Point3::new(0.0, 0.0, z_min), Vec3::z(), Vec3::x())
        .map_err(|e| kernel::refused(node, e))?;
    let sketch = Sketch { plane, outer: outline, holes: Vec::new() };
    let mut m = Model::default();
    let (body, provenance) =
        arris::ops::extrude(&mut m, &sketch, Vec3::z(), z_max - z_min, &Control::NONE)
            .map_err(|e| kernel::refused(node, e))?;
    let made = Spec::of_body(node, &m, body)?;
    let handles = m.faces(body).map_err(|e| kernel::refused(node, e))?;
    let mut parts = vec![SweepPart::StartCap];
    parts.extend((0..edges).map(|segment| SweepPart::Side { loop_index: 0, segment }));
    parts.push(SweepPart::EndCap);
    let mut faces = Vec::with_capacity(parts.len());
    for part in parts {
        let shapes = provenance.generated_from(Role::Extrude(part));
        let place = handles
            .iter()
            .position(|h| shapes.iter().any(|s| s.id == h.id.into()))
            .ok_or_else(|| kernel::refused(node, format!("no face of {part:?}")))?;
        faces.extend(made.faces.get(place).cloned());
    }
    if faces.len() != made.faces.len() {
        return Err(kernel::refused(node, "faces not each one part's"));
    }
    Ok(Spec { faces, ..made })
}

/// A closed curve's spans, anticlockwise in z = their own, swept up by `height`: a NURBS
/// face for each, and planes at the two ends.
fn of_curve(node: NodeId, rows: &[crate::nurbs::Row], height: f64) -> Result<Spec, BrepError> {
    let mut net = Net::default();
    let (mut bottoms, mut tops) = (Vec::new(), Vec::new());
    for row in rows {
        let up = |p: &Point3| [*p, Point3::new(p.x, p.y, p.z + height)];
        let patch = Patch {
            degrees: [row.degree, 1],
            knots: [row.knots.clone(), vec![0.0, 0.0, 1.0, 1.0]],
            points: row.points.iter().map(|p| up(p).to_vec()).collect(),
            weights: row.weights.iter().map(|w| vec![*w; 2]).collect(),
        };
        // The span along u anticlockwise and z along v: S_u × S_v points out.
        let [bottom, _, top, _] = net.patch(node, &patch, true)?;
        bottoms.push(bottom);
        tops.push(top);
    }
    let z = rows.first().and_then(|r| r.points.first()).map_or(0.0, |p| p.z);
    let frame = |at: f64, up: Vec3| {
        Frame::new(Point3::new(0.0, 0.0, at), up, Vec3::x()).map_err(|e| kernel::refused(node, e))
    };
    // The bottom faces down: its spans walked back, clockwise seen from +z.
    let back: Vec<(usize, bool)> = bottoms.iter().rev().map(|(e, runs)| (*e, !runs)).collect();
    net.plane(node, frame(z, -Vec3::z())?, &back)?;
    net.plane(node, frame(z + height, Vec3::z())?, &tops)?;
    let mut spec = net.finish();
    // Made sides, bottom, top; named bottom, sides, top.
    let top = spec.faces.pop();
    let bottom = spec.faces.pop();
    spec.faces.splice(0..0, bottom);
    spec.faces.extend(top);
    Ok(spec)
}
