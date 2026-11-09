//! A pattern of as many copies as a graph read holds (`ReadLimits::pattern_copies`),
//! evaluated within the gate's time and memory (TESTING.md §4; ADR-0024, M3's review): the
//! copies joined in pairs, then pairs of pairs.

use std::error::Error;

use stampino::{Settings, Unit, evaluate};
use stampino_param::{Cylinder, Graph, LinearPattern, Node, ReadLimits};

type BoxError = Box<dyn Error + Send + Sync>;

/// A row of 10 000 cylinders of radius 1 and height 1, 3 apart, is evaluated at 1 mm with
/// every copy's leaves: 1.5 leaves a copy, 15 008 in all, the test measured (2026-11-09,
/// timed.py) in 2.16 s holding 903 MB. Joined one after another, the copies held 2.62 GB in 82 s, past the
/// gate's 2 GB and its 10 s a test binary, either of which fails this test's run.
#[test]
fn a_row_of_as_many_copies_as_a_graph_holds_is_evaluated() -> Result<(), BoxError> {
    let copies = ReadLimits::DEFAULT.pattern_copies;
    let mut graph = Graph::new();
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    let row = LinearPattern::new(cylinder, [3.0, 0.0, 0.0], f64::from(copies));
    let root = graph.add(Node::LinearPattern(row))?;
    let sdf =
        evaluate(&graph, root, &Settings::new(1.0, Settings::DEFAULT_BAND, Unit::Millimetre)?)?;
    let leaves = sdf.grid.topology().leaf_numbers().count();
    assert_eq!(leaves, 15_008, "the copies' leaves");
    // The last copy's axis, x = 3 · 9999, is inside: no copy was lost.
    let last = (3.0 * f64::from(copies - 1)).floor();
    #[expect(clippy::cast_possible_truncation, reason = "a voxel index within the row")]
    let v = [last as i32, 0, 0];
    assert!(sdf.grid.value_at(v)? < 0.0, "the last copy is not there");
    Ok(())
}
