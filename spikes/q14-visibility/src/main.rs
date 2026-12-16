//! Q14: whether each facet of a solid's surface is seen from a direction d, from its SDF on
//! the sparse grid, against references worked out apart from the code (closed-form SDFs,
//! traced exactly), and at what cost.
//!
//! A facet (`stampo::facets`, ADR-0056) is seen from d when its outward normal n has n·d > 0
//! and the half-line from its point along +d meets no solid. Modes, each through the
//! product's own code:
//! - **ray_grid σ**: each ray walked cell by cell (Amanatides–Woo) over the narrow-band grid's
//!   dual cells, the field trilinear in each, solid where it is below 0 (tiles and the
//!   background by their values), starting σ voxels along d from the facet;
//! - **depth_map σ**: every solid voxel (a leaf's voxel below 0, a tile's voxels on its faces
//!   towards d) splatted onto a raster across d of pixels one voxel wide, each pixel keeping
//!   the greatest depth along d of the voxels whose circumscribed disc touches it; a facet is
//!   seen where its depth plus σ voxels reaches its pixel's;
//! - **ray_mesh**: each ray against `dc_mesh`'s triangles by a bounding-volume hierarchy, the
//!   facet's own quad (triangles 2k and 2k + 1) left out.
//!
//! The reference sorts each facet as **visible**, **hidden** (blocked, or facing away) or
//! **marginal**, by the closed-form normal at the facet and at the six points a voxel from
//! it, and by tracing the closed-form SDF along the ray with the margin μ of one voxel.

use std::time::Instant;

use stampo::brodo::accessor::ValueAccessor;
use stampo::brodo::topology::Topology;
use stampo::{Facet, Sdf, Settings, Unit, dc_mesh, evaluate, facets};
use stampo_param::primitives::{cuboid, torus};
use stampo_param::{Cylinder, Difference, Graph, Node, NodeId, Transform, Union};

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type V3 = [f64; 3];

const SIZES: [f64; 3] = [25.0, 50.0, 100.0];
/// The first three are those the rule was first measured on; the last three were added with
/// the rule's amendment (the owner, 2026-12-17) and confirm it on placements it was not
/// chosen from.
const PLACEMENTS: [V3; 6] = [
    [0.0; 3],
    [0.5; 3],
    [0.0371, 0.0529, 0.0613],
    [0.23, 0.71, 0.37],
    [0.83, 0.19, 0.62],
    [0.41, 0.93, 0.07],
];
const FIRST: usize = 3;
/// The amended rule's bound on the wrongly hidden area over the facets', set after the first
/// measurement so that ray_mesh's worst there, 9.221e-4, lies within half of it (the owner,
/// 2026-12-17); the wrongly seen area must be 0.
const RULE_HIDDEN: f64 = 2e-3;
const TURN: (V3, f64) = ([1.0, 2.0, 3.0], 0.7);
/// A facet within this angle of edge-on is marginal (the plan, 2026-12-12).
const GRAZING_DEG: f64 = 1.0;
/// The reference's step floor, in voxels, at its two settings.
const FLOORS: [f64; 2] = [1.0 / 64.0, 1.0 / 256.0];
const BAND: f64 = 3.0;

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: V3) -> V3 {
    scale(a, 1.0 / norm(a))
}
/// Rodrigues' rotation about the unit `k` by `angle`.
fn rotate(v: V3, k: V3, angle: f64) -> V3 {
    let (s, c) = angle.sin_cos();
    let kxv = cross(k, v);
    let kv = dot(k, v);
    [0, 1, 2].map(|i| v[i] * c + kxv[i] * s + k[i] * kv * (1.0 - c))
}

/// The SDF of a profile in the (ρ, z) half-plane turned about z: unsigned distance to its
/// edges off the axis, signed by the even-odd rule. Exact.
fn revolution_sdf(profile: &[[f64; 2]], p: V3) -> f64 {
    let rho = p[0].hypot(p[1]);
    let q = [rho, p[2]];
    let n = profile.len();
    let mut best = f64::INFINITY;
    let mut inside = false;
    for i in 0..n {
        let a = profile[i];
        let b = profile[(i + 1) % n];
        if (a[1] > q[1]) != (b[1] > q[1]) {
            let x = a[0] + (q[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if q[0] < x {
                inside = !inside;
            }
        }
        if a[0] == 0.0 && b[0] == 0.0 {
            continue;
        }
        let e = [b[0] - a[0], b[1] - a[1]];
        let w = [q[0] - a[0], q[1] - a[1]];
        let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0.0, 1.0);
        best = best.min((w[0] - t * e[0]).hypot(w[1] - t * e[1]));
    }
    if inside { -best } else { best }
}

/// A box of half-extents `b` about the origin. Exact.
fn box_sdf(b: V3, p: V3) -> f64 {
    let q = [p[0].abs() - b[0], p[1].abs() - b[1], p[2].abs() - b[2]];
    let outside = norm([q[0].max(0.0), q[1].max(0.0), q[2].max(0.0)]);
    outside + q[0].max(q[1]).max(q[2]).min(0.0)
}

/// A cylinder of radius `r` about the vertical through (x, y), z in [z0, z1]. Exact.
fn cyl_sdf(r: f64, x: f64, y: f64, z0: f64, z1: f64, p: V3) -> f64 {
    revolution_sdf(&[[0.0, z0], [r, z0], [r, z1], [0.0, z1]], [p[0] - x, p[1] - y, p[2]])
}

const Z: V3 = [0.0, 0.0, 1.0];
const X: V3 = [1.0, 0.0, 0.0];
fn diag() -> V3 {
    unit([1.0, 1.0, 1.0])
}
fn generic() -> V3 {
    unit([0.31, -0.52, 0.79])
}
/// z turned 30° about x.
fn tilt() -> V3 {
    [0.0, -0.5, 0.75_f64.sqrt()]
}

struct Fixture {
    name: &'static str,
    /// Its largest dimension: the voxel is `size / n`.
    size: f64,
    build: Box<dyn Fn(&mut Graph) -> Result<NodeId, BoxError>>,
    turned: bool,
    /// Its closed-form SDF in its own frame, |φ| at most the distance to its surface.
    sdf: Box<dyn Fn(V3) -> f64>,
    dirs: Vec<(&'static str, V3)>,
    /// What it is chosen to exercise, as figures of the voxel at 1/50.
    note: Box<dyn Fn(f64) -> String>,
}

const SPOOL: [[f64; 2]; 8] = [
    [0.0, 0.0],
    [1.0, 0.0],
    [1.0, 0.3],
    [0.35, 0.3],
    [0.35, 1.0],
    [0.7, 1.0],
    [0.7, 1.6],
    [0.0, 1.6],
];
/// The plate's holes: (x, radius, depth below the top face z = 0).
const HOLES: [(f64, f64, f64); 2] = [(-0.5, 0.3, 0.35), (0.5, 0.1, 0.2)];

fn moved(g: &mut Graph, n: NodeId, by: V3) -> Result<NodeId, BoxError> {
    Ok(g.add(Node::Transform(Transform::new(n).moved(by)))?)
}

fn fixtures() -> Vec<Fixture> {
    let mut out = Vec::new();
    // Spool: discs r 1 (z 0–0.3) and r 0.7 (z 1–1.6) on a shaft r 0.35. Seen along z the
    // upper disc shades the lower's ring r 0.35–0.7 from 0.7 away, past the band.
    out.push(Fixture {
        name: "spool",
        size: 2.0,
        build: Box::new(|g| {
            let a = g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 0.3)))?;
            let b = g.add(Node::Cylinder(Cylinder::new(0.35, 0.2, 1.1)))?;
            let c = g.add(Node::Cylinder(Cylinder::new(0.7, 1.0, 1.6)))?;
            Ok(g.add(Node::Union(Union::new(vec![a, b, c])))?)
        }),
        turned: false,
        sdf: Box::new(|x| revolution_sdf(&SPOOL, x)),
        dirs: vec![("z", Z), ("generic", generic())],
        note: Box::new(|h| {
            format!("occluder 0.7 away = {:.2} bands, upper disc 0.6 thick = {:.2} voxels", 0.7 / (BAND * h), 0.6 / h)
        }),
    });
    // Plate 2 × 1.2 × 0.5 (top at z = 0) with two blind holes, one wider than the band, one
    // narrower: near shading, concave corners, a lens of closed form seen tilted.
    out.push(Fixture {
        name: "holes",
        size: 2.0,
        build: Box::new(|g| {
            let plate = cuboid(g, [2.0, 1.2, 0.5])?;
            let plate = moved(g, plate, [0.0, 0.0, -0.25])?;
            let mut cut = Vec::new();
            for (x, r, depth) in HOLES {
                let c = g.add(Node::Cylinder(Cylinder::new(r, -depth, 0.2)))?;
                cut.push(moved(g, c, [x, 0.0, 0.0])?);
            }
            let cut = g.add(Node::Union(Union::new(cut)))?;
            Ok(g.add(Node::Difference(Difference::new(plate, cut)))?)
        }),
        turned: false,
        sdf: Box::new(|p| {
            let mut s = box_sdf([1.0, 0.6, 0.25], [p[0], p[1], p[2] + 0.25]);
            for (x, r, depth) in HOLES {
                s = s.max(-cyl_sdf(r, x, 0.0, -depth, 0.2, p));
            }
            s
        }),
        dirs: vec![("z", Z), ("tilt", tilt())],
        note: Box::new(|h| {
            format!(
                "hole radii {:.2} and {:.2} bands",
                HOLES[0].1 / (BAND * h),
                HOLES[1].1 / (BAND * h)
            )
        }),
    });
    // Torus R 1.5, a 0.5: a curved surface shading itself.
    let (rr, a) = (1.5, 0.5);
    out.push(Fixture {
        name: "torus",
        size: 2.0 * (rr + a),
        build: Box::new(move |g| Ok(torus(g, rr, a)?)),
        turned: false,
        sdf: Box::new(move |x| (x[0].hypot(x[1]) - rr).hypot(x[2]) - a),
        dirs: vec![("x", X), ("generic", generic())],
        note: Box::new(|_| "self-shading tube".into()),
    });
    // Overhang: a base 2 × 1 × 0.4, a post, and a plate 0.12 thick over the base.
    out.push(Fixture {
        name: "overhang",
        size: 2.0,
        build: Box::new(|g| {
            let base = cuboid(g, [2.0, 1.0, 0.4])?;
            let base = moved(g, base, [0.0, 0.0, 0.2])?;
            let post = g.add(Node::Cylinder(Cylinder::new(0.15, 0.3, 1.0)))?;
            let post = moved(g, post, [-0.7, 0.0, 0.0])?;
            let plate = cuboid(g, [1.6, 0.8, 0.12])?;
            let plate = moved(g, plate, [-0.1, 0.0, 0.96])?;
            Ok(g.add(Node::Union(Union::new(vec![base, post, plate])))?)
        }),
        turned: false,
        sdf: Box::new(|p| {
            let base = box_sdf([1.0, 0.5, 0.2], [p[0], p[1], p[2] - 0.2]);
            let post = cyl_sdf(0.15, -0.7, 0.0, 0.3, 1.0, p);
            let plate = box_sdf([0.8, 0.4, 0.06], [p[0] + 0.1, p[1], p[2] - 0.96]);
            base.min(post).min(plate)
        }),
        dirs: vec![("z", Z), ("diag", diag())],
        note: Box::new(|h| format!("plate 0.12 thick = {:.2} voxels", 0.12 / h)),
    });
    // Box 1 × 0.8 × 0.6 turned: sharp edges, convex, nothing shaded.
    out.push(Fixture {
        name: "box turned",
        size: 1.0,
        build: Box::new(|g| Ok(cuboid(g, [1.0, 0.8, 0.6])?)),
        turned: true,
        sdf: Box::new(|x| box_sdf([0.5, 0.4, 0.3], x)),
        dirs: vec![("generic", generic())],
        note: Box::new(|_| "convex, sharp edges".into()),
    });
    out
}

/// A shape placed: its local frame's map to the world and back.
struct Placed {
    turned: bool,
    moved: V3,
}

impl Placed {
    fn axis() -> V3 {
        unit(TURN.0)
    }
    fn to_local(&self, x: V3) -> V3 {
        let x = sub(x, self.moved);
        if self.turned { rotate(x, Self::axis(), -TURN.1) } else { x }
    }
    fn to_local_dir(&self, v: V3) -> V3 {
        if self.turned { rotate(v, Self::axis(), -TURN.1) } else { v }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Class {
    Visible,
    Blocked,
    Back,
    /// Within 1° of edge-on, at the facet or a voxel from it.
    Grazing,
    /// Its ray within μ of the surface, or past it by less than μ.
    Marginal,
}

/// The closed-form unit gradient at the local point `l`, by central differences of step `e`.
fn grad(sdf: &dyn Fn(V3) -> f64, l: V3, e: f64) -> V3 {
    unit([0, 1, 2].map(|i| {
        let mut a = l;
        let mut b = l;
        a[i] += e;
        b[i] -= e;
        (sdf(a) - sdf(b)) / (2.0 * e)
    }))
}

/// The reference's class of the facet at world `p` seen from world `d`, at voxel `h`, its
/// trace's step floor `floor` voxels.
fn classify(f: &Fixture, at: &Placed, p: V3, d: V3, h: f64, floor: f64) -> Class {
    classify_full(f, at, p, d, h, floor).0
}

/// The class, and for a facet facing d and not blocked, how far its ray runs before it is
/// first 2μ from the surface, and how near it passes after, both in voxels (diagnosis).
fn classify_full(f: &Fixture, at: &Placed, p: V3, d: V3, h: f64, floor: f64) -> (Class, f64, f64) {
    let l = at.to_local(p);
    let dl = at.to_local_dir(d);
    let s = GRAZING_DEG.to_radians().sin();
    let e = 1e-7 * f.size;
    let (mut front, mut back) = (true, true);
    let mut offsets = vec![[0.0; 3]];
    for i in 0..3 {
        for sg in [1.0, -1.0] {
            let mut o = [0.0; 3];
            o[i] = sg * h;
            offsets.push(o);
        }
    }
    for o in offsets {
        let c = dot(grad(&*f.sdf, add(l, o), e), dl);
        front &= c > s;
        back &= c < -s;
    }
    if back {
        return (Class::Back, f64::NAN, f64::NAN);
    }
    if !front {
        return (Class::Grazing, f64::NAN, f64::NAN);
    }
    let mu = h;
    let lim = norm(l) + 2.0 * f.size;
    let mut t = 1e-9 * f.size;
    let (mut phase_a, mut min_a, mut min_b) = (true, f64::INFINITY, f64::INFINITY);
    let (mut t2, mut min_c) = (f64::INFINITY, f64::INFINITY);
    loop {
        let v = (f.sdf)(add(l, scale(dl, t)));
        if v < -mu {
            return (Class::Blocked, f64::NAN, f64::NAN);
        }
        if phase_a && v >= mu {
            phase_a = false;
        }
        if t2.is_infinite() && v >= 2.0 * mu {
            t2 = t / h;
        }
        if t2.is_finite() {
            min_c = min_c.min(v);
        }
        if phase_a {
            min_a = min_a.min(v);
        } else {
            min_b = min_b.min(v);
        }
        if t > lim {
            break;
        }
        // A step no longer than the way to the nearest of −μ, 0, μ and 2μ, so that each
        // crossing of them is sampled within the floor.
        let to = (v + mu).abs().min(v.abs()).min((v - mu).abs()).min((v - 2.0 * mu).abs());
        t += to.max(floor * h);
    }
    let class =
        if !phase_a && min_a >= -1e-3 * h && min_b > mu { Class::Visible } else { Class::Marginal };
    (class, t2, min_c / h)
}

/// The SDF of `f` placed at voxel `h`, with Hermite data.
fn evaluated(f: &Fixture, h: f64, frac: V3) -> Result<(Sdf, Placed), BoxError> {
    let moved_by = frac.map(|c| c * h);
    let mut g = Graph::new(Unit::Millimetre);
    let mut root = (f.build)(&mut g)?;
    if f.turned {
        root = g.add(Node::Transform(Transform::new(root).turned(TURN.0, TURN.1)))?;
    }
    if moved_by != [0.0; 3] {
        root = moved(&mut g, root, moved_by)?;
    }
    Ok((with_hermite(&g, root, h)?, Placed { turned: f.turned, moved: moved_by }))
}

fn with_hermite(g: &Graph, root: NodeId, h: f64) -> Result<Sdf, BoxError> {
    let settings =
        Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(g, root, &settings)?;
    let t = sdf.meta.transform;
    let want = [[h, 0.0, 0.0, 0.0], [0.0, h, 0.0, 0.0], [0.0, 0.0, h, 0.0]];
    if t.iter().flatten().zip(want.iter().flatten()).any(|(a, b)| a.to_bits() != b.to_bits()) {
        return Err(format!("transform {t:?} is not voxel i at i·h").into());
    }
    Ok(sdf)
}

/// The voxel box holding every leaf and tile, `[lo, hi]` inclusive.
fn active_box(t: &Topology) -> Result<[[i32; 3]; 2], BoxError> {
    let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
    let mut grow = |o: [i32; 3], e: i32| {
        for i in 0..3 {
            lo[i] = lo[i].min(o[i]);
            hi[i] = hi[i].max(o[i] + e - 1);
        }
    };
    for n in t.leaf_numbers() {
        grow(t.leaf_origin(n)?, 8);
    }
    for n in t.tile_numbers() {
        let (level, o) = t.tile(n)?;
        grow(o, level.edge());
    }
    Ok([lo, hi])
}

/// ray_grid: each ray walked over the dual cells, the field trilinear in each.
fn ray_grid(sdf: &Sdf, fs: &[Facet], d: V3, h: f64, sigma: f64) -> Result<Vec<bool>, BoxError> {
    let t = sdf.grid.topology();
    let mut acc = ValueAccessor::new(t, sdf.grid.field())?;
    let [lo, hi] = active_box(t)?;
    let mut out = Vec::with_capacity(fs.len());
    for fc in fs {
        if dot(fc.normal, d) <= 0.0 {
            out.push(false);
            continue;
        }
        let q0 = scale(add(fc.point, scale(d, sigma * h)), 1.0 / h);
        let mut c = q0.map(|x| x.floor() as i32);
        let step = d.map(|x| if x > 0.0 { 1 } else { -1 });
        let delta = d.map(|x| if x == 0.0 { f64::INFINITY } else { 1.0 / x.abs() });
        let mut tmax = [0, 1, 2].map(|i| {
            if d[i] == 0.0 {
                f64::INFINITY
            } else {
                let edge = f64::from(c[i]) + if d[i] > 0.0 { 1.0 } else { 0.0 };
                (edge - q0[i]) / d[i]
            }
        });
        let mut s_in = 0.0;
        let mut seen = true;
        loop {
            if (0..3).any(|i| c[i] + 1 < lo[i] || c[i] > hi[i]) {
                break;
            }
            let a = if tmax[0] <= tmax[1] && tmax[0] <= tmax[2] {
                0
            } else if tmax[1] <= tmax[2] {
                1
            } else {
                2
            };
            let s_out = tmax[a];
            let mut v = [0.0_f64; 8];
            let mut any_neg = false;
            for (k, slot) in v.iter_mut().enumerate() {
                let k = k as i32;
                let x = acc.get([c[0] + (k & 1), c[1] + (k >> 1 & 1), c[2] + (k >> 2 & 1)]);
                *slot = f64::from(x);
                any_neg |= x < 0.0;
            }
            if any_neg {
                for j in 0..4 {
                    let s = s_in + (s_out - s_in) * f64::from(j) / 3.0;
                    let q = add(q0, scale(d, s));
                    let u = [0, 1, 2].map(|i| q[i] - f64::from(c[i]));
                    let mut val = 0.0;
                    for (k, vk) in v.iter().enumerate() {
                        let w: f64 = (0..3)
                            .map(|i| if k >> i & 1 == 1 { u[i] } else { 1.0 - u[i] })
                            .product();
                        val += w * vk;
                    }
                    if val < 0.0 {
                        seen = false;
                        break;
                    }
                }
                if !seen {
                    break;
                }
            }
            c[a] += step[a];
            s_in = s_out;
            tmax[a] += delta[a];
        }
        out.push(seen);
    }
    Ok(out)
}

/// Two unit vectors across `d`.
fn basis(d: V3) -> (V3, V3) {
    let a = if d[0].abs() <= d[1].abs() && d[0].abs() <= d[2].abs() {
        X
    } else if d[1].abs() <= d[2].abs() {
        [0.0, 1.0, 0.0]
    } else {
        Z
    };
    let u = unit(cross(d, a));
    (u, cross(d, u))
}

/// depth_map: the solid's greatest depth along d over a raster across it.
fn depth_map(sdf: &Sdf, fs: &[Facet], d: V3, h: f64, sigma: f64) -> Result<Vec<bool>, BoxError> {
    let t = sdf.grid.topology();
    let field = sdf.grid.field();
    let (u, w) = basis(d);
    let mut solid: Vec<V3> = Vec::new();
    for n in t.leaf_numbers() {
        let vals = field.leaf(t, n)?;
        for (v, x) in t.leaf_voxels(n)?.zip(vals.iter()) {
            if *x < 0.0 {
                solid.push(v.map(f64::from));
            }
        }
    }
    for n in t.tile_numbers() {
        if field.tile(t, n)? >= 0.0 {
            continue;
        }
        let (level, o) = t.tile(n)?;
        let e = level.edge();
        for i in 0..3 {
            if d[i] == 0.0 {
                continue;
            }
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            let fixed = o[i] + if d[i] > 0.0 { e - 1 } else { 0 };
            for a in 0..e {
                for b in 0..e {
                    let mut v = [0; 3];
                    v[i] = fixed;
                    v[j] = o[j] + a;
                    v[k] = o[k] + b;
                    solid.push(v.map(f64::from));
                }
            }
        }
    }
    let r = 3.0_f64.sqrt() / 2.0;
    let proj = |x: V3| (dot(x, u), dot(x, w));
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for v in &solid {
        let (a, b) = proj(*v);
        lo = [lo[0].min(a - r), lo[1].min(b - r)];
        hi = [hi[0].max(a + r), hi[1].max(b + r)];
    }
    for fc in fs {
        let (a, b) = proj(scale(fc.point, 1.0 / h));
        lo = [lo[0].min(a), lo[1].min(b)];
        hi = [hi[0].max(a), hi[1].max(b)];
    }
    let (i0, j0) = (lo[0].floor() as i64, lo[1].floor() as i64);
    let (ni, nj) = ((hi[0].floor() as i64 - i0 + 1) as usize, (hi[1].floor() as i64 - j0 + 1) as usize);
    let mut depth = vec![f64::NEG_INFINITY; ni * nj];
    for v in &solid {
        let (a, b) = proj(*v);
        let s = dot(*v, d);
        let (ia0, ia1) = ((a - r).floor() as i64, (a + r).floor() as i64);
        let (jb0, jb1) = ((b - r).floor() as i64, (b + r).floor() as i64);
        for i in ia0..=ia1 {
            for j in jb0..=jb1 {
                // The pixel's nearest point to the disc's centre.
                let px = a.clamp(i as f64, (i + 1) as f64);
                let py = b.clamp(j as f64, (j + 1) as f64);
                if (px - a).hypot(py - b) <= r {
                    let k = (i - i0) as usize * nj + (j - j0) as usize;
                    depth[k] = depth[k].max(s);
                }
            }
        }
    }
    Ok(fs
        .iter()
        .map(|fc| {
            if dot(fc.normal, d) <= 0.0 {
                return false;
            }
            let q = scale(fc.point, 1.0 / h);
            let (a, b) = proj(q);
            let k = (a.floor() as i64 - i0) as usize * nj + (b.floor() as i64 - j0) as usize;
            dot(q, d) + sigma >= depth[k]
        })
        .collect())
}

/// A bounding-volume hierarchy over triangles.
struct Bvh {
    tris: Vec<[V3; 3]>,
    order: Vec<u32>,
    nodes: Vec<BNode>,
}

struct BNode {
    lo: V3,
    hi: V3,
    /// A leaf: `order[first..first + count]`; else children `first` and `first + 1`.
    first: u32,
    count: u32,
}

impl Bvh {
    fn new(tris: Vec<[V3; 3]>) -> Self {
        let mut b = Self { order: (0..tris.len() as u32).collect(), tris, nodes: Vec::new() };
        let n = b.order.len();
        b.nodes.push(BNode { lo: [0.0; 3], hi: [0.0; 3], first: 0, count: 0 });
        b.build(0, 0, n);
        b
    }
    fn bounds(&self, from: usize, to: usize) -> (V3, V3) {
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for &t in &self.order[from..to] {
            for p in self.tris[t as usize] {
                for i in 0..3 {
                    lo[i] = lo[i].min(p[i]);
                    hi[i] = hi[i].max(p[i]);
                }
            }
        }
        (lo, hi)
    }
    fn build(&mut self, node: usize, from: usize, to: usize) {
        let (lo, hi) = self.bounds(from, to);
        self.nodes[node].lo = lo;
        self.nodes[node].hi = hi;
        if to - from <= 4 {
            self.nodes[node].first = from as u32;
            self.nodes[node].count = (to - from) as u32;
            return;
        }
        let ext = sub(hi, lo);
        let axis = if ext[0] >= ext[1] && ext[0] >= ext[2] {
            0
        } else if ext[1] >= ext[2] {
            1
        } else {
            2
        };
        let tris = &self.tris;
        let key = |t: &u32| tris[*t as usize].iter().map(|p| p[axis]).sum::<f64>();
        let mid = (from + to) / 2;
        self.order[from..to].select_nth_unstable_by(mid - from, |a, b| key(a).total_cmp(&key(b)));
        let left = self.nodes.len();
        self.nodes.push(BNode { lo: [0.0; 3], hi: [0.0; 3], first: 0, count: 0 });
        self.nodes.push(BNode { lo: [0.0; 3], hi: [0.0; 3], first: 0, count: 0 });
        self.nodes[node].first = left as u32;
        self.nodes[node].count = 0;
        self.build(left, from, mid);
        self.build(left + 1, mid, to);
    }
    /// Whether the ray `o + t·d`, t > `tmin`, meets a triangle other than `skip`'s.
    fn hits(&self, o: V3, d: V3, tmin: f64, skip: [u32; 2]) -> bool {
        let inv = d.map(|x| 1.0 / x);
        let mut stack = vec![0_usize];
        while let Some(n) = stack.pop() {
            let nd = &self.nodes[n];
            let (mut t0, mut t1) = (0.0_f64, f64::INFINITY);
            for i in 0..3 {
                let (a, b) = ((nd.lo[i] - o[i]) * inv[i], (nd.hi[i] - o[i]) * inv[i]);
                t0 = t0.max(a.min(b));
                t1 = t1.min(a.max(b));
            }
            if t0 > t1 {
                continue;
            }
            if nd.count == 0 {
                stack.push(nd.first as usize);
                stack.push(nd.first as usize + 1);
                continue;
            }
            for &k in &self.order[nd.first as usize..(nd.first + nd.count) as usize] {
                if skip.contains(&k) {
                    continue;
                }
                let [a, b, c] = self.tris[k as usize];
                let (e1, e2) = (sub(b, a), sub(c, a));
                let pv = cross(d, e2);
                let det = dot(e1, pv);
                if det.abs() < 1e-300 {
                    continue;
                }
                let tv = sub(o, a);
                let uu = dot(tv, pv) / det;
                if !(0.0..=1.0).contains(&uu) {
                    continue;
                }
                let qv = cross(tv, e1);
                let vv = dot(d, qv) / det;
                if vv < 0.0 || uu + vv > 1.0 {
                    continue;
                }
                if dot(e2, qv) / det > tmin {
                    return true;
                }
            }
        }
        false
    }
}

/// `dc_mesh`'s triangles in a hierarchy, two to each facet.
fn mesh_bvh(sdf: &Sdf, fs: &[Facet], h: f64) -> Result<Bvh, BoxError> {
    let mesh = dc_mesh(sdf.hermite.as_ref().ok_or("no hermite")?, h)?;
    if mesh.triangles.len() != 2 * fs.len() {
        return Err(format!("{} triangles, {} facets", mesh.triangles.len(), fs.len()).into());
    }
    Ok(Bvh::new(mesh.triangles.iter().map(|t| t.map(|i| mesh.vertices[i as usize])).collect()))
}

/// ray_mesh: rays against `dc_mesh`'s triangles, the facet's own quad left out.
fn ray_mesh(sdf: &Sdf, fs: &[Facet], d: V3, h: f64, size: f64) -> Result<Vec<bool>, BoxError> {
    let bvh = mesh_bvh(sdf, fs, h)?;
    Ok(fs
        .iter()
        .enumerate()
        .map(|(k, fc)| {
            let k = k as u32;
            dot(fc.normal, d) > 0.0 && !bvh.hits(fc.point, d, 1e-9 * size, [2 * k, 2 * k + 1])
        })
        .collect())
}

const MODES: [(&str, f64); 5] = [
    ("ray_grid", 1.0),
    ("ray_grid", 2.0),
    ("depth_map", 1.0),
    ("depth_map", 2.0),
    ("ray_mesh", 0.0),
];

fn run_mode(
    mode: (&str, f64),
    sdf: &Sdf,
    fs: &[Facet],
    d: V3,
    h: f64,
    size: f64,
) -> Result<Vec<bool>, BoxError> {
    match mode.0 {
        "ray_grid" => ray_grid(sdf, fs, d, h, mode.1),
        "depth_map" => depth_map(sdf, fs, d, h, mode.1),
        "ray_mesh" => ray_mesh(sdf, fs, d, h, size),
        other => Err(format!("unknown mode {other}").into()),
    }
}

fn mode_name(m: (&str, f64)) -> String {
    if m.0 == "ray_mesh" { m.0.into() } else { format!("{} σ{}", m.0, m.1) }
}

/// One mode's wrong verdicts on one run: area and count said seen of a hidden facet, and
/// said hidden of a visible one.
#[derive(Clone, Copy, Default)]
struct Wrong {
    seen_area: f64,
    seen: usize,
    hidden_area: f64,
    hidden: usize,
    /// The largest angle off edge-on, asin(n·d) by the facet's normal, of a wrong facet.
    elevation: f64,
    /// Of the wrongly hidden: those whose reference ray is first 2μ from the surface past 4
    /// voxels, or comes back within 1.5μ of it after; for ray_mesh, those whose every hit
    /// lies within a voxel of the facet; the rest, and the largest elevation among the rest.
    near_ray: usize,
    near_hit: usize,
    rest: usize,
    rest_elevation: f64,
}

/// The lens two discs of radius `r` with centres `delta` apart share.
fn lens(r: f64, delta: f64) -> f64 {
    2.0 * r * r * (delta / (2.0 * r)).acos() - 0.5 * delta * (4.0 * r * r - delta * delta).sqrt()
}

/// The reference's visible and marginal areas on a flat disc or ring (centre `c`, normal +z,
/// radii `r0` to `r1`) at voxel `h`, by a polar quadrature.
fn ring_check(f: &Fixture, c: V3, r0: f64, r1: f64, d: V3, h: f64) -> (f64, f64) {
    let at = Placed { turned: false, moved: [0.0; 3] };
    let (nr, np) = (120, 480);
    let (mut vis, mut marg) = (0.0, 0.0);
    for i in 0..nr {
        let rho = r0 + (r1 - r0) * (i as f64 + 0.5) / nr as f64;
        let da = rho * (r1 - r0) / nr as f64 * std::f64::consts::TAU / np as f64;
        for k in 0..np {
            let psi = (k as f64 + 0.5) * std::f64::consts::TAU / np as f64;
            let p = add(c, [rho * psi.cos(), rho * psi.sin(), 0.0]);
            match classify(f, &at, p, d, h, FLOORS[0]) {
                Class::Visible => vis += da,
                Class::Marginal | Class::Grazing => marg += da,
                _ => {}
            }
        }
    }
    (vis, marg)
}

fn closed_form_checks() {
    use std::f64::consts::PI;
    let fx = fixtures();
    let spool = &fx[0];
    let holes = &fx[1];
    println!("## the reference against closed forms, at 1/50 (polar quadrature 120 × 480)");
    let h = spool.size / 50.0;
    let (v, m) = ring_check(spool, [0.0, 0.0, 0.3], 0.35, 1.0, Z, h);
    let want = PI * (1.0 - 0.49);
    println!(
        "spool z, lower disc's ring r 0.35–1: visible {v:.6}, marginal or grazing {m:.6}, closed form \
         {want:.6}: visible ≤ closed form ≤ visible + marginal {}",
        bracketed(v, m, want)
    );
    let h = holes.size / 50.0;
    for (x, r, depth) in HOLES {
        let c = [x, 0.0, -depth];
        for (name, d) in [("z", Z), ("tilt", tilt())] {
            let (v, m) = ring_check(holes, c, 0.0, r, d, h);
            let delta = depth * (1.0 - d[2] * d[2]).sqrt() / d[2];
            let want = lens(r, delta);
            println!(
                "holes {name}, bottom of r {r}: visible {v:.6}, marginal or grazing {m:.6}, closed form \
                 {want:.6}: visible ≤ closed form ≤ visible + marginal {}",
                bracketed(v, m, want)
            );
        }
    }
}

/// Whether `want` lies in [v, v + m], within 1e-9 of it for the quadrature's rounding.
fn bracketed(v: f64, m: f64, want: f64) -> bool {
    let tol = 1e-9 * want;
    v <= want + tol && want <= v + m + tol
}

/// The modes' verdicts and the reference's classes on one run.
fn one_run(
    f: &Fixture,
    dir: (&str, V3),
    n: f64,
    frac: V3,
    floor_check: bool,
) -> Result<(Vec<Facet>, Vec<Class>, Vec<Wrong>, f64, f64), BoxError> {
    let h = f.size / n;
    let (sdf, at) = evaluated(f, h, frac)?;
    let fs = facets(&sdf)?;
    let d = dir.1;
    // The reference: the class at both floors where they agree, marginal where they do not
    // (the amendment, 2026-12-17); the area they disagree on is printed.
    let mut apart = 0.0;
    let classes: Vec<Class> = fs
        .iter()
        .map(|fc| {
            let fine = classify(f, &at, fc.point, d, h, FLOORS[1]);
            if floor_check && classify(f, &at, fc.point, d, h, FLOORS[0]) != fine {
                apart += fc.area;
                Class::Marginal
            } else {
                fine
            }
        })
        .collect();
    // The visible facets' area whose ray is first 2μ from the surface past 4 voxels or comes
    // back within 1.5μ after (diagnosis).
    let mut near_visible = 0.0;
    for (fc, c) in fs.iter().zip(&classes) {
        if *c == Class::Visible {
            let (_, t2, clear) = classify_full(f, &at, fc.point, d, h, FLOORS[1]);
            if t2 > 4.0 || clear < 1.5 {
                near_visible += fc.area;
            }
        }
    }
    let mut wrongs = Vec::new();
    let bvh = mesh_bvh(&sdf, &fs, h)?;
    for m in MODES {
        let seen = run_mode(m, &sdf, &fs, d, h, f.size)?;
        let mut w = Wrong::default();
        for (k, ((fc, c), s)) in fs.iter().zip(&classes).zip(seen).enumerate() {
            let k = k as u32;
            let wrong = match (c, s) {
                (Class::Blocked | Class::Back, true) => {
                    w.seen_area += fc.area;
                    w.seen += 1;
                    true
                }
                (Class::Visible, false) => {
                    w.hidden_area += fc.area;
                    w.hidden += 1;
                    true
                }
                _ => false,
            };
            if wrong {
                let el = dot(fc.normal, d).clamp(-1.0, 1.0).asin().to_degrees().abs();
                w.elevation = w.elevation.max(el);
            }
            if wrong && *c == Class::Visible {
                let (_, t2, clear) = classify_full(f, &at, fc.point, d, h, FLOORS[1]);
                if t2 > 4.0 || clear < 1.5 {
                    w.near_ray += 1;
                } else if m.0 == "ray_mesh" && !bvh.hits(fc.point, d, h, [2 * k, 2 * k + 1]) {
                    w.near_hit += 1;
                } else {
                    w.rest += 1;
                    let el = dot(fc.normal, d).clamp(-1.0, 1.0).asin().to_degrees().abs();
                    w.rest_elevation = w.rest_elevation.max(el);
                }
            }
        }
        wrongs.push(w);
    }
    if frac == PLACEMENTS[2] && n == 50.0 {
        println!(
            "exercise {} {} 1/50: tiles {}, {}",
            f.name,
            dir.0,
            sdf.grid.topology().tile_count(),
            (f.note)(h)
        );
    }
    Ok((fs, classes, wrongs, apart, near_visible))
}

fn class_areas(fs: &[Facet], cs: &[Class]) -> [f64; 5] {
    let mut a = [0.0; 5];
    for (fc, c) in fs.iter().zip(cs) {
        a[*c as usize] += fc.area;
    }
    a
}

fn m1_graph() -> Result<(Graph, NodeId), BoxError> {
    let path = format!(
        "{}/../../crates/stampo/tests/golden/m1_radial_impeller.json",
        env!("CARGO_MANIFEST_DIR")
    );
    Ok(stampo_param::read(&std::fs::read(path)?)?)
}

/// The time of the visibility pass alone, a fixture at 1/100 (M1's impeller: of its size 80),
/// placement 3, its first direction.
fn time_cmd(name: &str, mode: &str, sigma: f64) -> Result<(), BoxError> {
    let (sdf, d, h, size) = if name == "m1" {
        let (g, root) = m1_graph()?;
        let h = 80.0 / 100.0;
        (with_hermite(&g, root, h)?, Z, h, 80.0)
    } else {
        let f = fixtures().into_iter().find(|f| f.name == name).ok_or("no such fixture")?;
        let h = f.size / 100.0;
        (evaluated(&f, h, PLACEMENTS[2])?.0, f.dirs[0].1, h, f.size)
    };
    let fs = facets(&sdf)?;
    if mode == "none" {
        println!("time {name} none 1/100: facets {}", fs.len());
        return Ok(());
    }
    let start = Instant::now();
    let seen = run_mode((mode, sigma), &sdf, &fs, d, h, size)?;
    let secs = start.elapsed().as_secs_f64();
    let area: f64 = fs.iter().zip(&seen).filter(|(_, s)| **s).map(|(f, _)| f.area).sum();
    println!(
        "time {name} {} 1/100: facets {}, seen area {area:.6}, pass {secs:.3} s",
        mode_name((mode, sigma)),
        fs.len()
    );
    Ok(())
}

/// M1's impeller at 1/50 seen along z: each mode's seen area and its facets apart from
/// ray_mesh's, no reference.
fn m1_agreement() -> Result<(), BoxError> {
    let (g, root) = m1_graph()?;
    let h = 80.0 / 50.0;
    let sdf = with_hermite(&g, root, h)?;
    let fs = facets(&sdf)?;
    let total: f64 = fs.iter().map(|f| f.area).sum();
    let mesh = ray_mesh(&sdf, &fs, Z, h, 80.0)?;
    println!("## M1's impeller at 1/50 along z: no reference, modes against ray_mesh");
    println!("m1 facets {}, area {total:.6}", fs.len());
    for m in MODES {
        let seen = run_mode(m, &sdf, &fs, Z, h, 80.0)?;
        let area: f64 = fs.iter().zip(&seen).filter(|(_, s)| **s).map(|(f, _)| f.area).sum();
        let apart: f64 =
            fs.iter().zip(seen.iter().zip(&mesh)).filter(|(_, (a, b))| a != b).map(|(f, _)| f.area).sum();
        println!("m1 {}: seen area {area:.6}, apart from ray_mesh {apart:.6}", mode_name(m));
    }
    Ok(())
}

fn order(sizes: &[f64], values: &[f64]) -> f64 {
    let pts: Vec<(f64, f64)> = sizes
        .iter()
        .zip(values)
        .filter(|(_, v)| **v > 0.0)
        .map(|(n, v)| ((1.0 / n).ln(), v.ln()))
        .collect();
    if pts.len() < 2 {
        return f64::NAN;
    }
    let mx = pts.iter().map(|p| p.0).sum::<f64>() / pts.len() as f64;
    let my = pts.iter().map(|p| p.1).sum::<f64>() / pts.len() as f64;
    let num: f64 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let den: f64 = pts.iter().map(|p| (p.0 - mx).powi(2)).sum();
    num / den
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("time") {
        let usage = "time <fixture|m1> <none|mode> [σ]";
        let sigma = args.get(4).map(|s| s.parse()).transpose()?.unwrap_or(0.0);
        return time_cmd(args.get(2).ok_or(usage)?, args.get(3).ok_or(usage)?, sigma);
    }
    let sizes: Vec<f64> = match args.get(1).map(String::as_str) {
        Some("small") => vec![25.0],
        _ => SIZES.to_vec(),
    };

    closed_form_checks();

    println!("## runs: reference classes (area), the floors' disagreement, each mode's wrong verdicts");
    // Per mode, at 1/50 and 1/100: the worst wrong area over the facets' area, and the count.
    let mut decision = vec![(0.0_f64, 0_usize, 0.0_f64); MODES.len()];
    // Per mode, at 1/50 and 1/100: the wrongly hidden by kind, and the rest's largest elevation.
    let mut kinds = vec![(0_usize, 0_usize, 0_usize, 0.0_f64); MODES.len()];
    // Per mode, at 1/50 and 1/100, on the first and on the added placements: the worst
    // wrongly seen and wrongly hidden areas over the facets'.
    let mut amended = vec![[[0.0_f64; 2]; 2]; MODES.len()];
    let mut ref_apart_total = 0.0_f64;
    for f in fixtures() {
        for &dir in &f.dirs {
            let mut marginal = Vec::new();
            for &n in &sizes {
                let mut worst_marg = 0.0_f64;
                for (pi, frac) in PLACEMENTS.into_iter().enumerate() {
                    let (fs, cs, wrongs, apart, near_visible) = one_run(&f, dir, n, frac, true)?;
                    let a = class_areas(&fs, &cs);
                    let total: f64 = a.iter().sum();
                    let front = a[0] + a[1] + a[3] + a[4];
                    worst_marg = worst_marg.max(a[4] / front);
                    ref_apart_total = ref_apart_total.max(apart / total);
                    println!(
                        "{} {} 1/{n} {frac:?}: facets {}, area {total:.6}; visible {:.6}, blocked {:.6}, \
                         back {:.6}, grazing {:.6}, marginal {:.6} ({:.3e} of the not-back); floors apart \
                         {apart:.3e}; visible with a near ray {near_visible:.6} ({:.3e} of the visible)",
                        f.name,
                        dir.0,
                        fs.len(),
                        a[0],
                        a[1],
                        a[2],
                        a[3],
                        a[4],
                        a[4] / front,
                        near_visible / a[0]
                    );
                    for (m, w) in MODES.iter().zip(&wrongs) {
                        println!(
                            "  {}: wrongly seen {:.3e} ({}), wrongly hidden {:.3e} ({}), largest elevation \
                             {:.3}°; of the hidden, near ray {}, near hit {}, rest {} (largest elevation \
                             {:.3}°)",
                            mode_name(*m),
                            w.seen_area / total,
                            w.seen,
                            w.hidden_area / total,
                            w.hidden,
                            w.elevation,
                            w.near_ray,
                            w.near_hit,
                            w.rest,
                            w.rest_elevation
                        );
                    }
                    if n >= 50.0 {
                        let set = usize::from(pi >= FIRST);
                        for (k, w) in wrongs.iter().enumerate() {
                            let a = &mut amended[k][set];
                            a[0] = a[0].max(w.seen_area / total);
                            a[1] = a[1].max(w.hidden_area / total);
                        }
                    }
                    if n >= 50.0 && pi < FIRST {
                        for (k, w) in wrongs.iter().enumerate() {
                            decision[k].0 = decision[k].0.max((w.seen_area + w.hidden_area) / total);
                            decision[k].1 += w.seen + w.hidden;
                            decision[k].2 = decision[k].2.max(w.elevation);
                            kinds[k].0 += w.near_ray;
                            kinds[k].1 += w.near_hit;
                            kinds[k].2 += w.rest;
                            kinds[k].3 = kinds[k].3.max(w.rest_elevation);
                        }
                    }
                }
                marginal.push(worst_marg);
            }
            println!(
                "{} {} marginal over the not-back, worst by size {:?}, order {:.3}",
                f.name,
                dir.0,
                marginal.iter().map(|m| format!("{m:.3e}")).collect::<Vec<_>>(),
                order(&sizes, &marginal)
            );
        }
    }
    println!(
        "reference floors 1/64 and 1/256 apart: worst area {ref_apart_total:.3e} of the facets', \
         made marginal"
    );

    m1_agreement()?;

    if !sizes.contains(&50.0) {
        return Ok(());
    }
    println!(
        "## decision at 1/50 and 1/100 on the first three placements (rule set before measuring): \
         wrong area 0"
    );
    for (m, (worst, count, el)) in MODES.iter().zip(&decision) {
        println!(
            "decision {}: worst wrong area {worst:.3e} of the facets', wrong facets {count}, largest \
             elevation of one {el:.3}°: {}",
            mode_name(*m),
            if *count == 0 { "candidate" } else { "not a candidate" }
        );
    }
    println!(
        "## the amended rule (the owner, 2026-12-17), at 1/50 and 1/100: wrongly seen 0, wrongly \
         hidden at most {RULE_HIDDEN:e} of the facets' area, on the first and on the added placements"
    );
    for (m, sets) in MODES.iter().zip(&amended) {
        let pass = |s: [f64; 2]| s[0] == 0.0 && s[1] <= RULE_HIDDEN;
        println!(
            "amended {}: first placements seen {:.3e} hidden {:.3e} ({}), added placements seen {:.3e} \
             hidden {:.3e} ({}): {}",
            mode_name(*m),
            sets[0][0],
            sets[0][1],
            if pass(sets[0]) { "pass" } else { "fail" },
            sets[1][0],
            sets[1][1],
            if pass(sets[1]) { "pass" } else { "fail" },
            if pass(sets[0]) && pass(sets[1]) { "candidate" } else { "not a candidate" }
        );
    }
    println!("## the wrongly hidden at 1/50 and 1/100 by kind, first placements (diagnosis, not the rule)");
    for (m, (near_ray, near_hit, rest, el)) in MODES.iter().zip(&kinds) {
        println!(
            "kinds {}: near ray {near_ray}, near hit {near_hit}, rest {rest} (largest elevation {el:.3}°)",
            mode_name(*m)
        );
    }
    Ok(())
}
