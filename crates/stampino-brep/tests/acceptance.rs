//! M2's acceptance (ROADMAP.md): M1's impeller and volute, their graphs as M1's acceptance
//! checks them in (`crates/stampino/tests/golden/m1_<template>.json`), each written as STEP
//! and read back through OpenCASCADE's DRAWEXE, run (ADR-0030). Ignored without DRAWEXE on
//! the PATH.

use std::path::Path;

use stampino::Unit;
use stampino_brep::arris::Control;
use stampino_brep::arris::ops::measure::mass_properties;
use stampino_brep::{Names, Triangulation, read};

mod common;
use common::brep;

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

/// Each part read back from its STEP closed, its faces as many as written and named as
/// written, every face with its triangles, and its volume within 0.5 % of arris's, the
/// triangles at 0.01 mm inscribed in the faces.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn m1_s_parts_are_written_as_step_and_read_back_through_opencascade() {
    for part in ["radial_impeller", "volute"] {
        let golden =
            format!("{}/../stampino/tests/golden/m1_{part}.json", env!("CARGO_MANIFEST_DIR"));
        let (graph, root) = stampino_param::read(&std::fs::read(golden).unwrap()).unwrap();
        let b = brep(&graph, root, Unit::Millimetre).unwrap();
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("m2-{part}.stp"));
        std::fs::write(&path, b.step().unwrap()).unwrap();
        let mesh = read(&path, Unit::Millimetre, 0.01).unwrap();
        assert_eq!(mesh.face_count(), b.face_names().len(), "{part}");
        assert_eq!(mesh.names(), &Names::Named(b.face_names().to_vec()), "{part}");
        let faces: std::collections::BTreeSet<u32> = mesh.faces().iter().copied().collect();
        assert_eq!(faces.len(), b.face_names().len(), "{part}: a face with no triangle");
        let exact: f64 = b
            .bodies()
            .iter()
            .map(|body| mass_properties(b.model(), *body, &Control::NONE).unwrap().volume)
            .sum();
        let found = volume(&mesh);
        assert!((found - exact).abs() < 0.005 * exact, "{part}: volume {found}, arris's {exact}");
    }
}

/// The Tcl that fuses the solids of the STEP file `file`, two at least, in OpenCASCADE, one
/// after another by `bfuse`, and prints the result's validity and volume on a last line.
const BFUSE: &str = r#"
pload MODELING DATAEXCHANGE
stepread $file s *
set solids [explode s_1 So]
bfuse u [lindex $solids 0] [lindex $solids 1]
foreach solid [lrange $solids 2 end] { bfuse u u $solid }
set valid [expr {[string match "*seems to be valid*" [checkshape u]] ? 1 : 0}]
regexp {Mass\s*:\s*(\S+)} [vprops u 1.e-6] -> volume
puts "RESULT [llength $solids] $valid $volume"
"#;

/// M1's impeller fused: one solid, its 187 faces (measured 2026-11-02) each named for a face
/// of the hub or of a blade's copy, written as STEP and read back through OpenCASCADE
/// closed, named as written; its volume within 0.5 % of OpenCASCADE's own fusion of the
/// eight solids written apart, `bfuse`, a method of its own (TESTING.md T8), the triangles at
/// 0.01 mm inscribed in the faces.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn m1_s_impeller_fused_is_read_back_as_opencascade_fuses_it() {
    let golden =
        format!("{}/../stampino/tests/golden/m1_radial_impeller.json", env!("CARGO_MANIFEST_DIR"));
    let (graph, root) = stampino_param::read(&std::fs::read(golden).unwrap()).unwrap();
    let apart = brep(&graph, root, Unit::Millimetre).unwrap();
    let fused = apart.fused().unwrap();
    assert_eq!((fused.bodies().len(), fused.face_names().len()), (1, 187), "fused");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let (path, apart_path) = (dir.join("m2-fused.stp"), dir.join("m2-apart.stp"));
    std::fs::write(&path, fused.step().unwrap()).unwrap();
    std::fs::write(&apart_path, apart.step().unwrap()).unwrap();
    let mesh = read(&path, Unit::Millimetre, 0.01).unwrap();
    assert_eq!(mesh.face_count(), 187);
    assert_eq!(mesh.names(), &Names::Named(fused.face_names().to_vec()));
    let script = dir.join("m2-bfuse.tcl");
    std::fs::write(&script, format!("set file {{{}}}\n{BFUSE}", apart_path.display())).unwrap();
    let out = std::process::Command::new("DRAWEXE").args(["-b", "-f"]).arg(&script).output();
    let text = String::from_utf8_lossy(&out.unwrap().stdout).into_owned();
    let result = text.lines().find_map(|l| l.strip_prefix("RESULT ")).expect("a result line");
    let words: Vec<&str> = result.split_whitespace().collect();
    assert_eq!(words[..2], ["8", "1"], "solids apart, OpenCASCADE's fusion valid");
    let theirs: f64 = words[2].parse().unwrap();
    let found = volume(&mesh);
    assert!((found - theirs).abs() < 0.005 * theirs, "fused volume {found}, bfuse's {theirs}");
}
