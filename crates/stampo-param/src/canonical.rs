//! The canonical serialization of a graph and its hash (ARCHITECTURE.md §4.4, ADR-0014).
//!
//! Only the nodes the root reaches are written, numbered afresh in the order a depth-first
//! walk finishes them, operands in their order, so the root is last. Nodes alike in kind,
//! parameters and canonical operands are written once. A float is written as the hex of its
//! bits, −0 as +0, so that its notation is stampo's own. The format is JSON, carrying its
//! version.

use std::collections::BTreeMap;

use serde::{Serialize, Serializer};
use sha2::{Digest, Sha256};

use crate::error::GraphError;
use crate::graph::{Graph, NodeId};
use crate::node::Node;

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

/// The whole serialization: the format's version, then the nodes, the root last.
#[derive(Serialize)]
struct Document {
    format: u32,
    nodes: Vec<Entry>,
}

/// One node as written, its operands by their canonical numbers.
#[derive(Serialize)]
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
    use super::{canonical, graph_hash};
    use crate::error::GraphError;
    use crate::graph::Graph;
    use crate::node::{Cylinder, Extrusion, Node, Union};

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
}
