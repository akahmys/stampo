//! M4b's acceptance (ROADMAP.md), its second half: a STEP read back names its faces as the
//! named mesh does (ADR-0038). Ignored without OpenCASCADE's DRAWEXE on the PATH, run apart
//! from M2's acceptance so that each stays within its CPU limit (ADR-0040).

use std::collections::BTreeSet;
use std::path::Path;

use stampino::{Settings, Unit, named_mesh};
use stampino_brep::{Names, read};
use stampino_param::primitives::cuboid;
use stampino_param::{CircularPattern, Cylinder, Difference, Graph, Node, NodeId, Transform};

mod common;
use common::brep;

/// The shapes, each with whether its mesh names every face its STEP does.
fn shapes() -> Vec<(&'static str, Graph, NodeId, bool)> {
    let mut shapes = Vec::new();
    let mut g = Graph::new(Unit::Millimetre);
    let c = g.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0))).unwrap();
    shapes.push(("cylinder", g, c, true));
    let mut g = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut g, [8.0, 6.0, 4.0]).unwrap();
    shapes.push(("box", g, b, true));
    let mut g = Graph::new(Unit::Millimetre);
    let outer = g.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0))).unwrap();
    let inner = g.add(Node::Cylinder(Cylinder::new(3.0, -1.0, 11.0))).unwrap();
    let tube = g.add(Node::Difference(Difference::new(outer, inner))).unwrap();
    shapes.push(("tube", g, tube, true));
    let mut g = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut g, [4.0, 3.0, 2.0]).unwrap();
    let moved = g.add(Node::Transform(Transform::new(b).moved([10.0, 0.0, 0.0]))).unwrap();
    let pattern = g.add(Node::CircularPattern(CircularPattern::new(moved, 3))).unwrap();
    shapes.push(("pattern", g, pattern, true));
    for part in ["m1_volute", "m3_bracket"] {
        let golden = format!("{}/../stampino/tests/golden/{part}.json", env!("CARGO_MANIFEST_DIR"));
        let (g, root) = stampino_param::read(&std::fs::read(golden).unwrap()).unwrap();
        shapes.push((part, g, root, false));
    }
    shapes
}

/// Each shape's named mesh at a voxel of 0.5 and its STEP read back through DRAWEXE, run,
/// name their faces alike. A cylinder, a box, a tube and three turned copies of a moved
/// box, the faces each of which span voxels, give the same names; M1's volute and M3's
/// bracket, whose narrowest faces no quad's edge crosses at 0.5, give the mesh's names
/// among the STEP's, 48 of 50 and 30 of 37 measured (2026-11-21). OpenCASCADE's reading is
/// apart from the code naming the mesh (TESTING.md T8).
#[test]
#[ignore = "needs OpenCASCADE's DRAWEXE on the PATH"]
fn m4b_s_step_names_its_faces_as_the_named_mesh_does() {
    let settings = Settings::new(0.5, Settings::DEFAULT_BAND).unwrap();
    for (shape, graph, root, alike) in shapes() {
        let (_, named) = named_mesh(&graph, root, &settings).unwrap();
        let meshed: BTreeSet<&str> = named.names().iter().map(String::as_str).collect();
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("m4b-{shape}.stp"));
        std::fs::write(&path, brep(&graph, root).unwrap().step().unwrap()).unwrap();
        let Names::Named(read_back) = read(&path, Unit::Millimetre, 0.01).unwrap().names().clone()
        else {
            panic!("{shape}: the STEP's faces read back unnamed");
        };
        let stepped: BTreeSet<&str> = read_back.iter().map(String::as_str).collect();
        let missing: Vec<_> = meshed.difference(&stepped).collect();
        assert!(missing.is_empty(), "{shape}: the mesh's {missing:?} not in the STEP");
        if alike {
            assert_eq!(meshed, stepped, "{shape}: the mesh's names and the STEP's");
        }
        assert!(meshed.len() > 2, "{shape}: {} names", meshed.len());
    }
}
