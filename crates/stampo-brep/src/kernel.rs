//! A solid as arris takes it (ARCHITECTURE.md §6): its vertices, its edges with their curves,
//! and its faces with their surfaces, each use of an edge with its pcurve, held apart from
//! any model, so that a node's solid is made once and each copy turned from it, its points
//! mapped by the angle's sine and cosine, before arris assembles it and checks it fast.

use std::collections::BTreeMap;

use arris::check::{Level, check};
use arris::geom::{Curve, Curve2, NurbsCurve, NurbsSurface, Surface};
use arris::math::{Frame, Interval, Point3, UnitVec3, Vec3};
use arris::topo::builder::{
    Assembly, Builder, EdgeKey, EdgeSpec, FaceSpec, UseSpec, VertexKey, VertexSpec, effective_uses,
};
use arris::topo::entity::{BodyKind, EdgeGeometry};
use arris::topo::provenance::Origin;
use arris::topo::{Body, EntityId, FaceId, Model, Orientation, Provenance};
use stampo_param::NodeId;

use crate::error::BrepError;

/// An edge: its curve over `range`, from vertex `start` to vertex `end`; or, with no curve,
/// a degenerate edge, its two ends one vertex at a surface's singularity, as a cone's apex,
/// there to give its face's loop a pcurve across it, `range` its pcurves'.
#[derive(Debug, Clone)]
pub(crate) struct Edge {
    pub(crate) curve: Option<Curve>,
    pub(crate) range: Interval,
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) tolerance: f64,
}

/// A use of edge `edge`, along its curve or against it, drawn on its face by `pcurve`, by the
/// edge's own parameter.
#[derive(Debug, Clone)]
pub(crate) struct Use {
    pub(crate) edge: usize,
    pub(crate) orientation: Orientation,
    pub(crate) pcurve: Curve2,
}

/// A face on `surface`, its normal the surface's if `orientation` is forward, bounded by
/// `loops`, each in the order arris stores it, the face on its left in the surface's
/// (u, v), whichever way the face is turned.
#[derive(Debug, Clone)]
pub(crate) struct Face {
    pub(crate) surface: Surface,
    pub(crate) orientation: Orientation,
    pub(crate) loops: Vec<Vec<Use>>,
    pub(crate) tolerance: f64,
}

/// A solid's vertices, edges and faces, the faces in the order of their names.
#[derive(Debug, Clone, Default)]
pub(crate) struct Spec {
    pub(crate) vertices: Vec<(Point3, f64)>,
    pub(crate) edges: Vec<Edge>,
    pub(crate) faces: Vec<Face>,
}

/// arris's refusal of the node's solid, as text.
pub(crate) fn refused(node: NodeId, what: impl std::fmt::Display) -> BrepError {
    BrepError::Kernel { node, message: what.to_string() }
}

/// The ids of the faces of `body`, in its order.
pub(crate) fn ids(node: NodeId, m: &Model, body: Body) -> Result<Vec<FaceId>, BrepError> {
    Ok(m.faces(body).map_err(|e| refused(node, e))?.into_iter().map(|f| f.id).collect())
}

/// The names of `faces`, a Boolean's result, from `names`, its operands' faces' names: a
/// face the Boolean left whole keeps its id and its name, and a piece of one is recorded in
/// `provenance` as made from it, so that pieces of one face share its name. `None` if a face
/// is neither.
pub(crate) fn names_after<T: Clone>(
    names: &BTreeMap<FaceId, T>,
    provenance: &Provenance,
    faces: &[FaceId],
) -> Option<Vec<T>> {
    // A piece of a face is recorded by its id, whichever way the solid uses it.
    let mut made = BTreeMap::new();
    for output in provenance.outputs() {
        if let EntityId::Face(piece) = output.id {
            let from = provenance.origins(output).into_iter().find_map(|(_, origin)| {
                let Origin::Entity(shape) = origin else { return None };
                let EntityId::Face(face) = shape.id else { return None };
                names.get(&face)
            });
            if let Some(name) = from {
                made.entry(piece).or_insert(name);
            }
        }
    }
    faces.iter().map(|face| names.get(face).or_else(|| made.get(face).copied()).cloned()).collect()
}

/// A rotation about z by the sine and cosine of an angle, anticlockwise seen from +z.
#[derive(Debug, Clone, Copy)]
struct Turn {
    sin: f64,
    cos: f64,
}

impl Turn {
    fn point(self, p: Point3) -> Point3 {
        Point3::new(self.cos * p.x - self.sin * p.y, self.sin * p.x + self.cos * p.y, p.z)
    }

    fn vector(self, v: Vec3) -> Vec3 {
        Vec3::new(self.cos * v.x - self.sin * v.y, self.sin * v.x + self.cos * v.y, v.z)
    }

    fn frame(self, node: NodeId, frame: &Frame) -> Result<Frame, BrepError> {
        let (z, x) = (self.vector(frame.z().into_inner()), self.vector(frame.x().into_inner()));
        Frame::new(self.point(frame.origin()), z, x).map_err(|e| refused(node, e))
    }

    fn curve(self, node: NodeId, curve: &Curve) -> Result<Curve, BrepError> {
        Ok(match curve {
            Curve::Line { origin, direction } => Curve::Line {
                origin: self.point(*origin),
                direction: UnitVec3::new_normalize(self.vector(direction.into_inner())),
            },
            Curve::Circle { frame, radius } => {
                Curve::Circle { frame: self.frame(node, frame)?, radius: *radius }
            }
            Curve::Nurbs(c) => Curve::Nurbs(
                NurbsCurve::new(
                    c.degree(),
                    c.knots().to_vec(),
                    c.control_points().iter().map(|p| self.point(*p)).collect(),
                    c.weights().to_vec(),
                )
                .map_err(|e| refused(node, e))?,
            ),
            Curve::Ellipse { .. } => return Err(refused(node, "an ellipse is not turned")),
        })
    }

    fn surface(self, node: NodeId, surface: &Surface) -> Result<Surface, BrepError> {
        Ok(match surface {
            Surface::Plane { frame } => Surface::Plane { frame: self.frame(node, frame)? },
            Surface::Cylinder { frame, radius } => {
                Surface::Cylinder { frame: self.frame(node, frame)?, radius: *radius }
            }
            Surface::Cone { frame, radius, half_angle } => Surface::Cone {
                frame: self.frame(node, frame)?,
                radius: *radius,
                half_angle: *half_angle,
            },
            Surface::Nurbs(s) => Surface::Nurbs(
                NurbsSurface::new(
                    s.degree(),
                    s.knots().map(<[f64]>::to_vec),
                    s.control_points().iter().map(|p| self.point(*p)).collect(),
                    s.weights().to_vec(),
                )
                .map_err(|e| refused(node, e))?,
            ),
            Surface::EllipticCylinder { .. } | Surface::Sphere { .. } | Surface::Torus { .. } => {
                return Err(refused(node, "a surface of a kind not turned"));
            }
        })
    }
}

impl Face {
    /// The face as arris's builder takes it, its geometry added to `m`, its tolerance at
    /// least `least`, and each loop as it is walked seen from outside the material.
    fn spec(&self, m: &mut Model, least: f64) -> FaceSpec {
        let loops = self
            .loops
            .iter()
            .map(|uses| {
                let stored: Vec<_> = uses
                    .iter()
                    .map(|u| (u.edge, u.orientation, m.add_curve2(u.pcurve.clone())))
                    .collect();
                effective_uses(self.orientation, stored)
                    .into_iter()
                    .map(|(edge, orientation, pcurve)| UseSpec {
                        edge: EdgeKey::New(edge),
                        orientation,
                        pcurve,
                    })
                    .collect()
            })
            .collect();
        FaceSpec::New {
            surface: m.add_surface(self.surface.clone()),
            orientation: self.orientation,
            loops,
            tolerance: self.tolerance.max(least),
        }
    }
}

impl Spec {
    /// The solid `body` of `m`, its faces in `m`'s order.
    pub(crate) fn of_body(node: NodeId, m: &Model, body: Body) -> Result<Self, BrepError> {
        let mut spec = Spec::default();
        let (mut vertices, mut edges) = (BTreeMap::new(), BTreeMap::new());
        for handle in m.faces(body).map_err(|e| refused(node, e))? {
            let face = m.face(handle.id).map_err(|e| refused(node, e))?;
            let mut loops = Vec::new();
            for found in face.loops() {
                let mut uses = Vec::new();
                for coedge in found.coedges() {
                    let id = coedge.edge();
                    let next = spec.edges.len();
                    let index = *edges.entry(id).or_insert(next);
                    if index == next {
                        let edge = m.edge(id).map_err(|e| refused(node, e))?;
                        let curve = match edge.curve() {
                            Some((curve, _)) => {
                                Some(m.curve(curve).map_err(|e| refused(node, e))?.clone())
                            }
                            None => None,
                        };
                        let mut vertex = |v| -> Result<usize, BrepError> {
                            let next = spec.vertices.len();
                            let k = *vertices.entry(v).or_insert(next);
                            if k == next {
                                let found = m.vertex(v).map_err(|e| refused(node, e))?;
                                spec.vertices.push((found.point(), found.tolerance()));
                            }
                            Ok(k)
                        };
                        let (start, end) = (vertex(edge.start())?, vertex(edge.end())?);
                        spec.edges.push(Edge {
                            curve,
                            range: edge.range(),
                            start,
                            end,
                            tolerance: edge.tolerance(),
                        });
                    }
                    let pcurve = m.curve2(coedge.pcurve()).map_err(|e| refused(node, e))?.clone();
                    uses.push(Use { edge: index, orientation: coedge.orientation(), pcurve });
                }
                loops.push(uses);
            }
            spec.faces.push(Face {
                surface: m.surface(face.surface()).map_err(|e| refused(node, e))?.clone(),
                orientation: handle.orientation,
                loops,
                tolerance: face.tolerance(),
            });
        }
        Ok(spec)
    }

    /// The solid turned about z by `angle`, anticlockwise seen from +z: its points, its
    /// curves' and surfaces' points and frames mapped by the angle's sine and cosine; its
    /// pcurves, in each surface's own parameters, as they are. At angle 0, the solid itself.
    pub(crate) fn turned(&self, node: NodeId, angle: f64) -> Result<Self, BrepError> {
        if angle == 0.0 {
            return Ok(self.clone());
        }
        let (sin, cos) = stampo::internal::sin_cos(angle);
        let turn = Turn { sin, cos };
        let edges = self
            .edges
            .iter()
            .map(|e| {
                let curve = e.curve.as_ref().map(|c| turn.curve(node, c)).transpose()?;
                Ok(Edge { curve, ..e.clone() })
            })
            .collect::<Result<_, BrepError>>()?;
        let faces = self
            .faces
            .iter()
            .map(|f| Ok(Face { surface: turn.surface(node, &f.surface)?, ..f.clone() }))
            .collect::<Result<_, BrepError>>()?;
        let vertices = self.vertices.iter().map(|(p, t)| (turn.point(*p), *t)).collect();
        Ok(Spec { vertices, edges, faces })
    }

    /// The solid assembled in `m` and checked at arris's fast level, as its STEP reader
    /// checks what it reads: the body, its faces in this solid's order.
    pub(crate) fn build(&self, node: NodeId, m: &mut Model) -> Result<Body, BrepError> {
        let tolerance = m.precision().default_tolerance;
        let vertices = self
            .vertices
            .iter()
            .map(|(point, t)| VertexSpec::New { point: *point, tolerance: t.max(tolerance) })
            .collect();
        let mut assembly = Assembly { vertices, ..Assembly::default() };
        for edge in &self.edges {
            let geometry = match &edge.curve {
                Some(curve) => {
                    EdgeGeometry::Curve { curve: m.add_curve(curve.clone()), range: edge.range }
                }
                None => EdgeGeometry::Degenerate { range: edge.range },
            };
            assembly.edges.push(EdgeSpec::New {
                geometry,
                start: VertexKey::New(edge.start),
                end: VertexKey::New(edge.end),
                tolerance: edge.tolerance.max(tolerance),
            });
        }
        assembly.shells = vec![self.faces.iter().map(|f| f.spec(m, tolerance)).collect()];
        let (builder, _) =
            Builder::assemble(m, tolerance, assembly).map_err(|e| refused(node, e))?;
        let built = builder.finish(m, BodyKind::Solid).map_err(|e| refused(node, e))?;
        let report = check(m, built.body, Level::Fast);
        if !report.is_ok() {
            return Err(refused(node, report));
        }
        Ok(built.body)
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::FRAC_PI_2;

    use stampo::Unit;
    use stampo_param::{Extrusion, Graph, Node};

    /// A solid turned by the `f64` nearest a quarter turn takes each vertex (x, y, z) to
    /// (−y, x, z) bit for bit, as the SDF's copy does: its sine and cosine 1 and 0 exactly
    /// (ADR-0044 item 5), where `FRAC_PI_2.sin_cos()`'s cosine is 6.1e-17.
    #[test]
    fn a_quarter_turn_is_exact() {
        let mut graph = Graph::new(Unit::Millimetre);
        let square = vec![[2.0, 0.5], [3.0, 0.5], [3.0, 1.5], [2.0, 1.5]];
        let node = graph.add(Node::Extrusion(Extrusion::new(square, 0.0, 1.0))).unwrap();
        let Ok(Node::Extrusion(extrusion)) = graph.get(node) else { panic!("no extrusion") };
        let spec = crate::extrusion::solid(&graph, node, extrusion, 1.0).unwrap().0;
        let turned = spec.turned(node, FRAC_PI_2).unwrap();
        assert_eq!(spec.vertices.len(), 8);
        for ((p, _), (q, _)) in spec.vertices.iter().zip(&turned.vertices) {
            let want = [-p.y, p.x, p.z].map(f64::to_bits);
            assert_eq!([q.x, q.y, q.z].map(f64::to_bits), want, "{p:?}");
        }
    }
}
