//! M2's acceptance (ROADMAP.md), its parts: M1's impeller and volute, their graphs as M1's
//! acceptance checks them in (`crates/stampino/tests/golden/m1_<template>.json`), each
//! written as STEP and read back through OpenCASCADE's DRAWEXE, run (ADR-0030). Ignored
//! without DRAWEXE on the PATH, run apart from the rest of M2's acceptance so that each stays
//! within its CPU limit (ADR-0040).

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
        let b = brep(&graph, root).unwrap();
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
