//! A difference as a solid (ARCHITECTURE.md §6): its first operand less its second, each a
//! shape, a difference or an intersection, cut by arris. Each face keeps the name of the
//! operand's face it is a piece of: a face the cut left whole keeps its id, and a piece of
//! one is recorded in the cut's provenance as made from it. The faces of a difference's and
//! an intersection's shapes are counted here, before any is built.

use std::collections::BTreeMap;

use arris::Control;
use arris::ops::cut;
use arris::topo::{Body, Model, Provenance};
use stampino_param::{Difference, Graph, Node, NodeId};

use crate::Labelled;
use crate::error::BrepError;
use crate::intersection::MAX_COMMON;
use crate::kernel::{self, Spec};

/// The most faces the shapes a B-rep's differences are cut from have between them, each
/// difference's counted once however often it is copied, since each is cut on its own: two
/// scrolls of a
/// 96-gon, 196 faces, were cut in 235 s, of a 48-gon, 98, in 65 s, of a 24-gon, 50, in
/// 21 s, the time near the square of the faces (the dev profile, a quiet machine,
/// 2026-11-01), and one, three and their union in 19.8 s and 62.0 s (2026-11-02); M1's
/// volute's three shapes have 55.
pub(crate) const MAX_CUT: usize = 200;

/// What a difference or an intersection is made from, counted before any of it is built.
#[derive(Clone, Copy)]
pub(crate) struct Counts {
    /// Its shapes' faces, each shape counted as often as it is reached.
    pub(crate) faces: usize,
    /// The points its shapes' faces are fitted through.
    pub(crate) points: usize,
    /// Whether an intersection is among it, itself included: its faces are then held to
    /// [`MAX_COMMON`], not [`MAX_CUT`].
    pub(crate) common: bool,
}

impl Counts {
    /// The most faces it may have: [`MAX_COMMON`] with an intersection among it.
    pub(crate) const fn limit(self) -> usize {
        if self.common { MAX_COMMON } else { MAX_CUT }
    }
}

/// The faces and the points of the shapes the difference or intersection `node` is made
/// from, each counted as often as it is reached, before any is built:
/// [`BrepError::TooManyToCut`] past [`MAX_CUT`] faces, or past [`MAX_COMMON`] once an
/// intersection is met, each shape counted as one face at least, so that the walk stops
/// within 2 × [`MAX_CUT`] steps, and [`BrepError::Unsupported`] for an operand that is not
/// a shape, a difference or an intersection.
// Bounded recursion: it counts each shape it reaches by `faces` and `points`, which call it
// again only for a difference or an intersection, and it pushes no shape's operands.
pub(crate) fn counts(graph: &Graph, node: NodeId) -> Result<Counts, BrepError> {
    let mut counts = Counts { faces: 0, points: 0, common: false };
    let mut stack = vec![node];
    while let Some(id) = stack.pop() {
        match graph.get(id)? {
            Node::Difference(difference) => {
                stack.extend([difference.minus(), difference.from()]);
            }
            Node::Intersection(intersection) => {
                counts.common = true;
                stack.extend(intersection.operands().into_iter().rev());
            }
            Node::Thickening(_)
            | Node::Cylinder(_)
            | Node::Extrusion(_)
            | Node::Revolution(_)
            | Node::Scroll(_) => {
                counts.faces = counts.faces.saturating_add(crate::faces(graph, id)?.max(1));
                counts.points = counts.points.saturating_add(crate::points(graph, id)?);
            }
            Node::Union(_)
            | Node::CircularPattern(_)
            | Node::LinearPattern(_)
            | Node::Composite(_)
            | Node::Curve(_)
            | Node::Law(_)
            | Node::MeridionalMap(_)
            | Node::OnMap(_)
            | Node::Ruled(_)
            | Node::Parameter(_)
            | Node::Formula(_)
            | Node::Transform(_)
            | Node::Tpms(_)
            | Node::Blend(_)
            | Node::Shell(_) => return Err(BrepError::Unsupported { node }),
        }
        if counts.faces > counts.limit() {
            return Err(BrepError::TooManyToCut { node, limit: counts.limit() });
        }
    }
    Ok(counts)
}

/// The difference `node` as a solid in millimetres, its lengths multiplied by `scale`, with
/// each face's name: its operands built apart, each checked fast, in a model of their own,
/// and cut there.
///
/// # Errors
///
/// The errors in building either operand, and arris's refusal of the cut,
/// [`BrepError::Kernel`].
pub(crate) fn solid(
    graph: &Graph,
    node: NodeId,
    difference: &Difference,
    scale: f64,
) -> Result<Labelled, BrepError> {
    joined(graph, node, [difference.from(), difference.minus()], scale, cut)
}

/// The Boolean `node` of its two `operands` as a solid in millimetres, their lengths
/// multiplied by `scale`, with each face's name: the operands built apart, each checked
/// fast, in a model of their own, and joined there by `boolean`, arris's `cut` or `common`.
///
/// # Errors
///
/// The errors in building either operand, and arris's refusal of the Boolean,
/// [`BrepError::Kernel`].
// Bounded recursion: each operand is a shape, a difference or an intersection of fewer
// shapes, at most [`MAX_CUT`] in all, counted by [`counts`] before any is built.
pub(crate) fn joined<E: std::fmt::Display>(
    graph: &Graph,
    node: NodeId,
    operands: [NodeId; 2],
    scale: f64,
    boolean: impl FnOnce(&mut Model, Body, Body, &Control) -> Result<(Body, Provenance), E>,
) -> Result<Labelled, BrepError> {
    let [first, second] = operands;
    let (first, first_names) = crate::solid(graph, first, scale)?;
    let (second, second_names) = crate::solid(graph, second, scale)?;
    let mut m = Model::default();
    let (a, b) = (first.build(node, &mut m)?, second.build(node, &mut m)?);
    let mut names = BTreeMap::new();
    for (body, labels) in [(a, &first_names), (b, &second_names)] {
        names.extend(kernel::ids(node, &m, body)?.into_iter().zip(labels.iter().copied()));
    }
    let (body, provenance) =
        boolean(&mut m, a, b, &Control::NONE).map_err(|e| kernel::refused(node, e))?;
    let labels = kernel::names_after(&names, &provenance, &kernel::ids(node, &m, body)?)
        .ok_or_else(|| kernel::refused(node, "a face of the result from neither operand"))?;
    Ok((Spec::of_body(node, &m, body)?, labels))
}
