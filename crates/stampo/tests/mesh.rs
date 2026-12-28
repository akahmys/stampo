//! Surface nets and binary STL (ARCHITECTURE.md §5.1), against references worked out
//! another way (TESTING.md T8).
//!
//! Worked out first: a crossing lies on an edge where φ changes sign, so within h of the
//! surface; a vertex is a mean of crossings in its cell, within √3·h of one of them; so
//! |φ| at a vertex is at most (1 + √3)·h. On a plane φ is linear and the interpolation
//! exact, so a vertex whose cell meets only that plane lies on it but for f32's rounding of
//! the stored values. A closed surface of genus g has V − E + F = 2 − 2g: 2 for a cylinder,
//! 0 for a ring.

use std::collections::BTreeMap;
use std::error::Error;

use stampo::{Mesh, Sdf, Settings, Unit, evaluate, surface_nets, write_stl};
use stampo_param::{Cylinder, Extrusion, Graph, Node, Revolution};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
/// A vertex's distance to the surface, at most: (1 + √3)·h.
const VERTEX_TOLERANCE: f64 = (1.0 + 1.732_050_807_568_877_2) * H;
/// A vertex's distance to a plane it alone meets: f32's rounding of φ, far below this.
const PLANE_TOLERANCE: f64 = 1e-5;

fn sdf(node: Node) -> Result<Sdf, BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(node)?;
    Ok(evaluate(&graph, root, &Settings::new(H, Settings::DEFAULT_BAND)?)?)
}

/// The cylinder of radius 5 from z = 0 to 10, by the nearest point of its (ρ, z) rectangle.
fn cylinder_distance([x, y, z]: [f64; 3]) -> f64 {
    let (rho, (r, z0, z1)) = (x.hypot(y), (5.0, 0.0, 10.0));
    if rho <= r && (z0..=z1).contains(&z) {
        -(r - rho).min(z - z0).min(z1 - z)
    } else {
        (rho - rho.min(r)).hypot(z - z.clamp(z0, z1))
    }
}

/// V − E + F, after checking that each directed edge is met once and its reverse once.
fn euler_of_closed(mesh: &Mesh) -> i64 {
    let mut directed: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for [a, b, c] in &mesh.triangles {
        for edge in [(*a, *b), (*b, *c), (*c, *a)] {
            *directed.entry(edge).or_insert(0) += 1;
        }
    }
    for (&(a, b), &n) in &directed {
        assert_eq!(n, 1, "edge {a}→{b} met {n} times");
        assert_eq!(directed.get(&(b, a)), Some(&1), "edge {a}→{b} has no reverse");
    }
    let count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
    count(mesh.vertices.len()) - count(directed.len() / 2) + count(mesh.triangles.len())
}

fn normal(mesh: &Mesh, t: [u32; 3]) -> ([f64; 3], [f64; 3]) {
    let [a, b, c] = t.map(|i| mesh.vertices[usize::try_from(i).unwrap_or(usize::MAX)]);
    let (u, v) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    ([0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0), n)
}

/// An STL's coordinates are in the graph's unit (ARCHITECTURE.md §5.1, ADR-0019, amended
/// 2026-11-22): a cylinder of radius 5 in millimetres, centimetres and inches gives the
/// same bytes, its coordinates reaching about 5 whatever the unit, not 50 or 127.
#[test]
fn an_stl_is_in_the_graphs_unit() -> Result<(), BoxError> {
    let stl = |unit| -> Result<Vec<u8>, BoxError> {
        let mut graph = Graph::new(unit);
        let root = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 2.0)))?;
        let sdf = evaluate(&graph, root, &Settings::new(H, Settings::DEFAULT_BAND)?)?;
        Ok(write_stl(&surface_nets(&sdf)?)?)
    };
    let millimetres = stl(Unit::Millimetre)?;
    let mut most: f32 = 0.0;
    let (records, _) = millimetres.get(84..).ok_or("no records")?.as_chunks::<50>();
    for record in records {
        for k in 0..9 {
            let at = 12 + 4 * k;
            let bytes = record.get(at..at + 4).ok_or("short record")?;
            most = most.max(f32::from_le_bytes(bytes.try_into()?).abs());
        }
    }
    assert!((4.5..=5.5).contains(&most), "the coordinates reach {most}, not about 5");
    for unit in [Unit::Centimetre, Unit::Inch] {
        assert!(stl(unit)? == millimetres, "the STL in {unit:?} differs from millimetres'");
    }
    Ok(())
}

#[test]
fn a_cylinder_is_closed_outward_and_near_its_surface() -> Result<(), BoxError> {
    let mesh = surface_nets(&sdf(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?)?;
    assert!(mesh.triangles.len() > 100, "{} triangles", mesh.triangles.len());
    assert_eq!(euler_of_closed(&mesh), 2);
    for v in &mesh.vertices {
        let d = cylinder_distance(*v);
        assert!(d.abs() <= VERTEX_TOLERANCE, "{v:?}: {d}");
    }
    for t in &mesh.triangles {
        let (centre, n) = normal(&mesh, *t);
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let step = |s: f64| [0, 1, 2].map(|k| centre[k] + s * 0.25 * H * n[k] / length);
        let (out, inn) = (cylinder_distance(step(1.0)), cylinder_distance(step(-1.0)));
        assert!(out > inn, "{t:?} at {centre:?} faces inward");
    }
    Ok(())
}

#[test]
fn a_ring_is_closed_with_genus_one() -> Result<(), BoxError> {
    let ring = vec![[3.0, 0.0], [9.0, 0.0], [9.0, 5.0], [3.0, 5.0]];
    let mesh = surface_nets(&sdf(Node::Revolution(Revolution::new(ring)))?)?;
    assert_eq!(euler_of_closed(&mesh), 0);
    Ok(())
}

#[test]
fn a_plane_face_is_met_exactly() -> Result<(), BoxError> {
    let square = vec![[-4.3, -6.0], [4.7, -6.0], [4.7, 6.0], [-4.3, 6.0]];
    let mesh = surface_nets(&sdf(Node::Extrusion(Extrusion::new(square, -6.0, 6.0)))?)?;
    let on_face: Vec<&[f64; 3]> = mesh
        .vertices
        .iter()
        .filter(|[x, y, z]| *x > 4.0 && y.abs() < 6.0 - 2.0 * H && z.abs() < 6.0 - 2.0 * H)
        .collect();
    assert!(on_face.len() > 100, "{} vertices on the face", on_face.len());
    for v in on_face {
        assert!((v[0] - 4.7).abs() <= PLANE_TOLERANCE, "{v:?}");
    }
    Ok(())
}

/// Read by the binary layout Wikipedia's "STL (file format)" states, read 2026-10-24
/// (TESTING.md T12): an 80-byte header not beginning `solid`, a little-endian `u32` count,
/// then per triangle a normal and three vertices as `f32` and two bytes of attributes.
#[test]
fn stl_holds_the_mesh_record_by_record() -> Result<(), BoxError> {
    let mesh = surface_nets(&sdf(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?)?;
    let bytes = write_stl(&mesh)?;
    let header = bytes.get(..80).ok_or("no header")?;
    assert!(!header.starts_with(b"solid"));
    let count = u32::from_le_bytes(bytes.get(80..84).ok_or("no count")?.try_into()?);
    assert_eq!(usize::try_from(count)?, mesh.triangles.len());
    assert_eq!(bytes.len(), 84 + 50 * mesh.triangles.len());
    let f32_at = |at: usize| -> Result<f32, BoxError> {
        Ok(f32::from_le_bytes(bytes.get(at..at + 4).ok_or("short")?.try_into()?))
    };
    for (k, t) in mesh.triangles.iter().enumerate() {
        let at = 84 + 50 * k;
        let n = [f32_at(at)?, f32_at(at + 4)?, f32_at(at + 8)?];
        let length = n.iter().map(|c| c * c).sum::<f32>().sqrt();
        assert!((length - 1.0).abs() < 1e-5, "triangle {k}: normal {n:?}");
        for (j, i) in t.iter().enumerate() {
            let v = mesh.vertices[usize::try_from(*i)?];
            for (c, want) in v.iter().enumerate() {
                #[expect(clippy::cast_possible_truncation, reason = "STL stores f32")]
                let want = *want as f32;
                assert_eq!(f32_at(at + 12 + 12 * j + 4 * c)?.to_bits(), want.to_bits());
            }
        }
        assert_eq!(bytes.get(at + 48..at + 50), Some(&[0_u8, 0][..]));
    }
    Ok(())
}

/// Each cell has one vertex, those that several leaves meet among them; the vertices are
/// numbered as the quads first take them, and the quads follow the grid's leaves in order,
/// whichever leaf's thread ends first (CODING.md Rule 22): on a cylinder off the lattice
/// whose surface crosses leaves on every side.
#[test]
fn a_cell_has_one_vertex_numbered_as_first_met() -> Result<(), BoxError> {
    let sdf = sdf(Node::Cylinder(Cylinder::new(9.13, -7.21, 8.37)))?;
    let t = sdf.grid.topology();
    let mut leaves = BTreeMap::new();
    for n in t.leaf_numbers() {
        leaves.insert(t.leaf_origin(n)?, n);
    }
    assert!(leaves.len() >= 64, "{} leaves", leaves.len());
    let mesh = surface_nets(&sdf)?;
    let (mut cells, mut order) = (BTreeMap::new(), Vec::new());
    for (k, v) in mesh.vertices.iter().enumerate() {
        // A vertex off the lattice lies inside its cell, whose corners are voxel centres.
        #[expect(clippy::cast_possible_truncation, reason = "a cell of a small cylinder")]
        let cell = v.map(|c| (c / H - 0.5).floor() as i32);
        assert_eq!(cells.insert(cell, k), None, "vertex {k}: a second in cell {cell:?}");
        order.push(cell);
    }
    let (mut met, mut last) = (0, None);
    for (k, [one, other]) in mesh.triangles.as_chunks::<2>().0.iter().enumerate() {
        let most = one.iter().chain(other).copied().max().unwrap_or(0);
        assert!(most <= met + 4, "quad {k} takes vertex {most}, {met} met before it");
        met = met.max(most + 1);
        // The quad's edge starts at the voxel highest among its cells' lowest corners.
        let mut voxel = [i32::MIN; 3];
        for i in one.iter().chain(other) {
            let cell = order[usize::try_from(*i)?];
            voxel = [0, 1, 2].map(|a| voxel[a].max(cell[a]));
        }
        let leaf = leaves.get(&voxel.map(|c| c.div_euclid(8) * 8)).copied();
        assert!(leaf.is_some() && leaf >= last, "quad {k}: leaf {leaf:?} after {last:?}");
        last = leaf;
    }
    assert_eq!(usize::try_from(met)?, mesh.vertices.len(), "every vertex taken");
    Ok(())
}

#[test]
fn the_same_sdf_gives_the_same_stl_at_any_thread_count() -> Result<(), BoxError> {
    let stl = |threads: usize| -> Result<Vec<u8>, BoxError> {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build()?;
        pool.install(|| -> Result<Vec<u8>, BoxError> {
            let ring = vec![[3.0, 0.0], [9.0, 0.0], [9.0, 5.0], [3.0, 5.0]];
            Ok(write_stl(&surface_nets(&sdf(Node::Revolution(Revolution::new(ring)))?)?)?)
        })
    };
    assert!(stl(1)? == stl(8)?);
    Ok(())
}
