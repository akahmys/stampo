//! Extruded polygons against reference distances worked out another way: a box, and an
//! L-shaped profile that is not convex (ARCHITECTURE.md §4.1).

/// What the tests share.
pub mod common;

use std::error::Error;

use brodo::grid::Grid;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{Extrusion, Graph, Node};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;

/// Between a value and the reference, both clamped and rounded to f32: a few f32 ulps at
/// the band's largest value, 1.5.
const VALUE_TOLERANCE: f32 = 1e-6;

/// A rectangle off the axis, x from −4 to 12 and y from −8 to 8, extruded from z = −6 to 12:
/// region centres, at 2 + 4k, lie 6 deep along each axis, enough for tiles (3 + 3.5√3
/// voxels, 4.53).
const SQUARE: [[f64; 2]; 4] = [[-4.0, -8.0], [12.0, -8.0], [12.0, 8.0], [-4.0, 8.0]];
const SQUARE_Z: (f64, f64) = (-6.0, 12.0);

/// An L: the union of [−8, 10] × [−8, 2] and [−8, 2] × [−8, 10], with a corner pointing
/// in at (2, 2), extruded from z = 0 to 12.
const L: [[f64; 2]; 6] =
    [[-8.0, -8.0], [10.0, -8.0], [10.0, 2.0], [2.0, 2.0], [2.0, 10.0], [-8.0, 10.0]];
const L_Z: (f64, f64) = (0.0, 12.0);

/// The L's edges written out by hand, each axis-aligned: (along x, fixed coordinate, from,
/// to).
const L_EDGES: [(bool, f64, f64, f64); 6] = [
    (true, -8.0, -8.0, 10.0),
    (false, 10.0, -8.0, 2.0),
    (true, 2.0, 2.0, 10.0),
    (false, 2.0, 2.0, 10.0),
    (true, 10.0, -8.0, 2.0),
    (false, -8.0, -8.0, 10.0),
];

fn extruded(profile: &[[f64; 2]], (z_min, z_max): (f64, f64)) -> Result<Grid<f32>, BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Extrusion(Extrusion::new(profile.to_vec(), z_min, z_max)))?;
    Ok(evaluate(&graph, root, &Settings::new(H, Settings::DEFAULT_BAND)?)?.grid)
}

/// The centre of voxel `v`: (v + ½)·h.
fn centre(v: [i32; 3]) -> [f64; 3] {
    common::centre(v, H)
}

/// Every voxel of a box at least 8 voxels larger than either band, each side.
fn voxels() -> impl Iterator<Item = [i32; 3]> {
    (-20..36).flat_map(|z| (-28..32).flat_map(move |y| (-28..32).map(move |x| [x, y, z])))
}

/// The signed distance to a box by its excess along each axis.
fn box_distance(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> f64 {
    let mut q = [0.0; 3];
    for (k, q) in q.iter_mut().enumerate() {
        *q = (p[k] - 0.5 * (lo[k] + hi[k])).abs() - 0.5 * (hi[k] - lo[k]);
    }
    let outside = q.map(|c| c.max(0.0));
    let length =
        (outside[0] * outside[0] + outside[1] * outside[1] + outside[2] * outside[2]).sqrt();
    length + q[0].max(q[1]).max(q[2]).min(0.0)
}

/// The signed distance in the plane to the L: to the nearest of its edges written by hand,
/// each by its excess along the edge and its offset across it; inside if in either
/// rectangle.
fn l_distance([x, y]: [f64; 2]) -> f64 {
    let mut nearest = f64::INFINITY;
    for (along_x, fixed, from, to) in L_EDGES {
        let (s, t) = if along_x { (x, y) } else { (y, x) };
        let excess = (from - s).max(s - to).max(0.0);
        nearest = nearest.min(excess.hypot(t - fixed));
    }
    let inside = ((-8.0..=10.0).contains(&x) && (-8.0..=2.0).contains(&y))
        || ((-8.0..=2.0).contains(&x) && (-8.0..=10.0).contains(&y));
    if inside { -nearest } else { nearest }
}

/// Distances in the plane and along z joined into one in space, case by case.
fn joined(d: f64, z: f64, (z_min, z_max): (f64, f64)) -> f64 {
    let dz = (z_min - z).max(z - z_max);
    if d < 0.0 && dz < 0.0 { d.max(dz) } else { d.max(0.0).hypot(dz.max(0.0)) }
}

fn check(grid: &Grid<f32>, reference: impl Fn([f64; 3]) -> f64) -> Result<(), BoxError> {
    let band = f64::from(Settings::DEFAULT_BAND) * H;
    for v in voxels() {
        #[expect(clippy::cast_possible_truncation, reason = "the reference, rounded to f32")]
        let want = reference(centre(v)).clamp(-band, band) as f32;
        let got = grid.value_at(v)?;
        assert!((got - want).abs() <= VALUE_TOLERANCE, "{v:?}: {got} instead of {want}");
    }
    Ok(())
}

#[test]
fn an_extruded_rectangle_is_a_box() -> Result<(), BoxError> {
    let grid = extruded(&SQUARE, SQUARE_Z)?;
    let (lo, hi) = ([-4.0, -8.0, SQUARE_Z.0], [12.0, 8.0, SQUARE_Z.1]);
    check(&grid, |p| box_distance(p, lo, hi))?;
    assert!(grid.topology().tile_count() > 0, "the inside holds tiles");
    Ok(())
}

#[test]
fn an_extruded_l_is_its_reference() -> Result<(), BoxError> {
    let grid = extruded(&L, L_Z)?;
    check(&grid, |[x, y, z]| joined(l_distance([x, y]), z, L_Z))
}
