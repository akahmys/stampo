//! STEP read through OpenCASCADE's DRAWEXE (ARCHITECTURE.md §6, ADR-0030): what is refused
//! before or without the program, in the gate; and stampino's own STEP read back, its faces,
//! names, closure and volume, in tests ignored without DRAWEXE on the PATH.

use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use stampino::Unit;
use stampino_brep::error::Size;
use stampino_brep::{Names, ReadError, ReadLimits, Reader, Triangulation, brep, read};
use stampino_param::{
    CircularPattern, Cylinder, Extrusion, Graph, Law, Node, NodeId, Profile, Scroll, Value,
};

/// `root`'s STEP written to `<stem>.stp` in the tests' scratch directory.
fn written(graph: &Graph, root: NodeId, stem: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("read-{stem}.stp"));
    std::fs::write(&path, brep(graph, root, Unit::Millimetre).unwrap().step().unwrap()).unwrap();
    path
}

fn cylinder() -> (Graph, NodeId) {
    let mut graph = Graph::new();
    let root = graph.add(Node::Cylinder(Cylinder::new(1.6, -1.0, 4.0))).unwrap();
    (graph, root)
}

/// The signed volume the triangles enclose, by the divergence theorem.
fn volume(mesh: &Triangulation) -> f64 {
    let p = mesh.positions();
    let at = |k: u32| p[usize::try_from(k).unwrap()];
    mesh.triangles()
        .iter()
        .map(|&[a, b, c]| {
            let (a, b, c) = (at(a), at(b), at(c));
            a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0])
        })
        .sum::<f64>()
        / 6.0
}

/// A deflection not positive and finite, a file not there, one past the limit of bytes, a
/// program not there and one that says nothing are each refused by name; none needs
/// OpenCASCADE.
#[test]
fn reading_is_refused_before_or_without_opencascade() {
    let (graph, root) = cylinder();
    let path = written(&graph, root, "refused");
    for deflection in [0.0, -0.1, f64::NAN, f64::INFINITY] {
        let refused = read(&path, Unit::Millimetre, deflection);
        assert!(matches!(refused, Err(ReadError::Deflection(_))), "{deflection}: {refused:?}");
    }
    let missing = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-such.stp");
    let refused = read(&missing, Unit::Millimetre, 0.1);
    assert!(
        matches!(&refused, Err(ReadError::File { path, .. }) if *path == missing),
        "{refused:?}"
    );
    let small = ReadLimits { bytes: 100, ..ReadLimits::DEFAULT };
    let refused = Reader::default().with_limits(small).read(&path, Unit::Millimetre, 0.1);
    assert_eq!(refused, Err(ReadError::TooLarge { what: Size::Bytes, limit: 100 }));
    let absent =
        Reader::default().with_program("/no/such/DRAWEXE").read(&path, Unit::Millimetre, 0.1);
    assert!(matches!(absent, Err(ReadError::NoProgram { .. })), "{absent:?}");
    let silent = Reader::default().with_program("/usr/bin/true").read(&path, Unit::Millimetre, 0.1);
    assert_eq!(silent, Err(ReadError::NotRead { said: String::new() }));
}

/// A cylinder, radius 1.6 from z = −1 to 4, read back as five faces named as written,
/// closed, each face's triangles numbered by it, its volume under πr²h by its inscribed
/// polygons at 0.01 mm; read in centimetres, every point a tenth, the volume a thousandth.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn a_cylinder_reads_back_named_closed_and_in_the_unit_asked() {
    let (graph, root) = cylinder();
    let path = written(&graph, root, "cylinder");
    let mesh = read(&path, Unit::Millimetre, 0.01).unwrap();
    assert_eq!(mesh.face_count(), 5);
    assert_eq!(
        mesh.names(),
        &Names::Named(brep(&graph, root, Unit::Millimetre).unwrap().face_names().to_vec())
    );
    let faces: std::collections::BTreeSet<u32> = mesh.faces().iter().copied().collect();
    assert_eq!(faces, (0..5).collect());
    let exact = PI * 1.6 * 1.6 * 5.0;
    let found = volume(&mesh);
    assert!(found < exact && found > 0.99 * exact, "volume {found}, exactly {exact}");
    let centimetres = read(&path, Unit::Centimetre, 0.001).unwrap();
    let found_cm = volume(&centimetres);
    assert!((found_cm * 1000.0 - found).abs() < 1e-9 * found, "{found_cm} cm³ against {found} mm³");
}

/// M1's outer scroll, 26 faces fitted through points, and a pattern of three square prisms
/// off the axis, 18 faces in three solids, read back closed, named as written; the
/// pattern's volume, its faces planes, three times the prism's read alone.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn a_scroll_and_a_pattern_read_back_named_and_closed() {
    let mut graph = Graph::new();
    let laws =
        [Law::linear(46.0, 54.0), Law::linear(7.0, 12.0)].map(|l| graph.add(Node::Law(l)).unwrap());
    let polygon =
        (0..24_u32).map(|k| f64::from(k) * PI / 12.0).map(|a| [a.cos(), a.sin()]).collect();
    let angles = [Value::Number(0.0), Value::Number(1.9 * PI)];
    let scroll = graph
        .add(Node::Scroll(Scroll::new(Profile::Polygon(polygon), laws, 4.0, angles, 1.5)))
        .unwrap();
    let mesh = read(&written(&graph, scroll, "scroll"), Unit::Millimetre, 0.1).unwrap();
    assert_eq!(mesh.face_count(), 26);
    assert_eq!(
        mesh.names(),
        &Names::Named(brep(&graph, scroll, Unit::Millimetre).unwrap().face_names().to_vec())
    );
    let mut graph = Graph::new();
    let square = vec![[10.0, 0.0], [11.0, 0.0], [11.0, 1.0], [10.0, 1.0]];
    let prism = graph.add(Node::Extrusion(Extrusion::new(square, 0.0, 2.0))).unwrap();
    let pattern = graph.add(Node::CircularPattern(CircularPattern::new(prism, 3))).unwrap();
    let alone = read(&written(&graph, prism, "prism"), Unit::Millimetre, 0.01).unwrap();
    assert!((volume(&alone) - 2.0).abs() < 1e-5, "volume {}", volume(&alone));
    let three = read(&written(&graph, pattern, "pattern"), Unit::Millimetre, 0.01).unwrap();
    assert_eq!(three.face_count(), 18);
    assert_eq!(
        three.names(),
        &Names::Named(brep(&graph, pattern, Unit::Millimetre).unwrap().face_names().to_vec())
    );
    assert!((volume(&three) - 6.0).abs() < 1e-4, "volume {}", volume(&three));
}

/// A shell with a face taken out of its list reads back open, and is refused.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn a_shell_with_a_face_left_out_is_refused() {
    let (graph, root) = cylinder();
    let text = brep(&graph, root, Unit::Millimetre).unwrap().step().unwrap();
    let (before, after) = text.split_once("CLOSED_SHELL('', (").unwrap();
    let (_, rest) = after.split_once(", ").unwrap();
    let open = format!("{before}CLOSED_SHELL('', ({rest}");
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("read-open.stp");
    std::fs::write(&path, open).unwrap();
    let refused = read(&path, Unit::Millimetre, 0.01);
    assert!(matches!(refused, Err(ReadError::Open { .. })), "{refused:?}");
}
