//! Circular patterns against the smallest of their copies' reference distances, each copy
//! turned by the test's own rotation (ARCHITECTURE.md §4.1, ADR-0017).

/// What the tests share.
pub mod common;

use std::error::Error;
use std::f64::consts::TAU;

use brodo::grid::Grid;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{CircularPattern, Cylinder, Extrusion, Graph, Node, NodeId, Union};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;

/// Between a value and the reference, both clamped and rounded to f32: a few f32 ulps at
/// the band's largest value, 1.5, and the rounding of a turn, far below them.
const VALUE_TOLERANCE: f32 = 1e-6;

/// A blade, x from 4 to 12 and y from 1 to 3, z from 0 to 10: not symmetric about the x
/// axis, and spanning less than 40° about z, so that five copies or fewer never overlap.
const BLADE_LO: [f64; 3] = [4.0, 1.0, 0.0];
const BLADE_HI: [f64; 3] = [12.0, 3.0, 10.0];
/// A hub the blades cut into: radius 5, z from 0 to 10.
const HUB: (f64, f64, f64) = (5.0, 0.0, 10.0);

fn settings() -> Result<Settings, BoxError> {
    common::settings(H)
}

fn add_blade(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let ([x0, y0, z0], [x1, y1, z1]) = (BLADE_LO, BLADE_HI);
    let profile = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    Ok(graph.add(Node::Extrusion(Extrusion::new(profile, z0, z1)))?)
}

/// Every voxel of a box at least 8 voxels larger than every copy's band, each side.
fn voxels() -> impl Iterator<Item = [i32; 3]> {
    (-8..30).flat_map(|z| (-34..34).flat_map(move |y| (-34..34).map(move |x| [x, y, z])))
}

/// The signed distance to the blade by its excess along each axis.
fn blade_distance(p: [f64; 3]) -> f64 {
    let q: Vec<f64> = (0..3)
        .map(|k| {
            (p[k] - 0.5 * (BLADE_LO[k] + BLADE_HI[k])).abs() - 0.5 * (BLADE_HI[k] - BLADE_LO[k])
        })
        .collect();
    let outside: f64 = q.iter().map(|c| c.max(0.0).powi(2)).sum::<f64>().sqrt();
    outside + q[0].max(q[1]).max(q[2]).min(0.0)
}

/// The smallest distance to `count` blades, copy k turned by 2πk/`count`: `p` turned back
/// by each copy's angle.
fn blades_distance(p: [f64; 3], count: u32) -> f64 {
    (0..count)
        .map(|k| {
            let angle = TAU * f64::from(k) / f64::from(count);
            let (s, c) = angle.sin_cos();
            blade_distance([c * p[0] + s * p[1], c * p[1] - s * p[0], p[2]])
        })
        .fold(f64::INFINITY, f64::min)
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
fn five_blades_are_the_nearest_copy() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let blade = add_blade(&mut graph)?;
    let pattern = graph.add(Node::CircularPattern(CircularPattern::new(blade, 5)))?;
    check(&evaluate(&graph, pattern, &settings()?)?.grid, |p| blades_distance(p, 5))
}

#[test]
fn one_copy_is_the_operand_itself() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let blade = add_blade(&mut graph)?;
    let once = graph.add(Node::CircularPattern(CircularPattern::new(blade, 1)))?;
    let settings = settings()?;
    let (alone, pattern) =
        (evaluate(&graph, blade, &settings)?.grid, evaluate(&graph, once, &settings)?.grid);
    for v in voxels() {
        assert_eq!(pattern.value_at(v)?.to_bits(), alone.value_at(v)?.to_bits(), "{v:?}");
    }
    Ok(())
}

#[test]
fn a_pattern_turns_the_operands_of_a_union_beneath_it() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let blade = add_blade(&mut graph)?;
    let hub = graph.add(Node::Cylinder(Cylinder::new(HUB.0, HUB.1, HUB.2)))?;
    let part = graph.add(Node::Union(Union::new(vec![blade, hub])))?;
    let pattern = graph.add(Node::CircularPattern(CircularPattern::new(part, 3)))?;
    check(&evaluate(&graph, pattern, &settings()?)?.grid, |p| {
        blades_distance(p, 3).min(common::cylinder_distance(p, HUB.0, HUB.1, HUB.2))
    })
}
