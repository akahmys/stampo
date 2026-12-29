//! The input boundary's probe cases (TESTING.md T10, ADR-0024): graphs a reader could
//! return whose work grows with a size, M4's review's, the curves and laws through points
//! of M4a's, the faces' names of M4b's, M9's chamfers, sweeps and lofts, M8's
//! sensitivities, M5's measurements, and M6's lattices.

use std::f64::consts::PI;

use stampo::internal::FaceNames;
use stampo::map::Meridional;
use stampo::mass::estimated;
use stampo::{
    Settings, Unit, Visibility, closed_voids, evaluate, faces_at, mass_properties, named_mesh,
    sensitivity, surface_area, thickness_field, thin_walls,
};
use stampo_param::primitives::cuboid;
use stampo_param::{
    Blend, BlendOperation, Chamfer, Curve, Curve3d, Cylinder, Formula, Graph, Lattice, LatticeCell,
    Law, LinearPattern, Loft, Node, NodeId, Parameter, Profile, ReadLimits, Representation,
    Section, Shell, Sweep, Transform, Union, Value, canonical,
};

/// The cases, each with what it builds from `size`.
pub const CASES: [(&str, &str); 38] = [
    ("b1", "two cubes of 10 blended by radius SIZE"),
    ("b2", "a chain of SIZE blends, each joining a cube moved along x"),
    ("b3", "SIZE blends, each of the one before with itself"),
    ("s1", "a box of 100 hollowed to a wall of SIZE"),
    ("s2", "SIZE shells, each of the one before, a wall of 2"),
    ("s3", "a row of SIZE cubes of 2, 3 apart, hollowed to a wall of 0.5, at h = 0.25"),
    ("r1", "a chain of SIZE unions, a blend at its far end: the representation found"),
    ("r2", "a chain of SIZE transforms and SIZE blends of its end, added to a graph"),
    ("p1", "a profile of SIZE vertices, every other at one point, near the largest float"),
    ("t1", "a curve through SIZE points on three quarters of a circle, spaced 1 then 10"),
    ("t2", "a law through SIZE points of a cubic, spaced 1 then 10"),
    ("o1", "the map of a meridian of SIZE points of degree 25, their weights 10⁶ apart, 10⁵ off"),
    ("n1", "a pattern of 1000 cubes under a chain of SIZE transforms: its faces' names"),
    ("n2", "a row of SIZE cubes of 2, 3 apart: its named mesh"),
    ("n3", "a row of SIZE cubes of 2, 3 apart: the face deciding at one point"),
    ("c1", "two cubes of 10 chamfered by SIZE"),
    ("c2", "a chain of SIZE chamfers, each joining a cube moved along x"),
    ("w1", "a square of 1 swept along a helix through SIZE points, at h = 0.25"),
    ("w2", "a SIZE-gon of radius 1 swept along a bend of 4 points, at h = 0.25"),
    ("l1", "a loft of SIZE squares of 1 along a bend of 4 points, at h = 0.25"),
    ("l2", "a loft of two SIZE-gons of radius 1 along a bend of 4 points, at h = 0.25"),
    ("d1", "∂φ/∂p at a point of a cylinder whose radius is a chain of SIZE formulas from p"),
    ("d2", "∂φ/∂p at a point of a cylinder, a chain of SIZE formulas each of 512 operands"),
    ("d3", "∂φ/∂p at a point of a pattern of SIZE cylinders whose step is p"),
    ("d4", "∂φ/∂p at 100 points of w1's sweep along a helix of SIZE points, moved by p"),
    ("m1", "a cube of SIZE at h = 1: its wall thickness field"),
    ("m2", "two cubes of 2, SIZE apart along each axis, at h = 1: their closed voids"),
    ("m3", "a cube of 100 at h = 1: its walls thinner than SIZE"),
    ("m4", "a row of SIZE cubes of 2, 3 apart, at h = 0.5: its facets seen from +z"),
    ("m5", "m4's row seen from (1, 0, 0.001), along it, each ray grazing the cubes' tops"),
    ("m6", "a cube of SIZE at h = 1: its mass properties, surface area and estimate"),
    ("m7", "a row of SIZE cubes of 2, 3 apart: its B-rep's mass properties by arris"),
    ("g1", "a cube of 10 filled with a lattice of SIZE body-centred cells to 1000"),
    ("g2", "a chain of SIZE lattices of cells of 4, each filling the one before, a cube of 10"),
    ("g3", "SIZE lattices whose radius is one law of 99 990 control values, added to a graph"),
    ("g4", "a cube of SIZE filled with a lattice of cells of 10"),
    ("g5", "g3's lattices, of cells of 1000 cutting a cube of 2, evaluated"),
    ("g6", "g1's lattice hollowed to a wall of 1"),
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
    if !CASES.iter().any(|(name, _)| name == case) {
        return Err(format!("no case {case}; one of {}", names()));
    }
    match case.as_str() {
        "t1" => return Ok(curve(size)),
        "t2" => return Ok(law(size)),
        "r1" => return representation(size).map_err(|e| e.to_string()),
        "r2" => return blends_of_a_chain(size).map_err(|e| e.to_string()),
        "o1" => return Ok(map_afar(size)),
        "p1" => return Ok(star(size)),
        "n1" => return face_names(size).map_err(|e| e.to_string()),
        "n2" | "n3" => return row_named(case == "n2", size).map_err(|e| e.to_string()),
        "g3" | "g5" => return long_law(case == "g5", size).map_err(|e| e.to_string()),
        "d1" | "d2" | "d3" | "d4" => return derivative(case, size).map_err(|e| e.to_string()),
        "m1" | "m2" | "m3" | "m4" | "m5" | "m6" | "m7" => {
            return measured(case, size).map_err(|e| e.to_string());
        }
        _ => {}
    }
    let mut graph = Graph::new(Unit::Millimetre);
    // A graph its own checks refuse, a chain past the shells' nesting, is a result too.
    let (root, voxel) = match shape(&mut graph, case, size) {
        Ok(built) => built,
        Err(error) => return Ok(format!("RESULT refused: {error}")),
    };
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
pub fn shape(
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
        "c1" | "c2" => chamfered(g, case, size)?,
        "g1" | "g2" | "g4" | "g6" => filled(g, case, size)?,
        "w1" | "w2" | "l1" | "l2" => return Ok((swept(g, case, size)?, 0.25)),
        _ => return Err(format!("no case {case}; one of {}", names()).into()),
    };
    Ok((root, 1.0))
}

/// A chamfer's case: `c1` two cubes of 10 chamfered by `size`, `c2` a chain of `size`
/// chamfers by 0.5, each joining a cube of 2 moved along x.
fn chamfered(g: &mut Graph, case: &str, size: u32) -> Result<NodeId, Box<dyn std::error::Error>> {
    let chamfer = |a, b, c| Node::Chamfer(Chamfer::new(BlendOperation::Union, a, b, c));
    if case == "c1" {
        let a = cuboid(g, [10.0, 10.0, 10.0])?;
        let b = moved(g, a, 5.0, 5.0)?;
        return Ok(g.add(chamfer(a, b, f64::from(size)))?);
    }
    let c = cuboid(g, [2.0, 2.0, 2.0])?;
    let mut x = c;
    for i in 1..=size {
        let next = moved(g, c, f64::from(i) * 1.5, 0.0)?;
        x = g.add(chamfer(x, next, 0.5))?;
    }
    Ok(x)
}

/// A lattice's case: body-centred, its struts' radius 0.1 to 0.2 over z from 0 to 1.
fn filled(g: &mut Graph, case: &str, size: u32) -> Result<NodeId, Box<dyn std::error::Error>> {
    let radius = g.add(Node::Law(Law::linear(0.1, 0.2)))?;
    let wide = f64::from(size);
    let (edge, cell, times) = match case {
        "g1" | "g6" => (10.0, 1000.0 / wide, 1),
        "g2" => (10.0, 4.0, size),
        _ => (wide, 10.0, 1),
    };
    let mut x = cuboid(g, [edge, edge, edge])?;
    for _ in 0..times {
        x = g.add(Node::Lattice(Lattice::new(LatticeCell::BodyCentred, x, radius, cell)))?;
    }
    if case == "g6" {
        x = g.add(Node::Shell(Shell::new(x, 1.0)))?;
    }
    Ok(x)
}

/// `size` lattices of one cube, no two of one cell's edge, their radius one law of 99 990
/// control values, joined: evaluated at h = 1 if `made`, else the graph a reader makes of
/// its bytes, each node checked as it is added.
fn long_law(made: bool, size: u32) -> Result<String, Box<dyn std::error::Error>> {
    let mut g = Graph::new(Unit::Millimetre);
    let n = 99_990_u32;
    let last = f64::from(n - 1);
    let mut knots = vec![0.0];
    knots.extend((0..n).map(|k| f64::from(k) / last));
    knots.push(1.0);
    let count = usize::try_from(n)?;
    let radius = g.add(Node::Law(Law::new(1, knots, vec![0.1; count], vec![1.0; count])))?;
    let (edge, cell) = if made { (2.0, 1000.0) } else { (10.0, 4.0) };
    let body = cuboid(&mut g, [edge, edge, edge])?;
    let mut all = Vec::new();
    for k in 0..size {
        let cell = cell + f64::from(k) * 1e-6;
        let one = Lattice::new(LatticeCell::BodyCentred, body, radius, cell);
        all.push(g.add(Node::Lattice(one))?);
    }
    let root = g.add(Node::Union(Union::new(all)))?;
    if made {
        let settings = Settings::new(1.0, Settings::DEFAULT_BAND)?;
        return Ok(match evaluate(&g, root, &settings) {
            Ok(sdf) => format!("RESULT ok {} leaves", sdf.grid.topology().leaf_count()),
            Err(error) => refused(&error),
        });
    }
    let bytes = canonical(&g, root)?.len();
    let within = bytes <= ReadLimits::DEFAULT.bytes;
    Ok(format!("RESULT ok {} nodes, {bytes} bytes, within the reader's {within}", g.len()))
}

/// A regular `n`-gon of radius `r` about the origin, anticlockwise.
fn gon(n: u32, r: f64) -> Vec<[f64; 2]> {
    (0..n)
        .map(|k| f64::from(k) * 2.0 * PI / f64::from(n))
        .map(|a| [r * a.cos(), r * a.sin()])
        .collect()
}

/// A sweep's or a loft's case: `w1` along a helix of radius 5 rising 10 over three turns
/// through `size` points, the others along a bend of 4 points.
fn swept(g: &mut Graph, case: &str, size: u32) -> Result<NodeId, Box<dyn std::error::Error>> {
    let path = if case == "w1" {
        let n = size.max(2);
        let at = |k: u32| f64::from(k) / f64::from(n - 1);
        let helix = (0..n).map(|k| {
            let t = 6.0 * PI * at(k);
            [5.0 * t.cos(), 5.0 * t.sin(), 10.0 * at(k)]
        });
        Curve3d::polyline(helix.collect())
    } else {
        Curve3d::polyline(vec![[0.0, 0.0, 0.0], [0.0, 0.0, 4.0], [3.0, 0.0, 7.0], [7.0, 0.0, 8.0]])
    };
    let path = g.add(Node::Curve3d(path))?;
    let square = || Profile::Polygon(gon(4, 1.0));
    Ok(match case {
        "w1" => g.add(Node::Sweep(Sweep::new(square(), path, 2.0)))?,
        "w2" => g.add(Node::Sweep(Sweep::new(Profile::Polygon(gon(size, 1.0)), path, 2.0)))?,
        "l1" => {
            let n = size.max(2);
            let sections = (0..n).map(|k| Section::new(f64::from(k) / f64::from(n - 1), square()));
            g.add(Node::Loft(Loft::new(path, sections.collect(), 2.0)))?
        }
        _ => {
            let sections = [0.0, 1.0].map(|at| Section::new(at, Profile::Polygon(gon(size, 1.0))));
            g.add(Node::Loft(Loft::new(path, sections.to_vec(), 2.0)))?
        }
    })
}

fn moved(g: &mut Graph, id: NodeId, x: f64, y: f64) -> Result<NodeId, stampo_param::GraphError> {
    g.add(Node::Transform(Transform::new(id).moved([x, y, 0.0])))
}

fn blend(g: &mut Graph, a: NodeId, b: NodeId, r: f64) -> Result<NodeId, stampo_param::GraphError> {
    g.add(Node::Blend(Blend::new(BlendOperation::Union, a, b, r)))
}

fn representation(size: u32) -> Result<String, stampo_param::GraphError> {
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

/// A chain of `size` transforms of a cube, and `size` blends of its end with itself, added.
fn blends_of_a_chain(size: u32) -> Result<String, stampo_param::GraphError> {
    let mut g = Graph::new(Unit::Millimetre);
    let mut x = cuboid(&mut g, [2.0, 2.0, 2.0])?;
    for _ in 0..size {
        x = moved(&mut g, x, 0.0, 0.0)?;
    }
    for _ in 0..size {
        blend(&mut g, x, x, 0.5)?;
    }
    Ok(format!("RESULT ok {} nodes", g.len()))
}

/// The meridional map of a meridian of `size` points in a box of 1, 10⁵ from the axis, its
/// spans even and its weights by turns a thousand and a thousandth.
fn map_afar(size: u32) -> String {
    let spans = size.saturating_sub(25).max(1);
    let knots = (0..size + 26).map(|k| f64::from(k.clamp(25, 25 + spans) - 25)).collect();
    let points = (0..size).map(|k| [1e5 + f64::from(k % 3) * 0.5, f64::from(k % 7) / 7.0]);
    let weights = (0..size).map(|k| if k % 2 == 0 { 1e3 } else { 1e-3 }).collect();
    match Meridional::new(&Curve::new(25, knots, points.collect(), weights)) {
        Ok(map) => format!("RESULT ok a length of {:e}", map.length()),
        Err(error) => format!("RESULT refused: {error}"),
    }
}

/// A profile of `size` vertices, every other at one point and the rest as far from it as two
/// floats are, added.
fn star(size: u32) -> String {
    let points = (0..size)
        .map(|k| if k % 2 == 0 { [-1.7e308, 0.0] } else { [1.7e308, f64::from(k)] })
        .collect();
    let node = Node::Extrusion(stampo_param::Extrusion::new(points, 0.0, 1.0));
    match Graph::new(Unit::Millimetre).add(node) {
        Ok(_) => "RESULT ok added".to_owned(),
        Err(error) => format!("RESULT refused: {error}"),
    }
}

/// The faces' names of a pattern of 1000 cubes under a chain of `size` transforms.
fn face_names(size: u32) -> Result<String, Box<dyn std::error::Error>> {
    let mut g = Graph::new(Unit::Millimetre);
    let c = cuboid(&mut g, [1.0, 1.0, 1.0])?;
    let mut x = g.add(Node::CircularPattern(stampo_param::CircularPattern::new(c, 1000)))?;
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

/// A sensitivity's case, `d1` to `d4`: ∂φ/∂p at its points, at h = 0.25, of a graph the
/// reader's byte limit holds, its canonical bytes printed.
fn derivative(case: &str, size: u32) -> Result<String, Box<dyn std::error::Error>> {
    let mut g = Graph::new(Unit::Millimetre);
    let (root, p) = parametrised(&mut g, case, size)?;
    let points: Vec<[f64; 3]> = if case == "d4" {
        let along = |k: u32| f64::from(k) / 99.0;
        let at = |t: f64, k| [5.2 * t.cos(), 5.2 * t.sin(), 10.0 * along(k)];
        (0..100).map(|k| at(6.0 * PI * along(k), k)).collect()
    } else {
        vec![[0.5, 0.5, 0.5]]
    };
    let bytes = canonical(&g, root)?.len();
    if bytes > ReadLimits::DEFAULT.bytes {
        return Ok(format!("RESULT refused: {bytes} bytes, past the reader's limit"));
    }
    let settings = Settings::new(0.25, Settings::DEFAULT_BAND)?;
    Ok(match sensitivity(&g, root, &settings, p, &points) {
        Ok(found) => format!("RESULT ok {} points, {bytes} bytes", found.len()),
        Err(error) => format!("RESULT refused: {error}"),
    })
}

/// A sensitivity's case's graph in `g`: its root and its parameter.
fn parametrised(
    g: &mut Graph,
    case: &str,
    size: u32,
) -> Result<(NodeId, NodeId), Box<dyn std::error::Error>> {
    Ok(match case {
        "d1" => {
            let p = g.add(Node::Parameter(Parameter::new("x", 1.0)))?;
            let mut x = p;
            for _ in 0..size {
                x = g.add(Node::Formula(Formula::new("x", "x + 0.000001", vec![x])?))?;
            }
            (g.add(Node::Cylinder(Cylinder::new(x, 0.0, 2.0)))?, p)
        }
        "d2" => {
            // Each formula sums 511 parameters and the formula before it, all named `f`.
            let mut names: Vec<String> = (0..511).map(|k| format!("a{k}")).collect();
            let mut operands = Vec::new();
            for name in &names {
                operands.push(g.add(Node::Parameter(Parameter::new(name, 1e-6)))?);
            }
            let p = operands[0];
            let mut x = g.add(Node::Parameter(Parameter::new("f", 1.0)))?;
            names.push("f".to_owned());
            let text = names.join("+");
            for _ in 0..size {
                let mut these = operands.clone();
                these.push(x);
                x = g.add(Node::Formula(Formula::new("f", &text, these)?))?;
            }
            (g.add(Node::Cylinder(Cylinder::new(x, 0.0, 2.0)))?, p)
        }
        "d3" => {
            let p = g.add(Node::Parameter(Parameter::new("p", 3.0)))?;
            let c = g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0)))?;
            let step = [Value::from(p), Value::from(0.0), Value::from(0.0)];
            let wide = f64::from(size);
            (g.add(Node::LinearPattern(LinearPattern::new(c, step, wide)))?, p)
        }
        _ => {
            let p = g.add(Node::Parameter(Parameter::new("p", 0.0)))?;
            let s = swept(g, "w1", size)?;
            let at = [Value::from(p), Value::from(0.0), Value::from(0.0)];
            (g.add(Node::Transform(Transform::new(s).moved(at)))?, p)
        }
    })
}

type Probed = Result<String, Box<dyn std::error::Error>>;

/// A measurement's case, `m1` to `m7`, on a graph evaluated as its line says.
fn measured(case: &str, size: u32) -> Probed {
    match case {
        "m1" | "m2" | "m3" => walls(case, size),
        "m4" | "m5" => sight(case == "m4", size),
        _ => mass(case == "m6", size),
    }
}

/// A row of `size` cubes of 2, 3 apart along x.
fn row(g: &mut Graph, size: u32) -> Result<NodeId, stampo_param::GraphError> {
    let c = cuboid(g, [2.0, 2.0, 2.0])?;
    g.add(Node::LinearPattern(LinearPattern::new(c, [3.0, 0.0, 0.0], f64::from(size))))
}

fn refused(error: &dyn std::fmt::Display) -> String {
    format!("RESULT refused: {error}")
}

/// `m1` a thickness field, `m2` closed voids, `m3` thin walls, each at h = 1.
fn walls(case: &str, size: u32) -> Probed {
    let mut g = Graph::new(Unit::Millimetre);
    let wide = f64::from(size);
    let settings = Settings::new(1.0, Settings::DEFAULT_BAND)?;
    Ok(match case {
        "m1" => {
            let root = cuboid(&mut g, [wide, wide, wide])?;
            match thickness_field(&g, root, &settings) {
                Ok(field) => format!("RESULT ok {} leaves", field.grid.topology().leaf_count()),
                Err(error) => refused(&error),
            }
        }
        "m2" => {
            let a = cuboid(&mut g, [2.0, 2.0, 2.0])?;
            let b = g.add(Node::Transform(Transform::new(a).moved([wide, wide, wide])))?;
            let root = g.add(Node::Union(Union::new(vec![a, b])))?;
            match evaluate(&g, root, &settings).and_then(|sdf| closed_voids(&sdf)) {
                Ok(voids) => format!("RESULT ok {} voids", voids.len()),
                Err(error) => refused(&error),
            }
        }
        _ => {
            let root = cuboid(&mut g, [100.0, 100.0, 100.0])?;
            match thin_walls(&g, root, &settings, wide) {
                Ok(found) => format!("RESULT ok {} medial voxels", found.len()),
                Err(error) => refused(&error),
            }
        }
    })
}

/// A row of `size` cubes seen at h = 0.5, from +z if `above`, else along the row.
fn sight(above: bool, size: u32) -> Probed {
    let mut g = Graph::new(Unit::Millimetre);
    let root = row(&mut g, size)?;
    let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?
        .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let d = if above { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.001] };
    let seen = evaluate(&g, root, &settings)
        .and_then(|sdf| Visibility::new(&sdf))
        .and_then(|v| Ok((v.facets().len(), v.seen(d)?)));
    Ok(match seen {
        Ok((n, seen)) => {
            let k = seen.iter().filter(|s| **s).count();
            format!("RESULT ok {k} of {n} facets seen")
        }
        Err(error) => refused(&error),
    })
}

/// `m6` a cube of `size` measured from its SDF at h = 1, `m7` a row of `size` cubes from its
/// B-rep by arris.
fn mass(sdf: bool, size: u32) -> Probed {
    let mut g = Graph::new(Unit::Millimetre);
    if !sdf {
        let root = row(&mut g, size)?;
        let Representation::Brep(shape) = g.representation(root)? else {
            return Ok("RESULT refused: no B-rep".to_owned());
        };
        return Ok(match stampo_brep::brep(&shape).and_then(|b| b.mass_properties()) {
            Ok(m) => format!("RESULT ok volume {:.0}", m.volume),
            Err(error) => refused(&error),
        });
    }
    let wide = f64::from(size);
    let root = cuboid(&mut g, [wide, wide, wide])?;
    let settings = Settings::new(1.0, Settings::DEFAULT_BAND)?
        .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let measures = evaluate(&g, root, &settings).and_then(|sdf| {
        Ok((mass_properties(&sdf)?, surface_area(&sdf)?, estimated(&g, root, &settings)?))
    });
    Ok(match measures {
        Ok((m, area, _)) => format!("RESULT ok volume {:.0}, area {area:.0}", m.volume),
        Err(error) => refused(&error),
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
