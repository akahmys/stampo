//! The minimum wall thickness check (ARCHITECTURE.md §5.1, §8): a known thin wall is
//! reported where it is, and thick shapes, their convex edges included, are not.
//!
//! Worked out first (2026-10-24) by the same rule on exact distances, at h = 0.5 and a
//! minimum of 2.0: a plate 8 × 8 × 1 reports all its 512 voxels; one 8 × 8 × 4 none; a
//! cylinder of radius 5 and height 10 none; a block 8 × 8 × 4 with a fin 4 × 4 × 1 joined
//! to its side reports the fin's 128 voxels and nothing else.

use std::error::Error;

use stampino::{EvalError, Sdf, Settings, Unit, evaluate, thin_walls};
use stampino_param::{Cylinder, Extrusion, Graph, Node, NodeId, Requirement, Union};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const MIN_THICKNESS: f64 = 2.0;

fn rectangle(
    graph: &mut Graph,
    [x0, y0, z0]: [f64; 3],
    [x1, y1, z1]: [f64; 3],
) -> Result<NodeId, BoxError> {
    let profile = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    Ok(graph.add(Node::Extrusion(Extrusion::new(profile, z0, z1)))?)
}

fn sdf(graph: &Graph, root: NodeId) -> Result<Sdf, BoxError> {
    Ok(evaluate(graph, root, &Settings::new(H, Settings::DEFAULT_BAND)?)?)
}

fn thin_of_box(lo: [f64; 3], hi: [f64; 3]) -> Result<Vec<[f64; 3]>, BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = rectangle(&mut graph, lo, hi)?;
    Ok(thin_walls(&sdf(&graph, root)?, MIN_THICKNESS)?)
}

#[test]
fn a_thin_plate_is_reported_where_it_is() -> Result<(), BoxError> {
    let thin = thin_of_box([0.0, 0.0, 0.0], [8.0, 8.0, 1.0])?;
    assert_eq!(thin.len(), 512);
    for [x, y, z] in &thin {
        assert!((0.0..8.0).contains(x) && (0.0..8.0).contains(y) && (0.0..1.0).contains(z));
    }
    Ok(())
}

#[test]
fn a_thick_plate_and_its_edges_are_not() -> Result<(), BoxError> {
    assert_eq!(thin_of_box([0.0, 0.0, 0.0], [8.0, 8.0, 4.0])?, Vec::<[f64; 3]>::new());
    Ok(())
}

#[test]
fn a_cylinder_is_not() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
    assert_eq!(thin_walls(&sdf(&graph, root)?, MIN_THICKNESS)?, Vec::<[f64; 3]>::new());
    Ok(())
}

#[test]
fn a_thin_fin_on_a_thick_block_is_reported_on_the_fin_alone() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let block = rectangle(&mut graph, [0.0, 0.0, 0.0], [8.0, 8.0, 4.0])?;
    let fin = rectangle(&mut graph, [8.0, 2.0, 1.5], [12.0, 6.0, 2.5])?;
    let root = graph.add(Node::Union(Union::new(vec![block, fin])))?;
    let thin = thin_walls(&sdf(&graph, root)?, MIN_THICKNESS)?;
    assert_eq!(thin.len(), 128);
    for [x, y, z] in &thin {
        assert!((8.0..12.0).contains(x) && (2.0..6.0).contains(y) && (1.5..2.5).contains(z));
    }
    Ok(())
}

#[test]
fn a_thickness_not_finite_positive_or_within_twice_the_band_is_refused() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = rectangle(&mut graph, [0.0, 0.0, 0.0], [8.0, 8.0, 4.0])?;
    let sdf = sdf(&graph, root)?;
    let invalid =
        |requirement| Err(EvalError::InvalidSetting { setting: "min_thickness", requirement });
    assert_eq!(thin_walls(&sdf, f64::NAN), invalid(Requirement::Finite));
    assert_eq!(thin_walls(&sdf, 0.0), invalid(Requirement::Positive));
    let most = 2.0 * f64::from(Settings::DEFAULT_BAND) * H;
    thin_walls(&sdf, most)?;
    assert_eq!(thin_walls(&sdf, most + 1e-9), Err(EvalError::ThicknessPastBand));
    Ok(())
}
