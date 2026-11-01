//! The shape instances a root reaches (ARCHITECTURE.md §6), a difference one solid: a
//! union's operands and a composite's root at its own angle, a pattern's copies of its operand at theirs, as
//! evaluation takes them (ADR-0017).

use std::collections::BTreeSet;

use stampino_param::{Graph, GraphError, Node, NodeId};

use crate::error::BrepError;

/// The most solids a B-rep is built of: 1024 blades are built in 3.0 s and written in
/// 1556 s, 2.69 GB and 550 MB of STEP, arris's writer integrating each solid's volume, about
/// 1.4 s a blade in the dev profile and in a release build alike (measured 2026-10-31 on a
/// quiet machine): what writing costs is open (ROADMAP.md, ADR-0030).
pub(crate) const MAX_SOLIDS: usize = 1024;

/// A node turned about z: the node, and the angle's bits, so that instances compare and
/// order as evaluation's do.
pub(crate) type Instance = (NodeId, u64);

/// The shape instances `root` reaches, each once however often it is reached, ordered by
/// node and then by angle. Walked with a stack, each entry carrying the nearest pattern
/// above it, or the root, which a count past [`MAX_SOLIDS`] names.
pub(crate) fn instances(graph: &Graph, root: NodeId) -> Result<BTreeSet<Instance>, BrepError> {
    let too_many = |node| BrepError::TooMany { node, limit: MAX_SOLIDS };
    let (mut shapes, mut seen) = (BTreeSet::new(), BTreeSet::new());
    let mut stack = vec![((root, 0.0_f64.to_bits()), root)];
    while let Some(((id, bits), by)) = stack.pop() {
        if !seen.insert((id, bits)) {
            continue;
        }
        match graph.get(id)? {
            Node::Thickening(_)
            | Node::Cylinder(_)
            | Node::Extrusion(_)
            | Node::Revolution(_)
            | Node::Scroll(_)
            | Node::Difference(_) => {
                shapes.insert((id, bits));
                if shapes.len() > MAX_SOLIDS {
                    return Err(too_many(by));
                }
            }
            Node::Union(union) => stack.extend(union.operands().iter().map(|o| ((*o, bits), by))),
            Node::Composite(composite) => {
                stack.push(((composite.root().ok_or(GraphError::UnknownNode(id))?, bits), by));
            }
            Node::CircularPattern(pattern) => {
                let count = graph.copies(id, pattern.count())?;
                // Each copy is at an angle of its own, so reaches a shape instance of its own.
                if usize::try_from(count).map_or(true, |n| n > MAX_SOLIDS) {
                    return Err(too_many(id));
                }
                let angle = f64::from_bits(bits);
                stack.extend((0..count).map(|k| {
                    ((pattern.operand(), stampino::copy_angle(angle, k, count).to_bits()), id)
                }));
            }
            Node::Curve(_)
            | Node::Law(_)
            | Node::MeridionalMap(_)
            | Node::OnMap(_)
            | Node::Ruled(_)
            | Node::Parameter(_)
            | Node::Formula(_) => return Err(BrepError::Unsupported { node: id }),
        }
    }
    Ok(shapes)
}
