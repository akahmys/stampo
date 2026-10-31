//! A scroll's solid, built by truck, rebuilt for arris (ADR-0030), until a unit builds it in
//! arris: each side, a B-spline surface fitted through points, as a patch whose edges are its
//! boundary rows, as truck's are, and each end, a plane, bounded by those edges.

use arris::math::{Frame, Point3, Vec3};
use stampino_param::NodeId;
use truck_modeling::{Curve as TruckCurve, Solid, Surface as TruckSurface};

use crate::error::BrepError;
use crate::kernel::{self, Spec};
use crate::nurbs::{Net, Patch, Row};

fn point(p: truck_modeling::Point3) -> Point3 {
    Point3::new(p.x, p.y, p.z)
}

/// A truck curve of a scroll, a line or a B-spline, as a row.
fn row(node: NodeId, curve: &TruckCurve) -> Result<Row, BrepError> {
    match curve {
        TruckCurve::Line(line) => Ok(Row {
            degree: 1,
            knots: vec![0.0, 0.0, 1.0, 1.0],
            points: vec![point(line.0), point(line.1)],
            weights: vec![1.0; 2],
        }),
        TruckCurve::BSplineCurve(b) => Ok(Row {
            degree: b.degree(),
            knots: b.knot_vec().to_vec(),
            points: b.control_points().iter().copied().map(point).collect(),
            weights: vec![1.0; b.control_points().len()],
        }),
        TruckCurve::NurbsCurve(_) | TruckCurve::IntersectionCurve(_) => {
            Err(kernel::refused(node, "a scroll's edge neither a line nor a B-spline"))
        }
    }
}

/// The scroll `node`'s solid as truck built it, its faces in its shell's order.
pub(crate) fn scroll(node: NodeId, solid: &Solid) -> Result<Spec, BrepError> {
    let mut net = Net::default();
    for shell in solid.boundaries() {
        for face in shell.face_iter() {
            match face.surface() {
                TruckSurface::BSplineSurface(s) => {
                    let (u, v) = s.knot_vecs();
                    let points: Vec<Vec<Point3>> = s
                        .control_points()
                        .iter()
                        .map(|r| r.iter().copied().map(point).collect())
                        .collect();
                    let patch = Patch {
                        degrees: [s.udegree(), s.vdegree()],
                        knots: [u.to_vec(), v.to_vec()],
                        weights: points.iter().map(|r| vec![1.0; r.len()]).collect(),
                        points,
                    };
                    net.patch(node, &patch, face.orientation())?;
                }
                TruckSurface::Plane(plane) => {
                    let mut boundary = Vec::new();
                    for wire in face.boundaries() {
                        for edge in wire.edge_iter() {
                            let (index, runs) =
                                net.edge(node, &row(node, &edge.absolute_clone().curve())?)?;
                            boundary.push((index, runs == edge.orientation()));
                        }
                    }
                    let (n, x) = (plane.normal(), plane.u_axis());
                    let sign = if face.orientation() { 1.0 } else { -1.0 };
                    let up = Vec3::new(sign * n.x, sign * n.y, sign * n.z);
                    let frame = Frame::new(point(plane.origin()), up, Vec3::new(x.x, x.y, x.z))
                        .map_err(|e| kernel::refused(node, e))?;
                    net.plane(node, frame, &boundary)?;
                }
                TruckSurface::NurbsSurface(_) | TruckSurface::RevolutedCurve(_) => {
                    return Err(kernel::refused(node, "a scroll's face of another kind"));
                }
            }
        }
    }
    Ok(net.finish())
}
