//! The instances a graph's root reaches, walked once for everything made of them: the
//! budget, the band, the grid, the field at a point and the faces' names (ARCHITECTURE.md
//! §4.1).

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use stampo_param::{Graph, GraphError, NodeId, Tangents};

use crate::band;
use crate::error::EvalError;
use crate::instance::{Instance, Place, Placements};
use crate::settings::Settings;
use crate::transform::Placement;

/// The instances a walk reaches, each with its parts in their order. An instance's parts
/// have lower ids than its own, so in the map's order each comes after all its parts.
pub(crate) type Parts = BTreeMap<Instance, Vec<Instance>>;

/// The instances `root` reaches and their parts, walked with a stack, each transform's
/// general part kept in `placements`.
///
/// Patterns nest, so instances multiply; each costs at least one region, so the walk stops
/// as soon as there are more than `most`, before it is finished, and takes a pattern's
/// copies one at a time, so that one of many copies is refused holding little (TESTING.md
/// T10); the general parts stop past [`crate::instance::MAX_PLACEMENTS`].
///
/// # Errors
///
/// [`EvalError::OverBudget`] past `most` instances; those of [`Placements::parts`].
pub(crate) fn instances(
    graph: &Graph,
    root: Instance,
    placements: &mut Placements,
    most: u64,
) -> Result<Parts, EvalError> {
    // An instance is entered when it is first met, its parts once it is walked.
    let (mut parts, mut stack) = (Parts::from([(root, Vec::new())]), vec![root]);
    while let Some((id, place)) = stack.pop() {
        let mut mine = Vec::new();
        for part in placements.parts(graph, id, place)? {
            mine.push(part);
            if let Entry::Vacant(met) = parts.entry(part) {
                met.insert(Vec::new());
                stack.push(part);
            }
            let instances = u64::try_from(parts.len()).unwrap_or(u64::MAX);
            if instances > most {
                return Err(EvalError::OverBudget { node: id, regions: instances, most });
            }
        }
        mine.shrink_to_fit();
        parts.insert((id, place), mine);
    }
    Ok(parts)
}

/// A root's instances walked under settings: what evaluating it, its field at a point and
/// its faces' names all read, so that a part's place means the same part to each.
#[derive(Debug)]
pub(crate) struct Walked<'g> {
    /// The graph walked.
    pub(crate) graph: &'g Graph,
    /// The settings asked for.
    pub(crate) settings: Settings,
    /// The settings at the band the root's blends need ([`band::widened`]).
    pub(crate) wide: Settings,
    root: Instance,
    parts: Parts,
    placements: Placements,
}

impl<'g> Walked<'g> {
    /// The instances `root` reaches in `graph`, at most the settings' regions of them; each
    /// placement's tangents taken by the parameter `by`, if there is one (ADR-0055).
    ///
    /// # Errors
    ///
    /// Those of [`instances`] and of [`band::widened`].
    pub(crate) fn new(
        graph: &'g Graph,
        root: NodeId,
        settings: &Settings,
        by: Option<Arc<Tangents>>,
    ) -> Result<Self, EvalError> {
        let (root, mut placements) = ((root, Place::ROOT), Placements::by(by));
        let parts = instances(graph, root, &mut placements, settings.max_regions())?;
        let wide = band::widened(graph, (&parts, &placements), settings)?;
        Ok(Self { graph, settings: *settings, wide, root, parts, placements })
    }

    /// The root's instance.
    pub(crate) const fn root(&self) -> Instance {
        self.root
    }

    /// Every instance and its parts, each instance after its parts.
    pub(crate) const fn parts(&self) -> &Parts {
        &self.parts
    }

    /// The parts of `instance`, in their order.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownNode`] for an instance not walked.
    pub(crate) fn parts_of(&self, instance: Instance) -> Result<&[Instance], EvalError> {
        Ok(self.parts.get(&instance).ok_or(GraphError::UnknownNode(instance.0))?)
    }

    /// Where `instance` is placed.
    ///
    /// # Errors
    ///
    /// Those of [`Placements::placement`].
    pub(crate) fn placement(&self, (id, place): Instance) -> Result<Placement, EvalError> {
        self.placements.placement(id, place)
    }

    /// How many times each instance is used: once by the root's caller, and once per place
    /// it appears among the parts of an instance.
    pub(crate) fn uses(&self) -> BTreeMap<Instance, usize> {
        let mut uses = BTreeMap::from([(self.root, 1)]);
        for part in self.parts.values().flatten() {
            *uses.entry(*part).or_insert(0) += 1;
        }
        uses
    }

    /// The instances `root`, one of those walked, reaches, itself among them, each after its
    /// parts.
    pub(crate) fn below(&self, root: Instance) -> BTreeSet<Instance> {
        let (mut seen, mut stack) = (BTreeSet::from([root]), vec![root]);
        while let Some(instance) = stack.pop() {
            for part in self.parts.get(&instance).into_iter().flatten() {
                if seen.insert(*part) {
                    stack.push(*part);
                }
            }
        }
        seen
    }
}
