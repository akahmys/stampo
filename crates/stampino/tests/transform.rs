//! A transform (ARCHITECTURE.md §4.1, ADR-0017) against its shape's distance worked out by
//! its closed form at the point moved back by hand (TESTING.md T8): each rotation written
//! here about its own axis, not by Rodrigues' formula the code uses; and against the shape
//! it should be, built without a transform, where one exists.

use std::error::Error;
use std::f64::consts::FRAC_PI_2;

use brodo::topology::Location;
use stampino::{EvalError, Settings, Source, Unit, evaluate, evaluate_with_sources};
use stampino_param::{
    CircularPattern, Cylinder, Extrusion, Graph, Node, NodeId, Tpms, TpmsKind, Transform,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;

/// The distance to the cylinder of radius `r` about z from `z0` to `z1`.
fn cylinder([x, y, z]: [f64; 3], r: f64, z0: f64, z1: f64) -> f64 {
    let (radial, axial) = (x.hypot(y) - r, (z - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0));
    radial.max(0.0).hypot(axial.max(0.0)) + radial.max(axial).min(0.0)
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

/// The grid of `root` against `want` at every voxel of the box from `lo` to `hi`, within
/// 2 × 10⁻⁶ (tests/difference.rs's); the voxels inside, and in tiles.
fn compare(
    graph: &Graph,
    root: NodeId,
    want: impl Fn([f64; 3]) -> f64,
    [lo, hi]: [[i32; 3]; 2],
) -> Result<(usize, usize), BoxError> {
    let grid = evaluate(graph, root, &settings()?)?.grid;
    let (mut inside, mut tiles) = (0, 0);
    for z in lo[2]..hi[2] {
        for y in lo[1]..hi[1] {
            for x in lo[0]..hi[0] {
                let v = [x, y, z];
                let (got, want) = (grid.value_at(v)?, clamped(want(centre(v))));
                assert!((got - want).abs() <= 2e-6, "{v:?}: {got} instead of {want}");
                inside += usize::from(want < 0.0);
                tiles += usize::from(matches!(grid.topology().locate(v), Location::Tile(..)));
            }
        }
    }
    Ok((inside, tiles))
}

/// A cylinder of radius 6 from z = 0 to 12 turned a quarter about x, then moved by
/// (10, −4, 2): a point p is the cylinder's at q = Rx(−π/2)(p − t), q = (x, y cos + z sin,
/// −y sin + z cos) at the quarter, so (x, z, −y) of p − t. Its axis lies along −y from
/// (10, −4, 2) to (10, −16, 2), so the box holds it, and 6 deep, past the 4.5 a region's
/// centre needs for a tile.
#[test]
fn a_turn_about_x_and_a_move_place_the_cylinder() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(6.0, 0.0, 12.0)))?;
    let t = Transform::new(c).turned([1.0, 0.0, 0.0], FRAC_PI_2).moved([10.0, -4.0, 2.0]);
    let root = graph.add(Node::Transform(t))?;
    let want = |[x, y, z]: [f64; 3]| {
        let [a, b, c] = [x - 10.0, y + 4.0, z - 2.0];
        cylinder([a, c, -b], 6.0, 0.0, 12.0)
    };
    let (inside, tiles) = compare(&graph, root, want, [[4, -36, -12], [36, -4, 20]])?;
    assert!(inside > 1000 && tiles > 0, "{inside} voxels inside, {tiles} in tiles");
    Ok(())
}

/// A cylinder of radius 4.5 from z = 0 to 9 scaled by 2 is the cylinder of radius 9 from 0
/// to 18, its distance twice the small one's at half the point: a region's centre at
/// (2, 2, 6) lies 6 deep, past the 4.5 a tile needs.
#[test]
fn a_scale_multiplies_the_distance() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(4.5, 0.0, 9.0)))?;
    let root = graph.add(Node::Transform(Transform::new(c).scaled(2.0)))?;
    let want = |p: [f64; 3]| cylinder(p, 9.0, 0.0, 18.0);
    let (inside, tiles) = compare(&graph, root, want, [[-24, -24, -6], [24, 24, 42]])?;
    assert!(inside > 1000 && tiles > 0, "{inside} voxels inside, {tiles} in tiles");
    Ok(())
}

/// A cylinder of radius 75 from z = 0 to 75 scaled by 1/10 is the cylinder of radius 7.5
/// from 0 to 7.5: its box, the band taken off before the scale and grown by it after, holds
/// the band out to 9, past the regions' edge at 8; the box scaled with its band would end
/// at 7.65, within the regions ending at 8, and leave the band's voxels past it out.
#[test]
fn a_scale_below_one_keeps_the_band() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(75.0, 0.0, 75.0)))?;
    let root = graph.add(Node::Transform(Transform::new(c).scaled(0.1)))?;
    let want = |p: [f64; 3]| cylinder(p, 7.5, 0.0, 7.5);
    let (inside, _) = compare(&graph, root, want, [[-20, -20, -6], [20, 20, 22]])?;
    assert!(inside > 1000, "{inside} voxels inside");
    Ok(())
}

/// An L mirrored in the plane x = 0 is the L whose vertices have x negated, built so: the
/// lattice's centres mirror onto centres, so each voxel is compared with its own.
#[test]
fn a_mirror_is_the_shape_mirrored() -> Result<(), BoxError> {
    let ell = [[0.0, 0.0], [6.0, 0.0], [6.0, 2.0], [2.0, 2.0], [2.0, 6.0], [0.0, 6.0]];
    let mut graph = Graph::new(Unit::Millimetre);
    let e = graph.add(Node::Extrusion(Extrusion::new(ell.to_vec(), 0.0, 3.0)))?;
    let root = graph.add(Node::Transform(Transform::new(e).mirrored([1.0, 0.0, 0.0])))?;
    let mut direct = Graph::new(Unit::Millimetre);
    let mirrored: Vec<[f64; 2]> = ell.iter().rev().map(|[x, y]| [-x, *y]).collect();
    let d = direct.add(Node::Extrusion(Extrusion::new(mirrored, 0.0, 3.0)))?;
    let (got, want) =
        (evaluate(&graph, root, &settings()?)?.grid, evaluate(&direct, d, &settings()?)?.grid);
    let mut inside = 0;
    for z in -6..12 {
        for y in -6..18 {
            for x in -18..6 {
                let v = [x, y, z];
                let (a, b) = (got.value_at(v)?, want.value_at(v)?);
                assert!((a - b).abs() <= 2e-6, "{v:?}: {a} instead of {b}");
                inside += usize::from(b < 0.0);
            }
        }
    }
    assert!(inside > 100, "{inside} voxels inside");
    Ok(())
}

/// Four copies of a cylinder of radius 2 moved 8 along x are four cylinders about (±8, 0)
/// and (0, ±8): the pattern turns the transform, and the transform's general part follows
/// each copy's turn.
#[test]
fn a_pattern_turns_a_transform() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(2.0, 0.0, 4.0)))?;
    let moved = graph.add(Node::Transform(Transform::new(c).moved([8.0, 0.0, 0.0])))?;
    let root = graph.add(Node::CircularPattern(CircularPattern::new(moved, 4)))?;
    let want = |[x, y, z]: [f64; 3]| {
        [[8.0, 0.0], [0.0, 8.0], [-8.0, 0.0], [0.0, -8.0]]
            .map(|[a, b]| cylinder([x - a, y - b, z], 2.0, 0.0, 4.0))
            .into_iter()
            .fold(f64::INFINITY, f64::min)
    };
    let (inside, _) = compare(&graph, root, want, [[-26, -26, -6], [26, 26, 14]])?;
    assert!(inside > 4 * 300, "{inside} voxels inside");
    Ok(())
}

/// A transform doing nothing places its operand where the operand alone is: the same
/// instance, the same bits.
#[test]
fn a_transform_doing_nothing_leaves_the_bits() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
    let root = graph.add(Node::Transform(Transform::new(c)))?;
    let (a, b) =
        (evaluate(&graph, root, &settings()?)?.grid, evaluate(&graph, c, &settings()?)?.grid);
    for z in -6..18 {
        for y in -10..10 {
            for x in -10..10 {
                let v = [x, y, z];
                assert_eq!(a.value_at(v)?.to_bits(), b.value_at(v)?.to_bits(), "{v:?}");
            }
        }
    }
    Ok(())
}

/// A voxel decided by a cylinder moved names the cylinder and where it is placed: the
/// turn's matrix and the move, as `placement_at` gives them.
#[test]
fn a_source_s_placement_is_its_transform_s() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
    let t = Transform::new(c).turned([1.0, 0.0, 0.0], FRAC_PI_2).moved([10.0, -4.0, 2.0]);
    let root = graph.add(Node::Transform(t))?;
    let sourced = evaluate_with_sources(&graph, root, &settings()?)?;
    // (10.25, −6.75, 2.25): 2.75 along the axis, on it: 3 deep in the side.
    let v = [20, -14, 4];
    assert_eq!(sourced.source_at(v)?, Source::Shape { node: c, angle: 0.0 });
    let rows = sourced.placement_at(v)?.ok_or("no placement")?;
    let want = [[1.0, 0.0, 0.0, 10.0], [0.0, 0.0, -1.0, -4.0], [0.0, 1.0, 0.0, 2.0]];
    for (row, want) in rows.iter().zip(want) {
        for (got, want) in row.iter().zip(want) {
            assert!((got - want).abs() < 1e-15, "{rows:?}");
        }
    }
    assert_eq!(sourced.placement_at([100, 100, 100])?, None);
    Ok(())
}

/// A TPMS placed by a transform is refused, naming it.
#[test]
fn a_transformed_sheet_is_refused() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
    let sheet = graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, c, 4.0, 1.0)))?;
    let root = graph.add(Node::Transform(Transform::new(sheet).moved([1.0, 0.0, 0.0])))?;
    let refused = evaluate(&graph, root, &settings()?).err();
    assert_eq!(refused, Some(EvalError::TransformedSheet { node: sheet }));
    Ok(())
}

/// Copies of a transform, each turned by its pattern, each a general part of its own, past
/// 2^20 of them are refused before anything is evaluated, holding little: the budget's 2^22
/// instances are not reached.
#[test]
fn too_many_placements_are_refused() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(0.1, 0.0, 0.1)))?;
    let moved = graph.add(Node::Transform(Transform::new(c).moved([1.0, 0.0, 0.0])))?;
    let root = graph.add(Node::CircularPattern(CircularPattern::new(moved, (1 << 20) + 1)))?;
    let refused = evaluate(&graph, root, &settings()?).err();
    assert_eq!(refused, Some(EvalError::TooManyPlacements { node: moved, most: 1 << 20 }));
    Ok(())
}
