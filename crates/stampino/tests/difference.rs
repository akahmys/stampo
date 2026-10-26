//! A difference (ARCHITECTURE.md §5.1) against the larger of its operands' distances, the
//! first's and the negation of the second's, each worked out by its closed form (TESTING.md
//! T8), at every voxel of a box holding both, background and tiles included: a box from
//! x, y = −20 to 20 and z = 0 to 12, less a cylinder of radius 9 through it, z = −1 to 13.
//!
//! Worked out first, with regions' centres at 4k + 2 mm: at (2, 2, 6) the box is 6 deep and
//! the cylinder 9 − 2.83 = 6.17, both past the 1.5 + 3.03 a centre needs for a tile, so a
//! tile of the box meets one of the cylinder and is left to the background; at
//! (14, 14, 6) the box is 6 deep and the cylinder 10.8 away, so the box's tile stays. (A
//! box of ±12 less a cylinder of radius 6, first tried, had neither: every tile of the box
//! met a leaf of the cylinder, which was nowhere deep enough for a tile.)

use std::error::Error;

use brodo::topology::Location;
use stampino::{Settings, Source, Unit, evaluate, evaluate_with_sources};
use stampino_param::{Cylinder, Difference, Extrusion, Graph, Node, NodeId};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;

fn box_distance([x, y, z]: [f64; 3]) -> f64 {
    let q = [x.abs() - 20.0, y.abs() - 20.0, (z - 6.0).abs() - 6.0];
    let outside = q.iter().map(|e| e.max(0.0).powi(2)).sum::<f64>().sqrt();
    outside + q[0].max(q[1]).max(q[2]).min(0.0)
}

fn cylinder_distance([x, y, z]: [f64; 3]) -> f64 {
    let (radial, axial) = (x.hypot(y) - 9.0, (z - 6.0).abs() - 7.0);
    radial.max(0.0).hypot(axial.max(0.0)) + radial.max(axial).min(0.0)
}

fn graph() -> Result<(Graph, NodeId, NodeId, NodeId), BoxError> {
    let mut graph = Graph::new();
    let square = vec![[-20.0, -20.0], [20.0, -20.0], [20.0, 20.0], [-20.0, 20.0]];
    let from = graph.add(Node::Extrusion(Extrusion::new(square, 0.0, 12.0)))?;
    let minus = graph.add(Node::Cylinder(Cylinder::new(9.0, -1.0, 13.0)))?;
    let root = graph.add(Node::Difference(Difference::new(from, minus)))?;
    Ok((graph, root, from, minus))
}

fn centre(v: [i32; 3]) -> [f64; 3] {
    v.map(|i| (f64::from(i) + 0.5) * H)
}

#[expect(clippy::cast_possible_truncation, reason = "the SDF stores f32")]
fn clamped(d: f64) -> f32 {
    d.clamp(-BAND, BAND) as f32
}

#[test]
fn a_difference_is_the_larger_of_the_first_and_the_second_negated() -> Result<(), BoxError> {
    let (graph, root, _, _) = graph()?;
    let grid =
        evaluate(&graph, root, &Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?)?.grid;
    let (mut tiles, mut removed) = (0, 0);
    for z in -6..30 {
        for y in -46..46 {
            for x in -46..46 {
                let v = [x, y, z];
                let p = centre(v);
                let want = clamped(box_distance(p).max(-cylinder_distance(p)));
                let got = grid.value_at(v)?;
                assert!((got - want).abs() <= 2e-6, "{v:?}: {got} instead of {want}");
                match grid.topology().locate(v) {
                    Location::Tile(..) => tiles += 1,
                    Location::Background if box_distance(p) < -BAND => removed += 1,
                    Location::Background | Location::Leaf(_) => {}
                }
            }
        }
    }
    assert!(
        tiles > 0 && removed > 0,
        "{tiles} voxels in tiles, {removed} inside the box left to the background"
    );
    Ok(())
}

#[test]
fn a_difference_s_sources_are_the_operand_that_decides() -> Result<(), BoxError> {
    let (graph, root, from, minus) = graph()?;
    let sourced = evaluate_with_sources(
        &graph,
        root,
        &Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?,
    )?;
    let mut decided = 0;
    for z in (-6..30).step_by(2) {
        for y in (-46..46).step_by(2) {
            for x in (-46..46).step_by(2) {
                let v = [x, y, z];
                let p = centre(v);
                let (a, b) = (clamped(box_distance(p)), clamped(-cylinder_distance(p)));
                let got = sourced.source_at(v)?;
                if a.max(b) >= clamped(BAND) || (a - b).abs() < 1e-6 {
                    continue;
                }
                let node = if b > a { minus } else { from };
                assert_eq!(got, Source::Shape { node, angle: 0.0 }, "{v:?}");
                decided += 1;
            }
        }
    }
    assert!(decided > 500, "{decided} voxels decided");
    Ok(())
}
