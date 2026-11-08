//! The shape instances a root reaches (ARCHITECTURE.md §6), a difference or an intersection
//! one solid: a union's operands and a composite's root at its own place, a pattern's copies
//! of its operand turned on about z, a transform's operand moved, as evaluation takes them
//! (ADR-0017).

use std::collections::{BTreeMap, BTreeSet};

use stampino::Affine;
use stampino_param::{Graph, GraphError, Node, NodeId};

use crate::error::BrepError;

/// The most solids a B-rep is built of: 1024 blades are built in 3.0 s and written in
/// 1556 s, 2.69 GB and 550 MB of STEP, arris's writer integrating each solid's volume, about
/// 1.4 s a blade in the dev profile and in a release build alike (measured 2026-10-31 on a
/// quiet machine): what writing costs is open (ROADMAP.md, ADR-0030).
pub(crate) const MAX_SOLIDS: usize = 1024;

/// The most general parts the walk keeps, as evaluation's (`stampino`'s `instance.rs`,
/// ADR-0017).
const MAX_PLACEMENTS: u32 = 1 << 20;

/// A node placed: the node, its angle about z's bits, and the row of its general part in
/// the walk's table, 0 for none, so that instances compare and order as evaluation's do.
pub(crate) type Instance = (NodeId, u64, u32);

/// The general parts the walk reached, each once by its bits, row 0 the identity.
pub(crate) struct Placements {
    rows: Vec<Affine>,
    numbers: BTreeMap<[u64; 13], u32>,
}

impl Placements {
    fn new() -> Self {
        Self {
            rows: vec![Affine::IDENTITY],
            numbers: BTreeMap::from([(Affine::IDENTITY.bits(), 0)]),
        }
    }

    /// The general part of row `row`, none for row 0.
    pub(crate) fn general(&self, node: NodeId, row: u32) -> Result<Option<Affine>, BrepError> {
        if row == 0 {
            return Ok(None);
        }
        let index = usize::try_from(row).map_err(|_| GraphError::UnknownNode(node))?;
        Ok(Some(*self.rows.get(index).ok_or(GraphError::UnknownNode(node))?))
    }

    /// The row of G · Rz(α) · T, G the general part of `row`, α the angle of `bits`, T the
    /// transform `node`'s map.
    fn moved(
        &mut self,
        graph: &Graph,
        node: NodeId,
        bits: u64,
        row: u32,
    ) -> Result<u32, BrepError> {
        let Node::Transform(t) = graph.get(node)? else {
            return Err(BrepError::Unsupported { node });
        };
        let g = self.general(node, row)?.unwrap_or(Affine::IDENTITY);
        let next = g.then(f64::from_bits(bits), &Affine::of(graph, t)?);
        let key = next.bits();
        if let Some(row) = self.numbers.get(&key) {
            return Ok(*row);
        }
        let row = u32::try_from(self.rows.len()).unwrap_or(u32::MAX);
        if row > MAX_PLACEMENTS {
            return Err(
                stampino::EvalError::TooManyPlacements { node, most: MAX_PLACEMENTS }.into()
            );
        }
        self.rows.push(next);
        self.numbers.insert(key, row);
        Ok(row)
    }
}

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
    let mut stack = vec![((root, 0.0_f64.to_bits(), 0), root)];
    let mut patterns: Vec<Copies> = Vec::new();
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
            Node::Transform(t) => {
                let moved = placements.moved(graph, id, bits, row)?;
                stack.push(((t.operand(), 0.0_f64.to_bits(), moved), by));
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
