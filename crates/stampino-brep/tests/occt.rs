//! The plate's, a pattern's, a cylinder's, extrusions' and revolutions' of polygons and
//! curves, M1's outer scroll's and a tube's, a difference, a fusion, STEP read by another program: OpenCASCADE's DRAWEXE, run, its source never read (AGENTS.md S1;
//! ADR-0030). The user installs it; without it the test is ignored.

use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::process::Command;
use std::sync::{Mutex, PoisonError};

use stampino::Unit;
use stampino_brep::Brep;

mod common;
use common::brep;
use stampino_param::primitives::{cone, sphere, torus};
use stampino_param::{
    CircularPattern, Curve, Cylinder, Difference, Extrusion, Graph, Intersection, Law,
    LinearPattern, MeridionalMap, Node, NodeId, OnMap, Profile, Revolution, Ruled, Scroll,
    Thickening, Transform, Union, Value,
};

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
set names [lsort -unique [regexp -all -inline {"[^"]*#[0-9]+:[^"]*"} [XDumpDF D]]]
foreach name $names { puts "NAME $name" }
puts "RESULT $valid [count $shapes FACE] [count $shapes SOLID] $free $volume [llength $names]"
"#;

/// The plate of tests/write.rs: the rectangle 4.5 × 3 thickened to 1.
fn plate() -> (Graph, NodeId) {
    blade(0.0, Law::constant(1.0))
}

/// The blade of tests/write.rs: the surface between θ = k·m′ on the discs z = 0 and 3, ρ
/// from 1.5 to 6, thickened by `law`.
fn blade(k: f64, law: Law) -> (Graph, NodeId) {
    let mut graph = Graph::new(Unit::Millimetre);
    let line = [[0.0, 0.0], [LENGTH, k * LENGTH]];
    let line = graph.add(Node::Curve(Curve::polyline(line.to_vec()))).unwrap();
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]]))).unwrap();
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc))).unwrap();
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line))).unwrap());
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1]))).unwrap();
    let law = graph.add(Node::Law(law)).unwrap();
    let root = graph.add(Node::Thickening(Thickening::new(surface, law, 1.0))).unwrap();
    (graph, root)
}

/// What DRAWEXE reads of `root`'s STEP, written to `<stem>.stp`: whether it is valid, its
/// faces, solids, free wires and names, and its volume.
fn read(graph: &Graph, root: NodeId, stem: &str) -> ([u32; 5], f64) {
    read_brep(&brep(graph, root).unwrap(), stem)
}

/// What DRAWEXE reads of `brep`'s STEP, written to `<stem>.stp`, as [`read`] gives it, its
/// names its faces' names told apart, each written read back and no other, a name past ASCII
/// among them (ADR-0038). Each `stem` is used once: the tests run in parallel, and two
/// writing one file read each other's.
fn read_brep(brep: &Brep, stem: &str) -> ([u32; 5], f64) {
    static STEMS: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
    let fresh = STEMS.lock().unwrap_or_else(PoisonError::into_inner).insert(stem.to_owned());
    assert!(fresh, "{stem}: the file's stem used twice");
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let (file, script) = (dir.join(format!("{stem}.stp")), dir.join(format!("{stem}.tcl")));
    std::fs::write(&file, brep.step().unwrap()).unwrap();
    std::fs::write(&script, format!("set file {{{}}}\n{SCRIPT}", file.display())).unwrap();
    let out =
        Command::new("DRAWEXE").args(["-b", "-f"]).arg(&script).output().expect("DRAWEXE runs");
    let text = String::from_utf8_lossy(&out.stdout);
    let result = text.lines().find_map(|l| l.strip_prefix("RESULT ")).expect("a result line");
    let words: Vec<&str> = result.split_whitespace().collect();
    let [valid, faces, solids, free, volume, names] = words[..] else { panic!("{result}") };
    let counts = [valid, faces, solids, free, names].map(|w| w.parse().unwrap());
    let found: std::collections::BTreeSet<&str> =
        text.lines().filter_map(|l| l.strip_prefix("NAME \"")?.strip_suffix('"')).collect();
    let written = brep.face_names().iter().map(String::as_str).collect();
    assert_eq!(found, written, "{stem}: the names read back");
    (counts, volume.parse().unwrap())
}

/// OpenCASCADE reads the plate as one valid solid of 42 faces with no free edge, its
/// volume the rectangle's swept by a ball, each face's name kept: the SDF's four, its two
/// sides and its edges s0 and s1.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn opencascade_reads_the_plate() {
    let (graph, root) = plate();
    let (counts, volume) = read(&graph, root, "plate");
    assert_eq!(counts, [1, 42, 1, 0, 4], "valid, faces, solids, free wires, names");
    let exact = 2.0 * 0.5 * 13.5 + PI * 0.25 / 2.0 * 15.0 + 4.0 / 3.0 * PI * 0.125;
    assert!((volume - exact).abs() < VOLUME_TOLERANCE, "volume {volume}, exactly {exact}");
}

/// OpenCASCADE reads a pattern of three blades as three valid solids apart, 126 faces with
/// no free edge, each name kept, four for each copy, three times the volume it reads of the
/// blade alone.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn opencascade_reads_a_pattern() {
    let (mut graph, root) = blade(0.7, Law::linear(0.4, 1.2));
    let pattern = graph.add(Node::CircularPattern(CircularPattern::new(root, 3))).unwrap();
    let (_, alone) = read(&graph, root, "blade");
    let (counts, volume) = read(&graph, pattern, "pattern");
    assert_eq!(counts, [1, 126, 3, 0, 12], "valid, faces, solids, free wires, names");
    assert!((volume - 3.0 * alone).abs() < 1e-3, "volume {volume}, three blades {alone}");
}

/// OpenCASCADE reads a torus of radii 6 and 2, a cone of radius 4 to its apex at 6, and a
/// sphere of radius 5, its poles degenerate edges (ADR-0012, amended 2026-11-09), each as one
/// valid solid of its faces with no free edge, each name kept, of its volume, 2π² · 6 · 4,
/// 32π and 4π·5³/3: their faces are exact.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn opencascade_reads_the_primitives() {
    let mut graph = Graph::new(Unit::Millimetre);
    let t = torus(&mut graph, 6.0, 2.0).unwrap();
    let c = cone(&mut graph, 4.0, 0.0, 6.0).unwrap();
    let s = sphere(&mut graph, 5.0).unwrap();
    for (root, stem, faces, exact) in [
        (t, "torus", 4, 2.0 * PI * PI * 24.0),
        (c, "apex", 2, 32.0 * PI),
        (s, "sphere", 2, 4.0 * PI * 125.0 / 3.0),
    ] {
        let (counts, volume) = read(&graph, root, stem);
        assert_eq!(counts, [1, faces, 1, 0, faces], "{stem}: valid, faces, solids, free, names");
        assert!((volume - exact).abs() < VOLUME_TOLERANCE, "{stem}: {volume}, exactly {exact}");
    }
}

/// OpenCASCADE reads a row of two rows of two cylinders of radius 1, 4 apart, as four valid
/// solids apart, twelve faces with no free edge, each name kept, of volume 4 · 2π.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn opencascade_reads_a_grid() {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0))).unwrap();
    let row = graph.add(Node::LinearPattern(LinearPattern::new(c, [4.0, 0.0, 0.0], 2.0))).unwrap();
    let grid =
        graph.add(Node::LinearPattern(LinearPattern::new(row, [0.0, 4.0, 0.0], 2.0))).unwrap();
    let (counts, volume) = read(&graph, grid, "grid");
    assert_eq!(counts, [1, 12, 4, 0, 12], "valid, faces, solids, free wires, names");
    let exact = 4.0 * 2.0 * PI;
    assert!((volume - exact).abs() < VOLUME_TOLERANCE, "volume {volume}, exactly {exact}");
}

/// OpenCASCADE reads a cylinder, radius 1.6 from z = −1 to 4, as one valid solid of three
/// named faces with no free edge, of volume πr²h: its faces are exact, two planes and a
/// cylinder, so only the volume's print, six figures, separates them (40.2124, measured
/// 2026-10-28). The volume's sign does not show a solid turned inside out: OpenCASCADE reads
/// it positive (docs/tools/opencascade.md).
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn opencascade_reads_a_cylinder() {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Cylinder(Cylinder::new(1.6, -1.0, 4.0))).unwrap();
    let (counts, volume) = read(&graph, root, "cylinder");
    assert_eq!(counts, [1, 3, 1, 0, 3], "valid, faces, solids, free wires, names");
    let exact = PI * 1.6 * 1.6 * 5.0;
    assert!((volume - exact).abs() < 1e-4, "volume {volume}, exactly {exact}");
}

/// OpenCASCADE reads an L, the square [0, 2]² less [1, 2]², extruded from z = 1 to 4 as one
/// valid solid of eight named faces with no free edge, all planes, of volume 9.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn opencascade_reads_an_extrusion() {
    let ell = vec![[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0], [1.0, 2.0], [0.0, 2.0]];
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Extrusion(Extrusion::new(ell, 1.0, 4.0))).unwrap();
    let (counts, volume) = read(&graph, root, "extrusion");
    assert_eq!(counts, [1, 8, 1, 0, 8], "valid, faces, solids, free wires, names");
    assert!((volume - 9.0).abs() < 1e-4, "volume {volume}, exactly 9");
}

/// OpenCASCADE reads M1's hub (tests/acceptance.rs), its profile along the axis, as one
/// valid solid of five named faces with no free edge, of volume π(40² · 3 + 10² · 6):
/// the discs from the axis are planes, so no face meets the axis at a point, which
/// OpenCASCADE reads short in area (docs/tools/opencascade.md), and only the volume's print,
/// six figures, separates them (16964.6, measured 2026-10-28).
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn opencascade_reads_a_revolution() {
    let hub = vec![[0.0, -3.0], [40.0, -3.0], [40.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Revolution(Revolution::new(hub))).unwrap();
    let (counts, volume) = read(&graph, root, "revolution");
    assert_eq!(counts, [1, 5, 1, 0, 5], "valid, faces, solids, free wires, names");
    let exact = PI * (1600.0 * 3.0 + 100.0 * 6.0);
    assert!((volume - exact).abs() < 0.1, "volume {volume}, exactly {exact}");
}

/// OpenCASCADE reads a cone, (0, 0), (10, 0), (0, 10) in (ρ, z) turned, its apex on the
/// axis, which arris writes as a vertex where the seam ends, as one valid solid with no free
/// edge, its two faces named, its volume exact, 1000π/3, where truck's apex read short
/// (ADR-0030; 1047.2, six figures, measured 2026-11-04).
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn opencascade_reads_a_cone() {
    let cone = vec![[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]];
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Revolution(Revolution::new(cone))).unwrap();
    let (counts, volume) = read(&graph, root, "cone");
    assert_eq!(counts, [1, 2, 1, 0, 2], "valid, faces, solids, free wires, names");
    let exact = 1000.0 * PI / 3.0;
    assert!((volume - exact).abs() < 0.1, "volume {volume}, exactly {exact}");
}

/// OpenCASCADE reads a circle of radius 1 extruded from z = 0 to 1, a torus, the same
/// circle about (ρ, z) = (3, 0) turned, and a cubic closed curve extruded from z = 0 to 2,
/// each as one valid solid with no free edge, its faces named, its volume exact: π,
/// 2π² · 3, and the curve's area by Green's theorem, 2.6, times 2 (measured 2026-10-28,
/// 3.14159, 59.2176 and 5.2, six figures).
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn opencascade_reads_curve_profiles() {
    let mut graph = Graph::new(Unit::Millimetre);
    let disc = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0))).unwrap();
    let ring = graph.add(Node::Curve(Curve::circle([3.0, 0.0], 1.0))).unwrap();
    let square = vec![[1.0, 0.0], [1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0], [1.0, 0.0]];
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0, 3.0, 3.0];
    let rounded = graph.add(Node::Curve(Curve::new(3, knots, square, vec![1.0; 6]))).unwrap();
    let cylinder = Node::Extrusion(Extrusion::of(Profile::Curve(disc), 0.0, 1.0));
    let torus = Node::Revolution(Revolution::of(Profile::Curve(ring)));
    let prism = Node::Extrusion(Extrusion::of(Profile::Curve(rounded), 0.0, 2.0));
    for (stem, node, faces, exact, tolerance) in [
        ("curve_extrusion", cylinder, 6, PI, 1e-4),
        ("curve_torus", torus, 4, 2.0 * PI * PI * 3.0, 1e-3),
        ("cubic_extrusion", prism, 5, 5.2, 1e-4),
    ] {
        let root = graph.add(node).unwrap();
        let (counts, volume) = read(&graph, root, stem);
        assert_eq!(counts, [1, faces, 1, 0, faces], "{stem}: valid, faces, solids, free, names");
        assert!((volume - exact).abs() < tolerance, "{stem}: volume {volume}, exactly {exact}");
    }
}

/// OpenCASCADE reads M1's outer scroll (tests/acceptance.rs), a 24-gon of radius 1 at ρ 46
/// to 54 scaled 7 to 12, at z = 4, turned 0 to 1.9π, as one valid solid of 26 named faces
/// with no free edge, of the volume Pappus's theorem gives, A₀ · 1.9π · 4680 with
/// A₀ = 12 sin(π/12) (tests/write.rs), within 10⁻⁴ of it: its sides lie within 10⁻⁴ mm of
/// the zero set, on an area of about 2 × 10⁴ mm², and only the volume's print, six figures,
/// separates them (86761.4, measured 2026-10-29), no face reported turned over.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn opencascade_reads_a_scroll() {
    let gon: Vec<[f64; 2]> =
        (0..24_u32).map(|k| f64::from(k) * PI / 12.0).map(|a| [a.cos(), a.sin()]).collect();
    let mut graph = Graph::new(Unit::Millimetre);
    let laws = [Law::linear(46.0, 54.0), Law::linear(7.0, 12.0)]
        .map(|law| graph.add(Node::Law(law)).unwrap());
    let angles = [Value::Number(0.0), Value::Number(1.9 * PI)];
    let scroll = Scroll::new(Profile::Polygon(gon), laws, 4.0, angles, 1.5);
    let root = graph.add(Node::Scroll(scroll)).unwrap();
    let (counts, volume) = read(&graph, root, "scroll");
    assert_eq!(counts, [1, 26, 1, 0, 26], "valid, faces, solids, free wires, names");
    let exact = 12.0 * (PI / 12.0).sin() * 1.9 * PI * 4680.0;
    assert!((volume / exact - 1.0).abs() < 1e-4, "volume {volume}, exactly {exact}");
}

/// OpenCASCADE reads a cylinder of radius 1 less one of radius 0.5 through it as one valid
/// solid of four faces with no free edge, each name kept, of volume π · 0.75 · 2.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn opencascade_reads_a_difference() {
    let mut graph = Graph::new(Unit::Millimetre);
    let outer = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0))).unwrap();
    let inner = graph.add(Node::Cylinder(Cylinder::new(0.5, -1.0, 3.0))).unwrap();
    let root = graph.add(Node::Difference(Difference::new(outer, inner))).unwrap();
    let (counts, volume) = read(&graph, root, "tube");
    assert_eq!(counts, [1, 4, 1, 0, 4], "valid, faces, solids, free wires, names");
    let exact = PI * 0.75 * 2.0;
    assert!((volume - exact).abs() < VOLUME_TOLERANCE, "volume {volume}, exactly {exact}");
}

/// OpenCASCADE reads a cube of side 10 about the origin and a cylinder of radius 3 through it
/// along z, intersected, as one valid solid of three faces with no free edge, each name
/// kept, of volume π · 9 · 10.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn opencascade_reads_an_intersection() {
    let mut graph = Graph::new(Unit::Millimetre);
    let square = vec![[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]];
    let cube = graph.add(Node::Extrusion(Extrusion::new(square, -5.0, 5.0))).unwrap();
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, -10.0, 10.0))).unwrap();
    let root = graph.add(Node::Intersection(Intersection::new(cube, cylinder))).unwrap();
    let (counts, volume) = read(&graph, root, "common");
    assert_eq!(counts, [1, 3, 1, 0, 3], "valid, faces, solids, free wires, names");
    let exact = PI * 9.0 * 10.0;
    assert!((volume - exact).abs() < VOLUME_TOLERANCE, "volume {volume}, exactly {exact}");
}

/// OpenCASCADE reads an L of area 3 from z = 0 to 1, mirrored in the plane normal to
/// (1, 1, 0), turned 0.7 rad about (1, 2, 3) and moved by (3, −2, 5), as one valid solid of
/// eight faces with no free edge, each name kept, of volume 3.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn opencascade_reads_a_transform() {
    let ell = vec![[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0], [1.0, 2.0], [0.0, 2.0]];
    let mut graph = Graph::new(Unit::Millimetre);
    let e = graph.add(Node::Extrusion(Extrusion::new(ell, 0.0, 1.0))).unwrap();
    let t = Transform::new(e)
        .mirrored([1.0, 1.0, 0.0])
        .turned([1.0, 2.0, 3.0], 0.7)
        .moved([3.0, -2.0, 5.0]);
    let root = graph.add(Node::Transform(t)).unwrap();
    let (counts, volume) = read(&graph, root, "placed");
    assert_eq!(counts, [1, 8, 1, 0, 8], "valid, faces, solids, free wires, names");
    assert!((volume - 3.0).abs() < VOLUME_TOLERANCE, "volume {volume}, exactly 3");
}

/// OpenCASCADE reads a cylinder of radius 2 from z = 0 to 1 and four bars through its side,
/// fused, as one valid solid of the faces written with no free edge, each name kept, of the
/// volume worked out in tests/write.rs: 4π and 0.6 ∫ (3 − √(4 − y²)) dy over |y| < 0.25 a
/// bar.
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn opencascade_reads_a_fusion() {
    let mut graph = Graph::new(Unit::Millimetre);
    let hub = graph.add(Node::Cylinder(Cylinder::new(2.0, 0.0, 1.0))).unwrap();
    let bar = vec![[1.0, -0.25], [3.0, -0.25], [3.0, 0.25], [1.0, 0.25]];
    let bar = graph.add(Node::Extrusion(Extrusion::new(bar, 0.2, 0.8))).unwrap();
    let bars = graph.add(Node::CircularPattern(CircularPattern::new(bar, 4))).unwrap();
    let union = graph.add(Node::Union(Union::new(vec![hub, bars]))).unwrap();
    let fused = brep(&graph, union).unwrap().fused().unwrap();
    let faces = u32::try_from(fused.face_names().len()).unwrap();
    let names = fused.face_names().iter().collect::<std::collections::BTreeSet<_>>().len();
    let (counts, volume) = read_brep(&fused, "fusion");
    let names = u32::try_from(names).unwrap();
    assert_eq!(counts, [1, faces, 1, 0, names], "valid, faces, solids, free wires, names");
    let outside = 1.5 - 2.0 * ((4.0_f64 - 1.0 / 16.0).sqrt() / 8.0 + 2.0 * (0.125_f64).asin());
    let exact = 4.0 * PI + 4.0 * 0.6 * outside;
    assert!((volume - exact).abs() < VOLUME_TOLERANCE, "volume {volume}, exactly {exact}");
}
