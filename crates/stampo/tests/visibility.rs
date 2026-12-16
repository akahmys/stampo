//! Whether facets are seen from a direction (`stampo::Visibility`, ADR-0057): a spool's ring
//! under its upper disc is hidden from above and its upper disc's underside from below, by a
//! closed-form reference, along an axis and turned from it; a convex solid is seen wherever
//! it faces the direction and nowhere else; bad arguments and an SDF without Hermite data are
//! refused.

/// What the tests share.
pub mod common;

use stampo::{EvalError, Facet, Settings, Unit, Visibility, evaluate, facets};
use stampo_param::primitives::{cuboid, sphere};
use stampo_param::{Cylinder, Graph, Node, NodeId, Requirement, Transform, Union};

type BoxError = Box<dyn std::error::Error + Send + Sync>;
/// A reference's outward normal at a facet, or none where it leaves the facet out.
type Normal = dyn Fn(&Facet) -> Option<[f64; 3]>;

/// The voxels across the largest dimension.
const ACROSS: f64 = 50.0;
/// Off the lattice by these fractions of a voxel.
const OFF: [f64; 3] = [0.0371, 0.0529, 0.0613];
/// The area read hidden that the reference sees, over the solid's area: ADR-0057's bound.
const HIDDEN: f64 = 2e-3;
/// A facet within 1° of edge-on to the direction, by the reference's normal, is left out.
const GRAZING_DEG: f64 = 1.0;

/// The spool's discs and shaft: (radius, z from, z to).
const SPOOL: [(f64, f64, f64); 3] = [(1.0, 0.0, 0.3), (0.35, 0.2, 1.1), (0.7, 1.0, 1.6)];
/// The least area the spool's reference sees and finds blocked from each direction.
const SPOOL_CLASSED: f64 = 0.5;
/// The box's sides, and the axis and angle it is turned by.
const BOX: [f64; 3] = [1.0, 0.8, 0.6];
const BOX_AXIS: [f64; 3] = [1.0, 2.0, 3.0];
const BOX_ANGLE: f64 = 0.7;
/// The least share of a convex solid's area its reference sees, and finds facing away.
const CONVEX_CLASSED: f64 = 0.4;

/// What the reference says of a facet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Seen,
    /// Facing the direction, its ray blocked.
    Blocked,
    /// Facing away.
    Back,
    /// Within a voxel of a shadow's edge, or within 1° of edge-on.
    Marginal,
}

/// The facets of `root` placed off the lattice at a voxel of 1/50 of `size`, with the
/// placement and the voxel.
fn measured(
    g: &mut Graph,
    root: NodeId,
    size: f64,
) -> Result<(Visibility, Vec<Facet>, [f64; 3], f64), BoxError> {
    let h = size / ACROSS;
    let by = OFF.map(|o| o * h);
    let root = g.add(Node::Transform(Transform::new(root).moved(by)))?;
    let settings = common::settings(h)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(g, root, &settings)?;
    Ok((Visibility::new(&sdf)?, facets(&sdf)?, by, h))
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let n = dot(a, a).sqrt();
    a.map(|c| c / n)
}

/// The nearest the ray `p + t·d`, t past a thousandth of `h`, comes to the z axis while
/// within `[z0, z1]`, or none if it is never there: a facet's ray leaves its own face, its
/// point within a millionth of a voxel of it, sooner.
fn nearest_axis(p: [f64; 3], d: [f64; 3], z0: f64, z1: f64, h: f64) -> Option<f64> {
    let (a, b) = ((z0 - p[2]) / d[2], (z1 - p[2]) / d[2]);
    let (lo, hi) = (a.min(b).max(1e-3 * h), a.max(b));
    if lo > hi {
        return None;
    }
    let (w, e) = ([p[0], p[1]], [d[0], d[1]]);
    let ee = e[0] * e[0] + e[1] * e[1];
    let t = if ee > 0.0 { (-(w[0] * e[0] + w[1] * e[1]) / ee).clamp(lo, hi) } else { lo };
    Some((w[0] + t * e[0]).hypot(w[1] + t * e[1]))
}

/// The reference's class of a spool's facet at `p` (in the spool's frame) whose closed-form
/// normal is `n`, seen from `d`, at voxel `h`: hidden where its ray passes more than a voxel
/// inside a disc or the shaft, seen where it passes more than a voxel outside all of them.
fn spool_class(p: [f64; 3], n: [f64; 3], d: [f64; 3], h: f64) -> Class {
    let c = dot(n, d);
    if c.abs() < GRAZING_DEG.to_radians().sin() {
        return Class::Marginal;
    }
    if c < 0.0 {
        return Class::Back;
    }
    let mut class = Class::Seen;
    for (r, z0, z1) in SPOOL {
        match nearest_axis(p, d, z0, z1, h) {
            Some(rho) if rho < r - h => return Class::Blocked,
            Some(rho) if rho <= r + h => class = Class::Marginal,
            _ => {}
        }
    }
    class
}

/// The spool's closed-form outward normal at a facet's point, on its flat faces only: a
/// disc's top or bottom, by the facet's height, else none.
fn spool_flat_normal(p: [f64; 3], h: f64) -> Option<[f64; 3]> {
    let rho = p[0].hypot(p[1]);
    let near = |z: f64| (p[2] - z).abs() < 1e-6 * h;
    if near(0.3) && rho > 0.35 + h && rho < 1.0 - h {
        Some([0.0, 0.0, 1.0])
    } else if near(1.0) && rho > 0.35 + h && rho < 0.7 - h {
        Some([0.0, 0.0, -1.0])
    } else if near(1.6) && rho < 0.7 - h {
        Some([0.0, 0.0, 1.0])
    } else if near(0.0) && rho < 1.0 - h {
        Some([0.0, 0.0, -1.0])
    } else {
        None
    }
}

/// The area read hidden that `reference` sees and the area read seen that it hides, and the
/// area it sees, finds blocked and finds facing away, over the facets it classes.
fn compared(
    f: &[Facet],
    seen: &[bool],
    reference: &dyn Fn(&Facet) -> Option<Class>,
) -> ([f64; 2], [f64; 3]) {
    let (mut wrong, mut classes) = ([0.0; 2], [0.0; 3]);
    for (x, &s) in f.iter().zip(seen) {
        let (k, right) = match reference(x) {
            Some(Class::Seen) => (0, s),
            Some(Class::Blocked) => (1, !s),
            Some(Class::Back) => (2, !s),
            Some(Class::Marginal) | None => continue,
        };
        classes[k] += x.area;
        if !right {
            wrong[k.min(1)] += x.area;
        }
    }
    (wrong, classes)
}

fn total(f: &[Facet]) -> f64 {
    f.iter().map(|f| f.area).sum()
}

/// A spool seen from above and below along z and z turned 30° about x: no facet facing away
/// by its normal read seen, its sides edge-on among them; of its flat faces, none the
/// reference hides read seen, at most [`HIDDEN`] of the area read hidden that it sees.
#[test]
fn a_spool_s_discs_shade_each_other() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let parts = SPOOL
        .map(|(r, z0, z1)| g.add(Node::Cylinder(Cylinder::new(r, z0, z1))))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let spool = g.add(Node::Union(Union::new(parts)))?;
    let (v, f, by, h) = measured(&mut g, spool, 2.0)?;
    let area = total(&f);
    for d in [[0.0, 0.0, 1.0], [0.0, -0.5, 0.75_f64.sqrt()]] {
        for d in [d, d.map(|c| -c)] {
            let seen = v.seen(d)?;
            for (x, &s) in f.iter().zip(&seen) {
                assert!(
                    !s || dot(x.normal, d) > 0.0,
                    "{d:?}: the facet at {:?} faces away by its normal and is read seen",
                    x.point
                );
            }
            let reference = |x: &Facet| {
                let p = [x.point[0] - by[0], x.point[1] - by[1], x.point[2] - by[2]];
                spool_flat_normal(p, h).map(|n| spool_class(p, n, d, h))
            };
            let (wrong, classes) = compared(&f, &seen, &reference);
            assert!(
                classes[0] > SPOOL_CLASSED && classes[1] > SPOOL_CLASSED,
                "{d:?}: the reference sees {} and finds {} blocked",
                classes[0],
                classes[1]
            );
            assert!(
                wrong[1] == 0.0,
                "{d:?}: {} of the area the reference hides read seen",
                wrong[1]
            );
            let rel = wrong[0] / area;
            assert!(
                rel <= HIDDEN,
                "{d:?}: {rel:e} of the area read hidden, the reference seeing it"
            );
        }
    }
    Ok(())
}

/// `v` turned by `angle` about the unit axis `k`, by Rodrigues' formula.
fn rotate(v: [f64; 3], k: [f64; 3], angle: f64) -> [f64; 3] {
    let (s, c) = angle.sin_cos();
    let kxv = [k[1] * v[2] - k[2] * v[1], k[2] * v[0] - k[0] * v[2], k[0] * v[1] - k[1] * v[0]];
    let kv = dot(k, v);
    [0, 1, 2].map(|a| v[a] * c + kxv[a] * s + k[a] * kv * (1.0 - c))
}

/// The box's closed-form outward normal at a facet's point, turned back into the box's
/// frame: its nearest face's, or none within a voxel of an edge. Its point lies within a
/// millionth of a voxel of a face, which checks the turn's sense.
fn box_normal(p: [f64; 3], h: f64) -> Option<[f64; 3]> {
    let l = rotate(p, unit(BOX_AXIS), -BOX_ANGLE);
    let off = [0, 1, 2].map(|a| (l[a].abs() - BOX[a] / 2.0).abs());
    let face = (0..3).min_by(|&a, &b| off[a].total_cmp(&off[b]))?;
    assert!(off[face] < 1e-6 * h, "a facet at {p:?} lies {} voxels off the box", off[face] / h);
    if (0..3).any(|a| a != face && off[a] < h) {
        return None;
    }
    let mut n = [0.0; 3];
    n[face] = l[face].signum();
    Some(rotate(n, unit(BOX_AXIS), BOX_ANGLE))
}

/// A sphere and a box turned are seen wherever they face the direction and nowhere else: no
/// part of a convex solid hides another.
#[test]
fn a_convex_solid_is_seen_wherever_it_faces() -> Result<(), BoxError> {
    let d = unit([0.31, -0.52, 0.79]);
    let mut g = Graph::new(Unit::Millimetre);
    let s = sphere(&mut g, 1.0)?;
    let (v, f, by, _) = measured(&mut g, s, 2.0)?;
    let sphere_normal = move |x: &Facet| Some(unit([0, 1, 2].map(|a| x.point[a] - by[a])));
    let mut g = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut g, BOX)?;
    let b = g.add(Node::Transform(Transform::new(b).turned(BOX_AXIS, BOX_ANGLE)))?;
    let (vb, fb, by_b, h_b) = measured(&mut g, b, 1.0)?;
    let box_normal = move |x: &Facet| box_normal([0, 1, 2].map(|a| x.point[a] - by_b[a]), h_b);
    let cases: [(&str, &Visibility, &[Facet], &Normal); 2] =
        [("sphere", &v, &f, &sphere_normal), ("box", &vb, &fb, &box_normal)];
    for (name, v, f, normal) in cases {
        for d in [d, d.map(|c| -c)] {
            let seen = v.seen(d)?;
            let reference = |x: &Facet| {
                let c = dot(normal(x)?, d);
                Some(if c.abs() < GRAZING_DEG.to_radians().sin() {
                    Class::Marginal
                } else if c > 0.0 {
                    Class::Seen
                } else {
                    Class::Back
                })
            };
            let (wrong, classes) = compared(f, &seen, &reference);
            let area = total(f);
            assert!(
                classes[0] > CONVEX_CLASSED * area && classes[2] > CONVEX_CLASSED * area,
                "{name} {d:?}: the reference sees {} and finds {} facing away of {area}",
                classes[0],
                classes[2]
            );
            assert!(wrong[1] == 0.0, "{name} {d:?}: {} facing away read seen", wrong[1]);
            let rel = wrong[0] / area;
            assert!(rel <= HIDDEN, "{name} {d:?}: {rel:e} of its area read hidden, facing d");
        }
    }
    Ok(())
}

/// A direction not finite or of no length, and an SDF without Hermite data, are refused; the
/// facets are `facets`'s, in its order.
#[test]
fn bad_arguments_are_refused() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut g, [1.0, 1.0, 1.0])?;
    let (v, f, _, _) = measured(&mut g, b, 1.0)?;
    assert!(v.facets() == f.as_slice(), "the facets differ from facets(&sdf)'s");
    let refused = |requirement| EvalError::InvalidSetting { setting: "direction", requirement };
    let cases = [
        ([0.0, 0.0, 0.0], refused(Requirement::Positive)),
        ([f64::NAN, 0.0, 1.0], refused(Requirement::Finite)),
        ([0.0, f64::INFINITY, 1.0], refused(Requirement::Finite)),
    ];
    for (d, want) in cases {
        let got = v.seen(d);
        assert!(
            matches!((&got, &want), (Err(a), b) if a.to_string() == b.to_string()),
            "direction {d:?}: got {:?}, want {want:?}",
            got.map(|s| s.len())
        );
    }
    let b = cuboid(&mut g, [1.0, 1.0, 1.0])?;
    let sdf = evaluate(&g, b, &common::settings(0.1)?)?;
    assert!(
        matches!(Visibility::new(&sdf), Err(EvalError::NoHermite)),
        "an SDF without Hermite data was not refused"
    );
    Ok(())
}
