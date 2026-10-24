//! The evaluation's budget of leaf-sized regions (ARCHITECTURE.md §7): counted before
//! anything is allocated, each shape instance once.
//!
//! Worked out by hand for a cylinder of radius 10 from z = −6 to 14 at h = 0.5, its band
//! 1.5: voxels −23 to 22 across, regions −3 to 2, six; −15 to 30 along z, regions −2 to 3,
//! six; 216 regions. For radius 10⁶: 500 002 regions across, 1 500 012 000 024 in all.

use std::error::Error;
use std::time::{Duration, Instant};

use stampo::{EvalError, Settings, Unit, evaluate};
use stampo_param::{Cylinder, Graph, Node, NodeId, Requirement, Union};

type BoxError = Box<dyn Error + Send + Sync>;

/// Refusing must take no time to speak of: well under what allocating would.
const REFUSAL_TIME: Duration = Duration::from_secs(1);

fn settings(most: u64) -> Result<Settings, BoxError> {
    Ok(Settings::new(0.5, Settings::DEFAULT_BAND, Unit::Millimetre)?.with_max_regions(most)?)
}

fn cylinder(radius: f64) -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new();
    let root = graph.add(Node::Cylinder(Cylinder::new(radius, -6.0, 14.0)))?;
    Ok((graph, root))
}

#[test]
fn a_cylinder_takes_its_216_regions_and_no_fewer() -> Result<(), BoxError> {
    let (graph, root) = cylinder(10.0)?;
    evaluate(&graph, root, &settings(216)?)?;
    let refused = evaluate(&graph, root, &settings(215)?);
    assert!(
        matches!(refused, Err(EvalError::OverBudget { node, regions: 216, most: 215 }) if node == root),
        "{refused:?}"
    );
    Ok(())
}

#[test]
fn a_shape_used_twice_is_counted_once() -> Result<(), BoxError> {
    let (mut graph, a) = cylinder(10.0)?;
    let twice = graph.add(Node::Union(Union::new(vec![a, a])))?;
    evaluate(&graph, twice, &settings(216)?)?;
    Ok(())
}

#[test]
fn a_huge_shape_is_refused_before_anything_is_allocated() -> Result<(), BoxError> {
    let (graph, root) = cylinder(1e6)?;
    let start = Instant::now();
    let refused = evaluate(&graph, root, &Settings::new(0.5, 3, Unit::Millimetre)?);
    assert!(start.elapsed() < REFUSAL_TIME, "took {:?}", start.elapsed());
    let most = Settings::DEFAULT_MAX_REGIONS;
    assert!(
        matches!(refused, Err(EvalError::OverBudget { regions: 1_500_012_000_024, most: m, .. }) if m == most),
        "{refused:?}"
    );
    Ok(())
}

#[test]
fn a_budget_of_none_is_refused() -> Result<(), BoxError> {
    let base = Settings::new(0.5, 3, Unit::Millimetre)?;
    assert_eq!(base.max_regions(), 1 << 22);
    assert_eq!(
        base.with_max_regions(0),
        Err(EvalError::InvalidSetting {
            setting: "max_regions",
            requirement: Requirement::Positive
        })
    );
    Ok(())
}
