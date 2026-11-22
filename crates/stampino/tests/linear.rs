//! A linear pattern (ARCHITECTURE.md §4.1, ADR-0017) against the union of its copies'
//! distances, each worked out by its closed form at the copy's own place (TESTING.md T8):
//! a row, a grid as a row of rows, and a circular pattern of a row.

use std::error::Error;

use stampino::{EvalError, Settings, Source, Unit, evaluate, evaluate_with_sources};
use stampino_param::{CircularPattern, Cylinder, Graph, LinearPattern, Node, NodeId};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;

/// The distance to the cylinder of radius `r` about the line x = `a`, y = `b`, from z = 0
/// to 4.
fn cylinder([x, y, z]: [f64; 3], r: f64, [a, b]: [f64; 2]) -> f64 {
    let (radial, axial) = ((x - a).hypot(y - b) - r, (z - 2.0).abs() - 2.0);
    radial.max(0.0).hypot(axial.max(0.0)) + radial.max(axial).min(0.0)
}

/// The nearest of the cylinders of radius `r` about `centres`.
fn nearest(p: [f64; 3], r: f64, centres: &[[f64; 2]]) -> f64 {
    centres.iter().map(|c| cylinder(p, r, *c)).fold(f64::INFINITY, f64::min)
}

fn settings() -> Result<Settings, BoxError> {
    Ok(Settings::new(H, Settings::DEFAULT_BAND)?)
}

fn centre(v: [i32; 3]) -> [f64; 3] {
    v.map(|i| (f64::from(i) + 0.5) * H)
}

#[expect(clippy::cast_possible_truncation, reason = "the SDF stores f32")]
fn clamped(d: f64) -> f32 {
    d.clamp(-BAND, BAND) as f32
}

/// The grid of `root` against `want` at every voxel from `lo` to `hi`, within 2 × 10⁻⁶
/// (tests/difference.rs's); the voxels inside.
fn compare(
    graph: &Graph,
    root: NodeId,
    want: impl Fn([f64; 3]) -> f64,
    [lo, hi]: [[i32; 3]; 2],
) -> Result<usize, BoxError> {
    let grid = evaluate(graph, root, &settings()?)?.grid;
    let mut inside = 0;
    for z in lo[2]..hi[2] {
        for y in lo[1]..hi[1] {
            for x in lo[0]..hi[0] {
                let v = [x, y, z];
                let (got, want) = (grid.value_at(v)?, clamped(want(centre(v))));
                assert!((got - want).abs() <= 2e-6, "{v:?}: {got} instead of {want}");
                inside += usize::from(want < 0.0);
            }
        }
    }
    Ok(inside)
}

/// Three cylinders of radius 2, 10 apart along x: about (0, 0), (10, 0) and (20, 0).
#[test]
fn a_row_is_its_copies_moved() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(2.0, 0.0, 4.0)))?;
    let root = graph.add(Node::LinearPattern(LinearPattern::new(c, [10.0, 0.0, 0.0], 3.0)))?;
    let centres = [[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]];
    let want = |p| nearest(p, 2.0, &centres);
    let inside = compare(&graph, root, want, [[-10, -10, -6], [50, 10, 14]])?;
    assert!(inside > 3 * 300, "{inside} voxels inside");
    Ok(())
}

/// A row of two rows of three is a grid of six: (0, 0) to (20, 8), 10 apart along x and 8
/// along y.
#[test]
fn a_row_of_rows_is_a_grid() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(2.0, 0.0, 4.0)))?;
    let row = graph.add(Node::LinearPattern(LinearPattern::new(c, [10.0, 0.0, 0.0], 3.0)))?;
    let root = graph.add(Node::LinearPattern(LinearPattern::new(row, [0.0, 8.0, 0.0], 2.0)))?;
    let centres = [[0.0, 0.0], [10.0, 0.0], [20.0, 0.0], [0.0, 8.0], [10.0, 8.0], [20.0, 8.0]];
    let want = |p| nearest(p, 2.0, &centres);
    let inside = compare(&graph, root, want, [[-10, -10, -6], [50, 26, 14]])?;
    assert!(inside > 6 * 300, "{inside} voxels inside");
    Ok(())
}

/// Four copies about z of a row of two, 5 apart along x: the row's first copy at the axis
/// four times, its second at (5, 0), (0, 5), (−5, 0) and (0, −5).
#[test]
fn a_circular_pattern_turns_a_row() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 4.0)))?;
    let row = graph.add(Node::LinearPattern(LinearPattern::new(c, [5.0, 0.0, 0.0], 2.0)))?;
    let root = graph.add(Node::CircularPattern(CircularPattern::new(row, 4)))?;
    let centres = [[0.0, 0.0], [5.0, 0.0], [0.0, 5.0], [-5.0, 0.0], [0.0, -5.0]];
    let want = |p| nearest(p, 1.0, &centres);
    let inside = compare(&graph, root, want, [[-16, -16, -6], [16, 16, 14]])?;
    assert!(inside > 5 * 50, "{inside} voxels inside");
    Ok(())
}

/// Each of eight copies 10.3 apart is placed k × 10.3 along x, bit for bit: a sum of k
/// steps rounds to another float from k = 6, 6 × 10.3 being 61.800000000000004 and the sum
/// of six 61.8.
#[test]
fn each_copy_is_moved_k_steps_at_once() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(2.0, 0.0, 4.0)))?;
    let root = graph.add(Node::LinearPattern(LinearPattern::new(c, [10.3, 0.0, 0.0], 8.0)))?;
    let sourced = evaluate_with_sources(&graph, root, &settings()?)?;
    let (mut sum, mut apart) = (0.0_f64, 0);
    for k in 0..8_u32 {
        let x = f64::from(k) * 10.3;
        apart += usize::from(sum.to_bits() != x.to_bits());
        sum += 10.3;
        // The voxel whose centre lies nearest the copy's axis, 2 above its bottom.
        #[expect(clippy::cast_possible_truncation, reason = "a voxel's index, small")]
        let v = [(x / H).floor() as i32, 0, 4];
        assert_eq!(sourced.source_at(v)?, Source::Shape { node: c, angle: 0.0 }, "copy {k}");
        let rows = sourced.placement_at(v)?.ok_or("no placement")?;
        let got = rows.first().and_then(|row| row.get(3)).copied().ok_or("no row")?;
        assert_eq!(got.to_bits(), x.to_bits(), "copy {k}: {got} instead of {x}");
    }
    assert!(apart > 0, "no copy's sum of steps rounds apart from its product");
    Ok(())
}

/// A row of 2^20 + 2 copies, each but the first, which is not moved, a general part of its
/// own, is refused past 2^20 of them, before anything is evaluated: the budget's 2^22
/// regions, a copy's four, are not reached first.
#[test]
fn too_many_copies_in_a_row_are_refused() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(0.1, 0.0, 0.1)))?;
    let count = f64::from((1_u32 << 20) + 2);
    let root = graph.add(Node::LinearPattern(LinearPattern::new(c, [1.0, 0.0, 0.0], count)))?;
    let refused = evaluate(&graph, root, &settings()?).err();
    assert_eq!(refused, Some(EvalError::TooManyPlacements { node: root, most: 1 << 20 }));
    Ok(())
}
