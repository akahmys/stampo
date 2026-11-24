//! Offsets, closings and openings (ARCHITECTURE.md §5.1, ADR-0032).
//!
//! - **An offset's values** are the distance to the zero set less r, clamped to the band. A
//!   cylinder of radius 10 from z = −10 to 10, at h = 0.5 and the default band of 1.5, is
//!   offset by ±1, ±4 and −8 voxels and compared at every voxel of a box holding the result's
//!   band with its closed form less r: within the input's band to f32's rounding, past it,
//!   where the distance comes from the zero set's mesh, within 0.6 h.
//!   Measured (2026-11-06), in mm: 9·10⁻⁸ within the band, past it 0.243 outwards and
//!   0.0075 inwards.
//! - **Every leaf** of an offset holds a voxel within the band.
//! - **The cylinder closed** by 0.5 and 2 is itself, and opened is the cylinder shrunk by r
//!   less r, its rim rounded: every value within 0.6 h, measured (2026-11-06) within 0.250 mm.
//! - **A closing** fills a gap of 1.0 between two blocks, by a radius of 1.0; an opening by
//!   0.5 removes a fin 0.6 thick from a block and keeps the block.

/// What the tests share.
pub mod common;

use std::error::Error;

use stampino::{EvalError, Sdf, Settings, Unit, closing, evaluate, offset, opening};
use stampino_param::{Cylinder, Extrusion, Graph, Node, NodeId, Requirement, Union};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const BUDGET: u64 = 1 << 20;

fn settings() -> Result<Settings, BoxError> {
    common::settings(H)
}

/// The cylinder's distance in closed form.
fn cylinder_distance(p: [f64; 3]) -> f64 {
    shrunk(p, 0.0)
}

/// The distance to the cylinder shrunk by `s`: radius 10 − s, from z = −10 + s to 10 − s.
fn shrunk([x, y, z]: [f64; 3], s: f64) -> f64 {
    let q = [x.hypot(y) - (10.0 - s), z.abs() - (10.0 - s)];
    q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0)
}

fn cylinder() -> Result<Sdf, BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Cylinder(Cylinder::new(10.0, -10.0, 10.0)))?;
    Ok(evaluate(&graph, root, &settings()?)?)
}

fn centre(v: [i32; 3]) -> [f64; 3] {
    common::centre(v, H)
}

/// The largest error within the input's band and past it, against the closed form less r.
fn errors(input: &Sdf, out: &Sdf, r: f64) -> Result<(f64, f64), BoxError> {
    errors_against(input, out, |p| cylinder_distance(p) - r)
}

/// The largest error within the input's band and past it, against `exact`.
fn errors_against(
    input: &Sdf,
    out: &Sdf,
    exact: impl Fn([f64; 3]) -> f64,
) -> Result<(f64, f64), BoxError> {
    let band = f64::from(input.grid.field().background());
    let (mut kept, mut filled) = (0.0_f64, 0.0_f64);
    for z in -34..34 {
        for y in -34..34 {
            for x in -34..34 {
                let v = [x, y, z];
                let expected = exact(centre(v)).clamp(-band, band);
                let got = f64::from(out.grid.value_at(v)?);
                let e = (got - expected).abs();
                if f64::from(input.grid.value_at(v)?).abs() < band {
                    kept = kept.max(e);
                } else {
                    filled = filled.max(e);
                }
            }
        }
    }
    Ok((kept, filled))
}

/// Whether every leaf of `sdf` holds a voxel within the band.
fn every_leaf_in_band(sdf: &Sdf) -> Result<bool, BoxError> {
    let band = sdf.grid.field().background();
    let t = sdf.grid.topology();
    for n in t.leaf_numbers() {
        if !sdf.grid.field().leaf(t, n)?.iter().any(|v| v.abs() < band) {
            return Ok(false);
        }
    }
    Ok(true)
}

#[test]
fn a_cylinder_offset_is_its_distance_less_r() -> Result<(), BoxError> {
    let input = cylinder()?;
    // Tiles inside, which an offset inwards makes leaves: a region's centre deeper than the
    // band and its reach, 1.5 + 3.03, its voxels 4.7 deep at least (the centre at ρ = 2√2,
    // 7.17 deep, less 1.75√2), so that only r = −4, reaching 5.5, needs them.
    assert!(input.grid.topology().tile_count() > 0, "no tiles to grow into");
    for voxels in [1.0, 4.0, -1.0, -4.0, -8.0] {
        let r = voxels * H;
        let out = offset(&input, r, BUDGET)?;
        let (kept, filled) = errors(&input, &out, r)?;
        assert!(kept <= 1e-5, "r = {r}: off by {kept} within the band");
        assert!(filled <= 0.6 * H, "r = {r}: off by {filled} past the band");
        assert!(every_leaf_in_band(&out)?, "r = {r}: a leaf holds no voxel within the band");
        assert!(!out.meta.extra.contains_key("stampino.graph_hash"));
    }
    Ok(())
}

#[test]
fn a_cylinder_closed_is_itself_and_opened_is_rounded() -> Result<(), BoxError> {
    let input = cylinder()?;
    for r in [0.5, 2.0] {
        let (near, far) = errors(&input, &closing(&input, r, BUDGET)?, 0.0)?;
        let rounded = |p| shrunk(p, r) - r;
        let (near_o, far_o) = errors_against(&input, &opening(&input, r, BUDGET)?, rounded)?;
        let most = near.max(far).max(near_o).max(far_o);
        assert!(most <= 0.6 * H, "r = {r}: off by {most}");
    }
    Ok(())
}

fn block(
    graph: &mut Graph,
    [x0, y0, z0]: [f64; 3],
    [x1, y1, z1]: [f64; 3],
) -> Result<NodeId, BoxError> {
    let profile = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    Ok(graph.add(Node::Extrusion(Extrusion::new(profile, z0, z1)))?)
}

#[test]
fn a_closing_fills_a_gap_and_an_opening_does_not() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let a = block(&mut graph, [-6.0, -3.0, -3.0], [-0.5, 3.0, 3.0])?;
    let b = block(&mut graph, [0.5, -3.0, -3.0], [6.0, 3.0, 3.0])?;
    let root = graph.add(Node::Union(Union::new(vec![a, b])))?;
    let input = evaluate(&graph, root, &settings()?)?;
    // The voxel at (0.25, 0.25, 0.25), in the gap.
    let gap = [0, 0, 0];
    assert!(input.grid.value_at(gap)? > 0.0);
    assert!(closing(&input, 1.0, BUDGET)?.grid.value_at(gap)? < 0.0, "the closing left the gap");
    assert!(opening(&input, 1.0, BUDGET)?.grid.value_at(gap)? > 0.0, "the opening filled the gap");
    Ok(())
}

#[test]
fn an_opening_removes_a_thin_fin_and_keeps_the_block() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let a = block(&mut graph, [-6.0, -3.0, -3.0], [0.0, 3.0, 3.0])?;
    let b = block(&mut graph, [0.0, -0.3, -3.0], [4.0, 0.3, 3.0])?;
    let root = graph.add(Node::Union(Union::new(vec![a, b])))?;
    let input = evaluate(&graph, root, &settings()?)?;
    // A voxel of the fin, at (2.25, 0.25, 0.25), and one deep in the block, at (−3.25, …).
    let (fin, deep) = ([4, 0, 0], [-7, 0, 0]);
    assert!(input.grid.value_at(fin)? < 0.0);
    let opened = opening(&input, 0.5, BUDGET)?;
    assert!(opened.grid.value_at(fin)? > 0.0, "the opening kept the fin");
    assert!(opened.grid.value_at(deep)? < 0.0, "the opening removed the block");
    Ok(())
}

#[test]
fn an_offset_is_the_same_bytes_twice() -> Result<(), BoxError> {
    let input = cylinder()?;
    let (a, b) = (offset(&input, 2.0, BUDGET)?, offset(&input, 2.0, BUDGET)?);
    assert_eq!(a.grid.topology().leaf_count(), b.grid.topology().leaf_count());
    for z in -34..34 {
        for y in -34..34 {
            for x in -34..34 {
                assert_eq!(
                    a.grid.value_at([x, y, z])?.to_bits(),
                    b.grid.value_at([x, y, z])?.to_bits()
                );
            }
        }
    }
    Ok(())
}

#[test]
fn an_offset_refuses_what_it_cannot_do() -> Result<(), BoxError> {
    let input = cylinder()?;
    let finite =
        EvalError::InvalidSetting { setting: "distance", requirement: Requirement::Finite };
    assert_eq!(offset(&input, f64::NAN, BUDGET).err(), Some(finite));
    let positive =
        EvalError::InvalidSetting { setting: "radius", requirement: Requirement::Positive };
    assert_eq!(closing(&input, 0.0, BUDGET).err(), Some(positive.clone()));
    assert_eq!(opening(&input, -1.0, BUDGET).err(), Some(positive));
    assert!(matches!(offset(&input, 2.0, 1), Err(EvalError::OffsetOverBudget { most: 1, .. })));
    Ok(())
}
