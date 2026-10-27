//! The plate's STEP read by another program: OpenCASCADE's DRAWEXE, run, its source never
//! read (AGENTS.md S1; ADR-0030). The user installs it; without it the test is ignored.

use std::f64::consts::PI;
use std::process::Command;

use stampino::Unit;
use stampino_brep::brep;
use stampino_param::{Curve, Graph, Law, MeridionalMap, Node, OnMap, Ruled, Thickening};

/// m′ from ρ = 1.5 to 6 on a disc: ln 4.
const LENGTH: f64 = 1.386_294_361_119_890_6;

/// How far OpenCASCADE's volume may be from the exact one, as in tests/write.rs.
const VOLUME_TOLERANCE: f64 = 6e-3;

/// The Tcl DRAWEXE runs, after a line setting `file` to the STEP file's path, since DRAWEXE
/// passes a script no arguments: the file read and checked, then its faces' names read into a
/// document. The reader repairs what it reads, making the edges' curves on their surfaces,
/// which truck does not write. nbshapes and freebounds are run at the top level, where
/// DRAWEXE sees the shapes; freebounds leaves a null shape where there are no free edges.
const SCRIPT: &str = r#"
pload ALL
proc count {text kind} {
    if {[regexp "$kind *: *(\[0-9\]+)" $text -> n]} { return $n }
    return 0
}
stepread $file s *
set valid [expr {[string match "*seems to be valid*" [checkshape s_1]] ? 1 : 0}]
set shapes [nbshapes s_1]
freebounds s_1 0
set free [expr {[count [nbshapes s_1_c] WIRE] + [count [nbshapes s_1_o] WIRE]}]
regexp {Mass\s*:\s*(\S+)} [vprops s_1 1.e-9] -> volume
param read.stepcaf.subshapes.name 1
ReadStep D $file
set names [llength [lsort -unique [regexp -all -inline {"n[0-9]+/f[0-9]+"} [XDumpDF D]]]]
puts "RESULT $valid [count $shapes FACE] [count $shapes SOLID] $free $volume $names"
"#;

/// The plate of tests/write.rs: the rectangle 4.5 × 3 thickened to 1.
fn plate() -> (Graph, stampino_param::NodeId) {
    let mut graph = Graph::new();
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, 0.0]]))).unwrap();
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]]))).unwrap();
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc))).unwrap();
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line))).unwrap());
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1]))).unwrap();
    let law = graph.add(Node::Law(Law::constant(1.0))).unwrap();
    let root = graph.add(Node::Thickening(Thickening::new(surface, law, 1.0))).unwrap();
    (graph, root)
}

/// OpenCASCADE reads the plate as one valid solid of 42 faces with no free edge, its
/// volume the rectangle's swept by a ball, each face's name kept.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn opencascade_reads_the_plate() {
    let (graph, root) = plate();
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let (file, script) = (dir.join("plate.stp"), dir.join("check.tcl"));
    std::fs::write(&file, brep(&graph, root, Unit::Millimetre).unwrap().step().unwrap()).unwrap();
    std::fs::write(&script, format!("set file {{{}}}\n{SCRIPT}", file.display())).unwrap();
    let out =
        Command::new("DRAWEXE").args(["-b", "-f"]).arg(&script).output().expect("DRAWEXE runs");
    let text = String::from_utf8_lossy(&out.stdout);
    let result = text.lines().find_map(|l| l.strip_prefix("RESULT ")).expect("a result line");
    let words: Vec<&str> = result.split_whitespace().collect();
    let [valid, faces, solids, free, volume, names] = words[..] else { panic!("{result}") };
    let counts: Vec<u32> =
        [valid, faces, solids, free, names].iter().map(|w| w.parse().unwrap()).collect();
    assert_eq!(counts, [1, 42, 1, 0, 42], "valid, faces, solids, free wires, names: {result}");
    let volume: f64 = volume.parse().unwrap();
    let exact = 2.0 * 0.5 * 13.5 + PI * 0.25 / 2.0 * 15.0 + 4.0 / 3.0 * PI * 0.125;
    assert!((volume - exact).abs() < VOLUME_TOLERANCE, "volume {volume}, exactly {exact}");
}
