//! The instances a graph's root reaches, each a node turned about z, and how often each is
//! used: the walk evaluation and the field at a point share (ARCHITECTURE.md §5).

use std::collections::{BTreeMap, BTreeSet};

use stampino_param::{CircularPattern, Graph, GraphError, Node, NodeId};

use crate::bounds::{reached_bounds, shape_bounds};
use crate::error::EvalError;
use crate::layers::Layers;
use crate::settings::Settings;
use crate::transform::Rotation;
use crate::{raster, sheet, tpms, transform};

/// A node to evaluate, turned about the z axis by an angle: the node, and the angle's bits.
pub(crate) type Instance = (NodeId, u64);

/// The instances a node turned by `angle` is the union of: its operands at the same angle,
/// each once however often a union repeats it, or a pattern's copies of its operand.
pub(crate) fn parts(
    graph: &Graph,
    id: NodeId,
    node: &Node,
    angle: f64,
) -> Result<Vec<Instance>, EvalError> {
    Ok(match node {
        Node::Cylinder(_)
        | Node::Extrusion(_)
        | Node::Revolution(_)
        | Node::Curve(_)
        | Node::Law(_)
        | Node::MeridionalMap(_)
        | Node::OnMap(_)
        | Node::Ruled(_)
        | Node::Parameter(_)
        | Node::Formula(_)
        | Node::Thickening(_)
        | Node::Scroll(_) => Vec::new(),
        Node::Union(union) => {
            let mut seen = BTreeSet::new();
            let operands = union.operands().iter().map(|id| (*id, angle.to_bits()));
            operands.filter(|part| seen.insert(*part)).collect()
        }
        Node::Difference(d) => vec![(d.from(), angle.to_bits()), (d.minus(), angle.to_bits())],
        Node::Intersection(i) => i.operands().map(|operand| (operand, angle.to_bits())).to_vec(),
        Node::Tpms(t) => vec![(t.body(), angle.to_bits())],
        Node::Composite(composite) => {
            vec![(composite.root().ok_or(GraphError::UnknownNode(id))?, angle.to_bits())]
        }
        Node::CircularPattern(pattern) => copies(graph, id, pattern, angle)?.collect(),
    })
}

/// The copies of the pattern `id` turned by `angle`, one at a time.
fn copies(
    graph: &Graph,
    id: NodeId,
    pattern: &CircularPattern,
    angle: f64,
) -> Result<impl Iterator<Item = Instance>, EvalError> {
    let (operand, count) = (pattern.operand(), graph.copies(id, pattern.count())?);
    Ok((0..count).map(move |k| (operand, transform::copy_angle(angle, k, count).to_bits())))
}

/// How many times each instance `root` reaches is used: once by `root`'s caller, and once
/// per place it appears among the parts of an instance reached. Walked with a stack.
///
/// Patterns nest, so instances multiply; each costs at least one region, so the walk stops
/// as soon as there are more than the settings' budget, before it is finished, and takes a
/// pattern's copies one at a time, so that one of many copies is refused holding little
/// (TESTING.md T10).
pub(crate) fn uses(
    graph: &Graph,
    root: Instance,
    settings: &Settings,
) -> Result<BTreeMap<Instance, usize>, EvalError> {
    let mut uses = BTreeMap::from([(root, 1)]);
    let mut seen = BTreeSet::from([root]);
    let mut stack = vec![root];
    while let Some((id, bits)) = stack.pop() {
        let (node, angle) = (graph.get(id)?, f64::from_bits(bits));
        let below: Box<dyn Iterator<Item = Instance>> = if let Node::CircularPattern(pattern) = node
        {
            Box::new(copies(graph, id, pattern, angle)?)
        } else {
            Box::new(parts(graph, id, node, angle)?.into_iter())
        };
        for part in below {
            *uses.entry(part).or_insert(0) += 1;
            if seen.insert(part) {
                stack.push(part);
            }
            let instances = u64::try_from(seen.len()).unwrap_or(u64::MAX);
            if instances > settings.max_regions() {
                let most = settings.max_regions();
                return Err(EvalError::OverBudget { node: id, regions: instances, most });
            }
        }
    }
    Ok(uses)
}

/// The grid of `instance` for one of its uses: moved out at its last use, copied before.
pub(crate) fn take(
    grids: &mut BTreeMap<Instance, Layers>,
    uses: &mut BTreeMap<Instance, usize>,
    instance: Instance,
) -> Result<Layers, EvalError> {
    let missing = GraphError::UnknownNode(instance.0);
    let left = uses.get_mut(&instance).ok_or(missing.clone())?;
    *left = left.saturating_sub(1);
    let grid = if *left == 0 { grids.remove(&instance) } else { grids.get(&instance).cloned() };
    Ok(grid.ok_or(missing)?)
}

/// Refuses, before anything is allocated, an evaluation whose shapes would consider more
/// leaf-sized regions in all than the settings allow: each shape instance counted in its
/// turned box, as rasterizing it would, once per path from `root` to it, since its grid is
/// copied and combined along each (TESTING.md T10). An instance's users have higher ids,
/// so walking the instances down from the highest finds each one's paths before its own.
pub(crate) fn within_budget(
    graph: &Graph,
    root: Instance,
    uses: &BTreeMap<Instance, usize>,
    settings: &Settings,
) -> Result<(), EvalError> {
    let (mut regions, mut paths) = (0_u64, BTreeMap::from([(root, 1_u64)]));
    for &(id, bits) in uses.keys().rev() {
        let through = paths.get(&(id, bits)).copied().unwrap_or(0);
        let node = graph.get(id)?;
        for part in parts(graph, id, node, f64::from_bits(bits))? {
            let count = paths.entry(part).or_insert(0);
            *count = count.saturating_add(through);
        }
        let shape = if let Node::Tpms(t) = node {
            // g's leaves in the box of the body's shapes grown, and the sheet's leaves at
            // the body's regions, at most as many as the box holds.
            let Some(body) = reached_bounds(graph, (t.body(), bits), settings)? else {
                continue;
            };
            let mesh = tpms::mesh_bounds(&body, sheet(graph, t)?, settings);
            let leaves = raster::region_count(id, &mesh, settings)?;
            leaves.saturating_add(raster::region_count(id, &body, settings)?)
        } else {
            let Some(bounds) = shape_bounds(node, graph, settings)? else {
                continue;
            };
            let turned = Rotation::about_z(f64::from_bits(bits)).bounds(&bounds);
            raster::region_count(id, &turned, settings)?
        };
        regions = regions.saturating_add(shape.saturating_mul(through));
        if regions > settings.max_regions() {
            return Err(EvalError::OverBudget { node: id, regions, most: settings.max_regions() });
        }
    }
    Ok(())
}
