//! The instances a graph's root reaches, each a node placed by an angle about z and a general
//! part (ADR-0017), and how often each is used: the walk evaluation and the field at a
//! point share (ARCHITECTURE.md §5).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use stampo_param::{
    CircularPattern, Graph, GraphError, Joined, Lattice, Meshed, Node, NodeId, Placed, Role,
    Tangents, Value,
};

use crate::bounds::{reached_bounds, shape_box};
use crate::error::EvalError;
use crate::grid::layers::Layers;
use crate::settings::Settings;
use crate::transform::{Affine, Placement};
use crate::{beams, lattice, raster, sheet, tpms, transform};

/// The most general parts a graph's transforms place their operands by, each kept once: a
/// pattern of 2^20 + 1 copies of a transform is refused past them in 1.23 s holding
/// 646152192 bytes, its test's whole run in the dev profile (`scripts/audit/timed.py`, loads
/// 2.31 and 2.70 at the start, 2026-11-08), where Q12's spike walked 2^22 such holding
/// 1884307456 (ADR-0017, `spikes/q12-placement`). A B-rep's walk keeps its table to the
/// same.
pub const MAX_PLACEMENTS: u32 = 1 << 20;

/// Where an instance is placed: the bits of its angle about z, and the row of its general
/// part, 0 for none, so that instances compare and order by node, then angle, as before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Place {
    /// The angle's bits.
    pub(crate) angle: u64,
    /// The general part's row in [`Placements`].
    pub(crate) row: u32,
}

impl Place {
    /// The root's: no turn, no general part.
    pub(crate) const ROOT: Self = Self { angle: 0, row: 0 };

    /// The angle about z, in radians.
    pub(crate) const fn angle(self) -> f64 {
        f64::from_bits(self.angle)
    }
}

/// A node to evaluate, placed: the node, and its place.
pub(crate) type Instance = (NodeId, Place);

/// The general parts the instances a walk reaches are placed by, each kept once by its bits,
/// row 0 the identity: an instance holds its row's number, not the part (ADR-0017). A
/// B-rep's walk keeps its own, so that its instances are placed as evaluation's, bit for
/// bit.
#[derive(Clone, Debug)]
pub struct Placements {
    rows: Vec<Affine>,
    numbers: BTreeMap<[u64; 26], u32>,
    /// The parameter each part's tangents are taken by, none for none (ADR-0055).
    by: Option<Arc<Tangents>>,
}

/// A placement's key, its bits and its tangents' bits.
fn key(a: &Affine) -> [u64; 26] {
    let mut out = [0; 26];
    for (slot, bits) in out.iter_mut().zip(a.bits().into_iter().chain(a.tangent_bits())) {
        *slot = bits;
    }
    out
}

impl Default for Placements {
    fn default() -> Self {
        Self::new()
    }
}

impl Placements {
    /// The identity alone.
    #[must_use]
    pub fn new() -> Self {
        Self {
            rows: vec![Affine::IDENTITY],
            numbers: BTreeMap::from([(key(&Affine::IDENTITY), 0)]),
            by: None,
        }
    }

    /// The identity alone, each part's tangents to be taken by the parameter `by`.
    pub(crate) fn by(by: Option<Arc<Tangents>>) -> Self {
        Self { by, ..Self::new() }
    }

    /// The tangents by the parameter, none for none.
    pub(crate) fn tangents(&self) -> Option<Arc<Tangents>> {
        self.by.clone()
    }

    /// ∂`value`/∂ its parameter, zero for none.
    fn tangent(&self, value: Value) -> f64 {
        self.by.as_deref().map_or(0.0, |t| t.of(value))
    }

    /// The general part of row `row`, none for row 0.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownNode`], naming `node`, for a row not held.
    pub fn general(&self, node: NodeId, row: u32) -> Result<Option<Affine>, EvalError> {
        if row == 0 {
            return Ok(None);
        }
        let index = usize::try_from(row).map_err(|_| GraphError::UnknownNode(node))?;
        Ok(Some(*self.rows.get(index).ok_or(GraphError::UnknownNode(node))?))
    }

    /// Where the instance of `node` at `place` is placed.
    pub(crate) fn placement(&self, node: NodeId, place: Place) -> Result<Placement, EvalError> {
        Ok(Placement::new(place.angle(), self.general(node, place.row)?))
    }

    /// The row of G · Rz(`angle`) · T, G the general part of `row` and T the transform
    /// `node`'s map `t`: the general part of an instance at `angle` and `row` moved by the
    /// transform, its angle then zero; a new row if none holds it.
    ///
    /// # Errors
    ///
    /// [`EvalError::TooManyPlacements`] for a row past [`MAX_PLACEMENTS`], naming `node`;
    /// those of [`Placements::general`].
    pub fn moved(
        &mut self,
        node: NodeId,
        angle: f64,
        row: u32,
        t: &Affine,
    ) -> Result<u32, EvalError> {
        let g = self.general(node, row)?.unwrap_or(Affine::IDENTITY);
        let bits = g.then(angle, t);
        let key = key(&bits);
        if let Some(row) = self.numbers.get(&key) {
            return Ok(*row);
        }
        let row = u32::try_from(self.rows.len()).unwrap_or(u32::MAX);
        if row > MAX_PLACEMENTS {
            return Err(EvalError::TooManyPlacements { node, most: MAX_PLACEMENTS });
        }
        self.rows.push(bits);
        self.numbers.insert(key, row);
        Ok(row)
    }

    /// The rows of a linear pattern `node`'s `count` copies, in their order, of an instance
    /// at `angle` and `row`: copy k moved by k times `step`, not a sum of steps, which rounds.
    ///
    /// # Errors
    ///
    /// Those of [`Placements::moved`].
    pub fn linear(
        &mut self,
        node: NodeId,
        (angle, row): (f64, u32),
        step: [f64; 3],
        count: u32,
    ) -> Result<Vec<u32>, EvalError> {
        self.linear_with(node, (angle, row), (step, [0.0; 3]), count)
    }

    /// [`Placements::linear`], the step's tangent by a parameter `d_step` (ADR-0055).
    ///
    /// # Errors
    ///
    /// Those of [`Placements::moved`].
    pub(crate) fn linear_with(
        &mut self,
        node: NodeId,
        (angle, row): (f64, u32),
        (step, d_step): ([f64; 3], [f64; 3]),
        count: u32,
    ) -> Result<Vec<u32>, EvalError> {
        (0..count)
            .map(|k| {
                let moved = Affine::translation_with(
                    step.map(|e| f64::from(k) * e),
                    d_step.map(|e| f64::from(k) * e),
                );
                self.moved(node, angle, row, &moved)
            })
            .collect()
    }
}

/// The instances a node placed at `place` is the union of: its operands at the same place,
/// each once however often a union repeats it, a pattern's copies of its operand, or a
/// transform's operand moved; [`EvalError::TransformedSheet`] for a TPMS placed by a
/// transform.
pub(crate) fn parts(
    graph: &Graph,
    id: NodeId,
    node: &Node,
    place: Place,
    placements: &mut Placements,
) -> Result<Vec<Instance>, EvalError> {
    Ok(match node.role() {
        Role::Shape(_) | Role::Other(_) => Vec::new(),
        Role::Placed(Placed::Union(union)) => {
            let mut seen = BTreeSet::new();
            let operands = union.operands().iter().map(|id| (*id, place));
            operands.filter(|part| seen.insert(*part)).collect()
        }
        Role::Joined(Joined::Difference(d)) => vec![(d.from(), place), (d.minus(), place)],
        Role::Joined(Joined::Intersection(i)) => {
            i.operands().map(|operand| (operand, place)).to_vec()
        }
        Role::Joined(Joined::Blend(b)) => b.operands().map(|operand| (operand, place)).to_vec(),
        Role::Joined(Joined::Chamfer(c)) => c.operands().map(|operand| (operand, place)).to_vec(),
        Role::Meshed(Meshed::Shell(s)) => vec![(s.operand(), place)],
        Role::Meshed(Meshed::Offset(o)) => vec![(o.operand(), place)],
        Role::Meshed(Meshed::Opening(o)) => vec![(o.operand(), place)],
        Role::Meshed(Meshed::Closing(c)) => vec![(c.operand(), place)],
        Role::Meshed(Meshed::Tpms(t)) => {
            if place.row != 0 {
                return Err(EvalError::TransformedSheet { node: id });
            }
            vec![(t.body(), place)]
        }
        Role::Meshed(Meshed::Lattice(l)) => {
            if place != Place::ROOT {
                return Err(EvalError::PlacedLattice { node: id });
            }
            vec![(l.body(), place)]
        }
        Role::Placed(Placed::Composite(composite)) => {
            vec![(composite.root().ok_or(GraphError::UnknownNode(id))?, place)]
        }
        Role::Placed(Placed::CircularPattern(pattern)) => {
            copies(graph, id, pattern, place)?.collect()
        }
        Role::Placed(Placed::LinearPattern(pattern)) => {
            let (count, [x, y, z]) = (graph.copies(id, pattern.count())?, pattern.step());
            let step = [graph.number(x)?, graph.number(y)?, graph.number(z)?];
            let d_step = [x, y, z].map(|v| placements.tangent(v));
            let rows =
                placements.linear_with(id, (place.angle(), place.row), (step, d_step), count)?;
            rows.into_iter().map(|row| (pattern.operand(), Place { angle: 0, row })).collect()
        }
        Role::Placed(Placed::Transform(t)) => {
            let moved = Affine::of_by(graph, t, placements.by.as_deref())?;
            let row = placements.moved(id, place.angle(), place.row, &moved)?;
            vec![(t.operand(), Place { angle: 0, row })]
        }
    })
}

/// The copies of the pattern `id` at `place`, one at a time: each turned on about z.
fn copies(
    graph: &Graph,
    id: NodeId,
    pattern: &CircularPattern,
    place: Place,
) -> Result<impl Iterator<Item = Instance>, EvalError> {
    let (operand, count) = (pattern.operand(), graph.copies(id, pattern.count())?);
    Ok((0..count).map(move |k| {
        let angle = transform::copy_angle(place.angle(), k, count).to_bits();
        (operand, Place { angle, row: place.row })
    }))
}

/// How many times each instance `root` reaches is used: once by `root`'s caller, and once
/// per place it appears among the parts of an instance reached. Walked with a stack, each
/// transform's general part kept in `placements`.
///
/// Patterns nest, so instances multiply; each costs at least one region, so the walk stops
/// as soon as there are more than the settings' budget, before it is finished, and takes a
/// pattern's copies one at a time, so that one of many copies is refused holding little
/// (TESTING.md T10); the general parts stop past [`MAX_PLACEMENTS`].
pub(crate) fn uses(
    graph: &Graph,
    root: Instance,
    settings: &Settings,
    placements: &mut Placements,
) -> Result<BTreeMap<Instance, usize>, EvalError> {
    let mut uses = BTreeMap::from([(root, 1)]);
    let mut seen = BTreeSet::from([root]);
    let mut stack = vec![root];
    while let Some((id, place)) = stack.pop() {
        let node = graph.get(id)?;
        let below: Box<dyn Iterator<Item = Instance>> = if let Node::CircularPattern(pattern) = node
        {
            Box::new(copies(graph, id, pattern, place)?)
        } else {
            Box::new(parts(graph, id, node, place, placements)?.into_iter())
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

/// The instances `root` reaches and their uses, as [`uses`] finds them, checked against the
/// settings' budget by [`within_budget`], with the general parts their transforms placed
/// them by.
pub(crate) fn walked(
    graph: &Graph,
    root: Instance,
    settings: &Settings,
) -> Result<(BTreeMap<Instance, usize>, Placements), EvalError> {
    let mut placements = Placements::new();
    let uses = uses(graph, root, settings, &mut placements)?;
    within_budget(graph, root, &uses, settings, &mut placements)?;
    Ok((uses, placements))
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

/// What the budget's walk finds of an instance for its joins: its parts, the paths from the
/// root to it, and its own shape's regions and box, if it has one.
struct Reached {
    parts: Vec<Instance>,
    path_count: u64,
    regions: u64,
    bounds: Option<raster::Bounds>,
}

/// Refuses, before anything is allocated, an evaluation whose shapes would consider more
/// leaf-sized regions in all than the settings allow: each shape instance counted in its
/// placed box, as rasterizing it would, once per path from `root` to it, since its grid is
/// copied and combined along each (TESTING.md T10); then one whose joins would go over
/// more, by [`joins_within_budget`]. An instance's users have higher ids, so walking the
/// instances down from the highest finds each one's paths before its own.
pub(crate) fn within_budget(
    graph: &Graph,
    root: Instance,
    uses: &BTreeMap<Instance, usize>,
    settings: &Settings,
    placements: &mut Placements,
) -> Result<(), EvalError> {
    let (mut regions, mut paths) = (0_u64, BTreeMap::from([(root, 1_u64)]));
    let mut reached = BTreeMap::new();
    for &(id, place) in uses.keys().rev() {
        let through = paths.get(&(id, place)).copied().unwrap_or(0);
        let node = graph.get(id)?;
        let mine = parts(graph, id, node, place, placements)?;
        for part in &mine {
            let count = paths.entry(*part).or_insert(0);
            *count = count.saturating_add(through);
        }
        let own = own_regions(graph, (id, place), settings, placements)?;
        let (shape, bounds) = own.map_or((0, None), |(shape, bounds)| (shape, Some(bounds)));
        let found = Reached { parts: mine, path_count: through, regions: shape, bounds };
        reached.insert((id, place), found);
        regions = regions.saturating_add(shape.saturating_mul(through));
        if regions > settings.max_regions() {
            return Err(EvalError::OverBudget { node: id, regions, most: settings.max_regions() });
        }
    }
    joins_within_budget(uses, &reached, settings)
}

/// The regions of the box of the shapes `operand` reaches, counted for the node `id`, and
/// the box: none where it reaches none.
fn operand_regions(
    graph: &Graph,
    id: NodeId,
    operand: Instance,
    settings: &Settings,
    placements: &mut Placements,
) -> Result<Option<(u64, raster::Bounds)>, EvalError> {
    let Some(solid) = reached_bounds(graph, operand, settings, placements)? else {
        return Ok(None);
    };
    Ok(Some((raster::region_count(id, &solid, settings)?, solid)))
}

/// A lattice's regions and its box: its leaves at its body's regions, and its lists, a
/// region for each `STRUTS_A_REGION` struts they may hold (ADR-0059); none where its body
/// reaches no shape.
fn lattice_regions(
    graph: &Graph,
    (id, place): Instance,
    l: &Lattice,
    settings: &Settings,
    placements: &mut Placements,
) -> Result<Option<(u64, raster::Bounds)>, EvalError> {
    let Some((regions, body)) =
        operand_regions(graph, id, (l.body(), place), settings, placements)?
    else {
        return Ok(None);
    };
    let listed = regions.saturating_mul(beams(graph, id, l)?.most_listed(settings));
    Ok(Some((regions.saturating_add(listed.div_ceil(lattice::STRUTS_A_REGION)), body)))
}

/// The leaf-sized regions an instance's own shape considers, and its placed box: none for
/// an instance with no shape of its own, or whose box holds nothing.
fn own_regions(
    graph: &Graph,
    (id, place): Instance,
    settings: &Settings,
    placements: &mut Placements,
) -> Result<Option<(u64, raster::Bounds)>, EvalError> {
    let node = graph.get(id)?;
    Ok(Some(match node.role() {
        // A shell's inner surface's leaves, split from the solid's tiles, and a lattice's at
        // its body's regions, at most the regions of the box of the operand's shapes.
        Role::Meshed(Meshed::Shell(s)) => {
            return operand_regions(graph, id, (s.operand(), place), settings, placements);
        }
        Role::Meshed(Meshed::Lattice(l)) => {
            return lattice_regions(graph, (id, place), l, settings, placements);
        }
        Role::Meshed(Meshed::Offset(o)) => {
            let Some(solid) = reached_bounds(graph, (o.operand(), place), settings, placements)?
            else {
                return Ok(None);
            };
            let d =
                (placements.placement(id, place)?.scale() * graph.number(o.distance())?).max(0.0);
            let grown = solid.grown(d);
            (raster::region_count(id, &grown, settings)?, grown)
        }
        Role::Meshed(Meshed::Opening(o)) => {
            let Some(solid) = reached_bounds(graph, (o.operand(), place), settings, placements)?
            else {
                return Ok(None);
            };
            (raster::region_count(id, &solid, settings)?.saturating_mul(2), solid)
        }
        Role::Meshed(Meshed::Closing(c)) => {
            let Some(solid) = reached_bounds(graph, (c.operand(), place), settings, placements)?
            else {
                return Ok(None);
            };
            let r = placements.placement(id, place)?.scale() * graph.number(c.radius())?;
            let grown = solid.grown(r);
            (raster::region_count(id, &grown, settings)?.saturating_mul(2), grown)
        }
        Role::Meshed(Meshed::Tpms(t)) => {
            // g's leaves in the box of the body's shapes grown, and the sheet's leaves at the
            // body's regions, at most as many as the box holds.
            let Some(body) = reached_bounds(graph, (t.body(), place), settings, placements)? else {
                return Ok(None);
            };
            let mesh = tpms::mesh_bounds(&body, sheet(graph, t)?, settings);
            let leaves = raster::region_count(id, &mesh, settings)?;
            (leaves.saturating_add(raster::region_count(id, &body, settings)?), mesh)
        }
        Role::Shape(shape) => {
            let bounds = shape_box(shape, graph, settings)?;
            let placed = placements.placement(id, place)?.bounds(&bounds, settings.band_width());
            (raster::region_count(id, &placed, settings)?, placed)
        }
        Role::Placed(_) | Role::Joined(_) | Role::Other(_) => return Ok(None),
    }))
}

/// ⌈log₂ k⌉, the rounds of joins in pairs, then pairs of pairs, that join `k` ≥ 2 parts;
/// none for fewer.
fn rounds(k: usize) -> Option<u64> {
    let less = k.checked_sub(1).filter(|less| *less > 0)?;
    Some(u64::from(usize::BITS - less.leading_zeros()))
}

/// Refuses, before anything is allocated, an evaluation whose joins would go over more
/// leaf-sized regions in all than the settings allow, counted apart from the shapes' own
/// (ADR-0024, M4's review). A node of k ≥ 2 parts joins their grids in pairs, then pairs of
/// pairs, each join going over its operands' grids: about ⌈log₂ k⌉ times the regions
/// below it, once per path from the root to it. The regions below an instance are its own
/// and its parts', at most as many as the box holding them all: a union's leaves are where
/// its operands' are, so a chain joining one shape again and again stays the shape's size,
/// and one joining shapes side by side grows with them, as its grid does. Walked up from the
/// lowest id, each instance after its parts.
fn joins_within_budget(
    uses: &BTreeMap<Instance, usize>,
    reached: &BTreeMap<Instance, Reached>,
    settings: &Settings,
) -> Result<(), EvalError> {
    let (mut joins, mut below) = (0_u64, BTreeMap::new());
    for instance in uses.keys() {
        // Every instance used was reached, and its parts, of lower ids, before it.
        let found = reached.get(instance).ok_or(GraphError::UnknownNode(instance.0))?;
        let (mut summed, mut bounds) = (0_u64, found.bounds);
        for part in &found.parts {
            let &(size, part_bounds) = below.get(part).ok_or(GraphError::UnknownNode(part.0))?;
            summed = summed.saturating_add(size);
            bounds = match (bounds, part_bounds) {
                (Some(b), Some(p)) => Some(raster::Bounds::hull(b, p)),
                (b, p) => b.or(p),
            };
        }
        let boxed = match &bounds {
            Some(b) => raster::region_count(instance.0, b, settings)?,
            None => 0,
        };
        if let Some(rounds) = rounds(found.parts.len()) {
            let work = summed.min(boxed).saturating_mul(rounds).saturating_mul(found.path_count);
            joins = joins.saturating_add(work);
            if joins > settings.max_regions() {
                let most = settings.max_regions();
                return Err(EvalError::JoinsOverBudget { node: instance.0, regions: joins, most });
            }
        }
        below.insert(*instance, (summed.saturating_add(found.regions).min(boxed), bounds));
    }
    Ok(())
}
