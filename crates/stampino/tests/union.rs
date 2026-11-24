//! The union of two cylinders against the smaller of their reference distances, and a union
//! that uses one node twice (ARCHITECTURE.md §5.1).

/// What the tests share.
pub mod common;

use std::collections::BTreeSet;
use std::error::Error;

use brodo::grid::Grid;
use brodo::topology::Location;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{Cylinder, Graph, Node, NodeId, Union};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;

/// The first operand: radius 10, z from −14 to 14.
const A: (f64, f64, f64) = (10.0, -14.0, 14.0);
/// The second: radius 8, z from 0 to 34. Chosen with the first so that, region by region,
/// every pairing of leaf, tile and background between the two occurs: a tile of one in a
/// tile of the other near z = 6, the other's bottom band in the first's tile near z = 2,
/// the other's tiles above the first near z = 22.
const B: (f64, f64, f64) = (8.0, 0.0, 34.0);

/// Between a value and the reference, both clamped and rounded to f32: a few f32 ulps at
/// the band's largest value, 1.5.
const VALUE_TOLERANCE: f32 = 1e-6;

fn settings() -> Result<Settings, BoxError> {
    common::settings(H)
}

fn add_cylinder(graph: &mut Graph, (r, z_min, z_max): (f64, f64, f64)) -> Result<NodeId, BoxError> {
    Ok(graph.add(Node::Cylinder(Cylinder::new(r, z_min, z_max)))?)
}

/// Every voxel of a box at least 8 voxels larger than both bands, each side.
fn voxels() -> impl Iterator<Item = [i32; 3]> {
    (-40..80).flat_map(|z| (-32..32).flat_map(move |y| (-32..32).map(move |x| [x, y, z])))
}

/// What holds a voxel, as a number to collect: 0 a leaf, 1 a tile, 2 the background.
fn kind(grid: &Grid<f32>, v: [i32; 3]) -> u8 {
    match grid.topology().locate(v) {
        Location::Leaf(_) => 0,
        Location::Tile(..) => 1,
        Location::Background => 2,
    }
}

#[test]
fn every_voxel_is_the_smaller_reference_distance() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let a = add_cylinder(&mut graph, A)?;
    let b = add_cylinder(&mut graph, B)?;
    let union = graph.add(Node::Union(Union::new(vec![a, b])))?;
    let settings = settings()?;
    let (grid_a, grid_b) =
        (evaluate(&graph, a, &settings)?.grid, evaluate(&graph, b, &settings)?.grid);
    let pairings: BTreeSet<(u8, u8)> = voxels()
        .filter(|v| v.iter().all(|c| c.rem_euclid(8) == 0))
        .map(|v| (kind(&grid_a, v), kind(&grid_b, v)))
        .collect();
    assert_eq!(pairings.len(), 9, "every pairing of the operands occurs: {pairings:?}");

    let grid = evaluate(&graph, union, &settings)?.grid;
    let band = f64::from(Settings::DEFAULT_BAND) * H;
    for v in voxels() {
        let p = common::centre(v, H);
        let d = common::cylinder_distance(p, A.0, A.1, A.2)
            .min(common::cylinder_distance(p, B.0, B.1, B.2));
        #[expect(clippy::cast_possible_truncation, reason = "the reference, rounded to f32")]
        let want = d.clamp(-band, band) as f32;
        let got = grid.value_at(v)?;
        assert!((got - want).abs() <= VALUE_TOLERANCE, "{v:?}: {got} instead of {want}");
    }
    Ok(())
}

/// A union makes a leaf wherever either operand has one, splitting the first's tile where
/// the second has a leaf (ARCHITECTURE.md §5.1), each way round: its values are the same
/// unsplit, so only its topology shows it. A cylinder of radius 2 within one of radius 20
/// puts some of its leaves in the large one's tiles, a count the test asserts.
#[test]
fn a_union_s_leaves_are_both_operands_leaves() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let large = add_cylinder(&mut graph, (20.0, -20.0, 20.0))?;
    let small = add_cylinder(&mut graph, (2.0, -1.0, 1.0))?;
    let settings = settings()?;
    let grids =
        [evaluate(&graph, large, &settings)?.grid, evaluate(&graph, small, &settings)?.grid];
    let leaves = |grid: &Grid<f32>| -> Result<Vec<[i32; 3]>, BoxError> {
        let t = grid.topology();
        Ok(t.leaf_numbers().map(|n| t.leaf_origin(n)).collect::<Result<_, _>>()?)
    };
    let small_in_tiles = leaves(&grids[1])?
        .into_iter()
        .filter(|o| matches!(grids[0].topology().locate(*o), Location::Tile(..)))
        .count();
    assert!(small_in_tiles > 0, "no leaf of the small cylinder lies in a tile of the large");
    for operands in [vec![large, small], vec![small, large]] {
        let union = graph.add(Node::Union(Union::new(operands.clone())))?;
        let joined = evaluate(&graph, union, &settings)?.grid;
        for grid in &grids {
            for o in leaves(grid)? {
                let kind = kind(&joined, o);
                assert_eq!(kind, 0, "the union {operands:?} holds no leaf at {o:?}");
            }
        }
    }
    Ok(())
}

#[test]
fn a_node_used_twice_is_the_node_itself() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let a = add_cylinder(&mut graph, A)?;
    let twice = graph.add(Node::Union(Union::new(vec![a, a])))?;
    let settings = settings()?;
    let (alone, union) =
        (evaluate(&graph, a, &settings)?.grid, evaluate(&graph, twice, &settings)?.grid);
    for v in voxels() {
        assert_eq!(union.value_at(v)?.to_bits(), alone.value_at(v)?.to_bits(), "{v:?}");
    }
    Ok(())
}
