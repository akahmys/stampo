//! Q29a's fixtures as tests (ADR-0044): faces two operands share, an edge alone shared, a
//! flush cut, coplanar faces, copies touching at a quarter turn and a cylinder standing on
//! a box, each placed so that its faces meet the lattice, at its voxels' corners and at
//! their centres. Every sample's sign, the SDF's at a voxel's centre and Hermite data's at
//! its corner, is the solid's at the sample moved along d = (1, √2, √3)/√6 by as little as
//! needed, M_d, decided exactly: each face a plane x_i = c or a cylinder's side, every
//! coordinate a dyadic rational f64 holds, so that each comparison is exact. d's components
//! are all positive, so that a point moved along it lies inside a box closed below and
//! open above, and inside a disc where its radius is less or, equal, it moves inwards. A
//! crossing on a plane face, away from its edges, has the face's own normal.

use std::error::Error;

use brodo::hermite::Hermite;
use brodo::tree::Axis;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{
    CircularPattern, Cylinder, Difference, Extrusion, Graph, Intersection, Node, NodeId, Transform,
    Union,
};

type BoxError = Box<dyn Error + Send + Sync>;
type Build = fn(&mut Graph) -> Result<NodeId, BoxError>;

/// A fixture: its name, its plane faces' planes along each axis, its graph's builder, and
/// M_d, each in its own frame.
struct Fixture {
    name: &'static str,
    planes: [&'static [f64]; 3],
    build: Build,
    inside: fn([f64; 3]) -> bool,
}

/// The box from `lo` to `hi`, an extrusion of its rectangle.
fn cuboid(g: &mut Graph, lo: [f64; 3], hi: [f64; 3]) -> Result<NodeId, BoxError> {
    let square = vec![[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]];
    Ok(g.add(Node::Extrusion(Extrusion::new(square, lo[2], hi[2])))?)
}

/// Whether `p` moved along d is inside the box from `lo` to `hi`: closed below, open above.
fn in_box(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> bool {
    (0..3).all(|i| lo[i] <= p[i] && p[i] < hi[i])
}

/// Two boxes stacked, sharing the face z = 0.
fn stack(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-2.0, -2.0, -2.0], [2.0, 2.0, 0.0])?;
    let b = cuboid(g, [-2.0, -2.0, 0.0], [2.0, 2.0, 2.0])?;
    Ok(g.add(Node::Union(Union::new(vec![a, b])))?)
}

/// Two boxes sharing the edge x = z = 0 alone.
fn edge(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-2.0, -2.0, -2.0], [0.0, 2.0, 0.0])?;
    let b = cuboid(g, [0.0, -2.0, 0.0], [2.0, 2.0, 2.0])?;
    Ok(g.add(Node::Union(Union::new(vec![a, b])))?)
}

fn in_edge(p: [f64; 3]) -> bool {
    in_box(p, [-2.0, -2.0, -2.0], [0.0, 2.0, 0.0]) || in_box(p, [0.0, -2.0, 0.0], [2.0, 2.0, 2.0])
}

/// A box less a pocket cut flush with its top.
fn flush(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-3.0, -3.0, -2.0], [3.0, 3.0, 2.0])?;
    let b = cuboid(g, [-1.0, -1.0, 0.0], [1.0, 1.0, 2.0])?;
    Ok(g.add(Node::Difference(Difference::new(a, b)))?)
}

fn in_flush(p: [f64; 3]) -> bool {
    in_box(p, [-3.0, -3.0, -2.0], [3.0, 3.0, 2.0]) && !in_box(p, [-1.0, -1.0, 0.0], [1.0, 1.0, 2.0])
}

/// Two boxes' intersection, three of their faces coplanar.
fn coplanar(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-2.0, -2.0, -2.0], [2.0, 2.0, 2.0])?;
    let b = cuboid(g, [0.0, -2.0, -2.0], [4.0, 2.0, 2.0])?;
    Ok(g.add(Node::Intersection(Intersection::new(a, b)))?)
}

/// Four copies of a block a quarter turn apart, touching on x = 0 and y = 0.
fn ring(g: &mut Graph) -> Result<NodeId, BoxError> {
    let block = cuboid(g, [0.0, 0.0, -1.0], [2.0, 2.0, 1.0])?;
    Ok(g.add(Node::CircularPattern(CircularPattern::new(block, 4)))?)
}

/// A cylinder of radius 1.5 standing on a box's top.
fn boss(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-3.0, -3.0, -2.0], [3.0, 3.0, 0.0])?;
    let c = g.add(Node::Cylinder(Cylinder::new(1.5, 0.0, 3.0)))?;
    Ok(g.add(Node::Union(Union::new(vec![a, c])))?)
}

fn in_boss(p: [f64; 3]) -> bool {
    let n = 6.0_f64.sqrt();
    let (dx, dy) = (1.0 / n, 2.0_f64.sqrt() / n);
    let squared = p[0] * p[0] + p[1] * p[1];
    let on_side = squared.to_bits() == 2.25_f64.to_bits();
    let in_disc = squared < 2.25 || (on_side && p[0] * dx + p[1] * dy < 0.0);
    in_box(p, [-3.0, -3.0, -2.0], [3.0, 3.0, 0.0]) || (in_disc && (0.0..3.0).contains(&p[2]))
}

const FIXTURES: [Fixture; 6] = [
    Fixture {
        name: "stack",
        planes: [&[-2.0, 2.0], &[-2.0, 2.0], &[-2.0, 0.0, 2.0]],
        build: stack,
        inside: |p| in_box(p, [-2.0, -2.0, -2.0], [2.0, 2.0, 2.0]),
    },
    Fixture {
        name: "edge",
        planes: [&[-2.0, 0.0, 2.0], &[-2.0, 2.0], &[-2.0, 0.0, 2.0]],
        build: edge,
        inside: in_edge,
    },
    Fixture {
        name: "flush",
        planes: [&[-3.0, -1.0, 1.0, 3.0], &[-3.0, -1.0, 1.0, 3.0], &[-2.0, 0.0, 2.0]],
        build: flush,
        inside: in_flush,
    },
    Fixture {
        name: "coplanar",
        planes: [&[-2.0, 0.0, 2.0, 4.0], &[-2.0, 2.0], &[-2.0, 2.0]],
        build: coplanar,
        inside: |p| in_box(p, [0.0, -2.0, -2.0], [2.0, 2.0, 2.0]),
    },
    Fixture {
        name: "ring",
        planes: [&[-2.0, 0.0, 2.0], &[-2.0, 0.0, 2.0], &[-1.0, 1.0]],
        build: ring,
        inside: |p| in_box(p, [-2.0, -2.0, -1.0], [2.0, 2.0, 1.0]),
    },
    Fixture {
        name: "boss",
        planes: [&[-3.0, 3.0], &[-3.0, 3.0], &[-2.0, 0.0, 3.0]],
        build: boss,
        inside: in_boss,
    },
];

/// Whether the crossing at `q` on an edge along `axis` lies on a plane face across it, away
/// from its edges: M_d differs across `q` along `axis`, and alike a quarter of a voxel
/// either way along the other two; then whether the edge's lower end is inside.
fn planar_across(
    inside: &dyn Fn([f64; 3]) -> bool,
    q: [f64; 3],
    axis: usize,
    h: f64,
) -> Option<bool> {
    let across = |p: [f64; 3]| {
        let (mut lo, mut hi) = (p, p);
        lo[axis] -= 1e-7 * h;
        hi[axis] += 1e-7 * h;
        (inside(lo), inside(hi))
    };
    let here = across(q);
    if here.0 == here.1 {
        return None;
    }
    let others: Vec<usize> = (0..3).filter(|a| *a != axis).collect();
    for s in [-0.25 * h, 0.25 * h] {
        for t in [-0.25 * h, 0.25 * h] {
            let mut p = q;
            p[others[0]] += s;
            p[others[1]] += t;
            if across(p) != here {
                return None;
            }
        }
    }
    Some(here.0)
}

/// A fixture placed at a voxel of `h`, moved `shift` voxels along each axis.
struct Placed<'f> {
    f: &'f Fixture,
    h: f64,
    shift: f64,
}

impl Placed<'_> {
    /// M_d at `p`, in the world's frame.
    fn inside(&self, p: [f64; 3]) -> bool {
        (self.f.inside)(p.map(|c| c - self.shift * self.h))
    }

    /// Whether `p` lies on one of the fixture's faces' planes.
    fn on_a_plane(&self, p: [f64; 3]) -> bool {
        (0..3).any(|a| self.f.planes[a].contains(&(p[a] - self.shift * self.h)))
    }

    fn label(&self) -> String {
        format!("{} at {} moved {}", self.f.name, self.h, self.shift)
    }
}

/// The samples and the plane crossings of `f` checked at a voxel of `h`, moved by `shift`
/// voxels along each axis: each SDF sign M_d's; then the Hermite data's, `hermite_checked`.
/// The SDF's samples and those on a face's plane, counted, then `hermite_checked`'s.
fn checked(f: &Fixture, h: f64, shift: f64) -> Result<[usize; 5], BoxError> {
    let at = Placed { f, h, shift };
    let mut g = Graph::new(Unit::Millimetre);
    let local = (f.build)(&mut g)?;
    let moved = Transform::new(local).moved([shift * h; 3]);
    let root = if shift > 0.0 { g.add(Node::Transform(moved))? } else { local };
    let settings =
        Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(&g, root, &settings)?;
    let (mut samples, mut on_planes) = (0, 0);
    let t = sdf.grid.topology();
    for leaf in t.leaf_numbers() {
        for (v, value) in t.leaf_voxels(leaf)?.zip(sdf.grid.field().leaf(t, leaf)?) {
            let p = v.map(|i| (f64::from(i) + 0.5) * h);
            assert_eq!(*value < 0.0, at.inside(p), "{}: the SDF at {p:?}, {value}", at.label());
            samples += 1;
            on_planes += usize::from(at.on_a_plane(p));
        }
    }
    let [signs, normals, corners] = hermite_checked(&at, &sdf.hermite.ok_or("no Hermite data")?)?;
    Ok([samples, signs, normals, on_planes, corners])
}

/// `set`'s signs, each M_d's at its corner, and its crossings on a plane face, each with
/// the face's normal: the signs, those crossings and the corners on a face's plane, counted.
fn hermite_checked(at: &Placed<'_>, set: &Hermite) -> Result<[usize; 3], BoxError> {
    let (h, mut counts) = (at.h, [0; 3]);
    let t = set.topology();
    for leaf in t.leaf_numbers() {
        let signs = set.signs().leaf(t, leaf)?;
        for (i, v) in t.leaf_voxels(leaf)?.enumerate() {
            let p = v.map(|k| f64::from(k) * h);
            let sign = signs.get(i).copied().unwrap_or_default() == 1;
            assert_eq!(sign, at.inside(p), "{}: the sign at {p:?}", at.label());
            counts[0] += 1;
            counts[2] += usize::from(at.on_a_plane(p));
            for (axis, ax) in Axis::ALL.into_iter().enumerate() {
                let Some(x) = set.crossings().get(leaf, ax, i) else { continue };
                let mut q = p;
                q[axis] += f64::from(x.fraction) * h;
                let Some(low) = planar_across(&|p| at.inside(p), q, axis, h) else { continue };
                let along = f64::from(x.normal[axis]) * if low { 1.0 } else { -1.0 };
                assert!(
                    1.0 - along <= 5e-13,
                    "{}: the normal at {q:?}, {:?}",
                    at.label(),
                    x.normal
                );
                counts[1] += 1;
            }
        }
    }
    Ok(counts)
}

/// Each fixture at voxels of 0.25 and 0.5, its faces on the voxels' corners and, moved half
/// a voxel, on their centres: every sample's sign M_d's, every plane crossing's normal its
/// face's; and some samples on a face's plane, the corners' unmoved and the centres' moved,
/// each placement asserted to put its faces on the lattice it means to.
#[test]
fn ties_on_the_lattice_take_the_sign_along_d() -> Result<(), BoxError> {
    for f in &FIXTURES {
        for h in [0.25, 0.5] {
            let [_, _, _, centres, _] = checked(f, h, 0.5)?;
            let [_, _, normals, _, corners] = checked(f, h, 0.0)?;
            assert!(centres > 0 && corners > 0 && normals > 0, "{} at {h}", f.name);
        }
    }
    Ok(())
}
