//! The instances a graph's root reaches, each a node placed by an angle about z and a general
//! part (ADR-0017): a node's parts, which every walk takes, and what an evaluation of the
//! instances walked is counted to cost (ARCHITECTURE.md §5, §7).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pentola::sdf::Sdf as LevelSet;
use stampo_param::internal::{Joined, Meshed, Placed, Role};
use stampo_param::{Graph, GraphError, LinearPattern, Node, NodeId, Tangents, Value};

use crate::bounds::shape_bounds;
use crate::error::EvalError;
use crate::scalar::{Scalar, Sens};
use crate::transform::{Affine, Placement};
use crate::walked::Walked;
use crate::{beams, lattice, raster, sheet, tpms, transform};

/// The most general parts a graph's transforms place their operands by, each kept once: a
/// pattern of 2^20 + 1 copies of a transform is refused past them in 1.23 s holding
/// 646152192 bytes, its test's whole run in the dev profile (`scripts/audit/timed.py`, loads
/// 2.31 and 2.70 at the start, 2026-11-08), where Q12's spike walked 2^22 such holding
/// 1884307456 (ADR-0017, `spikes/q12-placement`). A B-rep's walk keeps its table to the
/// same.
pub(crate) const MAX_PLACEMENTS: u32 = 1 << 20;

/// Where an instance is placed: the bits of its angle about z, and the row of its general
/// part, 0 for none, so that instances compare and order by node, then angle, as before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    /// The angle's bits.
    angle: u64,
    /// The general part's row in [`Placements`].
    row: u32,
}

impl Place {
    /// The root's: no turn, no general part.
    pub const ROOT: Self = Self { angle: 0, row: 0 };

    /// The angle about z, in radians.
    const fn angle(self) -> f64 {
        f64::from_bits(self.angle)
    }

    /// The place of copy `k` of `count` of a circular pattern's here: turned on about z, by
    /// [`transform::copy_angle`].
    fn turned(self, k: u32, count: u32) -> Self {
        Self { angle: transform::copy_angle(self.angle(), k, count).to_bits(), row: self.row }
    }
}

/// A node to evaluate, placed: the node, and its place.
pub(crate) type Instance = (NodeId, Place);

/// The general parts the instances a walk reaches are placed by, each kept once by its bits,
/// row 0 the identity: an instance holds its row's number, not the part (ADR-0017). A
/// B-rep's walk keeps its own, taking each node's parts from it, [`Placements::parts`], so
/// that its instances are placed as evaluation's, bit for bit.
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

    /// `value` read from `graph`, and its tangent by the parameter, zero for none.
    fn number(&self, graph: &Graph, value: Value) -> Result<Sens, EvalError> {
        let d = self.by.as_deref().map_or(0.0, |t| t.of(value));
        Ok(Sens { v: graph.number(value)?, d })
    }

    /// The general part of row `row`, none for row 0.
    fn general(&self, node: NodeId, row: u32) -> Result<Option<Affine>, EvalError> {
        if row == 0 {
            return Ok(None);
        }
        let index = usize::try_from(row).map_err(|_| GraphError::UnknownNode(node))?;
        Ok(Some(*self.rows.get(index).ok_or(GraphError::UnknownNode(node))?))
    }

    /// Where the instance of `node` at `place` is placed.
    ///
    /// # Errors
    ///
    /// [`GraphError::UnknownNode`], naming `node`, for a place of another table's.
    pub fn placement(&self, node: NodeId, place: Place) -> Result<Placement, EvalError> {
        Ok(Placement::new(place.angle(), self.general(node, place.row)?))
    }

    /// The place of an instance at `place` moved by the transform `node`'s map `t`: the
    /// general part G · Rz(α) · t, its angle zero; a new row if none holds it.
    ///
    /// # Errors
    ///
    /// [`EvalError::TooManyPlacements`] for a row past [`MAX_PLACEMENTS`], naming `node`;
    /// those of [`Placements::placement`].
    fn moved(&mut self, node: NodeId, place: Place, t: &Affine) -> Result<Place, EvalError> {
        let g = self.general(node, place.row)?.unwrap_or(Affine::IDENTITY);
        let general = g.then(place.angle(), t);
        let key = key(&general);
        if let Some(row) = self.numbers.get(&key) {
            return Ok(Place { angle: 0, row: *row });
        }
        let row = u32::try_from(self.rows.len()).unwrap_or(u32::MAX);
        if row > MAX_PLACEMENTS {
            return Err(EvalError::TooManyPlacements { node, most: MAX_PLACEMENTS });
        }
        self.rows.push(general);
        self.numbers.insert(key, row);
        Ok(Place { angle: 0, row })
    }

    /// The places of the copies of `pattern`, the node `node` of `graph`, at `place`, in
    /// their order: copy k moved by k times the step, not a sum of steps, which rounds.
    ///
    /// # Errors
    ///
    /// The graph's, reading the count and the step; those of [`Placements::moved`].
    fn linear(
        &mut self,
        graph: &Graph,
        (node, pattern): (NodeId, &LinearPattern),
        place: Place,
    ) -> Result<Vec<Place>, EvalError> {
        let count = graph.copies(node, pattern.count())?;
        let [x, y, z] = pattern.step();
        let step = [self.number(graph, x)?, self.number(graph, y)?, self.number(graph, z)?];
        (0..count)
            .map(|k| {
                let k = Sens::from_f64(f64::from(k));
                self.moved(node, place, &Affine::translation_with(step.map(|e| k * e)))
            })
            .collect()
    }

    /// The parts of the node `id` of `graph` at `place`, each with its place, in their order:
    /// its operands at the same place, each once however often a union repeats it, a
    /// pattern's copies of its operand, or a transform's operand moved; none for a shape. A
    /// circular pattern's copies are made one at a time, as they are taken, so that a walk
    /// stopping at a limit holds none past it (TESTING.md T10).
    ///
    /// # Errors
    ///
    /// The graph's; [`EvalError::TooManyPlacements`] for a part moved past
    /// `MAX_PLACEMENTS`; [`EvalError::PlacedLattice`] for a lattice anywhere but at
    /// [`Place::ROOT`].
    pub fn parts(
        &mut self,
        graph: &Graph,
        id: NodeId,
        place: Place,
    ) -> Result<Box<dyn Iterator<Item = (NodeId, Place)>>, EvalError> {
        if let Node::CircularPattern(pattern) = graph.get(id)? {
            let (operand, count) = (pattern.operand(), graph.copies(id, pattern.count())?);
            return Ok(Box::new((0..count).map(move |k| (operand, place.turned(k, count)))));
        }
        Ok(Box::new(self.listed(graph, id, place)?.into_iter()))
    }

    /// The parts of a node that is no circular pattern, as [`Placements::parts`] gives them.
    fn listed(
        &mut self,
        graph: &Graph,
        id: NodeId,
        place: Place,
    ) -> Result<Vec<Instance>, EvalError> {
        Ok(match graph.get(id)?.role() {
            // A circular pattern's copies are not listed.
            Role::Shape(_) | Role::Other(_) | Role::Placed(Placed::CircularPattern(_)) => {
                Vec::new()
            }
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
            Role::Joined(Joined::Chamfer(c)) => {
                c.operands().map(|operand| (operand, place)).to_vec()
            }
            Role::Meshed(Meshed::Shell(s)) => vec![(s.operand(), place)],
            Role::Meshed(Meshed::Offset(o)) => vec![(o.operand(), place)],
            Role::Meshed(Meshed::Opening(o)) => vec![(o.operand(), place)],
            Role::Meshed(Meshed::Closing(c)) => vec![(c.operand(), place)],
            Role::Meshed(Meshed::Tpms(t)) => vec![(t.body(), place)],
            Role::Meshed(Meshed::Lattice(l)) => {
                if place != Place::ROOT {
                    return Err(EvalError::PlacedLattice { node: id });
                }
                vec![(l.body(), place)]
            }
            Role::Placed(Placed::Composite(composite)) => {
                vec![(composite.root().ok_or(GraphError::UnknownNode(id))?, place)]
            }
            Role::Placed(Placed::LinearPattern(pattern)) => {
                let copies = self.linear(graph, (id, pattern), place)?;
                copies.into_iter().map(|copy| (pattern.operand(), copy)).collect()
            }
            Role::Placed(Placed::Transform(t)) => {
                let moved = Affine::of_by(graph, t, self.by.as_deref())?;
                vec![(t.operand(), self.moved(id, place, &moved)?)]
            }
        })
    }
}

/// The grid of `instance` for one of its uses: moved out at its last use, copied before.
pub(crate) fn take(
    grids: &mut BTreeMap<Instance, LevelSet>,
    uses: &mut BTreeMap<Instance, usize>,
    instance: Instance,
) -> Result<LevelSet, EvalError> {
    let missing = GraphError::UnknownNode(instance.0);
    let left = uses.get_mut(&instance).ok_or(missing.clone())?;
    *left = left.saturating_sub(1);
    let grid = if *left == 0 { grids.remove(&instance) } else { grids.get(&instance).cloned() };
    Ok(grid.ok_or(missing)?)
}

/// What the budget finds of an instance for its joins: the paths from the root to it, and
/// its own shape's regions and box, if it has one.
struct Counted {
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
pub(crate) fn within_budget(walked: &Walked<'_>) -> Result<(), EvalError> {
    let settings = &walked.wide;
    let boxes = boxes(walked)?;
    let (mut regions, mut paths) = (0_u64, BTreeMap::from([(walked.root(), 1_u64)]));
    let mut counted = BTreeMap::new();
    for (&(id, place), parts) in walked.parts().iter().rev() {
        let through = paths.get(&(id, place)).copied().unwrap_or(0);
        for part in parts {
            let count = paths.entry(*part).or_insert(0);
            *count = count.saturating_add(through);
        }
        let own = own_regions(walked, (id, place), &boxes)?;
        let (shape, bounds) = own.map_or((0, None), |(shape, bounds)| (shape, Some(bounds)));
        let found = Counted { path_count: through, regions: shape, bounds };
        counted.insert((id, place), found);
        regions = regions.saturating_add(shape.saturating_mul(through));
        if regions > settings.max_regions() {
            return Err(EvalError::OverBudget { node: id, regions, most: settings.max_regions() });
        }
    }
    joins_within_budget(walked, &counted)
}

/// The box each instance's solid lies in, none where it reaches no shape: a shape's placed
/// and grown by the band, else the box holding its parts', an offset's and a closing's grown
/// by how far they grow the solid. An instance's parts have lower ids, so each box is made
/// once, from its parts' boxes, however many paths reach it.
type Boxes = BTreeMap<Instance, Option<raster::Bounds>>;

/// The [`Boxes`] of the instances `walked`.
fn boxes(walked: &Walked<'_>) -> Result<Boxes, EvalError> {
    let mut boxes = Boxes::new();
    for (&(id, place), parts) in walked.parts() {
        let node = walked.graph.get(id)?;
        let placement = walked.placement((id, place))?;
        let own = shape_bounds(node, walked.graph)?;
        let own = own.map(|b| placement.bounds(&b, walked.wide.band_width()));
        let below = parts.iter().filter_map(|part| boxes.get(part).copied().flatten());
        let held = own.into_iter().chain(below).reduce(raster::Bounds::hull);
        let grown = match node.role() {
            Role::Meshed(Meshed::Offset(o)) => {
                (placement.scale() * walked.graph.number(o.distance())?).max(0.0)
            }
            Role::Meshed(Meshed::Closing(c)) => {
                placement.scale() * walked.graph.number(c.radius())?
            }
            Role::Meshed(
                Meshed::Tpms(_) | Meshed::Lattice(_) | Meshed::Shell(_) | Meshed::Opening(_),
            )
            | Role::Shape(_)
            | Role::Placed(_)
            | Role::Joined(_)
            | Role::Other(_) => 0.0,
        };
        boxes.insert((id, place), held.map(|b| b.grown(grown)));
    }
    Ok(boxes)
}

/// The regions a node made from its operand's grid considers, and the box they lie in, its
/// own of [`boxes`] being `solid`.
fn meshed_regions(
    walked: &Walked<'_>,
    (id, place): Instance,
    meshed: Meshed<'_>,
    solid: raster::Bounds,
) -> Result<(u64, raster::Bounds), EvalError> {
    let (graph, settings) = (walked.graph, &walked.wide);
    let count = |bounds: &raster::Bounds| raster::region_count(id, bounds, settings);
    Ok(match meshed {
        // A shell's inner surface's leaves, split from the solid's tiles, at most the regions
        // of the box of the solid's shapes; an offset's in the solid's box grown.
        Meshed::Shell(_) | Meshed::Offset(_) => (count(&solid)?, solid),
        // Its leaves at its body's regions, and its lists, a region for each
        // `STRUTS_A_REGION` struts they may hold (ADR-0059).
        Meshed::Lattice(l) => {
            let regions = count(&solid)?;
            let listed = regions.saturating_mul(beams(graph, id, l)?.most_listed(settings));
            (regions.saturating_add(listed.div_ceil(lattice::STRUTS_A_REGION)), solid)
        }
        Meshed::Opening(_) | Meshed::Closing(_) => (count(&solid)?.saturating_mul(2), solid),
        Meshed::Tpms(t) => {
            // g's leaves in the box of the body's shapes grown, and the sheet's leaves at the
            // body's regions, at most as many as the box holds.
            let sheet = sheet(graph, t)?.placed(walked.placement((id, place))?);
            let mesh = tpms::mesh_bounds(&solid, &sheet, settings);
            (count(&mesh)?.saturating_add(count(&solid)?), mesh)
        }
    })
}

/// The leaf-sized regions an instance's own shape considers, and its placed box: none for
/// an instance with no shape of its own, or whose box holds nothing.
fn own_regions(
    walked: &Walked<'_>,
    instance: Instance,
    boxes: &Boxes,
) -> Result<Option<(u64, raster::Bounds)>, EvalError> {
    let Some(solid) = boxes.get(&instance).copied().flatten() else {
        return Ok(None);
    };
    match walked.graph.get(instance.0)?.role() {
        Role::Meshed(meshed) => meshed_regions(walked, instance, meshed, solid).map(Some),
        Role::Shape(_) => {
            Ok(Some((raster::region_count(instance.0, &solid, &walked.wide)?, solid)))
        }
        Role::Placed(_) | Role::Joined(_) | Role::Other(_) => Ok(None),
    }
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
    walked: &Walked<'_>,
    counted: &BTreeMap<Instance, Counted>,
) -> Result<(), EvalError> {
    let settings = &walked.wide;
    let (mut joins, mut below) = (0_u64, BTreeMap::new());
    for (instance, parts) in walked.parts() {
        // Every instance walked was counted, and its parts, of lower ids, before it.
        let found = counted.get(instance).ok_or(GraphError::UnknownNode(instance.0))?;
        let (mut summed, mut bounds) = (0_u64, found.bounds);
        for part in parts {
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
        if let Some(rounds) = rounds(parts.len()) {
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
