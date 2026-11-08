//! The shape instances a root reaches (ARCHITECTURE.md §6), a difference or an intersection
//! one solid: a union's operands and a composite's root at its own place, a pattern's copies
//! of its operand turned on about z, a transform's operand moved, as evaluation takes them
//! (ADR-0017).

use std::collections::BTreeSet;

use stampino::{Affine, Placements};
use stampino_param::{Graph, GraphError, Node, NodeId};

use crate::error::BrepError;

/// The most solids a B-rep is built of: 1024 blades are built in 3.0 s and written in
/// 1556 s, 2.69 GB and 550 MB of STEP, arris's writer integrating each solid's volume, about
/// 1.4 s a blade in the dev profile and in a release build alike (measured 2026-10-31 on a
/// quiet machine): what writing costs is open (ROADMAP.md, ADR-0030).
pub(crate) const MAX_SOLIDS: usize = 1024;

/// A node placed: the node, its angle about z's bits, and the row of its general part in
/// the walk's table, `stampino`'s [`Placements`], 0 for none, so that instances compare and
/// order, and are placed, as evaluation's do.
pub(crate) type Instance = (NodeId, u64, u32);

/// A pattern whose copies are still to be walked: the pattern, its angle's bits and row, its
/// operand, its count, and the next copy.
struct Copies {
    pattern: NodeId,
    bits: u64,
    row: u32,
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
        let angle = stampino::copy_angle(f64::from_bits(self.bits), k, self.count);
        Some(((self.operand, angle.to_bits(), self.row), self.pattern))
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
/// evaluation moves them (`stampino`'s `instance::parts`).
fn moved(
    graph: &Graph,
    (id, bits, row): Instance,
    by: NodeId,
    placements: &mut Placements,
) -> Result<Vec<(Instance, NodeId)>, BrepError> {
    let angle = f64::from_bits(bits);
    let node = graph.get(id)?;
    if let Node::Transform(t) = node {
        let moved = placements.moved(id, angle, row, &Affine::of(graph, t)?)?;
        return Ok(vec![((t.operand(), 0.0_f64.to_bits(), moved), by)]);
    }
    let Node::LinearPattern(pattern) = node else {
        return Err(BrepError::Unsupported { node: id });
    };
    let (count, [x, y, z]) = (graph.copies(id, pattern.count())?, pattern.step());
    let step = [graph.number(x)?, graph.number(y)?, graph.number(z)?];
    let mut out = Vec::new();
    // Rows are taken in the copies' order, as evaluation takes them, so that copies number
    // alike; then reversed, so that the stack walks the first first.
    for k in 0..count {
        let moved = Affine::translation(step.map(|e| f64::from(k) * e));
        let moved = placements.moved(id, angle, row, &moved)?;
        out.push(((pattern.operand(), 0.0_f64.to_bits(), moved), id));
    }
    out.reverse();
    Ok(out)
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
    let (mut stack, mut patterns) = (vec![((root, 0.0_f64.to_bits(), 0), root)], Vec::new());
    while let Some(((id, bits, row), by)) = next(&mut stack, &mut patterns) {
        if !seen.insert((id, bits, row)) {
            continue;
        }
        match graph.get(id)? {
            Node::Thickening(_)
            | Node::Cylinder(_)
            | Node::Extrusion(_)
            | Node::Revolution(_)
            | Node::Scroll(_)
            | Node::Difference(_)
            | Node::Intersection(_) => {
                shapes.insert((id, bits, row));
                if shapes.len() > MAX_SOLIDS {
                    return Err(too_many(by));
                }
            }
            Node::Union(union) => {
                stack.extend(union.operands().iter().map(|o| ((*o, bits, row), by)));
            }
            Node::Composite(composite) => {
                let root = composite.root().ok_or(GraphError::UnknownNode(id))?;
                stack.push(((root, bits, row), by));
            }
            Node::Transform(_) | Node::LinearPattern(_) => {
                stack.extend(moved(graph, (id, bits, row), by, &mut placements)?);
            }
            Node::CircularPattern(pattern) => {
                let count = graph.copies(id, pattern.count())?;
                let operand = pattern.operand();
                patterns.push(Copies { pattern: id, bits, row, operand, count, next: 0 });
            }
            Node::Curve(_)
            | Node::Law(_)
            | Node::MeridionalMap(_)
            | Node::OnMap(_)
            | Node::Ruled(_)
            | Node::Parameter(_)
            | Node::Formula(_)
            | Node::Tpms(_) => return Err(BrepError::Unsupported { node: id }),
        }
    }
    Ok((shapes, placements))
}
