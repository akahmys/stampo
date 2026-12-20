//! The boxes a shape's band lies in, unturned, and the box holding every shape an instance
//! reaches (ARCHITECTURE.md §5).

use std::collections::BTreeSet;

use stampo_param::{Graph, Meshed, Node, Profile, Role, Shape, Thickening};

use crate::error::EvalError;
use crate::field::{closed_curve, thickening};
use crate::instance::{Instance, Placements, parts};
use crate::path;
use crate::settings::Settings;
use crate::{raster, scroll, sweep};

/// The box holding every shape `instance` reaches, each placed as it is reached; none if it
/// reaches none. Walked with a stack, each instance once.
pub(crate) fn reached_bounds(
    graph: &Graph,
    instance: Instance,
    settings: &Settings,
    placements: &mut Placements,
) -> Result<Option<raster::Bounds>, EvalError> {
    let (mut out, mut seen, mut stack): (Option<raster::Bounds>, _, _) =
        (None, BTreeSet::new(), vec![(instance, 0.0_f64)]);
    while let Some(((id, place), margin)) = stack.pop() {
        let key = (id, place, margin.to_bits());
        if !seen.insert(key) {
            continue;
        }
        let node = graph.get(id)?;
        if let Some(bounds) = shape_bounds(node, graph, settings)? {
            let turned = placements
                .placement(id, place)?
                .bounds(&bounds, settings.band_width())
                .grown(margin);
            out = Some(out.map_or(turned, |b| b.hull(turned)));
        }
        let extra = match node.role() {
            Role::Meshed(Meshed::Offset(o)) => {
                (placements.placement(id, place)?.scale() * graph.number(o.distance())?).max(0.0)
            }
            Role::Meshed(Meshed::Closing(c)) => {
                placements.placement(id, place)?.scale() * graph.number(c.radius())?
            }
            Role::Meshed(
                Meshed::Tpms(_) | Meshed::Lattice(_) | Meshed::Shell(_) | Meshed::Opening(_),
            )
            | Role::Shape(_)
            | Role::Placed(_)
            | Role::Joined(_)
            | Role::Other(_) => 0.0,
        };
        let next_margin = margin + extra;
        for part in parts(graph, id, node, place, placements)? {
            stack.push((part, next_margin));
        }
    }
    Ok(out)
}

/// The box outside which the distance of the shape `node` is at least the band's
/// half-width, unturned; none for a node that is no shape, which rasterizes nothing of its
/// own.
pub(crate) fn shape_bounds(
    node: &Node,
    graph: &Graph,
    settings: &Settings,
) -> Result<Option<raster::Bounds>, EvalError> {
    match node.role() {
        Role::Shape(shape) => shape_box(shape, graph, settings).map(Some),
        Role::Placed(_) | Role::Joined(_) | Role::Meshed(_) | Role::Other(_) => Ok(None),
    }
}

/// The box outside which the distance of `shape` is at least the band's half-width,
/// unturned.
pub(crate) fn shape_box(
    shape: Shape<'_>,
    graph: &Graph,
    settings: &Settings,
) -> Result<raster::Bounds, EvalError> {
    let band = settings.band_width();
    // A curve lies within its control points' hull, its weights being positive.
    let points = |profile: &Profile| -> Result<Vec<[f64; 2]>, EvalError> {
        match profile {
            Profile::Polygon(polygon) => Ok(polygon.clone()),
            Profile::Curve(c) => Ok(closed_curve(graph, *c)?.0.points().to_vec()),
        }
    };
    let (lo, hi, z_min, z_max) = match shape {
        Shape::Cylinder(c) => {
            let r = graph.number(c.radius())?;
            ([-r; 2], [r; 2], graph.number(c.z_min())?, graph.number(c.z_max())?)
        }
        Shape::Extrusion(e) => {
            let (lo, hi) = profile_box(&points(e.profile())?);
            (lo, hi, graph.number(e.z_min())?, graph.number(e.z_max())?)
        }
        Shape::Revolution(r) => {
            let ([_, z_min], [rho, z_max]) = profile_box(&points(r.profile())?);
            let rho = rho.max(0.0);
            ([-rho; 2], [rho; 2], z_min, z_max)
        }
        // The surface lies within the solid of revolution of its meridians' control points,
        // and the solid within half the largest thickness of it, the law within its control
        // values' hull.
        Shape::Scroll(s) => {
            let (rho, [z_min, z_max]) = scroll::Scrolled::new(graph, s, None)?.reach();
            ([-rho; 2], [rho; 2], z_min, z_max)
        }
        Shape::Thickening(t) => thickening_box(graph, t)?,
        // The path lies within its box, and the solid within the farthest the profile
        // reaches from it.
        Shape::Sweep(s) => {
            let (lo, hi) = path::bounds(graph, s.path())?;
            let r = sweep::Swept::new(graph, s)?.reach();
            ([lo[0] - r, lo[1] - r], [hi[0] + r, hi[1] + r], lo[2] - r, hi[2] + r)
        }
        // The path lies within its box, and the solid within the farthest any section's
        // control point reaches from it.
        Shape::Loft(l) => {
            let (lo, hi) = path::bounds(graph, l.path())?;
            let r = sweep::Swept::loft(graph, l)?.reach();
            ([lo[0] - r, lo[1] - r], [hi[0] + r, hi[1] + r], lo[2] - r, hi[2] + r)
        }
    };
    Ok(raster::Bounds {
        lo: [lo[0] - band, lo[1] - band, z_min - band],
        hi: [hi[0] + band, hi[1] + band, z_max + band],
    })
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

/// A box as its lowest and highest x and y, then its lowest and highest z.
type Box2 = ([f64; 2], [f64; 2], f64, f64);

/// A thickening's box: the hull of its ruled surface's two paths' boxes, grown by half the
/// law's largest control value.
fn thickening_box(graph: &Graph, t: &Thickening) -> Result<Box2, EvalError> {
    let (_, law) = thickening(graph, t)?;
    let half = 0.5 * law.values().iter().copied().fold(0.0, f64::max);
    let Node::Ruled(ruled) = graph.get(t.surface())? else {
        return Err(EvalError::WrongKind {
            node: t.surface(),
            expected: stampo_param::Kind::Surface,
        });
    };
    let (lo0, hi0) = path::bounds(graph, ruled.from())?;
    let (lo1, hi1) = path::bounds(graph, ruled.to())?;
    let lo = [lo0[0].min(lo1[0]) - half, lo0[1].min(lo1[1]) - half];
    let hi = [hi0[0].max(hi1[0]) + half, hi0[1].max(hi1[1]) + half];
    Ok((lo, hi, lo0[2].min(lo1[2]) - half, hi0[2].max(hi1[2]) + half))
}
