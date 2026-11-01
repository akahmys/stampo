//! A difference as a solid (ARCHITECTURE.md §6): its first operand less its second, each a
//! shape or a difference, cut by arris. Each face keeps the name of the operand's face it is
//! a piece of: a face the cut left whole keeps its id, and a piece of one is recorded in the
//! cut's provenance as made from it.

use std::collections::BTreeMap;

use arris::Control;
use arris::ops::cut;
use arris::topo::provenance::Origin;
use arris::topo::{Body, EntityId, FaceId, Model};
use stampino_param::{Difference, Graph, Node, NodeId};

use crate::Labelled;
use crate::error::BrepError;
use crate::kernel::{self, Spec};

/// The most faces the shapes a B-rep's differences are cut from have between them, each
/// difference's counted once however often it is copied, since each is cut on its own: two
/// scrolls of a
/// 96-gon, 196 faces, were cut in 235 s, of a 48-gon, 98, in 65 s, of a 24-gon, 50, in
/// 21 s, the time near the square of the faces (the dev profile, a quiet machine,
/// 2026-11-01), and one, three and their union in 19.8 s and 62.0 s (2026-11-02); M1's
/// volute's three shapes have 55.
pub(crate) const MAX_CUT: usize = 200;

/// The faces and the points of the shapes the difference `node` is cut from, each counted
/// as often as it is reached, before any is built: [`BrepError::TooManyToCut`] past
/// [`MAX_CUT`] faces, each shape counted as one face at least, so that the walk stops within
/// 2 × [`MAX_CUT`] steps, and [`BrepError::Unsupported`] for an operand that is not a shape
/// or a difference.
// Bounded recursion: it counts each shape it reaches by `faces` and `points`, which call it
// again only for a difference, and it pushes no shape's operands.
pub(crate) fn counts(graph: &Graph, node: NodeId) -> Result<(usize, usize), BrepError> {
    let (mut faces, mut points) = (0_usize, 0_usize);
    let mut stack = vec![node];
    while let Some(id) = stack.pop() {
        match graph.get(id)? {
            Node::Difference(difference) => {
                stack.extend([difference.minus(), difference.from()]);
            }
            Node::Thickening(_)
            | Node::Cylinder(_)
            | Node::Extrusion(_)
            | Node::Revolution(_)
            | Node::Scroll(_) => {
                faces = faces.saturating_add(crate::faces(graph, id)?.max(1));
                points = points.saturating_add(crate::points(graph, id)?);
                if faces > MAX_CUT {
                    return Err(BrepError::TooManyToCut { node, limit: MAX_CUT });
                }
            }
            Node::Union(_)
            | Node::CircularPattern(_)
            | Node::Composite(_)
            | Node::Curve(_)
            | Node::Law(_)
            | Node::MeridionalMap(_)
            | Node::OnMap(_)
            | Node::Ruled(_)
            | Node::Parameter(_)
            | Node::Formula(_) => return Err(BrepError::Unsupported { node }),
        }
    }
    Ok((faces, points))
}

/// The ids of the faces of `body`, in its order.
fn ids(node: NodeId, m: &Model, body: Body) -> Result<Vec<FaceId>, BrepError> {
    Ok(m.faces(body).map_err(|e| kernel::refused(node, e))?.into_iter().map(|f| f.id).collect())
}

/// The difference `node` as a solid in millimetres, its lengths multiplied by `scale`, with
/// each face's name: its operands built apart, each checked fast, in a model of their own,
/// and cut there.
///
/// # Errors
///
/// The errors in building either operand, and arris's refusal of the cut,
/// [`BrepError::Kernel`].
// Bounded recursion: each operand is a shape or a difference of fewer shapes, at most
// [`MAX_CUT`] in all, counted by [`counts`] before any is built.
pub(crate) fn solid(
    graph: &Graph,
    node: NodeId,
    difference: &Difference,
    scale: f64,
) -> Result<Labelled, BrepError> {
    let (from, from_names) = crate::solid(graph, difference.from(), scale)?;
    let (minus, minus_names) = crate::solid(graph, difference.minus(), scale)?;
    let mut m = Model::default();
    let (a, b) = (from.build(node, &mut m)?, minus.build(node, &mut m)?);
    let mut names = BTreeMap::new();
    for (body, labels) in [(a, &from_names), (b, &minus_names)] {
        names.extend(ids(node, &m, body)?.into_iter().zip(labels.iter().copied()));
    }
    let (body, provenance) =
        cut(&mut m, a, b, &Control::NONE).map_err(|e| kernel::refused(node, e))?;
    // A piece of a face is recorded by its id, whichever way the solid uses it.
    let mut made = BTreeMap::new();
    for output in provenance.outputs() {
        if let EntityId::Face(piece) = output.id {
            let from = provenance.origins(output).into_iter().find_map(|(_, origin)| {
                let Origin::Entity(shape) = origin else { return None };
                let EntityId::Face(face) = shape.id else { return None };
                names.get(&face).copied()
            });
            if let Some(name) = from {
                made.entry(piece).or_insert(name);
            }
        }
    }
    let labels = ids(node, &m, body)?
        .into_iter()
        .map(|face| names.get(&face).or_else(|| made.get(&face)).copied())
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| kernel::refused(node, "a face of the cut from neither operand"))?;
    Ok((Spec::of_body(node, &m, body)?, labels))
}
