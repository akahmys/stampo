//! An intersection (ARCHITECTURE.md §5.1) against the larger of its operands' distances,
//! each worked out by its closed form (TESTING.md T8), at every voxel of a box holding both,
//! background and tiles included: a box from x, y = −20 to 20 and z = 0 to 12, and a
//! cylinder of radius 9 through it, z = −1 to 13, those of tests/difference.rs.
//!
//! Worked out first, with regions' centres at 4k + 2 mm: at (2, 2, 6) the box is 6 deep and
//! the cylinder 9 − 2.83 = 6.17, both past the 1.5 + 3.03 a centre needs for a tile, so a
//! tile of the box meets one of the cylinder and stays; at (14, 14, 6) the box is 6 deep
//! and the cylinder 10.8 away, past the band and a region's reach, so the box's tile meets
//! the background and is left to it; the box's sides at x, y = ±20 are leaves 11 from the
//! cylinder, and are left to the background too. Every value is clamped to the band, so
//! where either operand is the background the larger value is the background's.

use std::error::Error;

use brodo::topology::Location;
use stampino::{Settings, Source, Unit, evaluate, evaluate_with_sources};
use stampino_param::{Cylinder, Extrusion, Graph, Intersection, Node, NodeId};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;
/// Half a region's diagonal, 4 mm a side: a centre this far past the band holds no leaf.
const REACH: f64 = 3.47;

fn box_distance([x, y, z]: [f64; 3]) -> f64 {
    let q = [x.abs() - 20.0, y.abs() - 20.0, (z - 6.0).abs() - 6.0];
    let outside = q.iter().map(|e| e.max(0.0).powi(2)).sum::<f64>().sqrt();
    outside + q[0].max(q[1]).max(q[2]).min(0.0)
}

fn cylinder_distance([x, y, z]: [f64; 3]) -> f64 {
    let (radial, axial) = (x.hypot(y) - 9.0, (z - 6.0).abs() - 7.0);
    radial.max(0.0).hypot(axial.max(0.0)) + radial.max(axial).min(0.0)
}

/// The box and the cylinder, intersected in the order given, `true` the box first.
fn graph(box_first: bool) -> Result<(Graph, NodeId, NodeId, NodeId), BoxError> {
    let mut graph = Graph::new();
    let square = vec![[-20.0, -20.0], [20.0, -20.0], [20.0, 20.0], [-20.0, 20.0]];
    let cube = graph.add(Node::Extrusion(Extrusion::new(square, 0.0, 12.0)))?;
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(9.0, -1.0, 13.0)))?;
    let (a, b) = if box_first { (cube, cylinder) } else { (cylinder, cube) };
    let root = graph.add(Node::Intersection(Intersection::new(a, b)))?;
    Ok((graph, root, cube, cylinder))
}

fn settings() -> Result<Settings, BoxError> {
    Ok(Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?)
}

fn centre(v: [i32; 3]) -> [f64; 3] {
    v.map(|i| (f64::from(i) + 0.5) * H)
}

#[expect(clippy::cast_possible_truncation, reason = "the SDF stores f32")]
fn clamped(d: f64) -> f32 {
    d.clamp(-BAND, BAND) as f32
}

#[test]
fn an_intersection_is_the_larger_of_its_operands() -> Result<(), BoxError> {
    let (graph, root, _, _) = graph(true)?;
    let grid = evaluate(&graph, root, &settings()?)?.grid;
    let (mut tiles, mut removed, mut sides) = (0, 0, 0);
    for z in -6..30 {
        for y in -46..46 {
            for x in -46..46 {
                let v = [x, y, z];
                let p = centre(v);
                let (a, b) = (box_distance(p), cylinder_distance(p));
                let want = clamped(a.max(b));
                let got = grid.value_at(v)?;
                assert!((got - want).abs() <= 2e-6, "{v:?}: {got} instead of {want}");
                match grid.topology().locate(v) {
                    Location::Tile(..) => tiles += 1,
                    Location::Background if a < -BAND => removed += 1,
                    Location::Background | Location::Leaf(_) => {}
                }
                if a.abs() < BAND && b > BAND + REACH {
                    sides += 1;
                }
            }
        }
    }
    assert!(
        tiles > 0 && removed > 0 && sides > 0,
        "{tiles} voxels in tiles, {removed} inside the box left to the background, \
         {sides} on the box's band far from the cylinder"
    );
    Ok(())
}

/// Where the cylinder is the background, the box's leaves and tiles are left to it, not kept
/// holding the background's value at every voxel, which the values alone would not show: no
/// leaf or tile of the intersection is all background.
#[test]
fn no_leaf_or_tile_is_all_background() -> Result<(), BoxError> {
    let (graph, root, _, _) = graph(true)?;
    let grid = evaluate(&graph, root, &settings()?)?.grid;
    let (topology, field) = (grid.topology(), grid.field());
    let background = field.background();
    let mut leaves = 0;
    for n in topology.leaf_numbers() {
        let values = field.leaf(topology, n)?;
        assert!(values.iter().any(|v| *v < background), "leaf {n:?} is all background");
        leaves += 1;
    }
    let mut tiles = 0;
    for n in topology.tile_numbers() {
        assert!(field.tile(topology, n)? < background, "tile {n:?} is all background");
        tiles += 1;
    }
    assert!(leaves > 0 && tiles > 0, "{leaves} leaves, {tiles} tiles");
    Ok(())
}

#[test]
fn the_operands_order_leaves_the_grid_as_it_is() -> Result<(), BoxError> {
    let (one, root, _, _) = graph(true)?;
    let first = evaluate(&one, root, &settings()?)?.grid;
    let (other, root, _, _) = graph(false)?;
    let second = evaluate(&other, root, &settings()?)?.grid;
    assert_eq!(first.topology().leaf_numbers().count(), second.topology().leaf_numbers().count());
    assert_eq!(first.topology().tile_numbers().count(), second.topology().tile_numbers().count());
    for z in -6..30 {
        for y in -46..46 {
            for x in -46..46 {
                let v = [x, y, z];
                let (a, b) = (first.value_at(v)?, second.value_at(v)?);
                assert_eq!(a.to_bits(), b.to_bits(), "{v:?}: {a} and {b}");
            }
        }
    }
    Ok(())
}

#[test]
fn an_intersection_s_sources_are_the_farther_operand_and_the_first_on_a_tie() -> Result<(), BoxError>
{
    for box_first in [true, false] {
        let (shapes, root, cube, cylinder) = graph(box_first)?;
        let sourced = evaluate_with_sources(&shapes, root, &settings()?)?;
        let (first, second) = if box_first { (cube, cylinder) } else { (cylinder, cube) };
        let (mut decided, mut ties) = (0, 0);
        for z in -6..30 {
            for y in -46..46 {
                for x in -46..46 {
                    let v = [x, y, z];
                    let p = centre(v);
                    let (c, d) = (clamped(box_distance(p)), clamped(cylinder_distance(p)));
                    let (a, b) = if box_first { (c, d) } else { (d, c) };
                    if a.max(b) >= clamped(BAND)
                        || (a.to_bits() != b.to_bits() && (a - b).abs() < 1e-6)
                    {
                        continue;
                    }
                    let node = if b > a { second } else { first };
                    let got = sourced.source_at(v)?;
                    assert_eq!(got, Source::Shape { node, angle: 0.0 }, "{v:?}");
                    decided += 1;
                    if a.to_bits() == b.to_bits() {
                        ties += 1;
                    }
                }
            }
        }
        assert!(decided > 5000 && ties > 0, "{decided} voxels decided, {ties} ties");
    }
    Ok(())
}
