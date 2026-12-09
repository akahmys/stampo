//! The law's checks the binaries of `operand_kinds*.rs` share: a node's value against its
//! composition law over its operands' values evaluated alone, as `operand_kinds.rs` states
//! it.

use std::error::Error;

use brodo::grid::Grid;
use stampino::{Settings, evaluate};
use stampino_param::{Graph, NodeId};

use super::voxels;

type BoxError = Box<dyn Error + Send + Sync>;

/// The voxel's size.
pub const H: f64 = 0.25;
/// The band's width.
pub const BAND: f64 = 3.0 * H;
/// The fewest voxels within the band where the wrong law is told apart.
pub const APART: usize = 100;

/// `root`'s grid.
pub fn grid(graph: &Graph, root: NodeId, settings: &Settings) -> Result<Grid<f32>, BoxError> {
    Ok(evaluate(graph, root, settings)?.grid)
}

/// The value at `v`.
pub fn at(grid: &Grid<f32>, v: [i32; 3]) -> f64 {
    f64::from(grid.value_at(v).expect("every voxel has a value"))
}

/// A value as the grid holds it: clamped to the band and rounded to `f32`.
pub fn held(value: f64) -> f64 {
    #[expect(clippy::cast_possible_truncation, reason = "the grid holds f32")]
    let rounded = value.clamp(-BAND, BAND) as f32;
    f64::from(rounded)
}

/// `node`'s value at every voxel of the box within `tolerance` of `law`'s, and at least
/// [`APART`] voxels within the band where `wrong` lies off `law` past twice it.
pub fn check(
    name: &str,
    node: &Grid<f32>,
    tolerance: f64,
    law: impl Fn([i32; 3]) -> f64,
    wrong: impl Fn([i32; 3]) -> f64,
) {
    let apart_by = 2.0 * tolerance.max(1e-6);
    let mut apart = 0;
    for v in voxels() {
        let want = held(law(v));
        let got = at(node, v);
        assert!((got - want).abs() <= tolerance, "{name} {v:?}: {got} where the law gives {want}");
        if want.abs() < BAND && (held(wrong(v)) - want).abs() > apart_by {
            apart += 1;
        }
    }
    assert!(apart >= APART, "{name}: only {apart} voxels tell the wrong law apart");
}
