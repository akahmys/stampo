//! `read_graph`'s seeds (TESTING.md T6, ADR-0006): each is read as accepted and written back
//! to its own bytes, so that the fuzzer starts past refusals, and a change of the format
//! that leaves a seed behind fails here. The dictionary keeps step too: it opens a document
//! of the current format, and names every kind of node, each of which some seed holds.

use std::collections::BTreeSet;
use std::error::Error;
use std::path::Path;

use stampo_param::{
    Cylinder, FORMAT, Graph, GraphError, MAX_OPERANDS, MAX_POINTS, Node, NodeId, ReadLimits, Union,
    Unit, Value, canonical, graph_hash, read,
};

type BoxError = Box<dyn Error + Send + Sync>;

/// A graph carries its unit (ADR-0019, amended 2026-11-22): the same cylinder in millimetres
/// and in inches is other bytes and another hash, and each reads back in its own unit.
#[test]
fn a_graph_s_unit_is_written_hashed_and_read_back() -> Result<(), BoxError> {
    let mut written = Vec::new();
    for unit in [Unit::Millimetre, Unit::Inch] {
        let mut graph = Graph::new(unit);
        let root = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
        let bytes = canonical(&graph, root)?;
        let (back, _) = read(&bytes)?;
        assert_eq!(back.unit(), unit, "the unit read back");
        written.push((bytes, graph_hash(&graph, root)?));
    }
    assert_ne!(written[0].0, written[1].0, "the bytes in two units");
    assert_ne!(written[0].1, written[1].1, "the hashes in two units");
    Ok(())
}

/// A graph of format 3, which carried no unit, is refused as another format, and a unit not
/// in the set by its symbol (ADR-0019, amended 2026-11-22).
#[test]
fn format_3_and_a_unit_unknown_are_refused() {
    let nodes = r#""nodes":[{"Cylinder":{"radius":{"Number":"0x3ff0000000000000"},"z_min":{"Number":"0x0000000000000000"},"z_max":{"Number":"0x3ff0000000000000"}}}]}"#;
    let old = format!(r#"{{"format":3,{nodes}"#);
    let refused = read(old.as_bytes()).err();
    assert_eq!(refused, Some(GraphError::UnsupportedFormat { found: 3, supported: FORMAT }));
    let far = read(br#"{"format":5000000000,"nodes":[]}"#).err();
    let wanted = GraphError::UnsupportedFormat { found: 5_000_000_000, supported: FORMAT };
    assert_eq!(far, Some(wanted), "a version past u32");
    let feet = format!(r#"{{"format":{FORMAT},"unit":"ft",{nodes}"#);
    let refused = read(feet.as_bytes()).err();
    let wanted = Some(GraphError::UnknownUnit { found: "ft".to_owned() });
    assert_eq!(refused, wanted, "a unit unknown");
    let inches = format!(r#"{{"format":{FORMAT},"unit":"in",{nodes}"#);
    assert_eq!(read(inches.as_bytes()).map(|(g, _)| g.unit()).ok(), Some(Unit::Inch));
}

/// A union's operands keep their order in the canonical form (ARCHITECTURE.md §4.4): its
/// operands swapped give other bytes and another hash, and each reads back with its own
/// first operand first, the earlier operand deciding a tie in the SDF's sources.
#[test]
fn a_union_s_operands_keep_their_order() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let a = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    let b = graph.add(Node::Cylinder(Cylinder::new(2.0, 0.0, 1.0)))?;
    let ab = graph.add(Node::Union(Union::new(vec![a, b])))?;
    let ba = graph.add(Node::Union(Union::new(vec![b, a])))?;
    let (first, second) = (canonical(&graph, ab)?, canonical(&graph, ba)?);
    assert_ne!(first, second, "the swapped union's canonical bytes");
    assert_ne!(graph_hash(&graph, ab)?, graph_hash(&graph, ba)?, "the swapped union's hash");
    for (bytes, radius) in [(first, 1.0), (second, 2.0)] {
        let (back, root) = read(&bytes)?;
        let Node::Union(union) = back.get(root)? else { return Err("no union".into()) };
        let operand = union.operands().first().copied().ok_or("no operand")?;
        let Node::Cylinder(c) = back.get(operand)? else { return Err("no cylinder".into()) };
        assert_eq!(c.radius(), Value::Number(radius), "the first operand read back");
    }
    Ok(())
}

/// The reader's defaults and the limits ARCHITECTURE.md states by value, each asserted, so
/// that a changed value fails here as well as in the documents: the other tests use them by
/// name and would pass at any value.
#[test]
fn the_documented_limits_hold_their_values() {
    let limits = ReadLimits::DEFAULT;
    assert_eq!(limits.bytes, 16 << 20, "§4.4: 16 MiB");
    assert_eq!(limits.nodes, 100_000, "§4.4: 100 000 nodes");
    assert_eq!(limits.list_entries, 100_000, "§4.4: 100 000 entries a list");
    assert_eq!(limits.pattern_copies, 10_000, "§4.4: 10 000 copies a pattern");
    assert_eq!(limits.curve_points, 256, "§4.4: 256 control points a curve");
    assert_eq!(MAX_POINTS, 256, "§4.1: at most 256 points through");
    assert_eq!(MAX_OPERANDS, 1024, "§4.1: at most 1024 operands a formula");
}

/// The seeds the repository holds; a count, so that losing them fails too.
const SEEDS: usize = 31;

#[test]
fn every_seed_is_read_and_is_canonical() -> Result<(), BoxError> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/read_graph");
    let mut count = 0;
    for entry in std::fs::read_dir(&dir)? {
        let path = entry?.path();
        let bytes = std::fs::read(&path)?;
        let (graph, root) = read(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        assert!(canonical(&graph, root)? == bytes, "{} is not canonical", path.display());
        count += 1;
    }
    assert_eq!(count, SEEDS, "seeds in {}", dir.display());
    Ok(())
}

/// Every kind of node, as the format names it. A new kind breaks `kind`'s `match`, which
/// sends whoever adds it here, to a seed and to the dictionary.
const KINDS: [&str; 30] = [
    "Cylinder",
    "Union",
    "Extrusion",
    "Revolution",
    "CircularPattern",
    "Curve",
    "Curve3d",
    "Law",
    "MeridionalMap",
    "OnMap",
    "Ruled",
    "Thickening",
    "Parameter",
    "Formula",
    "Composite",
    "Difference",
    "Intersection",
    "Transform",
    "LinearPattern",
    "Scroll",
    "Sweep",
    "Loft",
    "Tpms",
    "Lattice",
    "Blend",
    "Chamfer",
    "Shell",
    "Offset",
    "Opening",
    "Closing",
];

const fn kind(node: &Node) -> &'static str {
    match node {
        Node::Cylinder(_) => "Cylinder",
        Node::Union(_) => "Union",
        Node::Extrusion(_) => "Extrusion",
        Node::Revolution(_) => "Revolution",
        Node::CircularPattern(_) => "CircularPattern",
        Node::Curve(_) => "Curve",
        Node::Curve3d(_) => "Curve3d",
        Node::Law(_) => "Law",
        Node::MeridionalMap(_) => "MeridionalMap",
        Node::OnMap(_) => "OnMap",
        Node::Ruled(_) => "Ruled",
        Node::Thickening(_) => "Thickening",
        Node::Parameter(_) => "Parameter",
        Node::Formula(_) => "Formula",
        Node::Composite(_) => "Composite",
        Node::Difference(_) => "Difference",
        Node::Intersection(_) => "Intersection",
        Node::Transform(_) => "Transform",
        Node::LinearPattern(_) => "LinearPattern",
        Node::Scroll(_) => "Scroll",
        Node::Sweep(_) => "Sweep",
        Node::Loft(_) => "Loft",
        Node::Tpms(_) => "Tpms",
        Node::Lattice(_) => "Lattice",
        Node::Blend(_) => "Blend",
        Node::Chamfer(_) => "Chamfer",
        Node::Shell(_) => "Shell",
        Node::Offset(_) => "Offset",
        Node::Opening(_) => "Opening",
        Node::Closing(_) => "Closing",
    }
}

/// The kinds of the nodes `root` reaches.
fn kinds(graph: &Graph, root: NodeId) -> Result<BTreeSet<&'static str>, BoxError> {
    let (mut out, mut stack) = (BTreeSet::new(), vec![root]);
    while let Some(id) = stack.pop() {
        let node = graph.get(id)?;
        out.insert(kind(node));
        stack.extend(node.operands());
    }
    Ok(out)
}

#[test]
fn the_dictionary_and_the_seeds_keep_step_with_the_format() -> Result<(), BoxError> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz");
    let dictionary = std::fs::read_to_string(root.join("read_graph.dict"))?;
    // A token is a quoted line, its inner quotes escaped.
    let tokens: Vec<String> = dictionary
        .lines()
        .filter_map(|l| l.strip_prefix('"').and_then(|l| l.strip_suffix('"')))
        .map(|t| t.replace("\\\"", "\""))
        .collect();
    let opening = format!("{{\"format\":{FORMAT},\"unit\":\"mm\",\"nodes\":[");
    assert!(tokens.contains(&opening), "no token {opening}");
    for name in KINDS {
        let start = format!("{{\"{name}\":");
        assert!(tokens.iter().any(|t| t.starts_with(&start)), "no token for {name}");
    }
    let mut seen = BTreeSet::new();
    for entry in std::fs::read_dir(root.join("seeds/read_graph"))? {
        let (graph, id) = read(&std::fs::read(entry?.path())?)?;
        seen.extend(kinds(&graph, id)?);
    }
    assert_eq!(seen, KINDS.into_iter().collect::<BTreeSet<_>>(), "kinds the seeds hold");
    Ok(())
}
