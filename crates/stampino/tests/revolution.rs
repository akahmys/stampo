//! Revolved profiles against reference distances worked out another way: a rectangle on
//! the axis, which is a cylinder, and one off it, which is a ring (ARCHITECTURE.md §4.1).

/// What the tests share.
pub mod common;

use std::error::Error;

use brodo::grid::Grid;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{Graph, Node, Revolution};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;

/// Between a value and the reference, both clamped and rounded to f32: a few f32 ulps at
/// the band's largest value, 1.5.
const VALUE_TOLERANCE: f32 = 1e-6;

/// The rectangle ρ from 0 to 10, z from −6 to 14: the cylinder `cylinder.rs` checks.
const CYLINDER: (f64, f64, f64) = (10.0, -6.0, 14.0);
/// A ring: ρ from 2 to 14, z from 0 to 12. Its section is 6 deep from its middle, so that
/// regions near ρ = 8 lie deeper than a tile needs (3 + 3.5√3 voxels, 4.53).
const RING_LO: [f64; 2] = [2.0, 0.0];
const RING_HI: [f64; 2] = [14.0, 12.0];

fn revolved(profile: Vec<[f64; 2]>) -> Result<Grid<f32>, BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Revolution(Revolution::new(profile)))?;
    Ok(evaluate(&graph, root, &Settings::new(H, Settings::DEFAULT_BAND)?)?.grid)
}

/// Every voxel of a box at least 8 voxels larger than either band, each side.
fn voxels() -> impl Iterator<Item = [i32; 3]> {
    (-24..40).flat_map(|z| (-40..40).flat_map(move |y| (-40..40).map(move |x| [x, y, z])))
}

fn check(grid: &Grid<f32>, reference: impl Fn([f64; 3]) -> f64) -> Result<(), BoxError> {
    let band = f64::from(Settings::DEFAULT_BAND) * H;
    for v in voxels() {
        #[expect(clippy::cast_possible_truncation, reason = "the reference, rounded to f32")]
        let want = reference(common::centre(v, H)).clamp(-band, band) as f32;
        let got = grid.value_at(v)?;
        assert!((got - want).abs() <= VALUE_TOLERANCE, "{v:?}: {got} instead of {want}");
    }
    Ok(())
}

#[test]
fn a_rectangle_on_the_axis_turns_into_a_cylinder() -> Result<(), BoxError> {
    let (r, z_min, z_max) = CYLINDER;
    let grid = revolved(vec![[0.0, z_min], [r, z_min], [r, z_max], [0.0, z_max]])?;
    check(&grid, |p| common::cylinder_distance(p, r, z_min, z_max))
}

#[test]
fn a_rectangle_off_the_axis_turns_into_a_ring() -> Result<(), BoxError> {
    let ([r0, z0], [r1, z1]) = (RING_LO, RING_HI);
    let grid = revolved(vec![[r0, z0], [r1, z0], [r1, z1], [r0, z1]])?;
    // The distance in the (ρ, z) half-plane to the section, by its excess along each axis.
    check(&grid, |[x, y, z]| {
        let q = [
            (x.hypot(y) - 0.5 * (r0 + r1)).abs() - 0.5 * (r1 - r0),
            (z - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0),
        ];
        q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0)
    })?;
    assert!(grid.topology().tile_count() > 0, "the inside holds tiles");
    Ok(())
}
