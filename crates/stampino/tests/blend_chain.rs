//! Nested blends and chamfers with non-exact-distance operands count against
//! `Shell::MOST_NESTED` (16, ADR-0035, ADR-0054, ADR-0024): sixteen nested blends succeed and
//! a seventeenth is refused by `GraphError::NestedShells`, and a chamfer's alike. A chain of
//! either over cubes whose faces lie on the lattice has a normal at every crossing (M9's
//! input boundary, ADR-0043: `NoNormal` refused it).

use std::error::Error;

use brodo::tree::Axis;
use stampino::{Settings, Unit, evaluate};
use stampino_param::primitives::cuboid;
use stampino_param::{
    Blend, BlendOperation, Chamfer, Cylinder, Graph, GraphError, Node, NodeId, Shell, Transform,
};

type BoxError = Box<dyn Error + Send + Sync>;

#[test]
fn sixteen_nested_blends_succeed_and_a_seventeenth_is_refused() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let small = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    // First blend has two exact-distance operands (count 0); the next 16 add 1 each.
    let mut last = graph.add(Node::Blend(Blend::new(BlendOperation::Union, small, small, 0.5)))?;
    for _ in 0..Shell::MOST_NESTED {
        last = graph.add(Node::Blend(Blend::new(BlendOperation::Union, last, small, 0.5)))?;
    }
    let err = graph
        .add(Node::Blend(Blend::new(BlendOperation::Union, last, small, 0.5)))
        .expect_err("17th nested QEF blend must be refused");
    assert!(
        matches!(
            err,
            GraphError::NestedShells { count, most, .. }
                if count == Shell::MOST_NESTED + 1 && most == Shell::MOST_NESTED
        ),
        "unexpected error: {err:?}"
    );
    let grid = evaluate(&graph, last, &Settings::new(0.25, 3)?)?.grid;
    let inside = grid.value_at([0, 0, 1])?.to_bits();
    assert_eq!(inside, (-0.75_f32).to_bits(), "inside the cylinder");
    Ok(())
}

/// A chain of four blends, then four chamfers, each joining a cube of 2 moved 1.5 along x
/// to the one before, at h = 1: each cube's faces on the lattice, its edges' crossings lying
/// in a face's plane, where central differences of a fillet's redistanced field find no
/// normal and its own gradient does (`xtask boundary b2 4`, `c2 4`).
#[test]
fn a_chain_of_cubes_on_the_lattice_has_every_normal() -> Result<(), BoxError> {
    let settings = Settings::new(1.0, 3)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    for chamfered in [false, true] {
        let mut graph = Graph::new(Unit::Millimetre);
        let cube = cuboid(&mut graph, [2.0, 2.0, 2.0])?;
        let mut last: NodeId = cube;
        for i in 1..=4 {
            let moved = Transform::new(cube).moved([f64::from(i) * 1.5, 0.0, 0.0]);
            let next = graph.add(Node::Transform(moved))?;
            let union = BlendOperation::Union;
            last = graph.add(if chamfered {
                Node::Chamfer(Chamfer::new(union, last, next, 0.5))
            } else {
                Node::Blend(Blend::new(union, last, next, 0.5))
            })?;
        }
        let hermite = evaluate(&graph, last, &settings)?.hermite.ok_or("no Hermite data")?;
        let t = hermite.topology();
        let mut crossings = 0;
        for n in t.leaf_numbers() {
            for axis in Axis::ALL {
                for i in 0..t.leaf_voxels(n)?.count() {
                    crossings += usize::from(hermite.crossings().get(n, axis, i).is_some());
                }
            }
        }
        // 94 and 108 when planned (2026-12-02).
        assert!(crossings >= 90, "chamfered {chamfered}: only {crossings} crossings");
    }
    Ok(())
}

#[test]
fn sixteen_nested_chamfers_are_held_and_a_seventeenth_is_refused() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let small = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    let chamfer = |a, b| Node::Chamfer(Chamfer::new(BlendOperation::Union, a, b, 0.5));
    // The first's operands are exact distances (count 0); the next 16 add 1 each.
    let mut last = graph.add(chamfer(small, small))?;
    for _ in 0..Shell::MOST_NESTED {
        last = graph.add(chamfer(last, small))?;
    }
    let err = graph.add(chamfer(last, small)).expect_err("a 17th nested chamfer is refused");
    assert!(
        matches!(
            err,
            GraphError::NestedShells { count, most, .. }
                if count == Shell::MOST_NESTED + 1 && most == Shell::MOST_NESTED
        ),
        "unexpected error: {err:?}"
    );
    Ok(())
}
