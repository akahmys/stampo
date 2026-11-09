//! The boxes a shape's band lies in, unturned, and the box holding every shape an instance
//! reaches (ARCHITECTURE.md §5).

use std::collections::BTreeSet;

use stampino_param::{Graph, Node, Profile, Thickening};

use crate::error::EvalError;
use crate::field::{closed_curve, meridians, thickening};
use crate::instance::{Instance, Placements, parts};
use crate::settings::Settings;
use crate::{raster, scroll};

/// The box holding every shape `instance` reaches, each placed as it is reached; none if it
/// reaches none. Walked with a stack, each instance once.
pub(crate) fn reached_bounds(
    graph: &Graph,
    instance: Instance,
    settings: &Settings,
    placements: &mut Placements,
) -> Result<Option<raster::Bounds>, EvalError> {
    let (mut out, mut seen, mut stack): (Option<raster::Bounds>, _, _) =
        (None, BTreeSet::from([instance]), vec![instance]);
    while let Some((id, place)) = stack.pop() {
        let node = graph.get(id)?;
        if let Some(bounds) = shape_bounds(node, graph, settings)? {
            let turned = placements.placement(id, place)?.bounds(&bounds, settings.band_width());
            out = Some(match out {
                None => turned,
                Some(b) => raster::Bounds {
                    lo: [0, 1, 2].map(|a| b.lo[a].min(turned.lo[a])),
                    hi: [0, 1, 2].map(|a| b.hi[a].max(turned.hi[a])),
                },
            });
        }
        for part in parts(graph, id, node, place, placements)? {
            if seen.insert(part) {
                stack.push(part);
            }
        }
    }
    Ok(out)
}

/// The box outside which a shape's distance is at least the band's half-width, unturned;
/// none for a union or a pattern, which rasterize nothing of their own.
pub(crate) fn shape_bounds(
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
        | Node::LinearPattern(_)
        | Node::Curve(_)
        | Node::Law(_)
        | Node::MeridionalMap(_)
        | Node::OnMap(_)
        | Node::Ruled(_)
        | Node::Parameter(_)
        | Node::Formula(_)
        | Node::Composite(_)
        | Node::Difference(_)
        | Node::Intersection(_)
        | Node::Transform(_)
        | Node::Tpms(_)
        | Node::Blend(_)
        | Node::Shell(_) => return Ok(None),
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
