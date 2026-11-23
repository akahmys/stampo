//! Q27: a TPMS sheet's foot search and a shell's inner surface's, as the patched copy's
//! `Q27` sets them (`T` the TPMS's, `S` the shell's, `U` the two joined), against feet
//! worked out apart: each crossing's normal set against the exact one, and the searches'
//! outcomes counted.

use std::f64::consts::TAU;

use brodo::hermite::Hermite;
use brodo::tree::Axis;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{Cylinder, Extrusion, Graph, Node, NodeId, Shell, Tpms, TpmsKind, Transform, Union};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// A crossing: its point, its normal, its group's name.
struct Crossing {
    p: [f64; 3],
    normal: [f64; 3],
    group: String,
}

fn crossings(set: &Hermite, h: f64) -> Result<Vec<Crossing>, BoxError> {
    let t = set.topology();
    let mut out = Vec::new();
    for n in t.leaf_numbers() {
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                if let Some(c) = set.crossings().get(n, a, i) {
                    let mut p = v.map(|x| f64::from(x) * h);
                    p[axis] += f64::from(c.fraction) * h;
                    let group = set.group_names()[usize::try_from(c.group)?].clone();
                    out.push(Crossing { p, normal: c.normal.map(f64::from), group });
                }
            }
        }
    }
    Ok(out)
}

fn hermite(graph: &Graph, root: NodeId, h: f64) -> Result<Vec<Crossing>, BoxError> {
    let settings = Settings::new(h, 3)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(graph, root, &settings)?;
    crossings(sdf.hermite.as_ref().ok_or("no Hermite data")?, h)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    dot(cross, cross).sqrt().atan2(dot(a, b))
}

// ---- A TPMS sheet's exact foot, worked out apart (`tests/tpms.rs`'s, its tolerance set).

fn field(kind: TpmsKind, period: f64, p: [f64; 3]) -> (f64, [f64; 3]) {
    let k = TAU / period;
    let [x, y, z] = p.map(|c| c * k);
    let (sx, cx, sy, cy, sz, cz) = (x.sin(), x.cos(), y.sin(), y.cos(), z.sin(), z.cos());
    let (v, g) = match kind {
        TpmsKind::Gyroid => (
            sx * cy + sy * cz + sz * cx,
            [cx * cy - sz * sx, -sx * sy + cy * cz, -sy * sz + cz * cx],
        ),
        TpmsKind::SchwarzP => (cx + cy + cz, [-sx, -sy, -sz]),
        TpmsKind::Diamond => (
            sx * sy * sz + sx * cy * cz + cx * sy * cz + cx * cy * sz,
            [
                cx * sy * sz + cx * cy * cz - sx * sy * cz - sx * cy * sz,
                sx * cy * sz - sx * sy * cz + cx * cy * cz - cx * sy * sz,
                sx * sy * cz - sx * cy * sz - cx * sy * sz + cx * cy * cz,
            ],
        ),
    };
    (v, g.map(|c| c * k))
}

fn reference_foot(kind: TpmsKind, period: f64, q: [f64; 3], start: [f64; 3], stop: f64) -> [f64; 3] {
    let mut x = start;
    for _ in 0..2000 {
        for _ in 0..4 {
            let (v, g) = field(kind, period, x);
            let gg = dot(g, g);
            x = [0, 1, 2].map(|a| x[a] - v * g[a] / gg);
        }
        let (_, g) = field(kind, period, x);
        let n = g.map(|c| c / dot(g, g).sqrt());
        let d = [0, 1, 2].map(|a| q[a] - x[a]);
        let along = dot(d, n);
        let step = [0, 1, 2].map(|a| 0.5 * (d[a] - along * n[a]));
        x = [0, 1, 2].map(|a| x[a] + step[a]);
        if step.iter().all(|s| s.abs() < stop) {
            break;
        }
    }
    x
}

/// The nearest of the feet from `q` and from six points `reach` from it along the axes.
fn nearest_foot(kind: TpmsKind, period: f64, q: [f64; 3], reach: f64, stop: f64) -> [f64; 3] {
    let mut starts = vec![q];
    for axis in 0..3 {
        for step in [-reach, reach] {
            let mut s = q;
            s[axis] += step;
            starts.push(s);
        }
    }
    let d = |x: [f64; 3]| dot([0, 1, 2].map(|a| q[a] - x[a]), [0, 1, 2].map(|a| q[a] - x[a]));
    starts.into_iter().map(|s| reference_foot(kind, period, q, s, stop)).min_by(|a, b| d(*a).total_cmp(&d(*b))).unwrap_or(q)
}

// ---- A shell's exact distance (`tests/hermite_shell.rs`'s).

const SHIFT: [f64; 3] = [0.03, 0.07, 0.11];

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

fn cylinder_e(p: [f64; 3]) -> f64 {
    let q = local(p);
    extruded(q[0].hypot(q[1]) - 5.0, q[2], (0.0, 8.0))
}

const ELL: [[f64; 2]; 6] = [[0.0, 0.0], [10.0, 0.0], [10.0, 3.0], [3.0, 3.0], [3.0, 10.0], [0.0, 10.0]];

fn ell_e(p: [f64; 3]) -> f64 {
    let q = local(p);
    extruded(polygon([q[0], q[1]], &ELL), q[2], (0.0, 6.0))
}

fn gradient(f: &dyn Fn([f64; 3]) -> f64, p: [f64; 3], step: f64) -> [f64; 3] {
    [0, 1, 2].map(|a| {
        let (mut ahead, mut behind) = (p, p);
        ahead[a] += step;
        behind[a] -= step;
        (f(ahead) - f(behind)) / (2.0 * step)
    })
}

/// The exact distance's gradient where smooth and steady within 0.09 either way along each
/// axis, as `hermite_shell.rs` checks an inner normal.
fn steady_gradient(f: &dyn Fn([f64; 3]) -> f64, p: [f64; 3]) -> Option<[f64; 3]> {
    let smooth = |q: [f64; 3]| {
        let fine = gradient(f, q, 1e-7);
        ((dot(fine, fine).sqrt() - 1.0).abs() < 1e-6 && angle(fine, gradient(f, q, 1e-5)) < 1e-6).then_some(fine)
    };
    let g = smooth(p)?;
    (0..3)
        .all(|axis| {
            [-0.09, 0.09].iter().all(|step| {
                let mut q = p;
                q[axis] += step;
                smooth(q).is_some_and(|k| angle(g, k) <= 0.05)
            })
        })
        .then_some(g)
}

#[cfg(feature = "instrumented")]
fn take(site: usize) -> [u64; 5] {
    stampino::q27::take(site)
}

#[cfg(not(feature = "instrumented"))]
fn take(_: usize) -> [u64; 5] {
    [0; 5]
}

/// The worst angle, how many past 1e-6 and past 1e-3 rad, of `checked`.
fn tally(angles: &[f64]) -> String {
    let worst = angles.iter().copied().fold(0.0, f64::max);
    let past = |b: f64| angles.iter().filter(|a| **a > b).count();
    format!("{} checked, worst {worst:e} rad, {} past 1e-6, {} past 1e-3", angles.len(), past(1e-6), past(1e-3))
}

fn outcomes(site: usize) -> String {
    let [found, none, rejected, moves, most] = take(site);
    let calls = found + none + rejected;
    #[allow(clippy::cast_precision_loss)]
    let mean = if calls > 0 { moves as f64 / calls as f64 } else { 0.0 };
    format!("searches {calls}: {found} found, {none} none, {rejected} rejected; moves {mean:.2} on average, {most} at most")
}

fn sheets() -> Result<(), BoxError> {
    let (h, period, thickness) = (0.5, 10.0, 1.0);
    for (label, kind) in [("gyroid", TpmsKind::Gyroid), ("Schwarz's P", TpmsKind::SchwarzP), ("Schwarz's D", TpmsKind::Diamond)] {
        let started = std::time::Instant::now();
        let mut graph = Graph::new(Unit::Millimetre);
        let square = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let cube = graph.add(Node::Extrusion(Extrusion::new(square, 0.0, 10.0)))?;
        let root = graph.add(Node::Tpms(Tpms::new(kind, cube, period, thickness)))?;
        let _ = take(0);
        let found = hermite(&graph, root, h)?;
        let counted = outcomes(0);
        let (mut angles, mut reference_off, mut certificate) = (Vec::new(), 0.0_f64, 0.0_f64);
        for c in found.iter().filter(|c| c.group.contains("tpms")) {
            let x = nearest_foot(kind, period, c.p, 0.5 * h, 1e-12);
            let away = [0, 1, 2].map(|a| c.p[a] - x[a]);
            let length = dot(away, away).sqrt();
            if length < 1e-9 {
                continue;
            }
            // The sheet's field is the distance less T/2: its gradient points from the foot.
            let want = away.map(|a| a / length);
            angles.push(angle(c.normal, want));
            // The reference's own error: a tighter stop and a wider reach, and the foot's
            // certificate, f there and the angle of p − x to ∇f.
            let tight = nearest_foot(kind, period, c.p, h, 1e-15);
            let t_away = [0, 1, 2].map(|a| c.p[a] - tight[a]);
            reference_off = reference_off.max(angle(want, t_away));
            let (v, g) = field(kind, period, x);
            certificate = certificate.max(v.abs()).max(angle(away, g).min(angle(away, g.map(|c| -c))));
        }
        println!(
            "{label} sheet, h {h}: {}; {counted}; the reference's two settings {reference_off:e} rad apart at most, its certificate {certificate:e}; {:.2} s",
            tally(&angles),
            started.elapsed().as_secs_f64()
        );
    }
    Ok(())
}

fn shells() -> Result<(), BoxError> {
    let h = 0.25;
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 8.0)))?;
    let moved = graph.add(Node::Transform(Transform::new(c).moved(SHIFT)))?;
    let cylinder = graph.add(Node::Shell(Shell::new(moved, 1.0)))?;
    let x = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 3.0], [0.0, 3.0]];
    let y = vec![[0.0, 0.0], [3.0, 0.0], [3.0, 10.0], [0.0, 10.0]];
    let a = graph.add(Node::Extrusion(Extrusion::new(x, 0.0, 6.0)))?;
    let b = graph.add(Node::Extrusion(Extrusion::new(y, 0.0, 6.0)))?;
    let union = graph.add(Node::Union(Union::new(vec![a, b])))?;
    let moved = graph.add(Node::Transform(Transform::new(union).moved(SHIFT)))?;
    let ell = graph.add(Node::Shell(Shell::new(moved, 1.0)))?;
    let exacts: [(&str, NodeId, &dyn Fn([f64; 3]) -> f64); 2] = [("cylinder", cylinder, &cylinder_e), ("L", ell, &ell_e)];
    for (label, root, exact) in exacts {
        let started = std::time::Instant::now();
        let _ = take(1);
        let found = hermite(&graph, root, h)?;
        let counted = outcomes(1);
        let mut angles = Vec::new();
        for c in found.iter().filter(|c| c.group.contains(":inner")) {
            if let Some(g) = steady_gradient(exact, c.p) {
                angles.push(angle(c.normal, g.map(|x| -x)));
            }
        }
        println!("{label} hollowed to 1, h {h}: inner {}; {counted}; {:.2} s", tally(&angles), started.elapsed().as_secs_f64());
    }
    Ok(())
}

fn main() -> Result<(), BoxError> {
    println!(
        "Q27, {} build, Q27 {:?}",
        if cfg!(feature = "instrumented") { "the patched copy's" } else { "HEAD's" },
        std::env::var("Q27").unwrap_or_default()
    );
    sheets()?;
    shells()
}
