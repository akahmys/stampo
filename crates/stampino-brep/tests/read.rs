//! STEP read through OpenCASCADE's DRAWEXE (ARCHITECTURE.md §6, ADR-0030): what is refused
//! before or without the program, and what a program in its place is held to, in the gate;
//! and stampino's own STEP read back, its faces, names, closure and volume, and what the
//! script refuses before it costs, in tests ignored without DRAWEXE on the PATH.

use std::f64::consts::PI;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use stampino::Unit;
use stampino_brep::error::{FaceProblem, Size};
use stampino_brep::{Names, ReadError, ReadLimits, Reader, Triangulation, read};

mod common;
use common::brep;
use stampino_param::{
    CircularPattern, Cylinder, Extrusion, Graph, Law, Node, NodeId, Profile, Scroll, Value,
};

/// The reader's default limits ARCHITECTURE.md §6 states by value, each asserted, so that
/// a changed value fails here as well as in the document; it needs no DRAWEXE.
#[test]
fn the_documented_limits_hold_their_values() {
    let limits = ReadLimits::DEFAULT;
    assert_eq!(limits.bytes, 64 << 20, "64 MiB");
    assert_eq!(limits.faces, 1 << 16, "2¹⁶ faces");
    assert_eq!(limits.triangles, 1 << 22, "2²² triangles");
    assert_eq!(limits.seconds, 300, "300 s");
}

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

/// A program `<stem>.sh` in the tests' scratch directory, running `body` under `sh`.
fn program(stem: &str, body: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{stem}.sh"));
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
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

/// DRAWEXE runs in a scratch directory of its own, on a copy of the file, so that no path
/// reaches its Tcl (ARCHITECTURE.md §6): a program in its place writes down where it ran,
/// what lay there and its script, which hold a copy of the file's bytes and not its path.
#[test]
fn the_program_runs_apart_on_a_copy() {
    let (graph, root) = cylinder();
    let path = written(&graph, root, "apart");
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("apart-out");
    if out.exists() {
        std::fs::remove_dir_all(&out).unwrap();
    }
    std::fs::create_dir_all(&out).unwrap();
    let o = out.display();
    let body = format!("pwd > {o}/cwd.txt\ncp in.stp {o}/in.stp\ncat read.tcl > {o}/tcl.txt");
    let reader = Reader::default().with_program(program("apart", &body));
    let refused = reader.read(&path, Unit::Millimetre, 0.1);
    assert_eq!(refused, Err(ReadError::NotRead { said: String::new() }));
    let ran = std::fs::read_to_string(out.join("cwd.txt")).unwrap();
    let ran = Path::new(ran.trim());
    assert!(ran != path.parent().unwrap(), "the program ran beside the file, in {ran:?}");
    let copied = std::fs::read(out.join("in.stp")).unwrap();
    assert!(copied == std::fs::read(&path).unwrap(), "the copy differs from the file");
    let tcl = std::fs::read_to_string(out.join("tcl.txt")).unwrap();
    let name = path.to_str().unwrap();
    assert!(!tcl.is_empty() && !tcl.contains(name), "the script names the file's path");
}

/// A program that runs past the limit of seconds is stopped there, and refused.
#[test]
fn a_program_is_stopped_at_its_time() {
    let (graph, root) = cylinder();
    let path = written(&graph, root, "time");
    let limits = ReadLimits { seconds: 1, ..ReadLimits::DEFAULT };
    let reader =
        Reader::default().with_program(program("sleeps", "exec sleep 30")).with_limits(limits);
    let started = Instant::now();
    let refused = reader.read(&path, Unit::Millimetre, 0.1);
    assert_eq!(refused, Err(ReadError::TooLarge { what: Size::Seconds, limit: 1 }));
    assert!(started.elapsed() < Duration::from_secs(5), "stopped after {:?}", started.elapsed());
}

/// A face's file far longer than the limit of triangles lets through, 3 GB of holes, is
/// refused by its length without being read whole, which the gate's 2 GB would catch.
#[test]
fn a_face_s_file_is_read_no_further_than_the_limits() {
    let (graph, root) = cylinder();
    let path = written(&graph, root, "long-face");
    let long = program(
        "long-face",
        "dd if=/dev/zero of=1.stl bs=1 count=0 seek=3000000000 2>/dev/null\necho 'RESULT 1 0'",
    );
    let limits = ReadLimits { triangles: 10, ..ReadLimits::DEFAULT };
    let refused =
        Reader::default().with_program(long).with_limits(limits).read(&path, Unit::Millimetre, 0.1);
    assert_eq!(refused, Err(ReadError::Face { face: 0, problem: FaceProblem::Length }));
}

/// Only the last 64 KiB of what the program says is read: a result line before 78 kB more
/// is not.
#[test]
fn only_the_end_of_what_the_program_says_is_read() {
    let (graph, root) = cylinder();
    let path = written(&graph, root, "said");
    let said = "x".repeat(64);
    let body = format!(
        "echo 'RESULT 0 0'\ni=0\nwhile [ $i -lt 1200 ]; do echo {said}; i=$((i + 1)); done"
    );
    let refused =
        Reader::default().with_program(program("says", &body)).read(&path, Unit::Millimetre, 0.1);
    assert_eq!(refused, Err(ReadError::NotRead { said }));
}

/// A cylinder, radius 1.6 from z = −1 to 4, read back as its three faces named as written,
/// closed, each face's triangles numbered by it, its volume under πr²h by its inscribed
/// polygons at 0.01 mm; read in centimetres, every point a tenth, the volume a thousandth.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn a_cylinder_reads_back_named_closed_and_in_the_unit_asked() {
    let (graph, root) = cylinder();
    let path = written(&graph, root, "cylinder");
    let mesh = read(&path, Unit::Millimetre, 0.01).unwrap();
    assert_eq!(mesh.face_count(), 3);
    assert_eq!(
        mesh.names(),
        &Names::Named(brep(&graph, root, Unit::Millimetre).unwrap().face_names().to_vec())
    );
    let faces: std::collections::BTreeSet<u32> = mesh.faces().iter().copied().collect();
    assert_eq!(faces, (0..3).collect());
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

/// The cylinder's box has a diagonal of 6.76 mm: a deflection under a hundred-thousandth of
/// it is refused, the least given in the unit asked, and one over it read.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn a_deflection_too_fine_for_the_shape_is_refused() {
    let (graph, root) = cylinder();
    let path = written(&graph, root, "fine");
    let Err(ReadError::TooFine { least }) = read(&path, Unit::Millimetre, 6e-5) else {
        panic!("6e-5 mm read");
    };
    assert!(least > 6.7e-5 && least < 6.8e-5, "least {least}");
    let Err(ReadError::TooFine { least: cm }) = read(&path, Unit::Centimetre, 6e-6) else {
        panic!("6e-6 cm read");
    };
    assert!((cm * 10.0 - least).abs() < 1e-12, "{cm} cm against {least} mm");
    assert_eq!(read(&path, Unit::Millimetre, 7e-5).unwrap().face_count(), 3);
}

/// Faces and triangles past the limits are refused before any face is written: DRAWEXE run
/// by a program that, when it finds one written, says so last.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn faces_and_triangles_past_the_limits_are_refused_before_any_is_written() {
    let (graph, root) = cylinder();
    let path = written(&graph, root, "limits");
    let watched = program(
        "watched",
        "DRAWEXE \"$@\"\nif ls ./*.stl >/dev/null 2>&1; then echo 'RESULT written'; fi",
    );
    let reader = Reader::default().with_program(watched);
    let read_by = |limits| reader.clone().with_limits(limits).read(&path, Unit::Millimetre, 0.01);
    let written = Err(ReadError::NotRead { said: "RESULT written".to_owned() });
    assert_eq!(read_by(ReadLimits::DEFAULT), written);
    let faces = ReadLimits { faces: 2, ..ReadLimits::DEFAULT };
    assert_eq!(read_by(faces), Err(ReadError::TooLarge { what: Size::Faces, limit: 2 }));
    let triangles = ReadLimits { triangles: 100, ..ReadLimits::DEFAULT };
    assert_eq!(read_by(triangles), Err(ReadError::TooLarge { what: Size::Triangles, limit: 100 }));
}

/// A shell with a face taken out of its list reads back open, and is refused.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn a_shell_with_a_face_left_out_is_refused() {
    let (graph, root) = cylinder();
    let text = brep(&graph, root, Unit::Millimetre).unwrap().step().unwrap();
    let (before, after) = text.split_once("CLOSED_SHELL('',(").unwrap();
    let (_, rest) = after.split_once(',').unwrap();
    let open = format!("{before}CLOSED_SHELL('',({rest}");
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("read-open.stp");
    std::fs::write(&path, open).unwrap();
    let refused = read(&path, Unit::Millimetre, 0.01);
    assert!(matches!(refused, Err(ReadError::Open { .. })), "{refused:?}");
}
