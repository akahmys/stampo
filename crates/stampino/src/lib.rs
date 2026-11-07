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
mod hermite;
pub mod law;
mod layers;
pub mod map;
pub mod mesh;
pub mod offset;
pub mod path;
mod point;
mod raster;
pub mod scalar;
mod scroll;
pub mod sdf;
pub mod settings;
pub mod source;
pub mod stl;
pub mod surface;
pub mod thickness;
mod tpms;
mod transform;
pub mod unit;

pub use error::EvalError;
pub use mesh::{Mesh, surface_nets};
pub use offset::{closing, offset, opening};
pub use scalar::Scalar;
pub use settings::Settings;
pub use source::{Source, Sourced, evaluate_with_sources};
pub use stl::write_stl;
pub use thickness::thin_walls;
pub use transform::copy_angle;
pub use unit::Unit;

use std::collections::{BTreeMap, BTreeSet};

use brodo::grid::Grid;
use brodo::meta::GridMeta;
use stampino_param::{
    CircularPattern, Curve, FORMAT, Graph, GraphError, Kind, Law, Node, NodeId, Profile,
    Thickening, Tpms, graph_hash,
};

use crate::layers::{Layers, Tag};
use crate::scalar::Dual;
use crate::surface::Ruled;
use crate::transform::Rotation;

/// A node to evaluate, turned about the z axis by an angle: the node, and the angle's bits.
pub(crate) type Instance = (NodeId, u64);

/// Each TPMS instance's sheet field, kept from evaluation for Hermite data (ADR-0020).
pub(crate) type Sheets = BTreeMap<Instance, tpms::SheetField>;

/// An SDF evaluated, and its metadata.
#[derive(Debug, Clone)]
pub struct Sdf {
    /// The narrow-band SDF: leaves within the band, tiles inside it, the background outside.
    pub grid: Grid<f32>,
    /// Its metadata: named `sdf`, in the settings' unit and voxel size, voxel `i` at its
    /// centre, and in its free pairs the graph's hash (`stampino.graph_hash`, hex) and the
    /// canonical format's version (`stampino.format`).
    pub meta: GridMeta,
    /// Hermite data on the SDF's topology, if the settings ask for it (ADR-0020): to write,
    /// `Hermite::entries` with [`Sdf::hermite_meta`] and `brodo::cache::write`.
    pub hermite: Option<brodo::hermite::Hermite>,
}

impl Sdf {
    /// The metadata Hermite data on this SDF is written with (ADR-0020): the SDF's, named
    /// `hermite`, without `sdf.version`, which brodo refuses on a Hermite set's grids
    /// (`HermiteError::ClaimsSdf`). Its transform, the SDF's, takes point v to the corner
    /// of voxel v, as brodo's Hermite format has it.
    #[must_use]
    pub fn hermite_meta(&self) -> GridMeta {
        let mut meta = self.meta.clone();
        "hermite".clone_into(&mut meta.name);
        meta.extra.remove(brodo::meta::SDF_KEY);
        meta
    }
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
    let mut sheets = Sheets::new();
    let keep = settings.hermite_steps().is_some();
    let grid = layers(graph, root, settings, false, keep.then_some(&mut sheets))?.0.sdf;
    let asked = hermite::asked(graph, root, settings, sheets)?;
    let hermite = asked.map(|asked| asked.make(&grid, settings)).transpose()?;
    Ok(Sdf { grid, meta, hermite })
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
    mut sheets: Option<&mut Sheets>,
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
            Node::Tpms(t) => {
                let body = take(&mut grids, &mut uses, (t.body(), bits))?;
                let (cut, field) = tpms::cut(id, body, (sheet(graph, t)?, angle), settings, tag)?;
                if let (Some(sheets), Some(field)) = (sheets.as_deref_mut(), field) {
                    sheets.insert((id, bits), field);
                }
                cut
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
        | Node::Tpms(_)
            if sourced =>
        {
            table.push(instance);
            Ok(Tag::On(u32::try_from(table.len()).map_err(|_| EvalError::MeshTooLarge)?))
        }
        Node::Cylinder(_)
        | Node::Extrusion(_)
        | Node::Revolution(_)
        | Node::Thickening(_)
        | Node::Scroll(_)
        | Node::Tpms(_) => Ok(Tag::Off),
    }
}

/// A TPMS's parameters, as `graph`'s values come to.
fn sheet(graph: &Graph, t: &Tpms) -> Result<tpms::Sheet, EvalError> {
    let (period, thickness) = (graph.number(t.period())?, graph.number(t.thickness())?);
    Ok(tpms::Sheet { kind: t.kind(), period, thickness })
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
fn uses(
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

/// The box holding every shape `instance` reaches, each turned as it is reached; none if it
/// reaches none. Walked with a stack, each instance once.
fn reached_bounds(
    graph: &Graph,
    instance: Instance,
    settings: &Settings,
) -> Result<Option<raster::Bounds>, EvalError> {
    let (mut out, mut seen, mut stack): (Option<raster::Bounds>, _, _) =
        (None, BTreeSet::from([instance]), vec![instance]);
    while let Some((id, bits)) = stack.pop() {
        let (node, angle) = (graph.get(id)?, f64::from_bits(bits));
        if let Some(bounds) = shape_bounds(node, graph, settings)? {
            let turned = Rotation::about_z(angle).bounds(&bounds);
            out = Some(match out {
                None => turned,
                Some(b) => raster::Bounds {
                    lo: [0, 1, 2].map(|a| b.lo[a].min(turned.lo[a])),
                    hi: [0, 1, 2].map(|a| b.hi[a].max(turned.hi[a])),
                },
            });
        }
        for part in parts(graph, id, node, angle)? {
            if seen.insert(part) {
                stack.push(part);
            }
        }
    }
    Ok(out)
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
        | Node::Difference(_)
        | Node::Tpms(_) => return Ok(None),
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
    let field = shape_field(graph, id, node)?;
    let bounds = shape_bounds(node, graph, settings)?.ok_or(GraphError::UnknownNode(id))?;
    let rotation = Rotation::about_z(angle);
    let turned = rotation.bounds(&bounds);
    let phi = (|p| field.at(rotation.invert(p)), field.lipschitz());
    raster::rasterize(id, &turned, settings, phi, tag)
}

/// A shape's field in its own frame, unturned: the one both rasterizing and evaluating at a
/// point use (ADR-0020).
pub(crate) enum ShapeField<'g> {
    /// A signed distance in closed form.
    Closed(Closed<'g>),
    /// A closed curve extruded or turned, its distance by the curve's nearest point.
    Profiled(Profiled<'g>),
    /// A thickening's field, changing faster than the distance (ADR-0028).
    Thickened(Box<Thickened<'g>>),
    /// A scroll's field, changing faster than the distance (ADR-0028).
    Scrolled(Box<scroll::Scrolled<'g>>),
    /// A TPMS sheet's field, from the mesh its voxels were valued from (ADR-0020).
    Sheet(Box<tpms::SheetField>),
}

/// A thickening ready to evaluate: its field d − τ(t*)/2, d the distance to the surface and
/// t* its nearest point's t, and its declared Lipschitz constant (ADR-0028).
pub(crate) struct Thickened<'g> {
    surface: Ruled<'g>,
    law: &'g Law,
    lipschitz: f64,
}

impl Thickened<'_> {
    const SEARCH: curve::Search = curve::Search::DEFAULT;

    /// The field at `p`.
    fn at(&self, p: [f64; 3]) -> Result<f64, EvalError> {
        let near = self.surface.nearest(p, &Self::SEARCH)?;
        Ok(near.distance - 0.5 * law::value::<f64>(self.law, near.t)?)
    }

    /// The face deciding at `p` (ADR-0020): the surface's side `p` lies on, `side +` along
    /// S_s × S_t, `side −` against it, where its nearest point is within the surface; where
    /// that point is on its edge, the edge, `edge s0`, `edge s1`, `edge t0` or `edge t1`.
    /// Its normal is not had here: NaN.
    fn face(&self, p: [f64; 3]) -> Result<Face, EvalError> {
        let near = self.surface.nearest(p, &Self::SEARCH)?;
        let (ordinal, name) = match (near.s, near.t) {
            (s, _) if s <= 0.0 => (2, "edge s0"),
            (s, _) if s >= 1.0 => (3, "edge s1"),
            (_, t) if t <= 0.0 => (4, "edge t0"),
            (_, t) if t >= 1.0 => (5, "edge t1"),
            (s, t) => {
                let n = self.surface.normal(s, t)?;
                let side: f64 = (0..3).map(|i| (p[i] - near.point[i]) * n[i]).sum();
                if side >= 0.0 { (0, "side +") } else { (1, "side −") }
            }
        };
        Ok(Face { ordinal, name: name.to_owned(), normal: [f64::NAN; 3] })
    }
}

/// A signed distance in closed form, generic over the scalar (ARCHITECTURE.md §4.5).
pub(crate) enum Closed<'g> {
    /// The cylinder of `radius` on the z axis, z in `z`.
    Cylinder { radius: f64, z: [f64; 2] },
    /// The extrusion of `polygon`, z in `z`.
    Extrusion { polygon: &'g [[f64; 2]], z: [f64; 2] },
    /// The full turn about z of `polygon`, in the (ρ, z) half-plane.
    Revolution { polygon: &'g [[f64; 2]] },
}

impl Closed<'_> {
    /// The signed distance at `p`.
    pub(crate) fn at<T: Scalar>(&self, p: [T; 3]) -> T {
        match *self {
            Self::Cylinder { radius, z: [lo, hi] } => {
                sdf::cylinder(p, T::from_f64(radius), T::from_f64(lo), T::from_f64(hi))
            }
            Self::Extrusion { polygon, z: [lo, hi] } => {
                sdf::extrusion(p, polygon, T::from_f64(lo), T::from_f64(hi))
            }
            Self::Revolution { polygon } => sdf::revolution(p, polygon),
        }
    }

    /// The face that decides the distance at `p`, and its outward normal there, by hand
    /// (ADR-0020): the side or an end of a cylinder or an extrusion, whichever of the
    /// distances in the plane and along z is the larger, the side on a tie; the polygon's
    /// nearest edge, or a revolution's nearest edge off the axis. None for a revolution
    /// with no edge off the axis.
    pub(crate) fn face(&self, [x, y, z]: [f64; 3]) -> Option<Face> {
        let end = |count: usize, range: [f64; 2]| end_face(count, range, z);
        Some(match *self {
            Self::Cylinder { radius, z: range } => {
                let rho = x.hypot(y);
                if rho - radius >= sdf::axial(z, range[0], range[1]) {
                    let normal = if rho > 0.0 { [x / rho, y / rho, 0.0] } else { [1.0, 0.0, 0.0] };
                    Face { ordinal: 0, name: "side".to_owned(), normal }
                } else {
                    end(1, range)
                }
            }
            Self::Extrusion { polygon, z: range } => {
                if sdf::polygon([x, y], polygon) >= sdf::axial(z, range[0], range[1]) {
                    let (k, t) = sdf::nearest_edge([x, y], polygon, |_, _| true)?;
                    let [nx, ny] = sdf::outward_normal(polygon, k, t);
                    Face { ordinal: k, name: format!("side {k}"), normal: [nx, ny, 0.0] }
                } else {
                    end(polygon.len(), range)
                }
            }
            Self::Revolution { polygon } => {
                let rho = x.hypot(y);
                let (k, t) = sdf::nearest_edge([rho, z], polygon, sdf::off_axis)?;
                let [n_rho, nz] = sdf::outward_normal(polygon, k, t);
                let [cx, cy] = if rho > 0.0 { [x / rho, y / rho] } else { [1.0, 0.0] };
                Face { ordinal: k, name: format!("edge {k}"), normal: [n_rho * cx, n_rho * cy, nz] }
            }
        })
    }

    /// The kind of node, as a group's name gives it.
    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Self::Cylinder { .. } => "cylinder",
            Self::Extrusion { .. } => "extrusion",
            Self::Revolution { .. } => "revolution",
        }
    }
}

/// An extrusion's end nearer `z` in `range`, numbered after its `count` sides: its bottom,
/// then its top.
fn end_face(count: usize, [lo, hi]: [f64; 2], z: f64) -> Face {
    let top = z >= 0.5 * (lo + hi);
    let ordinal = if top { count + 1 } else { count };
    let (name, normal) = if top { ("top", 1.0) } else { ("bottom", -1.0) };
    Face { ordinal, name: name.to_owned(), normal: [0.0, 0.0, normal] }
}

/// A closed curve extruded along z, from `z`'s first to its second, or turned about z in the
/// (ρ, z) half-plane where `z` is none: its distance in the plane by the curve's nearest
/// point, the sign by its pseudo-normal (`curve::signed_distance`).
pub(crate) struct Profiled<'g> {
    curve: &'g Curve,
    turn: f64,
    z: Option<[f64; 2]>,
    /// Distances in the plane already found: a column of voxels, or voxels at one (ρ, z) by
    /// the lattice's symmetries, share one.
    memo: Memo,
}

impl Profiled<'_> {
    const SEARCH: curve::Search = curve::Search::DEFAULT;

    /// The point of the curve's plane `p` lies on: (x, y) for an extrusion, (ρ, z) for a
    /// revolution.
    fn plane(&self, [x, y, z]: [f64; 3]) -> [f64; 2] {
        if self.z.is_some() { [x, y] } else { [x.hypot(y), z] }
    }

    /// A vector of the curve's plane at `p`, in space: as it is for an extrusion, turned
    /// into `p`'s half-plane for a revolution.
    fn lift(&self, [a, b]: [f64; 2], [x, y, _]: [f64; 3]) -> [f64; 3] {
        if self.z.is_some() {
            return [a, b, 0.0];
        }
        let rho = x.hypot(y);
        if rho > 0.0 { [a * x / rho, a * y / rho, b] } else { [a, 0.0, b] }
    }

    /// The signed distance at `p`.
    fn at(&self, p: [f64; 3]) -> Result<f64, EvalError> {
        let q = self.plane(p);
        let find = || curve::signed_distance(self.curve, q, self.turn, &Self::SEARCH);
        let d = self.memo.get(q, find)?;
        Ok(self.z.map_or(d, |[lo, hi]| sdf::extruded(d, p[2], lo, hi)))
    }

    /// The signed distance at `p` and its gradient: in the plane the curve's outward normal
    /// at its nearest point, the distance's gradient where that point is smooth; the
    /// derivative through the moving point, which the search finds only within its
    /// tolerance, points nowhere at a crossing (ADR-0020).
    fn dual(&self, p: [f64; 3]) -> Result<Dual, EvalError> {
        let foot = curve::outward(self.curve, self.plane(p), self.turn, &Self::SEARCH)?;
        let d = Dual { value: foot.distance, gradient: self.lift(foot.normal, p) };
        Ok(self.z.map_or(d, |[lo, hi]| {
            let z = Dual::variable(p[2], 2);
            sdf::extruded(d, z, Dual::from_f64(lo), Dual::from_f64(hi))
        }))
    }

    /// The face deciding at `p`: an extrusion's side by the span of the curve's nearest
    /// point, or its end, as a polygon's; a revolution's edge by that span.
    fn face(&self, p: [f64; 3]) -> Result<Face, EvalError> {
        let foot = curve::outward(self.curve, self.plane(p), self.turn, &Self::SEARCH)?;
        let k = foot.span;
        let normal = self.lift(foot.normal, p);
        let side = |name: &str| Face { ordinal: k, name: format!("{name} {k}"), normal };
        Ok(match self.z {
            Some([lo, hi]) if foot.distance < sdf::axial(p[2], lo, hi) => {
                end_face(curve::spans(self.curve), [lo, hi], p[2])
            }
            Some(_) => side("side"),
            None => side("edge"),
        })
    }

    /// The kind of node, as a group's name gives it.
    const fn kind(&self) -> &'static str {
        if self.z.is_some() { "extrusion" } else { "revolution" }
    }
}

/// A face of a shape in closed form: its number among the shape's faces, its name, and
/// its outward unit normal at a point, in the shape's frame.
pub(crate) struct Face {
    /// Its number: a cylinder's side 0, bottom 1, top 2; an extrusion's sides by their
    /// edges, then its bottom and top; a revolution's edges.
    pub(crate) ordinal: usize,
    /// Its name within its shape.
    pub(crate) name: String,
    /// Its outward unit normal.
    pub(crate) normal: [f64; 3],
}

impl ShapeField<'_> {
    /// The field at `p`, in the shape's frame.
    pub(crate) fn at(&self, p: [f64; 3]) -> Result<f64, EvalError> {
        match self {
            Self::Closed(closed) => Ok(closed.at(p)),
            Self::Profiled(profiled) => profiled.at(p),
            Self::Thickened(thickened) => thickened.at(p),
            Self::Scrolled(scrolled) => scrolled.field(p, &curve::Search::DEFAULT),
            Self::Sheet(sheet) => Ok(sheet.at(p)),
        }
    }

    /// Whether the field is found numerically, changing faster than the distance, its
    /// gradient not had in closed form (ADR-0020).
    pub(crate) const fn numeric(&self) -> bool {
        match self {
            Self::Closed(_) | Self::Profiled(_) | Self::Sheet(_) => false,
            Self::Thickened(_) | Self::Scrolled(_) => true,
        }
    }

    /// How many times as fast as the distance the field changes at most.
    pub(crate) const fn lipschitz(&self) -> f64 {
        match self {
            Self::Closed(_) | Self::Profiled(_) | Self::Sheet(_) => 1.0,
            Self::Thickened(thickened) => thickened.lipschitz,
            Self::Scrolled(scrolled) => scrolled.lipschitz,
        }
    }

    /// The field at `p` and its gradient, in the shape's frame; NaN for a field found
    /// numerically, so that it is never taken for one.
    pub(crate) fn dual(&self, p: [f64; 3]) -> Result<Dual, EvalError> {
        Ok(match self {
            Self::Closed(closed) => {
                let [x, y, z] = p;
                closed.at([Dual::variable(x, 0), Dual::variable(y, 1), Dual::variable(z, 2)])
            }
            Self::Profiled(profiled) => profiled.dual(p)?,
            Self::Sheet(sheet) => sheet.dual(p),
            Self::Thickened(_) | Self::Scrolled(_) => {
                Dual { value: self.at(p)?, gradient: [f64::NAN; 3] }
            }
        })
    }

    /// The kind of shape and its face deciding at `p`, in the shape's frame; none for a
    /// revolution with no edge off the axis.
    pub(crate) fn face(&self, p: [f64; 3]) -> Result<Option<(&'static str, Face)>, EvalError> {
        Ok(match self {
            Self::Closed(closed) => closed.face(p).map(|face| (closed.kind(), face)),
            Self::Profiled(profiled) => Some((profiled.kind(), profiled.face(p)?)),
            Self::Thickened(thickened) => Some(("thickening", thickened.face(p)?)),
            Self::Scrolled(scrolled) => {
                Some(("scroll", scrolled.face(p, &curve::Search::DEFAULT)?))
            }
            Self::Sheet(sheet) => Some(("tpms", sheet.face(p))),
        })
    }
}

/// The field of the shape `node`, the node `id` of `graph`.
pub(crate) fn shape_field<'g>(
    graph: &'g Graph,
    id: NodeId,
    node: &'g Node,
) -> Result<ShapeField<'g>, EvalError> {
    Ok(match node {
        Node::Cylinder(c) => {
            let [r, z_min, z_max] = [c.radius(), c.z_min(), c.z_max()].map(|v| graph.number(v));
            ShapeField::Closed(Closed::Cylinder { radius: r?, z: [z_min?, z_max?] })
        }
        Node::Extrusion(e) => {
            let (z_min, z_max) = (graph.number(e.z_min())?, graph.number(e.z_max())?);
            match e.profile() {
                Profile::Polygon(polygon) => {
                    ShapeField::Closed(Closed::Extrusion { polygon, z: [z_min, z_max] })
                }
                Profile::Curve(c) => {
                    let (curve, turn) = closed_curve(graph, *c)?;
                    let z = Some([z_min, z_max]);
                    ShapeField::Profiled(Profiled { curve, turn, z, memo: Memo::default() })
                }
            }
        }
        Node::Thickening(t) => {
            let (surface, law) = thickening(graph, t)?;
            let lipschitz = graph.number(t.lipschitz())?;
            ShapeField::Thickened(Box::new(Thickened { surface, law, lipschitz }))
        }
        Node::Scroll(s) => ShapeField::Scrolled(Box::new(scroll::Scrolled::new(graph, s)?)),
        Node::Revolution(r) => match r.profile() {
            Profile::Polygon(polygon) => ShapeField::Closed(Closed::Revolution { polygon }),
            Profile::Curve(c) => {
                let (curve, turn) = closed_curve(graph, *c)?;
                ShapeField::Profiled(Profiled { curve, turn, z: None, memo: Memo::default() })
            }
        },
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
        | Node::Difference(_) => return Err(EvalError::NotASolid { node: id }),
        // A sheet's field is had from its mesh, kept from evaluation (`Sheets`), not alone.
        Node::Tpms(_) => return Err(EvalError::NotASolid { node: id }),
    })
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
    Ok((c, curve::orientation(id, c)?))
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
