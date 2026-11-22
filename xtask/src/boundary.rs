//! The input boundary's probe cases (TESTING.md T10, ADR-0024): graphs a reader could
//! return whose work grows with a size, M4's review's, the curves and laws through points
//! of M4a's, and the faces' names of M4b's.

use std::f64::consts::PI;

use stampino::{FaceNames, Settings, Unit, evaluate, faces_at, named_mesh};
use stampino_param::primitives::cuboid;
use stampino_param::{
    Blend, BlendOperation, Curve, Graph, Law, LinearPattern, Node, NodeId, Representation, Shell,
    Transform, Union,
};

/// The cases, each with what it builds from `size`.
pub const CASES: [(&str, &str); 12] = [
    ("b1", "two cubes of 10 blended by radius SIZE"),
    ("b2", "a chain of SIZE blends, each joining a cube moved along x"),
    ("b3", "SIZE blends, each of the one before with itself"),
    ("s1", "a box of 100 hollowed to a wall of SIZE"),
    ("s2", "SIZE shells, each of the one before, a wall of 2"),
    ("s3", "a row of SIZE cubes of 2, 3 apart, hollowed to a wall of 0.5, at h = 0.25"),
    ("r1", "a chain of SIZE unions, a blend at its far end: the representation found"),
    ("t1", "a curve through SIZE points on three quarters of a circle, spaced 1 then 10"),
    ("t2", "a law through SIZE points of a cubic, spaced 1 then 10"),
    ("n1", "a pattern of 1000 cubes under a chain of SIZE transforms: its faces' names"),
    ("n2", "a row of SIZE cubes of 2, 3 apart: its named mesh"),
    ("n3", "a row of SIZE cubes of 2, 3 apart: the face deciding at one point"),
];

/// Runs `CASE SIZE [h]`: the line to print, or what was wrong with the arguments.
pub fn run(args: &[String]) -> Result<String, String> {
    let [case, size, rest @ ..] = args else {
        return Err(format!("boundary CASE SIZE [h], CASE one of {}", names()));
    };
    let size: u32 = size.parse().map_err(|e| format!("SIZE {size}: {e}"))?;
    let hermite = match rest {
        [] => false,
        [h] if h == "h" => true,
        _ => return Err(format!("after SIZE only `h`, not {rest:?}")),
    };
    match case.as_str() {
        "t1" => return Ok(curve(size)),
        "t2" => return Ok(law(size)),
        "r1" => return representation(size).map_err(|e| e.to_string()),
        "n1" => return face_names(size).map_err(|e| e.to_string()),
        "n2" | "n3" => return row_named(case == "n2", size).map_err(|e| e.to_string()),
        _ => {}
    }
    let mut graph = Graph::new(Unit::Millimetre);
    let (root, voxel) = shape(&mut graph, case, size).map_err(|e| e.to_string())?;
    let mut settings = Settings::new(voxel, Settings::DEFAULT_BAND).map_err(|e| e.to_string())?;
    if hermite {
        settings =
            settings.with_hermite(Settings::DEFAULT_HERMITE_STEPS).map_err(|e| e.to_string())?;
    }
    Ok(match evaluate(&graph, root, &settings) {
        Ok(sdf) => format!("RESULT ok {} leaves", sdf.grid.topology().leaf_count()),
        Err(error) => format!("RESULT refused: {error}"),
    })
}

fn names() -> String {
    CASES.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(", ")
}

/// The graph of a case evaluated, its root, and the voxel size it is evaluated at.
fn shape(
    g: &mut Graph,
    case: &str,
    size: u32,
) -> Result<(NodeId, f64), Box<dyn std::error::Error>> {
    let wide = f64::from(size);
    let root = match case {
        "b1" => {
            let a = cuboid(g, [10.0, 10.0, 10.0])?;
            let b = moved(g, a, 5.0, 5.0)?;
            blend(g, a, b, wide)?
        }
        "b2" => {
            let c = cuboid(g, [2.0, 2.0, 2.0])?;
            let mut x = c;
            for i in 1..=size {
                let next = moved(g, c, f64::from(i) * 1.5, 0.0)?;
                x = blend(g, x, next, 0.5)?;
            }
            x
        }
        "b3" => {
            let mut x = cuboid(g, [10.0, 10.0, 10.0])?;
            for _ in 0..size {
                x = blend(g, x, x, 1.0)?;
            }
            x
        }
        "s1" => {
            let c = cuboid(g, [100.0, 100.0, 100.0])?;
            g.add(Node::Shell(Shell::new(c, wide)))?
        }
        "s2" => {
            let mut x = cuboid(g, [100.0, 100.0, 100.0])?;
            for _ in 0..size {
                x = g.add(Node::Shell(Shell::new(x, 2.0)))?;
            }
            x
        }
        "s3" => {
            let c = cuboid(g, [2.0, 2.0, 2.0])?;
            let row = g.add(Node::LinearPattern(LinearPattern::new(c, [3.0, 0.0, 0.0], wide)))?;
            return Ok((g.add(Node::Shell(Shell::new(row, 0.5)))?, 0.25));
        }
        _ => return Err(format!("no case {case}; one of {}", names()).into()),
    };
    Ok((root, 1.0))
}

fn moved(g: &mut Graph, id: NodeId, x: f64, y: f64) -> Result<NodeId, stampino_param::GraphError> {
    g.add(Node::Transform(Transform::new(id).moved([x, y, 0.0])))
}

fn blend(
    g: &mut Graph,
    a: NodeId,
    b: NodeId,
    r: f64,
) -> Result<NodeId, stampino_param::GraphError> {
    g.add(Node::Blend(Blend::new(BlendOperation::Union, a, b, r)))
}

fn representation(size: u32) -> Result<String, stampino_param::GraphError> {
    let mut g = Graph::new(Unit::Millimetre);
    let c = cuboid(&mut g, [2.0, 2.0, 2.0])?;
    let a = moved(&mut g, c, 1.0, 0.0)?;
    let mut x = blend(&mut g, c, a, 0.5)?;
    for i in 1..size {
        let next = moved(&mut g, c, f64::from(i), 0.0)?;
        x = g.add(Node::Union(Union::new(vec![next, x])))?;
    }
    let only = matches!(g.representation(x)?, Representation::SdfOnly(_));
    Ok(format!("RESULT ok sdf-only {only}"))
}

/// The faces' names of a pattern of 1000 cubes under a chain of `size` transforms.
fn face_names(size: u32) -> Result<String, Box<dyn std::error::Error>> {
    let mut g = Graph::new(Unit::Millimetre);
    let c = cuboid(&mut g, [1.0, 1.0, 1.0])?;
    let mut x = g.add(Node::CircularPattern(stampino_param::CircularPattern::new(c, 1000)))?;
    for _ in 0..size {
        x = moved(&mut g, x, 0.0, 0.0)?;
    }
    Ok(match FaceNames::new(&g, x) {
        Ok(_) => "RESULT ok named".to_owned(),
        Err(error) => format!("RESULT refused: {error}"),
    })
}

/// A row of `size` cubes of 2, 3 apart, at h = 0.5: its named mesh if `mesh`, else the face
/// deciding at one point.
fn row_named(mesh: bool, size: u32) -> Result<String, Box<dyn std::error::Error>> {
    let mut g = Graph::new(Unit::Millimetre);
    let c = cuboid(&mut g, [2.0, 2.0, 2.0])?;
    let row =
        g.add(Node::LinearPattern(LinearPattern::new(c, [3.0, 0.0, 0.0], f64::from(size))))?;
    let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?;
    Ok(if mesh {
        match named_mesh(&g, row, &settings) {
            Ok((_, named)) => format!("RESULT ok {} triangles", named.faces().len()),
            Err(error) => format!("RESULT refused: {error}"),
        }
    } else {
        match faces_at(&g, row, &settings, &[[1.0, 0.0, 0.0]]) {
            Ok(found) => format!("RESULT ok {found:?}"),
            Err(error) => format!("RESULT refused: {error}"),
        }
    })
}

/// `n` abscissae from `a` to `b`, the first half of the steps 1 and the rest 10.
fn spaced(n: u32, a: f64, b: f64) -> Vec<f64> {
    let steps: Vec<f64> = (1..n).map(|k| if 2 * k <= n { 1.0 } else { 10.0 }).collect();
    let total: f64 = steps.iter().sum();
    let mut sum = 0.0;
    let mut out = vec![a];
    for step in steps {
        sum += step;
        out.push(a + (b - a) * sum / total);
    }
    out
}

fn curve(size: u32) -> String {
    let points: Vec<[f64; 2]> =
        spaced(size, 0.0, 1.5 * PI).iter().map(|t| [t.cos(), t.sin()]).collect();
    match Curve::through(&points) {
        Ok(c) => format!("RESULT ok {} control points", c.points().len()),
        Err(error) => format!("RESULT refused: {error}"),
    }
}

fn law(size: u32) -> String {
    let cubic = |x: f64| x * x * x - 2.0 * x * x + 0.5 * x + 1.0;
    let points: Vec<[f64; 2]> = spaced(size, -1.0, 2.0).iter().map(|&x| [x, cubic(x)]).collect();
    match Law::through(&points) {
        Ok(l) => format!("RESULT ok {} control values", l.values().len()),
        Err(error) => format!("RESULT refused: {error}"),
    }
}
