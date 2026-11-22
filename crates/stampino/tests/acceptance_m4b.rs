//! M4b's acceptance (ROADMAP.md), its first half: shapes whose faces are known give each
//! named face's area within a bound measured first (ADR-0038).
//!
//! A cylinder of radius 5 from z = 0 to 10, a box 8 × 6 × 4 about the origin, a tube, that
//! cylinder less one of radius 3 from z = −1 to 11, and three copies about z of a box
//! 4 × 3 × 2 moved 10 along x, each meshed and named at a voxel of 0.5 and 0.25. Each face's
//! area, its triangles' summed, is set against the exact face's, worked out in closed form
//! apart from the code (TESTING.md T8): a cylinder's side 2πrh and its ends πr², an
//! annulus π(R² − r²), a box's faces their sides' products. Surface nets cut the edges,
//! and the naming's error lies on top. The bounds lie above the largest errors measured
//! before (2026-11-21): 0.1 at 0.5 and 0.05 at 0.25 for the cylinder, the box and the tube,
//! largest the tube's 9.4652e-2 and the box's 4.4124e-2, Q19's spike's own; 0.25 and 0.15
//! for the pattern, 2.0096e-1 and 1.2913e-1, its copies turned off the voxels' axes and
//! its faces small against them, as the owner chose (8 × 6 × 4 boxes gave 1.2216e-1 and
//! 5.4341e-2).

use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::PI;

use stampino::{Mesh, Settings, Unit, named_mesh};
use stampino_param::primitives::cuboid;
use stampino_param::{CircularPattern, Cylinder, Difference, Graph, Node, NodeId, Transform};

type BoxError = Box<dyn Error + Send + Sync>;

/// The bound on a named face's area's relative error at each voxel, a shape's faces on
/// the voxels' axes or round about z.
const BOUNDS: [(f64, f64); 2] = [(0.5, 0.1), (0.25, 0.05)];

/// The bound at each voxel for the pattern's copies, turned off the voxels' axes.
const TURNED: [(f64, f64); 2] = [(0.5, 0.25), (0.25, 0.15)];

/// A shape: its name, graph and root, its faces' exact areas by name, and its bounds.
type Shape = (&'static str, Graph, NodeId, Vec<(String, f64)>, [(f64, f64); 2]);

/// A mesh's area, its triangles' summed.
fn area(mesh: &Mesh) -> Result<f64, BoxError> {
    let mut sum = 0.0;
    for triangle in &mesh.triangles {
        let mut corners = [[0.0_f64; 3]; 3];
        for (corner, &i) in corners.iter_mut().zip(triangle) {
            let vertex = mesh.vertices.get(usize::try_from(i)?).ok_or("a vertex missing")?;
            *corner = vertex.map(f64::from);
        }
        let [a, b, c] = corners;
        let (u, v) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        sum += 0.5 * n.iter().map(|x| x * x).sum::<f64>().sqrt();
    }
    Ok(sum)
}

/// A box's faces' exact areas, its extrusion's `x` by `y` rectangle from z = −`z`/2 to
/// `z`/2, named under `prefix`: its sides along x 0 and 2, along y 1 and 3, then its ends.
fn box_faces(prefix: &str, [x, y, z]: [f64; 3]) -> Vec<(String, f64)> {
    let faces = [("side 0", x * z), ("side 1", y * z), ("side 2", x * z), ("side 3", y * z)];
    let ends = [("bottom", x * y), ("top", x * y)];
    faces.into_iter().chain(ends).map(|(face, a)| (format!("{prefix}:{face}"), a)).collect()
}

/// The shapes, each with its faces' exact areas by name and its bounds.
fn shapes() -> Result<Vec<Shape>, BoxError> {
    let mut out = Vec::new();
    let mut g = Graph::new(Unit::Millimetre);
    let c = g.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
    let faces = vec![
        (format!("cylinder{c}:side"), 2.0 * PI * 5.0 * 10.0),
        (format!("cylinder{c}:bottom"), PI * 25.0),
        (format!("cylinder{c}:top"), PI * 25.0),
    ];
    out.push(("cylinder", g, c, faces, BOUNDS));
    let mut g = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut g, [8.0, 6.0, 4.0])?;
    out.push(("box", g, b, box_faces(&format!("extrusion{b}"), [8.0, 6.0, 4.0]), BOUNDS));
    let mut g = Graph::new(Unit::Millimetre);
    let outer = g.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
    let inner = g.add(Node::Cylinder(Cylinder::new(3.0, -1.0, 11.0)))?;
    let tube = g.add(Node::Difference(Difference::new(outer, inner)))?;
    let faces = vec![
        (format!("cylinder{outer}:side"), 2.0 * PI * 5.0 * 10.0),
        (format!("cylinder{inner}:side"), 2.0 * PI * 3.0 * 10.0),
        (format!("cylinder{outer}:bottom"), PI * (25.0 - 9.0)),
        (format!("cylinder{outer}:top"), PI * (25.0 - 9.0)),
    ];
    out.push(("tube", g, tube, faces, BOUNDS));
    let mut g = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut g, [4.0, 3.0, 2.0])?;
    let moved = g.add(Node::Transform(Transform::new(b).moved([10.0, 0.0, 0.0])))?;
    let pattern = g.add(Node::CircularPattern(CircularPattern::new(moved, 3)))?;
    let faces = (0..3)
        .flat_map(|k| {
            let prefix = format!("copy {k} of {pattern}/moved by {moved}/extrusion{b}");
            box_faces(&prefix, [4.0, 3.0, 2.0])
        })
        .collect();
    out.push(("pattern", g, pattern, faces, TURNED));
    Ok(out)
}

/// Each named face's area lies within its voxel's bound of the exact face's, every exact
/// face is named, and no name is left over.
#[test]
fn each_named_face_s_area_is_within_its_bound() -> Result<(), BoxError> {
    let mut worst = BTreeMap::new();
    for (shape, graph, root, faces, bounds) in shapes()? {
        for (h, bound) in bounds {
            let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
            let (_, named) = named_mesh(&graph, root, &settings)?;
            let mut areas = BTreeMap::new();
            for (k, name) in named.names().iter().enumerate() {
                let face = named.face(u32::try_from(k)?).ok_or("a face missing")?;
                areas.insert(name.clone(), area(&face)?);
            }
            assert_eq!(areas.len(), faces.len(), "{shape} at {h}: {:?}", areas.keys());
            for (name, exact) in &faces {
                let got = areas.get(name).ok_or_else(|| format!("{shape} at {h}: no {name}"))?;
                let error = (got - exact).abs() / exact;
                assert!(error <= bound, "{shape} at {h}: {name} {got} of {exact}, {error:.4e}");
                let most: &mut f64 = worst.entry((bound.to_bits(), h.to_bits())).or_insert(0.0);
                *most = most.max(error);
            }
        }
    }
    // The bounds' margin: under each bound, the largest error found lies within a fifth
    // below it.
    for (h, bound) in BOUNDS.into_iter().chain(TURNED) {
        let most = worst.get(&(bound.to_bits(), h.to_bits())).copied().unwrap_or(0.0);
        assert!(most > 0.8 * bound, "at {h} the largest error {most:.4e}, far under {bound}");
    }
    Ok(())
}
