//! A B-rep's faces named as the SDF names them (ADR-0038), against the SDF itself
//! (TESTING.md T8): each shape written as STEP and read back by OpenCASCADE's DRAWEXE, run,
//! its source never read (AGENTS.md S1; ADR-0030), each triangle's face's name is the name
//! of the face deciding the field at the triangle's centroid, `stampino::faces_at`, which
//! the B-rep's naming does not use.
//!
//! The shapes and deflections are Q19's spike's (`spikes/named-faces`), where no B-rep face
//! held triangles of two SDF faces: a cylinder, boxes wound both ways, a ring, a curve
//! extruded, a sphere, a difference, an intersection, a circular pattern, a grid of linear
//! patterns, a transform, the plate, a scroll and one whose law has knots inside. Ignored
//! without DRAWEXE on the PATH.

use std::f64::consts::PI;

use stampino::{Settings, Unit, faces_at};
use stampino_brep::{Names, read};
use stampino_param::primitives::{cuboid, sphere};
use stampino_param::{
    CircularPattern, Curve, Cylinder, Difference, Extrusion, Graph, Intersection, Law,
    LinearPattern, MeridionalMap, Node, NodeId, OnMap, Profile, Revolution, Ruled, Scroll,
    Thickening, Transform, Value,
};

mod common;
use common::brep;

/// A shape: its name, the graph and root, the voxel the field is set up at, and the
/// deflection DRAWEXE triangulates to.
type Shape = (&'static str, Graph, NodeId, f64, f64);

/// The plate of tests/write.rs: the rectangle 4.5 × 3 thickened to 1.
fn plate(g: &mut Graph) -> NodeId {
    const LENGTH: f64 = 1.386_294_361_119_890_6;
    let line = g.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, 0.0]]))).unwrap();
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = g.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]]))).unwrap();
        let map = g.add(Node::MeridionalMap(MeridionalMap::new(disc))).unwrap();
        paths.push(g.add(Node::OnMap(OnMap::new(map, line))).unwrap());
    }
    let surface = g.add(Node::Ruled(Ruled::new(paths[0], paths[1]))).unwrap();
    let law = g.add(Node::Law(Law::constant(1.0))).unwrap();
    g.add(Node::Thickening(Thickening::new(surface, law, 1.0))).unwrap()
}

/// A scroll of the regular polygon of `sides` about ρ given by `rho`, scaled 7 to 12, turned
/// 1.9π.
fn scroll(g: &mut Graph, sides: u32, rho: Law) -> NodeId {
    let step = 2.0 * PI / f64::from(sides);
    let gon = (0..sides).map(|k| f64::from(k) * step).map(|a| [a.cos(), a.sin()]).collect();
    let laws = [rho, Law::linear(7.0, 12.0)].map(|law| g.add(Node::Law(law)).unwrap());
    let angles = [Value::Number(0.0), Value::Number(1.9 * PI)];
    g.add(Node::Scroll(Scroll::new(Profile::Polygon(gon), laws, 4.0, angles, 1.5))).unwrap()
}

/// The shape `name` that `build` adds, at the voxel `h` and the deflection `deflection`.
fn shape(
    name: &'static str,
    build: &dyn Fn(&mut Graph) -> NodeId,
    h: f64,
    deflection: f64,
) -> Shape {
    let mut g = Graph::new();
    let root = build(&mut g);
    (name, g, root, h, deflection)
}

/// The shapes each of one node.
fn single() -> Vec<Shape> {
    let mut out = Vec::new();
    let mut add = |name, build: &dyn Fn(&mut Graph) -> NodeId, h, deflection| {
        out.push(shape(name, build, h, deflection));
    };
    add("cylinder", &|g| g.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0))).unwrap(), 0.25, 0.02);
    add("box", &|g| cuboid(g, [8.0, 6.0, 4.0]).unwrap(), 0.25, 0.02);
    let clockwise = vec![[-4.0, -3.0], [-4.0, 3.0], [4.0, 3.0], [4.0, -3.0]];
    let cw = |g: &mut Graph| {
        g.add(Node::Extrusion(Extrusion::new(clockwise.clone(), -2.0, 2.0))).unwrap()
    };
    add("box-clockwise", &cw, 0.25, 0.02);
    let ring = |g: &mut Graph| {
        let ring = vec![[1.0, 0.0], [3.0, 0.0], [3.0, 2.0], [1.0, 2.0]];
        g.add(Node::Revolution(Revolution::new(ring))).unwrap()
    };
    add("ring", &ring, 0.125, 0.02);
    let disc = |g: &mut Graph| {
        let disc = g.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0))).unwrap();
        g.add(Node::Extrusion(Extrusion::of(Profile::Curve(disc), 0.0, 1.0))).unwrap()
    };
    add("curve-extrusion", &disc, 0.0625, 0.005);
    add("sphere", &|g| sphere(g, 5.0).unwrap(), 0.25, 0.02);
    add("plate", &plate, 0.125, 0.02);
    add("scroll", &|g| scroll(g, 24, Law::linear(46.0, 54.0)), 1.0, 0.2);
    let knotted = |g: &mut Graph| {
        // A cubic through five values, with knots inside, where the B-rep cuts its turn.
        let points = [[0.0, 46.0], [0.25, 48.0], [0.5, 51.0], [0.75, 52.0], [1.0, 54.0]];
        scroll(g, 8, Law::through(&points).unwrap())
    };
    add("scroll-knotted", &knotted, 1.0, 0.2);
    out
}

/// The shapes made of others: a difference, an intersection, patterns and a transform.
fn composed() -> Vec<Shape> {
    let mut out = Vec::new();
    let mut add = |name, build: &dyn Fn(&mut Graph) -> NodeId, h, deflection| {
        out.push(shape(name, build, h, deflection));
    };
    let tube = |g: &mut Graph| {
        let a = g.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0))).unwrap();
        let b = g.add(Node::Cylinder(Cylinder::new(3.0, -1.0, 11.0))).unwrap();
        g.add(Node::Difference(Difference::new(a, b))).unwrap()
    };
    add("tube", &tube, 0.25, 0.02);
    let common = |g: &mut Graph| {
        let square = vec![[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]];
        let cube = g.add(Node::Extrusion(Extrusion::new(square, -5.0, 5.0))).unwrap();
        let c = g.add(Node::Cylinder(Cylinder::new(3.0, -10.0, 10.0))).unwrap();
        g.add(Node::Intersection(Intersection::new(cube, c))).unwrap()
    };
    add("common", &common, 0.25, 0.02);
    let pattern = |g: &mut Graph| {
        let square = vec![[5.0, -1.0], [7.0, -1.0], [7.0, 1.0], [5.0, 1.0]];
        let e = g.add(Node::Extrusion(Extrusion::new(square, 0.0, 1.0))).unwrap();
        g.add(Node::CircularPattern(CircularPattern::new(e, 3))).unwrap()
    };
    add("circular-pattern", &pattern, 0.125, 0.02);
    let grid = |g: &mut Graph| {
        let c = g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0))).unwrap();
        let row = g.add(Node::LinearPattern(LinearPattern::new(c, [4.0, 0.0, 0.0], 2.0)));
        let row = row.unwrap();
        g.add(Node::LinearPattern(LinearPattern::new(row, [0.0, 4.0, 0.0], 2.0))).unwrap()
    };
    add("grid", &grid, 0.125, 0.01);
    let transform = |g: &mut Graph| {
        let ell = vec![[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0], [1.0, 2.0], [0.0, 2.0]];
        let e = g.add(Node::Extrusion(Extrusion::new(ell, 0.0, 1.0))).unwrap();
        let t = Transform::new(e)
            .mirrored([1.0, 1.0, 0.0])
            .turned([1.0, 2.0, 3.0], 0.7)
            .moved([3.0, -2.0, 5.0]);
        g.add(Node::Transform(t)).unwrap()
    };
    add("transform", &transform, 0.0625, 0.01);
    out
}

/// Each triangle read back is named as the face deciding the field at its centroid.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn each_face_read_back_is_named_by_the_sdf_s_face_there() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    for (name, graph, root, h, deflection) in single().into_iter().chain(composed()) {
        let brep = brep(&graph, root, Unit::Millimetre).unwrap();
        let file = dir.join(format!("names-{name}.stp"));
        std::fs::write(&file, brep.step().unwrap()).unwrap();
        let mesh = read(&file, Unit::Millimetre, deflection).unwrap();
        let Names::Named(names) = mesh.names() else { panic!("{name}: unnamed") };
        let p = mesh.positions();
        let centroids: Vec<[f64; 3]> = mesh
            .triangles()
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|k| p[usize::try_from(k).unwrap()]);
                [0, 1, 2].map(|i| (a[i] + b[i] + c[i]) / 3.0)
            })
            .collect();
        let settings = Settings::new(h, Settings::DEFAULT_BAND, Unit::Millimetre).unwrap();
        let sdf = faces_at(&graph, root, &settings, &centroids).unwrap();
        let mut wrong = Vec::new();
        for ((face, at), c) in mesh.faces().iter().zip(&sdf).zip(&centroids) {
            let written = &names[usize::try_from(*face).unwrap()];
            if at.as_deref() != Some(written.as_str()) {
                wrong.push(format!("{written} at {c:?}, the SDF's {at:?}"));
            }
        }
        assert!(
            wrong.is_empty(),
            "{name}: {} of {}: {:?}",
            wrong.len(),
            sdf.len(),
            &wrong[..3.min(wrong.len())]
        );
    }
}
