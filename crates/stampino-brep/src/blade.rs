//! A thickened ruled surface as a solid: its zero set as forty-two bicubic patches fitted
//! through its points and joined at shared edges into a closed shell (ARCHITECTURE.md §6),
//! each edge a patch's boundary row, so that its pcurves are exact.
//! The patches are its two sheets S ± (τ/2)·n, the half-tubes rounding its edges s = 0 and
//! 1, and at each end t = 0 and 1 a half-cylinder about the end's ruling and a quarter
//! sphere about each corner, each as two octants of three quadrilaterals, so that no patch
//! has a flat corner, which leaves its Jacobian zero there and its triangulation folded.
//! A point of the zero set off a sheet is at τ/2 from its nearest point on an edge, in the
//! plane normal to that edge: a half-tube turns in the plane normal to S_t, a half-cylinder in
//! the plane normal to the ruling, and a corner's sphere spans the directions between them,
//! so that a surface whose ruling is not normal to S_t, skewed, is rounded as its field is.

use std::f64::consts::PI;

use arris::math::Point3;
use stampino::curve::Search;
use stampino::surface::Ruled;
use stampino_param::{Graph, Law, Node, NodeId, Thickening};

use crate::Numbered;
use crate::error::BrepError;
use crate::fit;
use crate::nurbs::{self, Patch};
use stampino::vector::{along, blend, cross, dot, finite, sub, unit};

/// Points across a side's sheet or tube; less one, a multiple of 4, so that the quarters
/// share their ends.
const ACROSS: usize = 29;

/// Points along the surface's t.
const ALONG: usize = 33;

/// Points across a quarter.
const QUARTER: usize = (ACROSS - 1) / 4 + 1;

/// The points the patches are fitted through: the two sheets and eight quarters of tube,
/// then at each end four quarters of half-cylinder and twelve quadrilaterals of sphere.
pub(crate) const POINTS: usize =
    2 * ACROSS * ALONG + 8 * QUARTER * ALONG + 2 * (4 * ACROSS * QUARTER + 12 * QUARTER * QUARTER);

/// The patches: two sheets, eight quarters of tube, and at each end four quarters of
/// half-cylinder and twelve quadrilaterals of sphere.
pub(crate) const FACES: usize = 2 + 8 + 2 * (4 + 12);

/// Two points of a patch's boundary closer than this, in the sum of the coordinates'
/// differences, are one point.
const SAME_POINT: f64 = 1e-9;

/// The step of the central differences for a frame's tangent along t.
const STEP_T: f64 = 1e-6;

/// The step of the central differences for the field's gradient, and for a patch's
/// tangents at its middle.
const STEP_FIELD: f64 = 1e-5;

/// The surface and its law, and the factor taking the graph's unit to the millimetre.
struct Blade<'g> {
    node: NodeId,
    surface: Ruled<'g>,
    law: &'g Law,
    scale: f64,
}

/// The surface's frame at a point: the point, the unit normal n = S_s × S_t, the unit
/// ruling e along s, the unit w = n × e normal to the ruling, towards S_t, and the unit
/// r = S_t × n normal to S_t, towards e. On a skewed surface w is not S_t's direction nor r
/// the ruling's.
struct Frame {
    point: [f64; 3],
    n: [f64; 3],
    e: [f64; 3],
    w: [f64; 3],
    r: [f64; 3],
}

impl Blade<'_> {
    /// The frame at (s, t), S_t by central differences kept in [0, 1].
    fn frame(&self, s: f64, t: f64) -> Result<Frame, BrepError> {
        let (t0, t1) = ((t - STEP_T).max(0.0), (t + STEP_T).min(1.0));
        let s_s = sub(self.surface.point(1.0, t)?, self.surface.point(0.0, t)?);
        let s_t = sub(self.surface.point(s, t1)?, self.surface.point(s, t0)?);
        let (n, e) = (unit(cross(s_s, s_t)), unit(s_s));
        let frame = Frame {
            point: self.surface.point(s, t)?,
            n,
            e,
            w: unit(cross(n, e)),
            r: unit(cross(s_t, n)),
        };
        if [frame.point, frame.n, frame.e, frame.w, frame.r].into_iter().all(finite) {
            Ok(frame)
        } else {
            Err(BrepError::NotFinite { node: self.node })
        }
    }

    /// Half the thickness at t.
    fn radius(&self, t: f64) -> Result<f64, BrepError> {
        Ok(0.5 * stampino::law::value::<f64>(self.law, t)?)
    }

    /// The field at `p`, d − τ(t*)/2, as stampino's thickening has it.
    fn phi(&self, p: [f64; 3]) -> Result<f64, BrepError> {
        let near = self.surface.nearest(p, &Search::DEFAULT)?;
        Ok(near.distance - self.radius(near.t)?)
    }

    /// The field's gradient at `p`, by central differences: the outward direction.
    fn outward(&self, [x, y, z]: [f64; 3]) -> Result<[f64; 3], BrepError> {
        let h = STEP_FIELD;
        let d = |a: [f64; 3], b: [f64; 3]| -> Result<f64, BrepError> {
            Ok((self.phi(a)? - self.phi(b)?) / (2.0 * h))
        };
        Ok([
            d([x + h, y, z], [x - h, y, z])?,
            d([x, y + h, z], [x, y - h, z])?,
            d([x, y, z + h], [x, y, z - h])?,
        ])
    }
}

type Map<'a> = Box<dyn Fn(f64, f64) -> Result<[f64; 3], BrepError> + 'a>;

/// A patch to fit: its point at (u, v) in [0, 1]², and how many points across each.
struct Surface<'a> {
    map: Map<'a>,
    nu: usize,
    nv: usize,
}

/// The arc of the great circle from the unit `a` to the unit `b`, at `u` in [0, 1].
fn slerp(a: [f64; 3], b: [f64; 3], u: f64) -> [f64; 3] {
    let w = dot(a, b).clamp(-1.0, 1.0).acos();
    blend(((1.0 - u) * w).sin() / w.sin(), a, (u * w).sin() / w.sin(), b)
}

/// The direction at (u, v) on the spherical quadrilateral of unit corners c, at (0, 0),
/// (1, 0), (1, 1) and (0, 1): the Coons patch of its four arcs, made a unit.
fn coons([c0, c1, c2, c3]: [[f64; 3]; 4], u: f64, v: f64) -> [f64; 3] {
    let (bottom, right, top, left) =
        (slerp(c0, c1, u), slerp(c1, c2, v), slerp(c3, c2, u), slerp(c0, c3, v));
    let ruled = blend(1.0, blend(1.0 - v, bottom, v, top), 1.0, blend(1.0 - u, left, u, right));
    let corners = blend(
        1.0,
        blend((1.0 - u) * (1.0 - v), c0, u * (1.0 - v), c1),
        1.0,
        blend(u * v, c2, (1.0 - u) * v, c3),
    );
    unit(sub(ruled, corners))
}

/// The two sheets, s = u, and the half-tubes about s = 1 and s = 0 in quarters, a across the
/// tube from +n through ±r, in the plane normal to the edge.
fn sides<'a>(blade: &'a Blade<'_>, out: &mut Vec<Surface<'a>>) {
    for sign in [1.0, -1.0] {
        let map: Map<'a> = Box::new(move |u, v| {
            let s = if sign > 0.0 { u } else { 1.0 - u };
            let f = blade.frame(s, v)?;
            Ok(along(f.point, f.n, sign * blade.radius(v)?))
        });
        out.push(Surface { map, nu: ACROSS, nv: ALONG });
    }
    for (s, sign) in [(1.0, 1.0), (0.0, -1.0)] {
        for h in [0.0, 0.25, 0.5, 0.75] {
            let map: Map<'a> = Box::new(move |u, v| {
                let (a, f) = (h + 0.25 * u, blade.frame(s, v)?);
                let d = blend(sign * (PI * a).cos(), f.n, sign * (PI * a).sin(), f.r);
                Ok(along(f.point, d, blade.radius(v)?))
            });
            out.push(Surface { map, nu: QUARTER, nv: ALONG });
        }
    }
}

/// At the end `te`: the half-cylinder about the ruling in quarters, β from +n to −n through
/// ±w away from the surface, in the plane normal to the ruling, and each corner's quarter
/// sphere as its two octants about ±n, ±w and ±r, each three quadrilaterals about its middle.
fn end<'a>(blade: &'a Blade<'_>, te: f64, out: &mut Vec<Surface<'a>>) {
    let away = if te > 0.5 { 1.0 } else { -1.0 };
    for h in [0.0, 0.25, 0.5, 0.75] {
        let map: Map<'a> = Box::new(move |u, v| {
            let (beta, f) = (PI * (h + 0.25 * v), blade.frame(u, te)?);
            let d = blend(beta.cos(), f.n, beta.sin(), f.w.map(|c| away * c));
            Ok(along(f.point, d, blade.radius(te)?))
        });
        out.push(Surface { map, nu: ACROSS, nv: QUARTER });
    }
    for (s, sign) in [(1.0, 1.0), (0.0, -1.0)] {
        for pole in [1.0, -1.0] {
            for corner in 0..3 {
                let map: Map<'a> = Box::new(move |u, v| {
                    let f = blade.frame(s, te)?;
                    let mut x =
                        [f.n.map(|c| pole * c), f.w.map(|c| away * c), f.r.map(|c| sign * c)];
                    x.rotate_left(corner);
                    let [a, b, c] = x;
                    let middle = unit(blend(1.0, blend(1.0, a, 1.0, b), 1.0, c));
                    let quad =
                        [a, unit(blend(1.0, a, 1.0, b)), middle, unit(blend(1.0, a, 1.0, c))];
                    Ok(along(f.point, coons(quad, u, v), blade.radius(te)?))
                });
                out.push(Surface { map, nu: QUARTER, nv: QUARTER });
            }
        }
    }
}

/// The patches of the blade's zero set, in the order their faces are named.
fn patches<'a>(blade: &'a Blade<'_>) -> Vec<Surface<'a>> {
    let mut out = Vec::new();
    sides(blade, &mut out);
    end(blade, 0.0, &mut out);
    end(blade, 1.0, &mut out);
    out
}

/// The corners and boundaries fitted so far, found again by their points, the eliminations
/// they and the faces are fitted by, and the faces made.
#[derive(Default)]
struct Shared {
    corners: Vec<[f64; 3]>,
    boundaries: Vec<Vec<[f64; 3]>>,
    fits: fit::Fits,
    net: nurbs::Net,
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs() < SAME_POINT
}

/// The first, middle and last of `points`.
fn marks(points: &[[f64; 3]]) -> Option<[[f64; 3]; 3]> {
    Some([*points.first()?, *points.get(points.len() / 2)?, *points.last()?])
}

impl Shared {
    fn corner(&mut self, p: [f64; 3]) -> [f64; 3] {
        if let Some(found) = self.corners.iter().find(|q| near(**q, p)) {
            return *found;
        }
        self.corners.push(p);
        p
    }

    /// `points` become the boundary's they were fitted through before, forwards or
    /// backwards, or, met first, its corners those met before: so that the faces beside a
    /// boundary are fitted through the same points.
    fn boundary(&mut self, node: NodeId, points: &mut [[f64; 3]]) -> Result<(), BrepError> {
        let [first, middle, last] = marks(points).ok_or(BrepError::Fit { node })?;
        for q in &self.boundaries {
            let Some([q0, qm, q1]) = marks(q).filter(|_| q.len() == points.len()) else {
                continue;
            };
            if near(q0, first) && near(qm, middle) && near(q1, last) {
                points.copy_from_slice(q);
                return Ok(());
            }
            if near(q0, last) && near(qm, middle) && near(q1, first) {
                points.iter_mut().zip(q.iter().rev()).for_each(|(p, r)| *p = *r);
                return Ok(());
            }
        }
        let (p0, p1) = (self.corner(first), self.corner(last));
        if let Some(p) = points.first_mut() {
            *p = p0;
        }
        if let Some(p) = points.last_mut() {
            *p = p1;
        }
        self.boundaries.push(points.to_vec());
        Ok(())
    }
}

/// The patch's points, `nu` × `nv`, in millimetres, u reversed if the patch's normal
/// S_u × S_v at its middle points against the field's gradient, so that its face is outward.
fn grid(blade: &Blade<'_>, patch: &Surface<'_>) -> Result<Vec<Vec<[f64; 3]>>, BrepError> {
    let at = |u: f64, v: f64| (patch.map)(u, v);
    let h = STEP_FIELD;
    let su = sub(at(0.5 + h, 0.5)?, at(0.5 - h, 0.5)?);
    let sv = sub(at(0.5, 0.5 + h)?, at(0.5, 0.5 - h)?);
    let flip = dot(cross(su, sv), blade.outward(at(0.5, 0.5)?)?) < 0.0;
    (0..patch.nu)
        .map(|i| {
            let u = fit::parameter(i, patch.nu);
            (0..patch.nv)
                .map(|j| {
                    let p = at(if flip { 1.0 - u } else { u }, fit::parameter(j, patch.nv))?;
                    Ok(p.map(|c| c * blade.scale))
                })
                .collect()
        })
        .collect()
}

/// The face through `grid`, its boundary anticlockwise in (u, v): v = 0, u = 1, v = 1
/// backwards, u = 0 backwards, each boundary's points shared with the faces made before it,
/// and its edges the fitted surface's boundary rows.
fn face(node: NodeId, shared: &mut Shared, mut grid: Vec<Vec<[f64; 3]>>) -> Result<(), BrepError> {
    let fit_error = || BrepError::Fit { node };
    let column = |grid: &[Vec<[f64; 3]>], last: bool| -> Option<Vec<[f64; 3]>> {
        grid.iter().map(|row| if last { row.last() } else { row.first() }.copied()).collect()
    };
    let mut bottom = column(&grid, false).ok_or_else(fit_error)?;
    let mut right = grid.last().cloned().ok_or_else(fit_error)?;
    let mut top: Vec<[f64; 3]> =
        column(&grid, true).ok_or_else(fit_error)?.into_iter().rev().collect();
    let mut left: Vec<[f64; 3]> =
        grid.first().ok_or_else(fit_error)?.iter().rev().copied().collect();
    for side in [&mut bottom, &mut right, &mut top, &mut left] {
        shared.boundary(node, side)?;
    }
    for (row, (b, t)) in grid.iter_mut().zip(bottom.iter().zip(top.iter().rev())) {
        if let Some(p) = row.first_mut() {
            *p = *b;
        }
        if let Some(p) = row.last_mut() {
            *p = *t;
        }
    }
    if let Some(row) = grid.last_mut() {
        row.iter_mut().zip(&right).for_each(|(p, q)| *p = *q);
    }
    if let Some(row) = grid.first_mut() {
        row.iter_mut().zip(left.iter().rev()).for_each(|(p, q)| *p = *q);
    }
    let ([u, v], controls) = shared.fits.net(&grid).ok_or_else(fit_error)?;
    let point = |[x, y, z]: [f64; 3]| Point3::new(x, y, z);
    let patch = Patch {
        degrees: [fit::degree(grid.len()), fit::degree(grid.first().map_or(0, Vec::len))],
        knots: [u, v],
        weights: controls.iter().map(|row| vec![1.0; row.len()]).collect(),
        points: controls.into_iter().map(|row| row.into_iter().map(point).collect()).collect(),
    };
    shared.net.patch(node, &patch, true)?;
    Ok(())
}

/// The SDF's number of each of [`patches`]'s faces, of the thickening's six
/// (`stampino`'s `field::THICKENING`): the sheets its sides + and −, 0 and 1; the tubes
/// about s = 1 and s = 0 its edges s1 and s0, 3 and 2; each end's half-cylinder its sides,
/// the quarters from +n to the surface + and the others −, the SDF's nearest point within
/// the surface there, never at t = 0 or 1; and each end's corners at s = 1 and s = 0 its
/// edges s1 and s0 (ADR-0038).
const NUMBERS: [usize; FACES] = [
    0, 1, 3, 3, 3, 3, 2, 2, 2, 2, 0, 0, 1, 1, 3, 3, 3, 3, 3, 3, 2, 2, 2, 2, 2, 2, 0, 0, 1, 1, 3, 3,
    3, 3, 3, 3, 2, 2, 2, 2, 2, 2,
];

/// The thickening `node` as a solid in millimetres, its points multiplied by `scale`, each
/// face with its number among the shape's faces as the SDF numbers them ([`NUMBERS`]).
pub(crate) fn solid(
    graph: &Graph,
    node: NodeId,
    thickening: &Thickening,
    scale: f64,
) -> Result<Numbered, BrepError> {
    let Node::Law(law) = graph.get(thickening.law())? else {
        return Err(BrepError::Unsupported { node: thickening.law() });
    };
    let blade = Blade { node, surface: Ruled::of(graph, thickening.surface())?, law, scale };
    let mut shared = Shared::default();
    for patch in patches(&blade) {
        face(node, &mut shared, grid(&blade, &patch)?)?;
    }
    Ok((shared.net.finish(), NUMBERS.to_vec()))
}
