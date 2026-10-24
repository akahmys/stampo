//! What `evaluate` returns beside the SDF: its metadata, in the settings' unit, voxel `i`
//! at its centre, with the graph's hash (ARCHITECTURE.md §7, ADR-0019).

use std::error::Error;

use stampo::{Settings, Unit, evaluate};
use stampo_param::{Cylinder, FORMAT, Graph, Node, NodeId, graph_hash};

type BoxError = Box<dyn Error + Send + Sync>;

fn graph() -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new();
    graph.add(Node::Cylinder(Cylinder::new(9.0, 0.0, 1.0)))?;
    let root = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
    Ok((graph, root))
}

#[test]
fn the_metadata_is_brodos_in_the_settings_unit_and_size() -> Result<(), BoxError> {
    let (graph, root) = graph()?;
    for (unit, symbol) in [(Unit::Millimetre, "mm"), (Unit::Inch, "in")] {
        let meta = evaluate(&graph, root, &Settings::new(0.5, 3, unit)?)?.meta;
        meta.check()?;
        assert_eq!((meta.name.as_str(), meta.unit.as_str()), ("sdf", symbol));
        assert_eq!(meta.voxel_size.map(f64::to_bits), [0.5_f64.to_bits(); 3]);
    }
    Ok(())
}

#[test]
fn the_transform_takes_a_voxel_to_its_centre() -> Result<(), BoxError> {
    let (graph, root) = graph()?;
    let meta = evaluate(&graph, root, &Settings::new(0.5, 3, Unit::Millimetre)?)?.meta;
    let [x, y, z] = [0.0, -1.0, 3.0];
    let centre = meta.transform.map(|[a, b, c, t]| a * x + b * y + c * z + t);
    assert_eq!(centre.map(f64::to_bits), [0.25, -0.25, 1.75].map(f64::to_bits));
    Ok(())
}

#[test]
fn the_metadata_carries_the_graphs_hash_and_format() -> Result<(), BoxError> {
    let (graph, root) = graph()?;
    let meta = evaluate(&graph, root, &Settings::new(0.5, 3, Unit::Millimetre)?)?.meta;
    let hash: String = graph_hash(&graph, root)?.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(meta.extra.get("stampo.graph_hash"), Some(&hash));
    assert_eq!(meta.extra.get("stampo.format"), Some(&FORMAT.to_string()));
    assert_eq!(meta.extra.len(), 2);
    Ok(())
}
