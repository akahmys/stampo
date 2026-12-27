//! The shape instances a root reaches (ARCHITECTURE.md §6), a difference or an intersection
//! one solid: a union's operands and a composite's root at its own place, a pattern's copies
//! of its operand turned on about z, a transform's operand moved, as evaluation takes them
//! (ADR-0017).

use std::collections::BTreeSet;

use stampo::{Affine, Place, Placements};
use stampo_param::{Graph, GraphError, Joined, Node, NodeId, Placed, Role};

use crate::error::BrepError;

/// The most solids a B-rep is built of: 1024 blades are built in 3.0 s (2026-10-31) and
/// written in 2697.77 s, 4.7 GB and 985 MB of STEP, arris's writer integrating each face's
/// flux, in the dev profile (spike Q37, 2026-12-03): the heaviest write the limits admit, a
/// time accepted (ADR-0043).
pub(crate) const MAX_SOLIDS: usize = 1024;

/// A node placed: the node, and its place in the walk's table, `stampo`'s [`Placements`], so
/// that instances compare and order, and are placed, as evaluation's do.
pub(crate) type Instance = (NodeId, Place);

/// A pattern whose copies are still to be walked: the pattern, its place, its operand, its count, and the next copy.
struct Copies {
    pattern: NodeId,
    place: Place,
    operand: NodeId,
    count: u32,
    next: u32,
}

impl Copies {
    /// The next copy, with the pattern it names; None once all are taken.
    fn take(&mut self) -> Option<(Instance, NodeId)> {
        let k = self.next;
        if k >= self.count {
            return None;
        }
        self.next = k + 1;
        Some(((self.operand, self.place.turned(k, self.count)), self.pattern))
    }
}

/// The next instance to walk, with the pattern it names: the stack's last, else the last
/// pattern's next copy, a pattern whose copies are all taken dropped.
fn next(
    stack: &mut Vec<(Instance, NodeId)>,
    patterns: &mut Vec<Copies>,
) -> Option<(Instance, NodeId)> {
    if let Some(entry) = stack.pop() {
        return Some(entry);
    }
    while let Some(copies) = patterns.last_mut() {
        if let Some(entry) = copies.take() {
            return Some(entry);
        }
        patterns.pop();
    }
    None
}

/// The operands a transform or a linear pattern `instance` moves, each with the pattern it
/// names, `by` for a transform's: a transform's moved by its map; a linear pattern's copies,
/// the first last, so that it is walked first, each moved by k times the step, as
/// evaluation moves them (`stampo`'s `instance::parts`).
fn moved(
    graph: &Graph,
    (id, place): Instance,
    by: NodeId,
    placements: &mut Placements,
) -> Result<Vec<(Instance, NodeId)>, BrepError> {
    let node = graph.get(id)?;
    if let Node::Transform(t) = node {
        let moved = placements.moved(id, place, &Affine::of(graph, t)?)?;
        return Ok(vec![((t.operand(), moved), by)]);
    }
    let Node::LinearPattern(pattern) = node else {
        return Err(BrepError::Unsupported { node: id });
    };
    // Places are taken in the copies' order, as evaluation takes them, so that copies number
    // alike; then reversed, so that the stack walks the first first.
    let copies = placements.linear(graph, (id, pattern), place)?;
    Ok(copies.into_iter().rev().map(|copy| ((pattern.operand(), copy), id)).collect())
}

/// The shape instances `root` reaches, each once however often it is reached, ordered by
/// node, then by angle, then by general part, with the general parts they are placed by.
/// Walked with a stack, each entry carrying the nearest pattern above it, or the root, which
/// a count past [`MAX_SOLIDS`] names; a pattern's copies are taken one at a time, so that
/// what the walk holds is bounded by the graph, not by the copies.
pub(crate) fn instances(
    graph: &Graph,
    root: NodeId,
) -> Result<(BTreeSet<Instance>, Placements), BrepError> {
    let too_many = |node| BrepError::TooMany { node, limit: MAX_SOLIDS };
    let (mut shapes, mut seen, mut placements) =
        (BTreeSet::new(), BTreeSet::new(), Placements::new());
    let (mut stack, mut patterns) = (vec![((root, Place::ROOT), root)], Vec::new());
    while let Some(((id, place), by)) = next(&mut stack, &mut patterns) {
        if !seen.insert((id, place)) {
            continue;
        }
        match graph.get(id)?.role() {
            Role::Shape(_) | Role::Joined(Joined::Difference(_) | Joined::Intersection(_)) => {
                shapes.insert((id, place));
                if shapes.len() > MAX_SOLIDS {
                    return Err(too_many(by));
                }
            }
            Role::Placed(Placed::Union(union)) => {
                stack.extend(union.operands().iter().map(|o| ((*o, place), by)));
            }
            Role::Placed(Placed::Composite(composite)) => {
                let root = composite.root().ok_or(GraphError::UnknownNode(id))?;
                stack.push(((root, place), by));
            }
            Role::Placed(Placed::Transform(_) | Placed::LinearPattern(_)) => {
                stack.extend(moved(graph, (id, place), by, &mut placements)?);
            }
            Role::Placed(Placed::CircularPattern(pattern)) => {
                let count = graph.copies(id, pattern.count())?;
                let operand = pattern.operand();
                patterns.push(Copies { pattern: id, place, operand, count, next: 0 });
            }
            Role::Joined(Joined::Blend(_) | Joined::Chamfer(_))
            | Role::Meshed(_)
            | Role::Other(_) => {
                return Err(BrepError::Unsupported { node: id });
            }
        }
    }
    Ok((shapes, placements))
}
