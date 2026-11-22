//! A shell's Hermite data (ARCHITECTURE.md §5.4, ADR-0036, amended) against its solid's
//! exact distance e by its closed form (TESTING.md T8): a cylinder of radius 5, 8 high, and
//! the L made as the union of two boxes, 6 high, each moved off the lattice and hollowed to
//! t = 1 at a voxel of 0.25.
//!
//! - **The outer surface**, where e > −t/2 at the crossing: the solid's own. Each crossing
//!   where the exact wall max(e, −e − t) changes sign along its edge within 10⁻⁶, and its
//!   normal within 10⁻⁶ rad of ∇e where e is smooth; its group a face of the solid.
//! - **The inner surface**, valued from the solid's surface as meshed: each crossing within
//!   0.09 of e = −t, the mesh's error measured as the plan was made (0.0884 at most on the
//!   L, 2026-11-09); its normal within a bound of −∇e, into the cavity, where e is smooth
//!   and its gradient turns less than `CREASE` within that place error: 10⁻⁶ rad on the
//!   cylinder, where its foot on the surface is found (3.65e-8 at most, 2026-11-10), and
//!   0.08 on the L, where at its concave edge the foot is not found and the mesh's
//!   direction is taken (0.0590 at most, 2026-11-10; 0.0768 at lattice points when
//!   planned); its group `shell<node>:inner`.

use std::error::Error;

use brodo::hermite::Hermite;
use brodo::tree::Axis;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{Cylinder, Extrusion, Graph, Node, NodeId, Shell, Transform, Union};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.25;
const T: f64 = 1.0;
/// The solids' move off the lattice, whose faces would otherwise hold its points.
const SHIFT: [f64; 3] = [0.03, 0.07, 0.11];
/// An outer crossing's fraction and normal error: an `f32`'s rounding.
const EXACT: f64 = 1e-6;
/// How far an inner crossing lies from e = −t: the mesh's error, 0.0884 when planned.
const INNER_PLACE: f64 = 0.09;

fn polygon(p: [f64; 2], vertices: &[[f64; 2]]) -> f64 {
    let (mut nearest, mut inside) = (f64::INFINITY, false);
    for (k, a) in vertices.iter().enumerate() {
        let b = vertices[(k + 1) % vertices.len()];
        let (e, w) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0.0, 1.0);
        nearest = nearest.min((w[0] - t * e[0]).hypot(w[1] - t * e[1]));
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * e[0] {
            inside = !inside;
        }
    }
    if inside { -nearest } else { nearest }
}

fn extruded(d: f64, z: f64, (z0, z1): (f64, f64)) -> f64 {
    let q = [d, (z - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0)];
    q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0)
}

fn local(p: [f64; 3]) -> [f64; 3] {
    [p[0] - SHIFT[0], p[1] - SHIFT[1], p[2] - SHIFT[2]]
}

fn cylinder(p: [f64; 3]) -> f64 {
    let q = local(p);
    extruded(q[0].hypot(q[1]) - 5.0, q[2], (0.0, 8.0))
}

const ELL: [[f64; 2]; 6] =
    [[0.0, 0.0], [10.0, 0.0], [10.0, 3.0], [3.0, 3.0], [3.0, 10.0], [0.0, 10.0]];

fn ell(p: [f64; 3]) -> f64 {
    let q = local(p);
    extruded(polygon([q[0], q[1]], &ELL), q[2], (0.0, 6.0))
}

struct Crossing {
    v: [i32; 3],
    axis: usize,
    fraction: f64,
    normal: [f64; 3],
    group: String,
}

fn crossings(set: &Hermite) -> Result<Vec<Crossing>, BoxError> {
    let t = set.topology();
    let mut out = Vec::new();
    for n in t.leaf_numbers() {
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                let Some(c) = set.crossings().get(n, a, i) else {
                    continue;
                };
                out.push(Crossing {
                    v,
                    axis,
                    fraction: f64::from(c.fraction),
                    normal: c.normal.map(f64::from),
                    group: set.group_names()[usize::try_from(c.group)?].clone(),
                });
            }
        }
    }
    Ok(out)
}

fn at(v: [i32; 3], axis: usize, f: f64) -> [f64; 3] {
    let mut p = v.map(|c| f64::from(c) * H);
    p[axis] += f * H;
    p
}

fn exact_fraction(field: &dyn Fn([f64; 3]) -> f64, v: [i32; 3], axis: usize) -> f64 {
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    let inside = field(at(v, axis, 0.0)) < 0.0;
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if (field(at(v, axis, mid)) < 0.0) == inside {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    (dot(a, b) / (dot(a, a) * dot(b, b)).sqrt()).clamp(-1.0, 1.0).acos()
}

fn gradient(f: &dyn Fn([f64; 3]) -> f64, p: [f64; 3], step: f64) -> [f64; 3] {
    [0, 1, 2].map(|a| {
        let (mut ahead, mut behind) = (p, p);
        ahead[a] += step;
        behind[a] -= step;
        (f(ahead) - f(behind)) / (2.0 * step)
    })
}

/// A distance's gradient where it is smooth: steps of 10⁻⁷ and 10⁻⁵ agreeing within 10⁻⁶
/// rad and of unit length, which two faces tied average short of.
fn smooth_gradient(f: &dyn Fn([f64; 3]) -> f64, p: [f64; 3]) -> Option<[f64; 3]> {
    let fine = gradient(f, p, 1e-7);
    let unit = (dot(fine, fine).sqrt() - 1.0).abs() < 1e-6;
    (unit && angle(fine, gradient(f, p, 1e-5)) < 1e-6).then_some(fine)
}

/// How far the exact normal may turn within the inner surface's place error for an inner
/// crossing's normal to be checked: past it, as within 0.09 of a crease where the offset of a
/// concave edge meets a face's, the crossing may lie on either side, and its normal be
/// either side's. A cylinder's side turns 0.09/7 within it.
const CREASE: f64 = 0.05;

/// Whether `exact`'s gradient stays within `CREASE` of `g` a place error either way along
/// each axis from `p`.
fn steady(exact: &dyn Fn([f64; 3]) -> f64, p: [f64; 3], g: [f64; 3]) -> bool {
    (0..3).all(|axis| {
        [-INNER_PLACE, INNER_PLACE].iter().all(|step| {
            let mut q = p;
            q[axis] += step;
            smooth_gradient(exact, q).is_some_and(|h| angle(g, h) <= CREASE)
        })
    })
}

/// What the checks of one set found.
struct Found {
    outer: u32,
    inner: u32,
    inner_normals: u32,
}

fn check(
    name: &str,
    (graph, root): (&Graph, NodeId),
    exact: &dyn Fn([f64; 3]) -> f64,
    inner_bound: f64,
) -> Result<Found, BoxError> {
    let settings =
        Settings::new(H, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let set = evaluate(graph, root, &settings)?.hermite.ok_or("no Hermite data")?;
    let wall = |p: [f64; 3]| {
        let e = exact(p);
        e.max(-e - T)
    };
    let inner_group = format!("shell{root}:inner");
    let mut found = Found { outer: 0, inner: 0, inner_normals: 0 };
    for c in crossings(&set)? {
        let p = at(c.v, c.axis, c.fraction);
        let label = format!("{name} {:?} {}", c.v, c.axis);
        let e = exact(p);
        if e > -0.5 * T {
            let want = exact_fraction(&wall, c.v, c.axis);
            assert!(
                (c.fraction - want).abs() <= EXACT,
                "{label}: fraction {} against {want}",
                c.fraction
            );
            if let Some(g) = smooth_gradient(exact, p) {
                assert!(
                    angle(c.normal, g) <= EXACT,
                    "{label}: outer normal {:?} against {g:?}",
                    c.normal
                );
            }
            assert_ne!(c.group, inner_group, "{label}: the outer surface's group");
            found.outer += 1;
        } else {
            assert!((e + T).abs() <= INNER_PLACE, "{label}: inner crossing at e = {e}");
            if let Some(g) = smooth_gradient(exact, p).filter(|g| steady(exact, p, *g)) {
                let into = g.map(|x| -x);
                let off = angle(c.normal, into);
                assert!(off <= inner_bound, "{label}: inner normal {:?} {off} rad off", c.normal);
                found.inner_normals += 1;
            }
            assert_eq!(c.group, inner_group, "{label}: the inner surface's group");
            found.inner += 1;
        }
    }
    Ok(found)
}

#[test]
fn a_hollowed_cylinder_s_crossings() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 8.0)))?;
    let moved = graph.add(Node::Transform(Transform::new(c).moved(SHIFT)))?;
    let root = graph.add(Node::Shell(Shell::new(moved, T)))?;
    // Where the foot on the surface is found, the normal is exact.
    let found = check("cylinder", (&graph, root), &cylinder, EXACT)?;
    assert!(
        found.outer > 100 && found.inner_normals > 100,
        "{} outer, {} inner normals",
        found.outer,
        found.inner_normals
    );
    Ok(())
}

#[test]
fn a_hollowed_union_s_crossings() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let rect = |w: f64, d: f64| vec![[0.0, 0.0], [w, 0.0], [w, d], [0.0, d]];
    let x = graph.add(Node::Extrusion(Extrusion::new(rect(10.0, 3.0), 0.0, 6.0)))?;
    let y = graph.add(Node::Extrusion(Extrusion::new(rect(3.0, 10.0), 0.0, 6.0)))?;
    let union = graph.add(Node::Union(Union::new(vec![x, y])))?;
    let moved = graph.add(Node::Transform(Transform::new(union).moved(SHIFT)))?;
    let root = graph.add(Node::Shell(Shell::new(moved, T)))?;
    // At the concave edge the mesh's direction is taken: 0.0768 rad off at most as planned.
    let found = check("union", (&graph, root), &ell, 0.08)?;
    assert!(found.outer > 100 && found.inner > 100, "{} outer, {} inner", found.outer, found.inner);
    Ok(())
}
