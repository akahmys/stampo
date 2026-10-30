//! Shape graphs to B-reps built with truck and written as STEP (ARCHITECTURE.md §6).
//!
//! A thickened ruled surface, a blade, is built as one solid, its faces bicubic patches
//! fitted through its zero set; a cylinder and an extrusion and a revolution of a polygon or
//! a closed curve are built exact, of planes and rational surfaces by truck's sweeps; a union's operands and a pattern's copies are solids apart,
//! each copy the solid turned about z, and a composite is its root. Other nodes are refused by
//! [`BrepError::Unsupported`] until they are built.
//!
//! STEP is read by running OpenCASCADE's DRAWEXE, which the user installs: [`read`] gives
//! a file's triangulation, each triangle with the face it came from.

/// truck's modelling crate, at the version stampino-brep is built with, so that its types
/// are the ones [`Brep::solids`] returns.
pub use truck_modeling;

mod blade;
mod curve;
mod cylinder;
pub mod error;
mod extrusion;
mod fit;
mod instance;
mod profile;
mod read;
mod revolution;
mod scroll;
mod step;
mod vector;

pub use error::{BrepError, ReadError};
pub use read::{Names, Part, ReadLimits, Reader, Triangulation, read, take};

use stampino::Unit;
use stampino_param::{Graph, Node, NodeId, Profile, Value, graph_hash};
use truck_modeling::{Matrix4, Solid, builder};

/// A shape graph's B-rep: its solids in millimetres, and the names of their faces.
#[derive(Debug, Clone)]
pub struct Brep {
    name: String,
    solids: Vec<Solid>,
    faces: Vec<String>,
}

impl Brep {
    /// The name its STEP file's header gives it: the graph hash, in lower-case hex.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its solids, in millimetres.
    #[must_use]
    pub fn solids(&self) -> &[Solid] {
        &self.solids
    }

    /// The names of its faces, each solid's in its shell's order: `n<node>/c<j>/f<k>`, the
    /// node the solid was built from, the solid's place among that node's copies, ordered by
    /// their angles, and the face's place among its faces.
    #[must_use]
    pub fn face_names(&self) -> &[String] {
        &self.faces
    }

    /// Its STEP text, in millimetres, the same bytes for the same B-rep.
    ///
    /// # Errors
    ///
    /// [`BrepError::Text`] if truck's text lacks the header line or the face names that
    /// stampino writes into it.
    pub fn step(&self) -> Result<String, BrepError> {
        step::text(&self.solids, &self.name, &self.faces)
    }
}

/// The B-rep of the solid `root` of `graph`, whose lengths are in `unit`: a solid for each
/// shape instance `root` reaches, each once, ordered by node and then by angle.
///
/// # Errors
///
/// [`BrepError::Unsupported`] for a node not built as a B-rep yet, [`BrepError::TooMany`]
/// past the most solids a B-rep is built of, [`BrepError::TooManyPoints`] past the most
/// points its faces are fitted through, each node's once, and [`BrepError::TooManyFaces`]
/// past the most faces, each instance's, all counted before any is built, and the errors in
/// evaluating its geometry, fitting its faces and joining them as a solid, each naming the
/// node.
pub fn brep(graph: &Graph, root: NodeId, unit: Unit) -> Result<Brep, BrepError> {
    // 1 mm is 1e-3 m: the factor is exactly 1 for the millimetre.
    let scale = unit.metres() * 1000.0;
    let instances = instance::instances(graph, root)?;
    let (mut fitted, mut written): (usize, usize) = (0, 0);
    let mut last = None;
    for (node, _) in &instances {
        let each = match last {
            Some((id, each)) if id == *node => each,
            _ => {
                fitted = fitted.saturating_add(points(graph, *node)?);
                if fitted > MAX_POINTS {
                    return Err(BrepError::TooManyPoints { node: *node, limit: MAX_POINTS });
                }
                faces(graph, *node)?
            }
        };
        last = Some((*node, each));
        written = written.saturating_add(each);
        if written > MAX_FACES {
            return Err(BrepError::TooManyFaces { node: *node, limit: MAX_FACES });
        }
    }
    let mut built: Option<(NodeId, Solid)> = None;
    let (mut solids, mut faces, mut copy) = (Vec::new(), Vec::new(), 0);
    for (node, bits) in instances {
        let base = match built {
            Some((id, ref solid)) if id == node => solid,
            _ => {
                copy = 0;
                &built.insert((node, solid(graph, node, scale)?)).1
            }
        };
        let solid = turned(base, f64::from_bits(bits));
        let number = node.to_string();
        let number = number.trim_start_matches('#');
        let count: usize = solid.boundaries().iter().map(|shell| shell.len()).sum();
        faces.extend((0..count).map(|k| format!("n{number}/c{copy}/f{k}")));
        solids.push(solid);
        copy += 1;
    }
    let name = graph_hash(graph, root)?.iter().map(|b| format!("{b:02x}")).collect();
    Ok(Brep { name, solids, faces })
}

/// The lengths `values` of `node`, multiplied by `scale`.
///
/// # Errors
///
/// The graph's error reading one, and [`BrepError::NotFinite`] for one not finite once
/// scaled.
fn lengths<const N: usize>(
    graph: &Graph,
    node: NodeId,
    values: [Value; N],
    scale: f64,
) -> Result<[f64; N], BrepError> {
    let mut out = [0.0; N];
    for (length, value) in out.iter_mut().zip(values) {
        *length = graph.number(value)? * scale;
    }
    if !out.iter().all(|n| n.is_finite()) {
        return Err(BrepError::NotFinite { node });
    }
    Ok(out)
}

/// The solid of the shape `node`, in millimetres, its lengths multiplied by `scale`.
fn solid(graph: &Graph, node: NodeId, scale: f64) -> Result<Solid, BrepError> {
    match graph.get(node)? {
        Node::Thickening(thickening) => blade::solid(graph, node, thickening, scale),
        Node::Cylinder(cylinder) => cylinder::solid(graph, node, cylinder, scale),
        Node::Extrusion(extrusion) => extrusion::solid(graph, node, extrusion, scale),
        Node::Revolution(revolution) => revolution::solid(graph, node, revolution, scale),
        Node::Scroll(scroll) => scroll::solid(graph, node, scroll, scale),
        Node::Union(_)
        | Node::CircularPattern(_)
        | Node::Curve(_)
        | Node::Law(_)
        | Node::MeridionalMap(_)
        | Node::OnMap(_)
        | Node::Ruled(_)
        | Node::Parameter(_)
        | Node::Formula(_)
        | Node::Composite(_)
        | Node::Difference(_) => Err(BrepError::Unsupported { node }),
    }
}

/// The most points a B-rep's faces are fitted through: 2²⁰, about 5 s to fit in the dev
/// profile at a scroll's 128 points along a piece of its turn, the most it takes, at about
/// 5 µs a point (1.30 ms for a side of 2 × 129, measured 2026-10-28).
const MAX_POINTS: usize = 1 << 20;

/// The most faces a B-rep is written with: 2¹⁶, about 2.8 s, 0.74 GB and 152 MB of STEP in
/// the dev profile for exact faces, at 300 000 a revolution's 12.6 s, 3.39 GB and 696 MB
/// (measured 2026-10-31); 1024 blades are 43 008.
const MAX_FACES: usize = 1 << 16;

/// The most faces of the shape `node`, as it is built: a revolution's polygon may lose its
/// run along the axis.
fn faces(graph: &Graph, node: NodeId) -> Result<usize, BrepError> {
    let edges = |profile: &Profile| match profile {
        Profile::Polygon(points) => Ok(points.len()),
        Profile::Curve(id) => curve::edge_count(graph, node, *id),
    };
    Ok(match graph.get(node)? {
        Node::Thickening(_) => blade::FACES,
        // Its bottom, its side in three thirds, its top.
        Node::Cylinder(_) => 5,
        Node::Extrusion(extrusion) => edges(extrusion.profile())?.saturating_add(2),
        // Three faces for each edge turned, and two discs where a polygon meets the axis.
        Node::Revolution(revolution) => {
            let profile = revolution.profile();
            let discs = match profile {
                Profile::Polygon(points) if points.iter().any(|p| p[0] == 0.0) => 2,
                Profile::Polygon(_) | Profile::Curve(_) => 0,
            };
            edges(profile)?.saturating_mul(3).saturating_add(discs)
        }
        Node::Scroll(scroll) => scroll::faces(graph, node, scroll)?,
        Node::Union(_)
        | Node::CircularPattern(_)
        | Node::Curve(_)
        | Node::Law(_)
        | Node::MeridionalMap(_)
        | Node::OnMap(_)
        | Node::Ruled(_)
        | Node::Parameter(_)
        | Node::Formula(_)
        | Node::Composite(_)
        | Node::Difference(_) => 0,
    })
}

/// The number of points the faces of the shape `node` are fitted through: none for a shape
/// whose faces are exact.
fn points(graph: &Graph, node: NodeId) -> Result<usize, BrepError> {
    Ok(match graph.get(node)? {
        Node::Thickening(_) => blade::POINTS,
        Node::Scroll(scroll) => scroll::points(graph, node, scroll)?,
        Node::Cylinder(_)
        | Node::Extrusion(_)
        | Node::Revolution(_)
        | Node::Union(_)
        | Node::CircularPattern(_)
        | Node::Curve(_)
        | Node::Law(_)
        | Node::MeridionalMap(_)
        | Node::OnMap(_)
        | Node::Ruled(_)
        | Node::Parameter(_)
        | Node::Formula(_)
        | Node::Composite(_)
        | Node::Difference(_) => 0,
    })
}

/// `solid` turned about z by `angle`, anticlockwise seen from +z, as evaluation turns a
/// pattern's copy: its points, curves' and surfaces' control points mapped by the matrix
/// of `angle`'s sine and cosine, which cgmath takes by columns.
fn turned(solid: &Solid, angle: f64) -> Solid {
    let (sin, cos) = angle.sin_cos();
    #[rustfmt::skip]
    let matrix = Matrix4::new(
        cos, sin, 0.0, 0.0,
        -sin, cos, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, 0.0, 1.0,
    );
    builder::transformed(solid, matrix)
}

#[cfg(test)]
mod tests {
    use std::f64::consts::{PI, TAU};

    use stampino::Unit;
    use stampino_param::{
        Curve, Cylinder, Extrusion, Graph, Law, Node, NodeId, Profile, Revolution, Scroll, Value,
    };

    use super::{brep, faces};

    /// A shape's faces as counted before it is built, and as built.
    fn counted(graph: &Graph, node: NodeId) -> (usize, usize) {
        let built = brep(graph, node, Unit::Millimetre).unwrap().face_names().len();
        (faces(graph, node).unwrap(), built)
    }

    /// The count is the faces built for a cylinder, an extrusion of a polygon and of a
    /// circle's four spans, a revolution clear of the axis, of a polygon and of a circle, and
    /// a scroll; for a revolution along the axis, which loses its run there, more than built.
    #[test]
    fn faces_are_counted_as_built_or_more() {
        let mut graph = Graph::new();
        let mut add = |node| graph.add(node).unwrap();
        let square = vec![[2.0, 0.0], [3.0, 0.0], [3.0, 1.0], [2.0, 1.0]];
        let cylinder = add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)));
        let prism = add(Node::Extrusion(Extrusion::new(square.clone(), 0.0, 1.0)));
        let circle = add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)));
        let disc = add(Node::Extrusion(Extrusion::of(Profile::Curve(circle), 0.0, 1.0)));
        let ring = add(Node::Revolution(Revolution::new(square)));
        let off = add(Node::Curve(Curve::circle([3.0, 0.0], 1.0)));
        let torus = add(Node::Revolution(Revolution::of(Profile::Curve(off))));
        let hub =
            vec![[0.0, -3.0], [40.0, -3.0], [40.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
        let hub = add(Node::Revolution(Revolution::new(hub)));
        let laws = [Law::linear(46.0, 54.0), Law::linear(7.0, 12.0)].map(|l| add(Node::Law(l)));
        let gon = (0..24_u32).map(|k| TAU * f64::from(k) / 24.0).map(|a| [a.cos(), a.sin()]);
        let angles = [Value::Number(0.0), Value::Number(1.9 * PI)];
        let profile = Profile::Polygon(gon.collect());
        let scroll = add(Node::Scroll(Scroll::new(profile, laws, 4.0, angles, 1.5)));
        let shapes = [(cylinder, 5), (prism, 6), (disc, 6), (ring, 12), (torus, 12), (scroll, 26)];
        for (node, faces) in shapes {
            assert_eq!(counted(&graph, node), (faces, faces), "node {node}");
        }
        assert_eq!(counted(&graph, hub), (20, 11));
    }
}
