//! The canonical serialization of a graph and its hash (ARCHITECTURE.md §4.4, ADR-0014).
//!
//! Only the nodes the root reaches are written, numbered afresh in the order a depth-first
//! walk finishes them, operands in their order, so the root is last. Nodes alike in kind,
//! parameters and canonical operands are written once. A float is written as the hex of its
//! bits, −0 as +0, so that its notation is stampo's own. The format is JSON, carrying its
//! version.

use std::collections::BTreeMap;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};

use crate::error::GraphError;
use crate::graph::{Graph, NodeId};
use crate::node::{CircularPattern, Cylinder, Extrusion, Node, Revolution, Union};

/// The version of the canonical format. A change of the format raises it.
pub const FORMAT: u32 = 1;

/// The canonical serialization of the nodes `root` reaches in `graph`.
///
/// # Errors
///
/// [`GraphError::UnknownNode`] if `graph` holds no node `root`;
/// [`GraphError::Serialization`] if the JSON writer fails.
pub fn canonical(graph: &Graph, root: NodeId) -> Result<Vec<u8>, GraphError> {
    let nodes = canonical_nodes(graph, root)?;
    to_json(&Document { format: FORMAT, nodes })
}

/// The SHA-256 of [`canonical`]: the same for every graph that serializes alike.
///
/// # Errors
///
/// Those of [`canonical`].
pub fn graph_hash(graph: &Graph, root: NodeId) -> Result<[u8; 32], GraphError> {
    Ok(Sha256::digest(canonical(graph, root)?).into())
}

/// Reads a graph in the canonical format, untrusted: its root is its last node. Every node
/// is checked as [`Graph::add`] checks it, so an operand must come before its user. A
/// serialization need not be canonical to be read; written again, it is.
///
/// # Errors
///
/// [`GraphError::Deserialization`] if the bytes are not the format's JSON, a field is
/// unknown or a float is not the hex of 64 bits; [`GraphError::UnsupportedFormat`] for
/// another version; [`GraphError::NoNodes`] for no node; any error of [`Graph::add`].
pub fn read(bytes: &[u8]) -> Result<(Graph, NodeId), GraphError> {
    let document: Document = serde_json::from_slice(bytes)
        .map_err(|e| GraphError::Deserialization { message: e.to_string() })?;
    if document.format != FORMAT {
        return Err(GraphError::UnsupportedFormat { found: document.format, supported: FORMAT });
    }
    let mut graph = Graph::new();
    let mut root = Err(GraphError::NoNodes);
    for entry in document.nodes {
        root = Ok(graph.add(node(entry))?);
    }
    Ok((graph, root?))
}

/// The node an entry describes, its operands' numbers taken as ids: nodes are added in the
/// entries' order, so number k is the k-th node added.
fn node(entry: Entry) -> Node {
    let profile = |p: Vec<[Bits; 2]>| p.into_iter().map(|v| v.map(|b| b.0)).collect();
    match entry {
        Entry::Cylinder { radius, z_min, z_max } => {
            Node::Cylinder(Cylinder::new(radius.0, z_min.0, z_max.0))
        }
        Entry::Union { operands } => {
            Node::Union(Union::new(operands.into_iter().map(NodeId::from_index).collect()))
        }
        Entry::Extrusion { profile: p, z_min, z_max } => {
            Node::Extrusion(Extrusion::new(profile(p), z_min.0, z_max.0))
        }
        Entry::Revolution { profile: p } => Node::Revolution(Revolution::new(profile(p))),
        Entry::CircularPattern { operand, count } => {
            Node::CircularPattern(CircularPattern::new(NodeId::from_index(operand), count))
        }
    }
}

/// The whole serialization: the format's version, then the nodes, the root last.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    format: u32,
    nodes: Vec<Entry>,
}

/// One node as written, its operands by their canonical numbers.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Entry {
    Cylinder { radius: Bits, z_min: Bits, z_max: Bits },
    Union { operands: Vec<u32> },
    Extrusion { profile: Vec<[Bits; 2]>, z_min: Bits, z_max: Bits },
    Revolution { profile: Vec<[Bits; 2]> },
    CircularPattern { operand: u32, count: u32 },
}

/// A float written as the hex of its bits, −0 as +0.
#[derive(Clone, Copy)]
struct Bits(f64);

impl Serialize for Bits {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let value = if self.0 == 0.0 { 0.0 } else { self.0 };
        serializer.serialize_str(&format!("0x{:016x}", value.to_bits()))
    }
}

impl<'de> Deserialize<'de> for Bits {
    /// Reads `0x` and sixteen lower-case hex digits, the notation [`Bits`] writes.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let digits = text
            .strip_prefix("0x")
            .filter(|d| d.len() == 16 && d.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')))
            .ok_or_else(|| D::Error::custom(format!("{text:?} is not 0x and 16 hex digits")))?;
        let bits = u64::from_str_radix(digits, 16).map_err(D::Error::custom)?;
        Ok(Self(f64::from_bits(bits)))
    }
}

fn to_json<T: Serialize>(value: &T) -> Result<Vec<u8>, GraphError> {
    serde_json::to_vec(value).map_err(|e| GraphError::Serialization { message: e.to_string() })
}

/// The nodes `root` reaches, in canonical order, each written once.
fn canonical_nodes(graph: &Graph, root: NodeId) -> Result<Vec<Entry>, GraphError> {
    let mut number: BTreeMap<NodeId, u32> = BTreeMap::new();
    let mut written: BTreeMap<Vec<u8>, u32> = BTreeMap::new();
    let mut entries = Vec::new();
    // A node is pushed unexpanded, then again expanded above its operands, so that it is
    // written once they all have their numbers.
    let mut stack = vec![(root, false)];
    while let Some((id, expanded)) = stack.pop() {
        if number.contains_key(&id) {
            continue;
        }
        let node = graph.get(id)?;
        if !expanded {
            stack.push((id, true));
            stack.extend(node.operands().iter().rev().map(|operand| (*operand, false)));
            continue;
        }
        let entry = entry(node, &number)?;
        let key = to_json(&entry)?;
        let next = u32::try_from(entries.len()).map_err(|_| GraphError::Full)?;
        let n = *written.entry(key).or_insert(next);
        if n == next {
            entries.push(entry);
        }
        number.insert(id, n);
    }
    Ok(entries)
}

/// `node` as written, its operands numbered by `number`.
fn entry(node: &Node, number: &BTreeMap<NodeId, u32>) -> Result<Entry, GraphError> {
    let numbered = |id: &NodeId| number.get(id).copied().ok_or(GraphError::UnknownNode(*id));
    let profile = |p: &[[f64; 2]]| p.iter().map(|v| v.map(Bits)).collect();
    Ok(match node {
        Node::Cylinder(c) => Entry::Cylinder {
            radius: Bits(c.radius()),
            z_min: Bits(c.z_min()),
            z_max: Bits(c.z_max()),
        },
        Node::Union(u) => {
            Entry::Union { operands: u.operands().iter().map(numbered).collect::<Result<_, _>>()? }
        }
        Node::Extrusion(e) => Entry::Extrusion {
            profile: profile(e.profile()),
            z_min: Bits(e.z_min()),
            z_max: Bits(e.z_max()),
        },
        Node::Revolution(r) => Entry::Revolution { profile: profile(r.profile()) },
        Node::CircularPattern(p) => {
            Entry::CircularPattern { operand: numbered(&p.operand())?, count: p.count() }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{FORMAT, canonical, graph_hash, read};
    use crate::error::GraphError;
    use crate::error::Requirement;
    use crate::graph::Graph;
    use crate::graph::NodeId;
    use crate::node::{CircularPattern, Cylinder, Extrusion, Node, Revolution, Union};

    fn cylinder(radius: f64, z_min: f64, z_max: f64) -> Node {
        Node::Cylinder(Cylinder::new(radius, z_min, z_max))
    }

    #[test]
    fn the_order_nodes_were_added_in_and_unreached_nodes_do_not_count() -> Result<(), GraphError> {
        let mut first = Graph::new();
        let a = first.add(cylinder(1.0, 0.0, 2.0))?;
        let b = first.add(cylinder(3.0, 1.0, 4.0))?;
        let root = first.add(Node::Union(Union::new(vec![a, b])))?;

        let mut second = Graph::new();
        second.add(cylinder(9.0, 0.0, 1.0))?;
        let b2 = second.add(cylinder(3.0, 1.0, 4.0))?;
        let a2 = second.add(cylinder(1.0, 0.0, 2.0))?;
        let root2 = second.add(Node::Union(Union::new(vec![a2, b2])))?;

        assert_eq!(canonical(&first, root)?, canonical(&second, root2)?);
        assert_eq!(graph_hash(&first, root)?, graph_hash(&second, root2)?);
        Ok(())
    }

    #[test]
    fn alike_nodes_are_written_once() -> Result<(), GraphError> {
        let mut graph = Graph::new();
        let a = graph.add(cylinder(1.0, 0.0, 2.0))?;
        let b = graph.add(cylinder(1.0, 0.0, 2.0))?;
        let twice = graph.add(Node::Union(Union::new(vec![a, b])))?;
        let same = graph.add(Node::Union(Union::new(vec![a, a])))?;
        assert_eq!(canonical(&graph, twice)?, canonical(&graph, same)?);
        Ok(())
    }

    #[test]
    fn minus_zero_is_written_as_zero() -> Result<(), GraphError> {
        let mut graph = Graph::new();
        let plus = graph.add(cylinder(1.0, 0.0, 2.0))?;
        let minus = graph.add(cylinder(1.0, -0.0, 2.0))?;
        assert_eq!(canonical(&graph, plus)?, canonical(&graph, minus)?);
        Ok(())
    }

    #[test]
    fn one_ulp_or_another_kind_changes_the_hash() -> Result<(), GraphError> {
        let mut graph = Graph::new();
        let a = graph.add(cylinder(1.0, 0.0, 2.0))?;
        let b = graph.add(cylinder(f64::from_bits(1.0_f64.to_bits() + 1), 0.0, 2.0))?;
        assert_ne!(graph_hash(&graph, a)?, graph_hash(&graph, b)?);
        let square = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]];
        let e = graph.add(Node::Extrusion(Extrusion::new(square, 0.0, 2.0)))?;
        let t = graph.add(Node::Revolution(crate::node::Revolution::new(vec![
            [0.0, 0.0],
            [1.0, 0.0],
            [1.0, 1.0],
        ])))?;
        assert_ne!(graph_hash(&graph, e)?, graph_hash(&graph, t)?);
        Ok(())
    }

    #[test]
    fn a_cylinder_is_written_out_so() -> Result<(), GraphError> {
        let mut graph = Graph::new();
        let a = graph.add(cylinder(1.0, -0.0, 2.0))?;
        let want = concat!(
            r#"{"format":1,"nodes":[{"Cylinder":{"radius":"0x3ff0000000000000","#,
            r#""z_min":"0x0000000000000000","z_max":"0x4000000000000000"}}]}"#,
        );
        assert_eq!(String::from_utf8_lossy(&canonical(&graph, a)?), want);
        Ok(())
    }

    /// A graph of every kind of node, a node used twice and one not reached.
    fn every_kind() -> Result<(Graph, NodeId), GraphError> {
        let mut graph = Graph::new();
        graph.add(cylinder(9.0, 0.0, 1.0))?;
        let hub = graph.add(Node::Revolution(Revolution::new(vec![
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 2.0],
        ])))?;
        let blade = graph.add(Node::Extrusion(Extrusion::new(
            vec![[4.0, 0.0], [9.0, 0.5], [9.0, 1.0]],
            -0.0,
            3.0,
        )))?;
        let blades = graph.add(Node::CircularPattern(CircularPattern::new(blade, 7)))?;
        let shaft = graph.add(cylinder(1.0, -2.0, 5.0))?;
        let root = graph.add(Node::Union(Union::new(vec![hub, blades, shaft, blades])))?;
        Ok((graph, root))
    }

    fn as_bytes(json: &str) -> Vec<u8> {
        json.as_bytes().to_vec()
    }

    #[test]
    fn a_graph_read_back_writes_the_same_bytes() -> Result<(), GraphError> {
        let (graph, root) = every_kind()?;
        let bytes = canonical(&graph, root)?;
        let (read_back, read_root) = read(&bytes)?;
        assert_eq!(canonical(&read_back, read_root)?, bytes);
        Ok(())
    }

    #[test]
    fn a_serialization_not_canonical_is_read_and_written_canonically() -> Result<(), GraphError> {
        let z = "0x0000000000000000";
        let one = "0x3ff0000000000000";
        let json = format!(
            r#"{{"format":{FORMAT},"nodes":[{{"Cylinder":{{"radius":"{one}","z_min":"0x8000000000000000","z_max":"{one}"}}}},{{"Cylinder":{{"radius":"{one}","z_min":"{z}","z_max":"{one}"}}}},{{"Union":{{"operands":[0,1]}}}}]}}"#
        );
        let (graph, root) = read(json.as_bytes())?;
        let mut alike = Graph::new();
        let a = alike.add(cylinder(1.0, 0.0, 1.0))?;
        let twice = alike.add(Node::Union(Union::new(vec![a, a])))?;
        assert_eq!(canonical(&graph, root)?, canonical(&alike, twice)?);
        Ok(())
    }

    #[test]
    fn what_is_not_the_format_is_refused_by_name() {
        let one = "0x3ff0000000000000";
        let cylinder = |radius: &str| {
            format!(
                r#"{{"Cylinder":{{"radius":"{radius}","z_min":"0x0000000000000000","z_max":"{one}"}}}}"#
            )
        };
        let doc = |nodes: &str| as_bytes(&format!(r#"{{"format":{FORMAT},"nodes":[{nodes}]}}"#));
        let deserialization = |r: Result<(Graph, NodeId), GraphError>| {
            matches!(r, Err(GraphError::Deserialization { .. }))
        };
        assert!(deserialization(read(b"not json")));
        assert!(deserialization(read(&doc(&cylinder("0x3FF0000000000000")))), "upper case");
        assert!(deserialization(read(&doc(&cylinder("0x3ff00000000000")))), "14 digits");
        assert!(deserialization(read(&doc(&cylinder("+x3ff0000000000000")))), "no 0x");
        assert!(deserialization(read(&doc(&cylinder("1.0")))), "a decimal");
        let extra = r#"{"Union":{"operands":[0,0],"extra":1}}"#;
        assert!(
            deserialization(read(&doc(&format!("{},{extra}", cylinder(one))))),
            "an unknown field"
        );
        assert!(
            deserialization(read(&doc(r#"{"Sphere":{"radius":"0x3ff0000000000000"}}"#))),
            "an unknown kind"
        );
        assert!(
            deserialization(read(&as_bytes(r#"{"format":1,"nodes":[],"root":0}"#))),
            "an unknown top field"
        );
        assert_eq!(
            read(&as_bytes(r#"{"format":2,"nodes":[]}"#)).err(),
            Some(GraphError::UnsupportedFormat { found: 2, supported: FORMAT }),
        );
        assert_eq!(read(&doc("")).err(), Some(GraphError::NoNodes));
    }

    #[test]
    fn every_node_read_is_checked_as_when_added() {
        let doc = |nodes: &str| format!(r#"{{"format":{FORMAT},"nodes":[{nodes}]}}"#);
        let negative = r#"{"Cylinder":{"radius":"0xbff0000000000000","z_min":"0x0000000000000000","z_max":"0x3ff0000000000000"}}"#;
        assert_eq!(
            read(doc(negative).as_bytes()).err(),
            Some(GraphError::InvalidParameter {
                node: NodeId::from_index(0),
                parameter: "radius",
                requirement: Requirement::Positive,
            }),
        );
        let forward = r#"{"CircularPattern":{"operand":0,"count":3}}"#;
        assert_eq!(
            read(doc(forward).as_bytes()).err(),
            Some(GraphError::UnknownOperand {
                node: NodeId::from_index(0),
                operand: NodeId::from_index(0)
            }),
        );
    }
}
