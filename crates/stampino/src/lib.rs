//! Evaluation of `stampino-param` shape graphs into SDFs, meshes and reports
//! (ARCHITECTURE.md §5).
//!
//! A graph is built of `stampino-param`'s nodes and evaluated with settings into an SDF and
//! its metadata (ARCHITECTURE.md §7):
//!
//! ```
//! use stampino::{Settings, Unit, evaluate};
//! use stampino_param::{Cylinder, Graph, Node};
//!
//! let mut graph = Graph::new();
//! let root = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
//! let settings = Settings::new(0.5, Settings::DEFAULT_BAND, Unit::Millimetre)?;
//! let sdf = evaluate(&graph, root, &settings)?;
//! assert_eq!(sdf.meta.unit, "mm");
//! // Voxel (0, 0, 10) has its centre at (0.25, 0.25, 5.25) mm, deep inside: the band's
//! // inner value, −3 voxels of 0.5 mm.
//! assert_eq!(sdf.grid.value_at([0, 0, 10])?, -1.5);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

/// brodo, at the revision stampino is built with, so that its types are the ones `evaluate`
/// returns.
pub use brodo;

mod csg;
pub mod curve;
pub mod error;
pub mod law;
mod layers;
pub mod map;
pub mod mesh;
pub mod path;
mod raster;
pub mod scalar;
mod scroll;
pub mod sdf;
pub mod settings;
pub mod source;
pub mod stl;
pub mod surface;
pub mod thickness;
mod transform;
pub mod unit;

pub use error::EvalError;
pub use mesh::{Mesh, surface_nets};
pub use scalar::Scalar;
pub use settings::Settings;
pub use source::{Source, Sourced, evaluate_with_sources};
pub use stl::write_stl;
pub use thickness::thin_walls;
pub use unit::Unit;

use std::collections::{BTreeMap, BTreeSet};

use brodo::grid::Grid;
use brodo::meta::GridMeta;
use stampino_param::{
    Curve, FORMAT, Graph, GraphError, Kind, Law, Node, NodeId, Profile, Revolution, Thickening,
    graph_hash,
};

use crate::layers::{Layers, Tag};
use crate::surface::Ruled;
use crate::transform::Rotation;

/// A node to evaluate, turned about the z axis by an angle: the node, and the angle's bits.
pub(crate) type Instance = (NodeId, u64);

/// An SDF evaluated, and its metadata.
#[derive(Debug, Clone)]
pub struct Sdf {
    /// The narrow-band SDF: leaves within the band, tiles inside it, the background outside.
    pub grid: Grid<f32>,
    /// Its metadata: named `sdf`, in the settings' unit and voxel size, voxel `i` at its
    /// centre, and in its free pairs the graph's hash (`stampino.graph_hash`, hex) and the
    /// canonical format's version (`stampino.format`).
    pub meta: GridMeta,
}

/// Evaluates the node `root` of `graph` into a narrow-band SDF and its metadata
/// (ARCHITECTURE.md §5.1, §7, ADR-0016).
///
/// # Errors
///
/// [`EvalError::Graph`] if `graph` holds no node `root`; [`EvalError::OutOfRange`] if a
/// node's band reaches beyond brodo's voxel coordinates; brodo's errors from building the
/// grids and their metadata.
pub fn evaluate(graph: &Graph, root: NodeId, settings: &Settings) -> Result<Sdf, EvalError> {
    let meta = meta(graph, root, settings)?;
    Ok(Sdf { grid: layers(graph, root, settings, false)?.0.sdf, meta })
}

/// The metadata of the SDF of `root`: the settings', with the graph's hash and format.
fn meta(graph: &Graph, root: NodeId, settings: &Settings) -> Result<GridMeta, EvalError> {
    let hash: String = graph_hash(graph, root)?.iter().map(|b| format!("{b:02x}")).collect();
    let extra = BTreeMap::from([
        ("stampino.format".to_owned(), FORMAT.to_string()),
        ("stampino.graph_hash".to_owned(), hash),
    ]);
    settings.meta(extra)
}

/// The narrow-band SDF of the node `root` of `graph`.
///
/// What is evaluated is a node turned by an angle: a pattern turns its operand once per
/// copy, a union passes its angle to its operands (ADR-0017). The instances `root` reaches
/// are evaluated in the order of their ids, each before every one that uses it; an
/// instance's grid is handed to its last user and copied for the others.
///
/// It fails as [`evaluate`] does, but for the metadata.
pub(crate) fn layers(
    graph: &Graph,
    root: NodeId,
    settings: &Settings,
    sourced: bool,
) -> Result<(Layers, Vec<Instance>), EvalError> {
    let root = (root, 0.0_f64.to_bits());
    let mut uses = uses(graph, root, settings)?;
    within_budget(graph, root, &uses, settings)?;
    let (mut grids, mut table) = (BTreeMap::new(), Vec::new());
    let order: Vec<Instance> = uses.keys().copied().collect();
    for (id, bits) in order {
        let angle = f64::from_bits(bits);
        let node = graph.get(id)?;
        let tag = tag(node, (id, bits), sourced, &mut table)?;
        let grid = match node {
            Node::Curve(_)
            | Node::Law(_)
            | Node::MeridionalMap(_)
            | Node::OnMap(_)
            | Node::Ruled(_)
            | Node::Parameter(_)
            | Node::Formula(_) => {
                return Err(EvalError::NotASolid { node: id });
            }
            Node::Cylinder(_)
            | Node::Extrusion(_)
            | Node::Revolution(_)
            | Node::Thickening(_)
            | Node::Scroll(_) => rasterize_shape(graph, id, node, angle, settings, tag)?,
            Node::Union(_) | Node::CircularPattern(_) | Node::Composite(_) => {
                let mut parts = parts(graph, id, node, angle)?.into_iter();
                let first = parts.next().ok_or(GraphError::UnknownNode(id))?;
                let mut grid = take(&mut grids, &mut uses, first)?;
                for part in parts {
                    grid = csg::union(grid, &take(&mut grids, &mut uses, part)?)?;
                }
                grid
            }
            Node::Difference(d) => {
                let from = take(&mut grids, &mut uses, (d.from(), bits))?;
                csg::difference(from, &take(&mut grids, &mut uses, (d.minus(), bits))?)?
            }
        };
        grids.insert((id, bits), grid);
    }
    Ok((take(&mut grids, &mut uses, root)?, table))
}

/// Whether the shape `node`, as `instance`, keeps its source, and under which number: its
/// place in `table`, from 1. Unions and patterns rasterize nothing of their own.
fn tag(
    node: &Node,
    instance: Instance,
    sourced: bool,
    table: &mut Vec<Instance>,
) -> Result<Tag, EvalError> {
    match node {
        Node::Union(_)
        | Node::CircularPattern(_)
        | Node::Curve(_)
        | Node::Law(_)
        | Node::MeridionalMap(_)
        | Node::OnMap(_)
        | Node::Ruled(_)
        | Node::Parameter(_)
        | Node::Formula(_)
        | Node::Composite(_)
        | Node::Difference(_) => Ok(Tag::Off),
        Node::Cylinder(_)
        | Node::Extrusion(_)
        | Node::Revolution(_)
        | Node::Thickening(_)
        | Node::Scroll(_)
            if sourced =>
        {
            table.push(instance);
            Ok(Tag::On(u32::try_from(table.len()).map_err(|_| EvalError::MeshTooLarge)?))
        }
        Node::Cylinder(_)
        | Node::Extrusion(_)
        | Node::Revolution(_)
        | Node::Thickening(_)
        | Node::Scroll(_) => Ok(Tag::Off),
    }
}

/// The instances a node turned by `angle` is the union of: its operands at the same angle,
/// each once however often a union repeats it, or a pattern's copies of its operand.
fn parts(graph: &Graph, id: NodeId, node: &Node, angle: f64) -> Result<Vec<Instance>, EvalError> {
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
        Node::Composite(composite) => {
            vec![(composite.root().ok_or(GraphError::UnknownNode(id))?, angle.to_bits())]
        }
        Node::CircularPattern(pattern) => {
            let count = graph.copies(id, pattern.count())?;
            (0..count)
                .map(|k| (pattern.operand(), transform::copy_angle(angle, k, count).to_bits()))
                .collect()
        }
    })
}

/// How many times each instance `root` reaches is used: once by `root`'s caller, and once
/// per place it appears among the parts of an instance reached. Walked with a stack.
///
/// Patterns nest, so instances multiply; each costs at least one region, so the walk stops
/// as soon as there are more than the settings' budget, before it is finished (TESTING.md
/// T10).
fn uses(
    graph: &Graph,
    root: Instance,
    settings: &Settings,
) -> Result<BTreeMap<Instance, usize>, EvalError> {
    let mut uses = BTreeMap::from([(root, 1)]);
    let mut seen = BTreeSet::from([root]);
    let mut stack = vec![root];
    while let Some((id, bits)) = stack.pop() {
        for part in parts(graph, id, graph.get(id)?, f64::from_bits(bits))? {
            *uses.entry(part).or_insert(0) += 1;
            if seen.insert(part) {
                stack.push(part);
            }
        }
        let instances = u64::try_from(seen.len()).unwrap_or(u64::MAX);
        if instances > settings.max_regions() {
            let most = settings.max_regions();
            return Err(EvalError::OverBudget { node: id, regions: instances, most });
        }
    }
    Ok(uses)
}

/// The grid of `instance` for one of its uses: moved out at its last use, copied before.
fn take(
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
fn within_budget(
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
        let Some(bounds) = shape_bounds(node, graph, settings)? else {
            continue;
        };
        let turned = Rotation::about_z(f64::from_bits(bits)).bounds(&bounds);
        let shape = raster::region_count(id, &turned, settings)?;
        regions = regions.saturating_add(shape.saturating_mul(through));
        if regions > settings.max_regions() {
            return Err(EvalError::OverBudget { node: id, regions, most: settings.max_regions() });
        }
    }
    Ok(())
}

/// The box outside which a shape's distance is at least the band's half-width, unturned;
/// none for a union or a pattern, which rasterize nothing of their own.
fn shape_bounds(
    node: &Node,
    graph: &Graph,
    settings: &Settings,
) -> Result<Option<raster::Bounds>, EvalError> {
    let band = settings.band_width();
    // A curve lies within its control points' hull, its weights being positive.
    let points = |profile: &Profile| -> Result<Vec<[f64; 2]>, EvalError> {
        match profile {
            Profile::Polygon(polygon) => Ok(polygon.clone()),
            Profile::Curve(c) => Ok(closed_curve(graph, *c)?.0.points().to_vec()),
        }
    };
    let (lo, hi, z_min, z_max) = match node {
        Node::Cylinder(c) => {
            let r = graph.number(c.radius())?;
            ([-r; 2], [r; 2], graph.number(c.z_min())?, graph.number(c.z_max())?)
        }
        Node::Extrusion(e) => {
            let (lo, hi) = profile_box(&points(e.profile())?);
            (lo, hi, graph.number(e.z_min())?, graph.number(e.z_max())?)
        }
        Node::Revolution(r) => {
            let ([_, z_min], [rho, z_max]) = profile_box(&points(r.profile())?);
            let rho = rho.max(0.0);
            ([-rho; 2], [rho; 2], z_min, z_max)
        }
        // The surface lies within the solid of revolution of its meridians' control points,
        // and the solid within half the largest thickness of it, the law within its control
        // values' hull.
        Node::Scroll(s) => {
            let (rho, [z_min, z_max]) = scroll::Scrolled::new(graph, s)?.reach();
            ([-rho; 2], [rho; 2], z_min, z_max)
        }
        Node::Thickening(t) => thickening_box(graph, t)?,
        Node::Union(_)
        | Node::CircularPattern(_)
        | Node::Curve(_)
        | Node::Law(_)
        | Node::MeridionalMap(_)
        | Node::OnMap(_)
        | Node::Ruled(_)
        | Node::Parameter(_)
        | Node::Formula(_)
        | Node::Composite(_)
        | Node::Difference(_) => return Ok(None),
    };
    Ok(Some(raster::Bounds {
        lo: [lo[0] - band, lo[1] - band, z_min - band],
        hi: [hi[0] + band, hi[1] + band, z_max + band],
    }))
}

/// The smallest and largest of a profile's coordinates, each axis apart.
fn profile_box(profile: &[[f64; 2]]) -> ([f64; 2], [f64; 2]) {
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for vertex in profile {
        for ((l, h), c) in lo.iter_mut().zip(hi.iter_mut()).zip(vertex) {
            *l = l.min(*c);
            *h = h.max(*c);
        }
    }
    (lo, hi)
}

/// The shape `node`, turned by `angle`, rasterized into its band.
fn rasterize_shape(
    graph: &Graph,
    id: NodeId,
    node: &Node,
    angle: f64,
    settings: &Settings,
    tag: Tag,
) -> Result<Layers, EvalError> {
    let search = curve::Search::DEFAULT;
    let shape = Shape { graph, id, node, angle, settings, tag };
    match node {
        Node::Cylinder(c) => {
            let [r, z_min, z_max] = [c.radius(), c.z_min(), c.z_max()].map(|v| graph.number(v));
            let (r, z_min, z_max) = (r?, z_min?, z_max?);
            shape.rasterize(|p| Ok(sdf::cylinder(p, r, z_min, z_max)))
        }
        Node::Extrusion(e) => {
            let (z_min, z_max) = (graph.number(e.z_min())?, graph.number(e.z_max())?);
            match e.profile() {
                Profile::Polygon(polygon) => {
                    shape.rasterize(|p| Ok(sdf::extrusion(p, polygon, z_min, z_max)))
                }
                Profile::Curve(c) => {
                    let (curve, turn) = closed_curve(graph, *c)?;
                    // The distance in the plane is the same all along a column of voxels.
                    let plane = Memo::default();
                    shape.rasterize(|[x, y, z]| {
                        let d = plane
                            .get([x, y], || curve::signed_distance(curve, [x, y], turn, &search))?;
                        Ok(sdf::extruded(d, z, z_min, z_max))
                    })
                }
            }
        }
        Node::Thickening(t) => thickened(&shape, t, &search),
        Node::Scroll(s) => {
            let scrolled = scroll::Scrolled::new(graph, s)?;
            shape.rasterize_field(|p| scrolled.field(p, &search), scrolled.lipschitz)
        }
        Node::Revolution(r) => revolved(&shape, r, &search),
        Node::Union(_)
        | Node::CircularPattern(_)
        | Node::Curve(_)
        | Node::Law(_)
        | Node::MeridionalMap(_)
        | Node::OnMap(_)
        | Node::Ruled(_)
        | Node::Parameter(_)
        | Node::Formula(_)
        | Node::Composite(_)
        | Node::Difference(_) => Err(EvalError::NotASolid { node: id }),
    }
}

/// Distances already found, by the bits of the plane point they were found at, shared by
/// the threads rasterizing: a value is the same whichever thread finds it first.
#[derive(Default)]
struct Memo(std::sync::Mutex<BTreeMap<[u64; 2], f64>>);

impl Memo {
    /// The distance at `at`, found by `find` unless already known.
    fn get(
        &self,
        at: [f64; 2],
        find: impl FnOnce() -> Result<f64, EvalError>,
    ) -> Result<f64, EvalError> {
        let key = at.map(f64::to_bits);
        let lock = || self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(d) = lock().get(&key) {
            return Ok(*d);
        }
        let d = find()?;
        lock().insert(key, d);
        Ok(d)
    }
}

/// The curve node `id`, and its turn: +1 anticlockwise, −1 clockwise.
fn closed_curve(graph: &Graph, id: NodeId) -> Result<(&Curve, f64), EvalError> {
    let Node::Curve(c) = graph.get(id)? else {
        return Err(EvalError::NotASolid { node: id });
    };
    Ok((c, curve::orientation(c)?))
}

/// A shape to rasterize, and what rasterizing it needs.
struct Shape<'a> {
    graph: &'a Graph,
    id: NodeId,
    node: &'a Node,
    angle: f64,
    settings: &'a Settings,
    tag: Tag,
}

impl Shape<'_> {
    /// Rasterizes `phi`, the shape's signed distance, in its box, both turned by its angle.
    fn rasterize(
        &self,
        phi: impl Fn([f64; 3]) -> Result<f64, EvalError> + Sync,
    ) -> Result<Layers, EvalError> {
        self.rasterize_field(phi, 1.0)
    }

    /// Rasterizes `phi`, the shape's field, changing at most `lipschitz` times as fast as
    /// the distance, in its box, both turned by its angle.
    fn rasterize_field(
        &self,
        phi: impl Fn([f64; 3]) -> Result<f64, EvalError> + Sync,
        lipschitz: f64,
    ) -> Result<Layers, EvalError> {
        let bounds = shape_bounds(self.node, self.graph, self.settings)?
            .ok_or(GraphError::UnknownNode(self.id))?;
        let rotation = Rotation::about_z(self.angle);
        let turned = rotation.bounds(&bounds);
        let field = (|p| phi(rotation.invert(p)), lipschitz);
        raster::rasterize(self.id, &turned, self.settings, field, self.tag)
    }
}

/// The thickening `t` rasterized as `shape`: its field d − τ(t*)/2, classified with its
/// Lipschitz constant (ADR-0028).
fn thickened(
    shape: &Shape<'_>,
    t: &Thickening,
    search: &curve::Search,
) -> Result<Layers, EvalError> {
    let (surface, law) = thickening(shape.graph, t)?;
    shape.rasterize_field(
        |p| {
            let near = surface.nearest(p, search)?;
            Ok(near.distance - 0.5 * law::value::<f64>(law, near.t)?)
        },
        shape.graph.number(t.lipschitz())?,
    )
}

/// The revolution `r` rasterized as `shape`.
fn revolved(
    shape: &Shape<'_>,
    r: &Revolution,
    search: &curve::Search,
) -> Result<Layers, EvalError> {
    match r.profile() {
        Profile::Polygon(polygon) => shape.rasterize(|p| Ok(sdf::revolution(p, polygon))),
        Profile::Curve(c) => {
            let (curve, turn) = closed_curve(shape.graph, *c)?;
            // Voxels at one (ρ, z), by the lattice's symmetries, share one distance.
            let section = Memo::default();
            shape.rasterize(|[x, y, z]| {
                let at = [x.hypot(y), z];
                section.get(at, || curve::signed_distance(curve, at, turn, search))
            })
        }
    }
}

/// A box as its lowest and highest x and y, then its lowest and highest z.
type Box2 = ([f64; 2], [f64; 2], f64, f64);

/// A thickening's box: the solid of revolution of its meridians' control points, grown by
/// half the law's largest control value.
fn thickening_box(graph: &Graph, t: &Thickening) -> Result<Box2, EvalError> {
    let (_, law) = thickening(graph, t)?;
    let half = 0.5 * law.values().iter().copied().fold(0.0, f64::max);
    let mut hull = Vec::new();
    for meridian in meridians(graph, t.surface())? {
        hull.extend_from_slice(meridian.points());
    }
    let ([_, z_min], [rho, z_max]) = profile_box(&hull);
    let rho = rho.max(0.0) + half;
    Ok(([-rho; 2], [rho; 2], z_min - half, z_max + half))
}

/// The thickening node `t`'s surface and law.
fn thickening<'g>(graph: &'g Graph, t: &Thickening) -> Result<(Ruled<'g>, &'g Law), EvalError> {
    Ok((Ruled::of(graph, t.surface())?, law::of(graph, t.law())?))
}

/// The meridians of a ruled surface node's two paths.
fn meridians(graph: &Graph, surface: NodeId) -> Result<Vec<&Curve>, EvalError> {
    let wrong = |node, expected| EvalError::WrongKind { node, expected };
    let Node::Ruled(ruled) = graph.get(surface)? else {
        return Err(wrong(surface, Kind::Surface));
    };
    let mut out = Vec::new();
    for path in [ruled.from(), ruled.to()] {
        out.push(path::parts(graph, path)?.0);
    }
    Ok(out)
}
