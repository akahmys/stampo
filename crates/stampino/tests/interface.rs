//! What `evaluate` returns beside the SDF: its metadata, in the settings' unit, voxel `i`
//! at its centre, with the graph's hash (ARCHITECTURE.md §7, ADR-0019).

use std::error::Error;

use stampino::{Settings, Unit, evaluate};
use stampino_param::{Cylinder, FORMAT, Graph, Node, NodeId, graph_hash};

type BoxError = Box<dyn Error + Send + Sync>;

/// `stampino` re-exports brodo (ARCHITECTURE.md §7), so that its types are named at the
/// revision stampino is built with: the SDF's grid is a `stampino::brodo` grid.
#[test]
fn brodo_is_named_through_stampino() -> Result<(), BoxError> {
    let (graph, root) = graph()?;
    let grid: stampino::brodo::grid::Grid<f32> =
        evaluate(&graph, root, &Settings::new(0.5, 3)?)?.grid;
    assert!(grid.topology().leaf_numbers().next().is_some(), "the grid holds no leaf");
    Ok(())
}

/// The settings' defaults and the path's limit the documents state by value, each asserted,
/// so that a changed value fails here as well as in the documents: the other tests use
/// them by name and would pass at any value.
#[test]
fn the_documented_defaults_hold_their_values() {
    assert_eq!(Settings::DEFAULT_BAND, 3, "ARCHITECTURE.md §5.1: 3 voxels by default");
    assert_eq!(Settings::DEFAULT_HERMITE_STEPS, 160, "ARCHITECTURE.md §5.4: 160 steps");
    assert_eq!(Settings::DEFAULT_MAX_REGIONS, 1 << 22, "ARCHITECTURE.md §7: 2²² regions");
    assert_eq!(stampino::MAX_PATH, 1024, "ARCHITECTURE.md §5.4, CHANGELOG.md: 1024 bytes");
}

fn graph() -> Result<(Graph, NodeId), BoxError> {
    graph_in(Unit::Millimetre)
}

/// The same two cylinders in `unit`.
fn graph_in(unit: Unit) -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new(unit);
    graph.add(Node::Cylinder(Cylinder::new(9.0, 0.0, 1.0)))?;
    let root = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
    Ok((graph, root))
}

/// The metadata is in the graph's unit (ADR-0019, amended 2026-11-22), the voxel size as
/// the settings give it.
#[test]
fn the_metadata_is_brodos_in_the_graphs_unit_and_size() -> Result<(), BoxError> {
    for (unit, symbol) in [(Unit::Millimetre, "mm"), (Unit::Inch, "in")] {
        let (graph, root) = graph_in(unit)?;
        let meta = evaluate(&graph, root, &Settings::new(0.5, 3)?)?.meta;
        meta.check()?;
        assert_eq!((meta.name.as_str(), meta.unit.as_str()), ("sdf", symbol));
        assert_eq!(meta.voxel_size.map(f64::to_bits), [0.5_f64.to_bits(); 3]);
    }
    Ok(())
}

/// By brodo's SDF convention the transform takes voxel v to its corner, v·h, and v + ½ to
/// its centre, where it is sampled.
#[test]
fn the_transform_takes_a_voxel_to_its_corner_and_its_middle_to_its_centre() -> Result<(), BoxError>
{
    let (graph, root) = graph()?;
    let meta = evaluate(&graph, root, &Settings::new(0.5, 3)?)?.meta;
    let map = |[x, y, z]: [f64; 3]| meta.transform.map(|[a, b, c, t]| a * x + b * y + c * z + t);
    assert_eq!(map([0.0, -1.0, 3.0]).map(f64::to_bits), [0.0, -0.5, 1.5].map(f64::to_bits));
    assert_eq!(map([0.5, -0.5, 3.5]).map(f64::to_bits), [0.25, -0.25, 1.75].map(f64::to_bits));
    Ok(())
}

#[test]
fn the_metadata_carries_the_graphs_hash_and_format() -> Result<(), BoxError> {
    let (graph, root) = graph()?;
    let meta = evaluate(&graph, root, &Settings::new(0.5, 3)?)?.meta;
    let hash: String = graph_hash(&graph, root)?.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(meta.extra.get("stampino.graph_hash"), Some(&hash));
    assert_eq!(meta.extra.get("stampino.format"), Some(&FORMAT.to_string()));
    assert_eq!(meta.extra.get("brodo.sdf.version").map(String::as_str), Some("2"));
    assert_eq!(meta.extra.len(), 3);
    Ok(())
}
