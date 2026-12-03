//! Shape graphs to B-reps built with arris and written as STEP (ARCHITECTURE.md §6).
//!
//! A thickened ruled surface, a blade, is built as one solid, its faces bicubic patches
//! fitted through its zero set; a cylinder and an extrusion and a revolution of a polygon or
//! a closed curve are built exact, of planes, cylinders, cones and NURBS surfaces; a scroll's
//! sides are bicubic patches fitted through its points, its ends planes; a difference is one solid, cut by arris, each face named for the shape's
//! face it is a piece of; a union's operands and a pattern's copies are
//! solids apart, each copy the solid turned about z, and a composite is its root, until
//! [`Brep::fused`] fuses them into one. Each solid passes arris's fast check. Other nodes are refused by [`BrepError::Unsupported`] until
//! they are built.
//!
//! STEP is read by running OpenCASCADE's DRAWEXE, which the user installs: [`read`] gives
//! a file's triangulation, each triangle with the face it came from.

/// arris, at the version stampino-brep is built with, so that its types are the ones
/// [`Brep::model`] and [`Brep::bodies`] return.
pub use arris;

mod blade;
mod clear;
mod curve;
mod cylinder;
mod difference;
pub mod error;
mod extrusion;
mod fit;
mod fuse;
mod instance;
mod intersection;
mod kernel;
mod mass;
mod nurbs;
mod place;
mod profile;
mod read;
mod revolution;
mod scroll;
mod step;
mod sweep;

pub use error::{BrepError, ReadError};
pub use read::{Names, Part, ReadLimits, Reader, Triangulation, read, take};

use std::collections::{BTreeMap, BTreeSet};

use arris::topo::{Body, Model};
use stampino::{Affine, FaceNames};
use stampino_param::{
    Brepable, Graph, Joined, Node, NodeId, Profile, Role, Shape, Value, graph_hash,
};

use crate::instance::Instance;
use crate::kernel::Spec;

/// A solid and the name of each of its faces: the shape node it was made from and the face's
/// number among that shape's faces, as the SDF numbers them (ADR-0038).
pub(crate) type Labelled = (Spec, Vec<(NodeId, usize)>);

/// A shape's solid and each of its faces' number among the shape's faces, as the SDF
/// numbers them: pieces of one face share its number.
pub(crate) type Numbered = (Spec, Vec<usize>);

/// A shape graph's B-rep: its solids in millimetres, arris's bodies in a model of their own,
/// and the names of their faces.
#[derive(Debug, Clone)]
pub struct Brep {
    name: String,
    root: NodeId,
    model: Model,
    bodies: Vec<Body>,
    faces: Vec<String>,
}

impl Brep {
    /// The name its STEP file's header gives it: the graph hash, in lower-case hex.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The model its bodies are in.
    #[must_use]
    pub fn model(&self) -> &Model {
        &self.model
    }

    /// Its solids, arris's bodies in [`Brep::model`], in millimetres.
    #[must_use]
    pub fn bodies(&self) -> &[Body] {
        &self.bodies
    }

    /// The names of its faces, each solid's in its shell's order: the name of the SDF's face
    /// each was built from, as Hermite data and a named mesh give it ([`stampino::FaceNames`],
    /// ADR-0038), so that pieces of one face share its name.
    #[must_use]
    pub fn face_names(&self) -> &[String] {
        &self.faces
    }

    /// Its STEP text, in millimetres, the same bytes for the same B-rep.
    ///
    /// # Errors
    ///
    /// [`BrepError::Write`] if arris refuses to write it, and [`BrepError::Text`] if its
    /// text lacks its one data section, or the header line or the face names that stampino
    /// writes into it.
    pub fn step(&self) -> Result<String, BrepError> {
        step::text(&self.model, &self.bodies, &self.name, &self.faces)
    }

    /// Its solids fused by arris into one, each face named after the face it is a piece of,
    /// so that pieces of one face share its name; solids that do not meet are its lumps,
    /// written as solids apart. A B-rep of one solid is given as it is.
    ///
    /// # Errors
    ///
    /// [`BrepError::TooManyToFuse`] past the most faces a B-rep is fused with, counted
    /// before any is fused, and arris's refusal of the fusion, [`BrepError::Kernel`], each
    /// naming the graph's root.
    pub fn fused(&self) -> Result<Self, BrepError> {
        fuse::fused(self)
    }

    /// Its mass properties at unit density (volume in mm³, centroid in mm, inertia tensor
    /// about the centroid in mm⁵), integrated over its faces by arris (ARCHITECTURE.md §6,
    /// ADR-0047).
    ///
    /// A B-rep of several solids is fused first so overlapping operands are not double-counted;
    /// disjoint lumps are combined by the parallel-axis theorem.
    ///
    /// # Errors
    ///
    /// [`Brep::fused`]'s when fusing multiple solids, [`BrepError::Kernel`] if arris refuses
    /// the measurement, and [`BrepError::Eval`] with [`stampino::EvalError::NoVolume`] if the
    /// B-rep holds no positive volume.
    pub fn mass_properties(&self) -> Result<stampino::MassProperties, BrepError> {
        mass::measure(self).map(|(props, _)| props)
    }

    /// Its surface area in mm², integrated over its faces by arris (ARCHITECTURE.md §6,
    /// ADR-0047).
    ///
    /// A B-rep of several solids is fused first so overlapping operands are not double-counted.
    ///
    /// # Errors
    ///
    /// [`Brep::fused`]'s when fusing multiple solids, [`BrepError::Kernel`] if arris refuses
    /// the measurement, and [`BrepError::Eval`] with [`stampino::EvalError::NoVolume`] if the
    /// B-rep holds no positive volume.
    pub fn surface_area(&self) -> Result<f64, BrepError> {
        mass::measure(self).map(|(_, area)| area)
    }
}

/// The B-rep of the solid `shape`, a graph's root checked to have one, its lengths in the
/// graph's unit: a solid for each shape instance the root reaches, each once, ordered by node
/// and then by angle.
///
/// A root reaching an SDF-only node is an [`SdfOnly`](stampino_param::SdfOnly), which is not
/// taken (ADR-0013):
///
/// ```
/// use stampino::Unit;
/// use stampino_brep::brep;
/// use stampino_param::{Cylinder, Graph, Node, Representation};
///
/// let mut graph = Graph::new(Unit::Millimetre);
/// let body = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
/// let Representation::Brep(shape) = graph.representation(body)? else { panic!() };
/// let _ = brep(&shape);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// The same with the root a TPMS, SDF-only, does not compile, its type being the only
/// difference:
///
/// ```compile_fail
/// use stampino::Unit;
/// use stampino_brep::brep;
/// use stampino_param::{Cylinder, Graph, Node, Representation, Tpms, TpmsKind};
///
/// let mut graph = Graph::new(Unit::Millimetre);
/// let body = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
/// let root = graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, body, 10.0, 1.0)))?;
/// let Representation::SdfOnly(shape) = graph.representation(root)? else { panic!() };
/// let _ = brep(&shape);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// [`BrepError::Unsupported`] for a node not built as a B-rep yet, [`BrepError::TooMany`]
/// past the most solids a B-rep is built of, [`BrepError::TooManyPoints`] past the most
/// points its faces are fitted through, each node's once, and [`BrepError::TooManyFaces`]
/// past the most faces, each instance's, and [`BrepError::TooManyToCut`] past the most faces the
/// shapes of its differences have between them, each difference's once, all counted before
/// any is built, and the errors in
/// evaluating its geometry, fitting its faces and joining them as a solid, and arris's
/// refusal of a solid, [`BrepError::Kernel`], each naming the node.
pub fn brep(shape: &Brepable<'_>) -> Result<Brep, BrepError> {
    let (graph, root) = (shape.graph(), shape.root());
    // Written in millimetres, from the graph's unit (ADR-0019, amended 2026-11-22): 1 mm is
    // 1e-3 m, so the factor is exactly 1 for the millimetre.
    let scale = graph.unit().metres() * 1000.0;
    let (instances, placements) = instance::instances(graph, root)?;
    counted(graph, &instances)?;
    let names = FaceNames::new(graph, root)?;
    let mut built: Option<(NodeId, u64, Labelled)> = None;
    let (mut model, mut bodies, mut faces, mut written) =
        (Model::default(), Vec::new(), Vec::new(), Written::default());
    for (node, bits, row) in instances {
        // A general part's scale is taken into the lengths the solid is built with.
        let general = placements.general(node, row)?;
        let size = general.map_or(1.0, |g| g.scale());
        let base = match built {
            Some((id, at, ref spec)) if id == node && at == size.to_bits() => spec,
            _ => &built.insert((node, size.to_bits(), solid(graph, node, scale * size)?)).2,
        };
        let body = base.0.turned(node, f64::from_bits(bits))?.build(node, &mut model)?;
        let body = match general {
            Some(g) => place::placed(&mut model, node, body, &g, scale)?,
            None => body,
        };
        // A difference's faces are known once it is cut, and may be more than its shapes'
        // counted before: those written are counted again.
        written.add(node, base.0.faces.len())?;
        faces.extend(named(&names, &base.1, f64::from_bits(bits), general.as_ref())?);
        bodies.push(body);
    }
    let name = graph_hash(graph, root)?.iter().map(|b| format!("{b:02x}")).collect();
    Ok(Brep { name, root, model, bodies, faces })
}

/// The names of a solid's faces, `labels` each face's shape node and number, the solid
/// placed by `angle` about z, then by `general`: each named as the SDF names its face, a
/// difference's operands lying where it does.
///
/// # Errors
///
/// Those of [`FaceNames::names`]; [`BrepError::Kernel`] for a shape the root reaches no
/// instance of so placed, or a face it does not have.
fn named(
    names: &FaceNames<'_>,
    labels: &[(NodeId, usize)],
    angle: f64,
    general: Option<&Affine>,
) -> Result<Vec<String>, BrepError> {
    let mut shapes: BTreeMap<NodeId, Vec<String>> = BTreeMap::new();
    let mut out = Vec::with_capacity(labels.len());
    for (shape, k) in labels {
        if !shapes.contains_key(shape) {
            let found = names.names(*shape, angle, general)?;
            let found = found.ok_or_else(|| kernel::refused(*shape, "an instance unnamed"))?;
            shapes.insert(*shape, found);
        }
        let name = shapes.get(shape).and_then(|found| found.get(*k));
        out.push(name.ok_or_else(|| kernel::refused(*shape, format!("no face {k}")))?.clone());
    }
    Ok(out)
}

/// The points, faces and faces to cut of `instances`, counted before any is built: each
/// node's points and faces to cut once, its faces once for each copy.
///
/// # Errors
///
/// [`BrepError::TooManyPoints`], [`BrepError::TooManyToCut`] and [`BrepError::TooManyFaces`]
/// past their limits, naming the node that passes it, and the errors in counting a node.
fn counted(graph: &Graph, instances: &BTreeSet<Instance>) -> Result<(), BrepError> {
    let (mut fitted, mut written) = (0_usize, Written::default());
    let (mut cut, mut common): (usize, usize) = (0, 0);
    let mut last = None;
    for (node, _, _) in instances {
        let each = match last {
            Some((id, each)) if id == *node => each,
            _ => {
                fitted = fitted.saturating_add(points(graph, *node)?);
                if fitted > MAX_POINTS {
                    return Err(BrepError::TooManyPoints { node: *node, limit: MAX_POINTS });
                }
                let each = faces(graph, *node)?;
                // Each difference and intersection is made on its own: their shapes' faces are
                // counted together, those with an intersection among them apart.
                if matches!(graph.get(*node)?, Node::Difference(_) | Node::Intersection(_)) {
                    let counts = difference::counts(graph, *node)?;
                    let total = if counts.common { &mut common } else { &mut cut };
                    *total = total.saturating_add(each);
                    if *total > counts.limit() {
                        return Err(BrepError::TooManyToCut { node: *node, limit: counts.limit() });
                    }
                }
                each
            }
        };
        last = Some((*node, each));
        written.add(*node, each)?;
    }
    Ok(())
}

/// The faces a B-rep is written with so far, held to [`MAX_FACES`]: counted before any
/// solid is built, and again as each is.
#[derive(Default)]
struct Written(usize);

impl Written {
    /// Adds `faces`, the shape `node`'s.
    ///
    /// # Errors
    ///
    /// [`BrepError::TooManyFaces`] past [`MAX_FACES`], naming `node`.
    fn add(&mut self, node: NodeId, faces: usize) -> Result<(), BrepError> {
        self.0 = self.0.saturating_add(faces);
        if self.0 > MAX_FACES {
            return Err(BrepError::TooManyFaces { node, limit: MAX_FACES });
        }
        Ok(())
    }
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

/// The solid of the shape, difference or intersection `node`, in millimetres, its lengths
/// multiplied by `scale`, with its faces' names.
// Bounded recursion: a difference or an intersection builds its operands, at most
// `difference::MAX_CUT` shapes in all, counted before any is built.
fn solid(graph: &Graph, node: NodeId, scale: f64) -> Result<Labelled, BrepError> {
    let spec = match graph.get(node)?.role() {
        Role::Joined(Joined::Difference(difference)) => {
            return difference::solid(graph, node, difference, scale);
        }
        Role::Joined(Joined::Intersection(intersection)) => {
            return intersection::solid(graph, node, intersection, scale);
        }
        Role::Shape(Shape::Thickening(thickening)) => blade::solid(graph, node, thickening, scale),
        Role::Shape(Shape::Cylinder(cylinder)) => cylinder::solid(graph, node, cylinder, scale),
        Role::Shape(Shape::Extrusion(extrusion)) => extrusion::solid(graph, node, extrusion, scale),
        Role::Shape(Shape::Revolution(revolution)) => {
            revolution::solid(graph, node, revolution, scale)
        }
        Role::Shape(Shape::Scroll(scroll)) => scroll::solid(graph, node, scroll, scale),
        Role::Shape(Shape::Sweep(sweep)) => sweep::solid(graph, node, sweep, scale),
        Role::Shape(Shape::Loft(loft)) => sweep::loft_solid(graph, node, loft, scale),
        Role::Joined(Joined::Blend(_) | Joined::Chamfer(_))
        | Role::Placed(_)
        | Role::Meshed(_)
        | Role::Other(_) => Err(BrepError::Unsupported { node }),
    }?;
    let (spec, numbers) = spec;
    if numbers.len() != spec.faces.len() {
        return Err(kernel::refused(node, "faces not each numbered"));
    }
    Ok((spec, numbers.into_iter().map(|k| (node, k)).collect()))
}

/// The most points a B-rep's faces are fitted through: 2²⁰, about 5 s to fit in the dev
/// profile at a scroll's 128 points along a piece of its turn, the most it takes, at about
/// 5 µs a point (1.30 ms for a side of 2 × 129, measured 2026-10-28). It bounds the fit, not
/// the write: arris's STEP writer integrates each face's flux, about 6 ms a surface of
/// degrees 1 × 3 and 50 ms one of 3 × 3, a 1000-sided polygon swept along a bend taking 22.93 s
/// (spike Q37, 2026-12-03), a time accepted (ADR-0043).
const MAX_POINTS: usize = 1 << 20;

/// The most faces a B-rep is written with: 2¹⁶, an extrusion's built in 2.9 s and written
/// in 5.3 s in all, 1.75 GB and 238 MB of STEP, a revolution's 5.4 s, 1.12 GB and 162 MB, in
/// the dev profile (measured 2026-10-31 on a quiet machine); 1024 blades are 43 008, and
/// cost most to write (`instance::MAX_SOLIDS`).
const MAX_FACES: usize = 1 << 16;

/// The most faces of the shape `node`, as it is built: a polygon may lose an edge it repeats
/// a point by.
fn faces(graph: &Graph, node: NodeId) -> Result<usize, BrepError> {
    let edges = |profile: &Profile| match profile {
        Profile::Polygon(points) => Ok(points.len()),
        Profile::Curve(id) => curve::span_count(graph, node, *id),
    };
    Ok(match graph.get(node)?.role() {
        Role::Shape(Shape::Thickening(_)) => blade::FACES,
        // Its bottom, its side, its top.
        Role::Shape(Shape::Cylinder(_)) => 3,
        Role::Shape(Shape::Extrusion(extrusion)) => edges(extrusion.profile())?.saturating_add(2),
        // A face for each edge turned off the axis.
        Role::Shape(Shape::Revolution(revolution)) => match revolution.profile() {
            Profile::Polygon(points) => {
                let next = points.iter().cycle().skip(1);
                points.iter().zip(next).filter(|(a, b)| a[0] != 0.0 || b[0] != 0.0).count()
            }
            Profile::Curve(id) => curve::span_count(graph, node, *id)?,
        },
        Role::Shape(Shape::Scroll(scroll)) => scroll::faces(graph, node, scroll)?,
        // Its operands' faces, before it is cut; those it is written with are counted again.
        Role::Joined(Joined::Difference(_) | Joined::Intersection(_)) => {
            difference::counts(graph, node)?.faces
        }
        Role::Shape(Shape::Sweep(sweep)) => sweep::faces(graph, node, sweep)?,
        Role::Shape(Shape::Loft(loft)) => sweep::loft_faces(graph, node, loft)?,
        Role::Joined(Joined::Blend(_) | Joined::Chamfer(_))
        | Role::Placed(_)
        | Role::Meshed(_)
        | Role::Other(_) => 0,
    })
}

/// The number of points the faces of the shape `node` are fitted through: none for a shape
/// whose faces are exact.
fn points(graph: &Graph, node: NodeId) -> Result<usize, BrepError> {
    Ok(match graph.get(node)?.role() {
        Role::Shape(Shape::Thickening(_)) => blade::POINTS,
        Role::Shape(Shape::Scroll(scroll)) => scroll::points(graph, node, scroll)?,
        Role::Shape(Shape::Sweep(sweep)) => sweep::points(graph, node, sweep)?,
        Role::Shape(Shape::Loft(loft)) => sweep::loft_points(graph, node, loft)?,
        Role::Joined(Joined::Difference(_) | Joined::Intersection(_)) => {
            difference::counts(graph, node)?.points
        }
        Role::Shape(Shape::Cylinder(_) | Shape::Extrusion(_) | Shape::Revolution(_))
        | Role::Joined(Joined::Blend(_) | Joined::Chamfer(_))
        | Role::Placed(_)
        | Role::Meshed(_)
        | Role::Other(_) => 0,
    })
}

#[cfg(test)]
mod tests {
    use std::f64::consts::{PI, TAU};

    use stampino::Unit;
    use stampino_param::{
        CircularPattern, Curve, Curve3d, Cylinder, Difference, Extrusion, Graph, Law, Loft, Node,
        NodeId, Profile, Representation, Revolution, Scroll, Section, Sweep, Value,
    };

    use super::{MAX_FACES, brep, faces};
    use crate::BrepError;

    /// A cut may be built with more faces than its shapes have: a comb of 12 teeth, 54
    /// faces, less a box of 6 across the teeth's upper ends, 60 counted, is built with 78,
    /// each tooth keeping its end below the box and gaining a piece of two of the box's
    /// faces. So 1024 copies, 61 440 faces counted, within 2¹⁶, are refused once built past
    /// it, naming the cut.
    #[test]
    fn faces_past_the_limit_once_cut_are_refused() {
        let mut graph = Graph::new(Unit::Millimetre);
        let mut comb = vec![[6.5, 7.0], [-6.5, 7.0], [-6.5, 6.0]];
        for k in 0..12_u32 {
            let a = -5.8 + f64::from(k);
            comb.extend([[a, 6.0], [a, -6.0], [a + 0.4, -6.0], [a + 0.4, 6.0]]);
        }
        comb.push([6.5, 6.0]);
        let comb = graph.add(Node::Extrusion(Extrusion::new(comb, 0.0, 1.0))).unwrap();
        let across = vec![[-7.3, -7.3], [7.3, -7.3], [7.3, -2.9], [-7.3, -2.9]];
        let across = graph.add(Node::Extrusion(Extrusion::new(across, 0.55, 2.0))).unwrap();
        let cut = graph.add(Node::Difference(Difference::new(comb, across))).unwrap();
        assert_eq!(counted(&graph, cut), (60, 78), "faces counted and built");
        const { assert!(1024 * 60 <= MAX_FACES && 1024 * 78 > MAX_FACES, "the copies' faces") };
        let copies = graph.add(Node::CircularPattern(CircularPattern::new(cut, 1024))).unwrap();
        let Ok(Representation::Brep(shape)) = graph.representation(copies) else {
            panic!("the copies have no B-rep");
        };
        let refused = brep(&shape).err();
        assert_eq!(refused, Some(BrepError::TooManyFaces { node: cut, limit: MAX_FACES }));
    }

    /// A shape's faces as counted before it is built, and as built.
    fn counted(graph: &Graph, node: NodeId) -> (usize, usize) {
        let Ok(Representation::Brep(shape)) = graph.representation(node) else {
            panic!("{node} has no B-rep");
        };
        let built = brep(&shape).unwrap().face_names().len();
        (faces(graph, node).unwrap(), built)
    }

    /// A square swept along the quarter circle of radius 10 about z, one span, and along the
    /// closed circle, four, added to `graph`.
    fn sweeps(graph: &mut Graph) -> [NodeId; 2] {
        let w = core::f64::consts::FRAC_1_SQRT_2;
        let r = 10.0;
        let quarter = Curve3d::new(
            2,
            vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            vec![[r, 0.0, 0.0], [r, r, 0.0], [0.0, r, 0.0]],
            vec![1.0, w, 1.0],
        );
        let corners =
            [[r, 0.0], [r, r], [0.0, r], [-r, r], [-r, 0.0], [-r, -r], [0.0, -r], [r, -r]];
        let mut points: Vec<[f64; 3]> = corners.iter().map(|[x, y]| [*x, *y, 0.0]).collect();
        points.push([r, 0.0, 0.0]);
        let knots = vec![0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0];
        let full = Curve3d::new(2, knots, points, vec![1.0, w, 1.0, w, 1.0, w, 1.0, w, 1.0]);
        let square = vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        [quarter, full].map(|path| {
            let path = graph.add(Node::Curve3d(path)).unwrap();
            let sweep = Sweep::new(Profile::Polygon(square.clone()), path, 1.0);
            graph.add(Node::Sweep(sweep)).unwrap()
        })
    }

    /// Lofts along the straight path from z = 0 to 4: a square to a square twice its size
    /// to the first again, a piece each side of the middle, and a square to the same square
    /// as a polyline curve, its sides the curve's spans, added to `graph`.
    fn lofts(graph: &mut Graph) -> [NodeId; 2] {
        let square = |s: f64| vec![[-s, -s], [s, -s], [s, s], [-s, s]];
        let mut closed = square(1.0);
        closed.extend(closed.first().copied());
        let curve = graph.add(Node::Curve(Curve::polyline(closed))).unwrap();
        let three = [(0.0, Profile::Polygon(square(1.0))), (0.4, Profile::Polygon(square(2.0)))]
            .into_iter()
            .chain([(1.0, Profile::Polygon(square(1.0)))]);
        let mixed = [(0.0, Profile::Polygon(square(1.0))), (1.0, Profile::Curve(curve))];
        [three.collect::<Vec<_>>(), mixed.to_vec()].map(|sections| {
            let path = Curve3d::polyline(vec![[0.0, 0.0, 0.0], [0.0, 0.0, 4.0]]);
            let path = graph.add(Node::Curve3d(path)).unwrap();
            let sections = sections.into_iter().map(|(at, p)| Section::new(at, p)).collect();
            graph.add(Node::Loft(Loft::new(path, sections, 2.0))).unwrap()
        })
    }

    /// The count is the faces built for a cylinder, an extrusion of a polygon and of a
    /// circle's four spans, a revolution clear of the axis, of a polygon and of a circle, one
    /// along the axis, which loses its run there, a cone, its apex on the axis, a scroll, and
    /// a sweep along an open path and a closed one, and a loft of three polygons and of a
    /// polygon and a curve.
    #[test]
    fn faces_are_counted_as_built_or_more() {
        let mut graph = Graph::new(Unit::Millimetre);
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
        let cone = add(Node::Revolution(Revolution::new(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]])));
        let laws = [Law::linear(46.0, 54.0), Law::linear(7.0, 12.0)].map(|l| add(Node::Law(l)));
        let gon = (0..24_u32).map(|k| TAU * f64::from(k) / 24.0).map(|a| [a.cos(), a.sin()]);
        let angles = [Value::Number(0.0), Value::Number(1.9 * PI)];
        let profile = Profile::Polygon(gon.collect());
        let scroll = add(Node::Scroll(Scroll::new(profile, laws, 4.0, angles, 1.5)));
        let [open, closed] = sweeps(&mut graph);
        let [three, mixed] = lofts(&mut graph);
        let shapes =
            [(cylinder, 3), (prism, 6), (disc, 6), (ring, 4), (torus, 4), (hub, 5), (cone, 2)];
        let lofts = [(three, 10), (mixed, 6)];
        let shapes = shapes.into_iter().chain([(scroll, 26), (open, 6), (closed, 16)]).chain(lofts);
        for (node, faces) in shapes {
            assert_eq!(counted(&graph, node), (faces, faces), "node {node}");
        }
    }
}
