//! The shape instances a root reaches (ARCHITECTURE.md §6), a difference or an intersection
//! one solid: a union's operands and a composite's root at its own place, a pattern's copies
//! of its operand turned on about z, a transform's operand moved, as evaluation takes them
//! (ADR-0017).

use std::collections::BTreeSet;

use stampo::internal::{Place, Placements};
use stampo_param::internal::{Joined, Placed, Role};
use stampo_param::{Graph, NodeId};

use crate::error::BrepError;

/// The most solids a B-rep is built of: 1024 blades are built in 3.0 s (2026-10-31) and
/// written in 2697.77 s, 4.7 GB and 985 MB of STEP, arris's writer integrating each face's
/// flux, in the dev profile (spike Q37, 2026-12-03): the heaviest write the limits admit, a
/// time accepted (ADR-0043).
pub(crate) const MAX_SOLIDS: usize = 1024;

/// A node placed: the node, and its place in the walk's table, `stampo`'s [`Placements`], so
/// that instances compare and order, and are placed, as evaluation's do.
pub(crate) type Instance = (NodeId, Place);

/// The shape instances `root` reaches, each once however often it is reached, ordered by
/// node, then by angle, then by general part, with the general parts they are placed by.
/// Walked depth first, a node's parts in their order, as evaluation takes them
/// ([`Placements::parts`]), each node's under the nearest pattern above it, or the root,
/// which a count past [`MAX_SOLIDS`] names; a circular pattern's copies are taken one at a
/// time, so that what the walk holds is bounded by the graph, not by them.
pub(crate) fn instances(
    graph: &Graph,
    root: NodeId,
) -> Result<(BTreeSet<Instance>, Placements), BrepError> {
    let (mut shapes, mut placements) = (BTreeSet::new(), Placements::new());
    let mut seen = BTreeSet::new();
    let once: Box<dyn Iterator<Item = Instance>> = Box::new(std::iter::once((root, Place::ROOT)));
    let mut stack = vec![(once, root)];
    while let Some((below, by)) = stack.last_mut() {
        let by = *by;
        let Some((id, place)) = below.next() else {
            stack.pop();
            continue;
        };
        if !seen.insert((id, place)) {
            continue;
        }
        let by = match graph.get(id)?.role() {
            Role::Shape(_) | Role::Joined(Joined::Difference(_) | Joined::Intersection(_)) => {
                shapes.insert((id, place));
                if shapes.len() > MAX_SOLIDS {
                    return Err(BrepError::TooMany { node: by, limit: MAX_SOLIDS });
                }
                continue;
            }
            Role::Placed(Placed::CircularPattern(_) | Placed::LinearPattern(_)) => id,
            Role::Placed(Placed::Union(_) | Placed::Composite(_) | Placed::Transform(_)) => by,
            Role::Joined(Joined::Blend(_) | Joined::Chamfer(_))
            | Role::Meshed(_)
            | Role::Other(_) => return Err(BrepError::Unsupported { node: id }),
        };
        stack.push((placements.parts(graph, id, place)?, by));
    }
    Ok((shapes, placements))
}
