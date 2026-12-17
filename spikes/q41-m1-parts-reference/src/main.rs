//! Q41: M1's casing's mass properties and both parts' areas against a reference made apart
//! from the SDF, the reference's own error measured first, and the voxel at which the SDF
//! holds ADR-0047's bounds against it.
//!
//! The reference is arris's `mass_properties` over the B-rep `stampo-brep` builds of each
//! part, `Brep::mass_properties` and `Brep::surface_area`: the impeller fused (Q22c's (a)),
//! the casing one solid. Its error is taken two ways:
//!
//! - **d**, how far the B-rep's surface lies from the part's own definition: at each point
//!   of arris's tessellation of the fused body, at two chords, |φ| / |∇φ|, φ the part's
//!   pointwise field (`stampo::sensitivity`'s value, every step taken) and ∇φ by central
//!   differences, the distance to the zero set to first order. A boundary within d moves
//!   the volume by at most d·A, the first moment by d·A·r, the second by d·A·r², A the
//!   part's area and r its farthest point from the origin, carried to the centroid and the
//!   inertia about it as Q22c carries them.
//! - **two settings**: run.sh runs this program on the product as it is and on a copy whose
//!   fitted faces take twice the points (a blade's `ACROSS` and `ALONG`, a scroll's
//!   `ACROSS` and half its `STEP`); the two references' difference is the reference's error
//!   by two of its settings, the area's among them, which d alone does not bound.
//!
//! The SDF's figures: `mass::estimated` and `surface_area` at each voxel asked, the part
//! placed on the lattice and moved off it by `OFF` of a voxel, the centroid compared less the
//! move.
//!
//! Usage: `q41-m1-parts-reference <label> <part>[,<part>] <h>[,<h>] [--no-sdf]`.

use std::time::Instant;

use stampo::mass::{Matrix3, estimated};
use stampo::{MassProperties, Settings, evaluate, sensitivity, surface_area};
use stampo_brep::arris::Control;
use stampo_brep::arris::mesh::tessellate;
use stampo_param::{Graph, Node, NodeId, Parameter, Representation, Transform};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// The move off the lattice, in voxels.
const OFF: [f64; 3] = [0.0371, 0.0529, 0.0613];
/// The step of the central differences for ∇φ, in millimetres.
const STEP: f64 = 1e-4;
/// The chords of arris's tessellation d is measured at.
const CHORDS: [f64; 2] = [0.05, 0.025];

/// A part's reference: arris's properties and area.
struct Reference {
    m: MassProperties,
    area: f64,
    size: f64,
}

fn frob(m: &Matrix3) -> f64 {
    m.iter().flatten().map(|x| x * x).sum::<f64>().sqrt()
}

fn diff(a: &Matrix3, b: &Matrix3) -> f64 {
    let mut s = 0.0;
    for i in 0..3 {
        for j in 0..3 {
            s += (a[i][j] - b[i][j]).powi(2);
        }
    }
    s.sqrt()
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// The relative errors of `got` against `want`, its centroid less `moved`: volume, centroid
/// over the size, inertia in the Frobenius norm, area; and the absolute ones of the first
/// three, as `estimated` states its own.
fn errors(got: &MassProperties, area: f64, moved: [f64; 3], want: &Reference) -> ([f64; 4], [f64; 3]) {
    let c = [0, 1, 2].map(|i| got.centroid[i] - moved[i] - want.m.centroid[i]);
    let dv = (got.volume - want.m.volume).abs();
    let dc = norm(c);
    let di = diff(&got.inertia, &want.m.inertia);
    (
        [dv / want.m.volume, dc / want.size, di / frob(&want.m.inertia), (area - want.area).abs() / want.area],
        [dv, dc, di],
    )
}

/// The parameter node `sensitivity` needs, its derivative unused: one added to a copy of
/// the graph, reaching nothing, so that the field is the part's.
fn with_parameter(g: &Graph) -> Result<(Graph, NodeId), BoxError> {
    let mut g = g.clone();
    let p = g.add(Node::Parameter(Parameter::new("q41_unused", 1.0)))?;
    Ok((g, p))
}

/// The part's reference by arris, and its error bounds by d.
fn reference(part: &str, g: &Graph, root: NodeId) -> Result<Reference, BoxError> {
    let t = Instant::now();
    let Representation::Brep(shape) = g.representation(root)? else { return Err("no B-rep".into()) };
    let built = stampo_brep::brep(&shape)?;
    let fused = if built.bodies().len() > 1 { built.fused()? } else { built };
    let m = fused.mass_properties()?;
    let area = fused.surface_area()?;
    println!(
        "{part} reference: bodies {}, volume {:.9}, area {:.9}, centroid {:.9} {:.9} {:.9}, inertia {:?} ({:.1} s)",
        fused.bodies().len(),
        m.volume,
        area,
        m.centroid[0],
        m.centroid[1],
        m.centroid[2],
        m.inertia,
        t.elapsed().as_secs_f64()
    );

    // d, at two chords, over the fused body's tessellation.
    let settings = Settings::new(1.0, Settings::DEFAULT_BAND)?;
    let (gp, p) = with_parameter(g)?;
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    let mut r_max = 0.0_f64;
    let mut d_max = 0.0_f64;
    for chord in CHORDS {
        let t = Instant::now();
        let mut points = Vec::new();
        for &body in fused.bodies() {
            let mesh = tessellate(fused.model(), body, chord, &Control::NONE)?;
            points.extend(mesh.positions().iter().copied());
        }
        let mut asked = Vec::with_capacity(points.len() * 7);
        for q in &points {
            asked.push(*q);
            for a in 0..3 {
                let (mut u, mut w) = (*q, *q);
                u[a] += STEP;
                w[a] -= STEP;
                asked.push(u);
                asked.push(w);
            }
            for a in 0..3 {
                lo[a] = lo[a].min(q[a]);
                hi[a] = hi[a].max(q[a]);
            }
            r_max = r_max.max(norm(*q));
        }
        let v = sensitivity(&gp, root, &settings, p, &asked)?;
        let (mut d, mut phi_max, mut grad_lo) = (0.0_f64, 0.0_f64, f64::INFINITY);
        for k in 0..points.len() {
            let at = |i: usize| v[7 * k + i].value;
            let grad = norm([0, 1, 2].map(|a| (at(1 + 2 * a) - at(2 + 2 * a)) / (2.0 * STEP)));
            phi_max = phi_max.max(at(0).abs());
            grad_lo = grad_lo.min(grad);
            d = d.max(at(0).abs() / grad);
        }
        println!(
            "{part} chord {chord}: {} points, largest |phi| {phi_max:.6e}, least |grad phi| {grad_lo:.6}, d {d:.6e} ({:.1} s)",
            points.len(),
            t.elapsed().as_secs_f64()
        );
        d_max = d_max.max(d);
    }
    let size = (0..3).map(|a| hi[a] - lo[a]).fold(0.0, f64::max);
    println!("{part} extent {:?} to {:?}, size {size:.6}, farthest point {r_max:.6}", lo, hi);

    // The bounds d gives, as Q22c carries them.
    let (v, a) = (m.volume, area);
    let dv = d_max * a;
    let dm1 = dv * r_max;
    let dm2 = dm1 * r_max;
    let cn = norm(m.centroid);
    let dc = (3f64.sqrt() * dm1 + cn * dv) / (v - dv);
    let entry = dm2 + dv * cn * cn + 2.0 * v * cn * dc + v * dc * dc;
    let di = 3.0 * 2.0 * entry;
    println!(
        "{part} reference bounds by d {d_max:.6e}: volume {:.6e}, centroid {:.6e} of the size, inertia {:.6e}; the area not bounded by d",
        dv / v,
        dc / size,
        di / frob(&m.inertia)
    );
    Ok(Reference { m, area, size })
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    let [_, label, parts, hs, rest @ ..] = args.as_slice() else {
        return Err("usage: q41-m1-parts-reference <label> <parts> <hs> [--no-sdf]".into());
    };
    let sdf = !rest.iter().any(|a| a == "--no-sdf");
    println!("## {label}");
    for part in parts.split(',') {
        let path = format!("{}/../../crates/stampo/tests/golden/m1_{part}.json", env!("CARGO_MANIFEST_DIR"));
        let (g, root) = stampo_param::read(&std::fs::read(path)?)?;
        let want = reference(part, &g, root)?;
        if !sdf {
            continue;
        }
        for h in hs.split(',') {
            let h: f64 = h.parse()?;
            for (place, off) in [("on", [0.0; 3]), ("off", OFF)] {
                let mut g = g.clone();
                let moved = off.map(|o| o * h);
                let root = g.add(Node::Transform(Transform::new(root).moved(moved)))?;
                let t = Instant::now();
                let s = Settings::new(h, Settings::DEFAULT_BAND)?;
                let e = estimated(&g, root, &s)?;
                let mass = t.elapsed().as_secs_f64();
                let t = Instant::now();
                let with = evaluate(&g, root, &s.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?)?;
                let area = surface_area(&with)?;
                let took = t.elapsed().as_secs_f64();
                let (rel, abs) = errors(&e.properties, area, moved, &want);
                println!(
                    "{part} h {h} {place}: 1/{:.1} of the size; errors volume {:.6e}, centroid {:.6e}, inertia {:.6e}, area {:.6e}; estimates over errors {:.3} {:.3} {:.3} ({mass:.1} s, area {took:.1} s)",
                    want.size / h,
                    rel[0],
                    rel[1],
                    rel[2],
                    rel[3],
                    e.volume / abs[0],
                    e.centroid / abs[1],
                    e.inertia / abs[2]
                );
            }
        }
    }
    Ok(())
}
