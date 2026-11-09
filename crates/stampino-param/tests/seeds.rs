//! `read_graph`'s seeds (TESTING.md T6, ADR-0006): each is read as accepted and written back
//! to its own bytes, so that the fuzzer starts past refusals, and a change of the format
//! that leaves a seed behind fails here. The dictionary keeps step too: it opens a document
//! of the current format, and names every kind of node, each of which some seed holds.

use std::collections::BTreeSet;
use std::error::Error;
use std::path::Path;

use stampino_param::{FORMAT, Graph, Node, NodeId, canonical, read};

type BoxError = Box<dyn Error + Send + Sync>;

/// The seeds the repository holds; a count, so that losing them fails too.
const SEEDS: usize = 23;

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
const KINDS: [&str; 22] = [
    "Cylinder",
    "Union",
    "Extrusion",
    "Revolution",
    "CircularPattern",
    "Curve",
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
    "Tpms",
    "Blend",
    "Shell",
];

const fn kind(node: &Node) -> &'static str {
    match node {
        Node::Cylinder(_) => "Cylinder",
        Node::Union(_) => "Union",
        Node::Extrusion(_) => "Extrusion",
        Node::Revolution(_) => "Revolution",
        Node::CircularPattern(_) => "CircularPattern",
        Node::Curve(_) => "Curve",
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
        Node::Tpms(_) => "Tpms",
        Node::Blend(_) => "Blend",
        Node::Shell(_) => "Shell",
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
    let opening = format!("{{\"format\":{FORMAT},\"nodes\":[");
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
