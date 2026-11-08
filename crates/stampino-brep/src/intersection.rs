//! An intersection as a solid (ARCHITECTURE.md §6): what its two operands, each a shape, a
//! difference or an intersection, have in common, by arris's `common`. Each face keeps the
//! name of the operand's face it is a piece of, as a difference's does. Solids apart, or
//! touching on a face alone, have nothing in common, and arris refuses them
//! (ADR-0030).

use arris::ops::common;
use stampino_param::{Graph, Intersection, NodeId};

use crate::Labelled;
use crate::difference;
use crate::error::BrepError;

/// The most faces the shapes a B-rep's intersections are made from have between them, and
/// a difference's with an intersection among it, each counted once however often it is
/// copied: arris's `common` of two scrolls of a 24-gon, one inside the other, 52 faces, took
/// 688.79 s and 15 MB in the dev profile (`scripts/audit/timed.py`, loads 2.11 and 2.26 at
/// the start, 2026-11-08), some thirty times their cut's 21 s at 50 (`difference::MAX_CUT`);
/// a blade and a cylinder, 45 faces, 50.091 s (Q11's spike, ADR-0030).
pub(crate) const MAX_COMMON: usize = 52;

/// The intersection `node` as a solid in millimetres, its lengths multiplied by `scale`,
/// with each face's name: its operands built apart, each checked fast, in a model of their
/// own, and intersected there.
///
/// # Errors
///
/// The errors in building either operand, and arris's refusal of the intersection,
/// [`BrepError::Kernel`]: for operands with nothing in common among others.
pub(crate) fn solid(
    graph: &Graph,
    node: NodeId,
    intersection: &Intersection,
    scale: f64,
) -> Result<Labelled, BrepError> {
    difference::joined(graph, node, intersection.operands(), scale, common)
}
