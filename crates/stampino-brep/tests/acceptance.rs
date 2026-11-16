//! M2's acceptance (ROADMAP.md): M1's impeller and volute, their graphs as M1's acceptance
//! checks them in (`crates/stampino/tests/golden/m1_<template>.json`), each written as STEP
//! and read back through OpenCASCADE's DRAWEXE, run (ADR-0030). Ignored without DRAWEXE on
//! the PATH. M3's, its bracket's B-rep and STEP, the same way. M4's, its housing's STEP
//! refused.

use std::path::Path;

use stampino::Unit;
use stampino_brep::arris::Control;
use stampino_brep::arris::ops::measure::mass_properties;
use stampino_brep::{BrepError, Names, Triangulation, read};
use stampino_param::Representation;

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

/// M3's bracket, its graph as M3's acceptance checks it in
/// (`crates/stampino/tests/golden/m3_bracket.json`), and its B-rep.
fn bracket() -> stampino_brep::Brep {
    let golden = format!("{}/../stampino/tests/golden/m3_bracket.json", env!("CARGO_MANIFEST_DIR"));
    let (graph, root) = stampino_param::read(&std::fs::read(golden).unwrap()).unwrap();
    brep(&graph, root, Unit::Millimetre).unwrap()
}

/// The bracket's solids' volumes, apart, by their closed forms: the base; the boss, a disc
/// of radius 12 less the two segments past ±10, 20 long; six frustums, πh(R² + Rr + r²)/3;
/// two tori, 2π²Rr².
fn bracket_volume() -> f64 {
    use std::f64::consts::PI;
    let segment = 144.0 * (10.0_f64 / 12.0).acos() - 10.0 * 44.0_f64.sqrt();
    let boss = (PI * 144.0 - 2.0 * segment) * 20.0;
    let pins = 6.0 * PI * 8.0 * (9.0 + 6.0 + 4.0) / 3.0;
    let lugs = 2.0 * 2.0 * PI * PI * 8.0 * 4.0;
    60.0 * 40.0 * 6.0 + boss + pins + lugs
}

/// The sum of arris's volumes of `b`'s solids.
fn arris_volume(b: &stampino_brep::Brep) -> f64 {
    b.bodies()
        .iter()
        .map(|body| mass_properties(b.model(), *body, &Control::NONE).unwrap().volume)
        .sum()
}

/// M3's acceptance (ROADMAP.md), its B-rep: the bracket's ten solids apart, the base, the
/// boss, six pins and two lugs, of 39 faces (measured 2026-11-09), and arris's volume the
/// closed forms' within 10⁻⁹ of it, measured at 3 × 10⁻¹⁶ the same day. The nearest wrong
/// solid is far past: a pin lost is 0.6 % of it, a boss left uncut by its box 2.9 %.
#[test]
fn m3_s_bracket_is_built_as_its_solids() {
    let b = bracket();
    assert_eq!((b.bodies().len(), b.face_names().len()), (10, 39));
    let (found, closed) = (arris_volume(&b), bracket_volume());
    assert!((found - closed).abs() < 1e-9 * closed, "volume {found}, the closed forms' {closed}");
}

/// M3's acceptance (ROADMAP.md), its STEP: the bracket written by arris and read back
/// through OpenCASCADE closed, its 39 faces named as written, every face with its triangles,
/// and the triangles' volume within 0.5 % of arris's, measured at 0.04 % (2026-11-09), the
/// triangles at 0.01 mm inscribed in the faces. Its extent is the parts' as placed, within
/// 0.02, twice the triangles' deflection: x to ±33, the lugs' tubes; y to ±20, the base; z
/// from −10, the lugs' rings, to 23, the boss's top flat. A lug unmirrored or unturned
/// moves an end by 3 at least; the boss's turn keeps its extent, and is checked by the
/// SDF's acceptance.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn m3_s_bracket_is_written_as_step_and_read_back_through_opencascade() {
    let b = bracket();
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("m3-bracket.stp");
    std::fs::write(&path, b.step().unwrap()).unwrap();
    let mesh = read(&path, Unit::Millimetre, 0.01).unwrap();
    assert_eq!(mesh.face_count(), 39);
    assert_eq!(mesh.names(), &Names::Named(b.face_names().to_vec()));
    let faces: std::collections::BTreeSet<u32> = mesh.faces().iter().copied().collect();
    assert_eq!(faces.len(), 39, "a face with no triangle");
    let p = mesh.positions();
    for (k, [lo, hi]) in [[-33.0, 33.0], [-20.0, 20.0], [-10.0, 23.0]].into_iter().enumerate() {
        let (min, max) = p
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q[k]), b.max(q[k])));
        assert!((min - lo).abs() < 0.02 && (max - hi).abs() < 0.02, "axis {k}: {min} to {max}");
    }
    let (found, exact) = (volume(&mesh), arris_volume(&b));
    assert!((found - exact).abs() < 0.005 * exact, "volume {found}, arris's {exact}");
}

/// M4's acceptance (ROADMAP.md), its STEP: the housing, its graph as M4's acceptance checks
/// it in (`crates/stampino/tests/golden/m4_housing.json`), blended and hollowed, has no
/// B-rep (ADR-0035): the graph says so, naming its root, the round difference, the first
/// node it meets with none, and its STEP is refused naming the same. Both, since the
/// B-rep's own walk refuses a blend too, whatever the graph says.
#[test]
fn m4_s_housing_s_step_is_refused() {
    let golden = format!("{}/../stampino/tests/golden/m4_housing.json", env!("CARGO_MANIFEST_DIR"));
    let (graph, root) = stampino_param::read(&std::fs::read(golden).unwrap()).unwrap();
    let Representation::SdfOnly(only) = graph.representation(root).unwrap() else {
        panic!("the housing is said to have a B-rep");
    };
    assert_eq!(only.node(), root, "the node said to have none");
    assert_eq!(
        brep(&graph, root, Unit::Millimetre).err(),
        Some(BrepError::Unsupported { node: root })
    );
}
