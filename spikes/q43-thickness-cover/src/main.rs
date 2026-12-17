//! Q43: how the wall thickness field gives an inside voxel near a wall's face the wall's
//! thickness where no discrete medial ball covers it, without reading a thin wall as the
//! thick part it meets.
//!
//! The candidates, each from one depth grid and one set of medial balls (`copy.patch`):
//!
//! - **A**: the field as it is, `thickness_field`'s, its bits checked against it on the
//!   fixtures.
//! - **B**: a ball covers within its radius and a voxel, |p − m| ≤ r + h, its value 2r.
//! - **C**: each ball's radius and centre corrected across the medial surface: n = (m −
//!   q(m))/d(m), q(m) the nearest point on the Hermite-QEF surface; over the neighbours m′
//!   inside whose nearest point lies on the other side (n · n′ < 0), r* = max(d, (d + d′ +
//!   (m′ − m) · n)/2), the centre moved to m + (r* − d) n.
//! - **B+C**: both.
//!
//! The fixtures, each with its reference: discs 3 thick (a slab), their axis along z, at
//! 22.5° and 45° from it, and along (1, 2, 3); a tube 3 thick about z; a disc 3 thick on a
//! hub 12 thick, along (1, 2, 3), its points 3 at least from the hub (a junction); and M1's
//! casing and impeller against their zero sets as Q42 takes them.
//!
//! At each point on a wall's middle, the value at the voxel holding it, and the least and
//! largest over the inside voxels holding the points of its normal between its faces, each
//! against the reference. Usage: `q43-thickness-cover <fixture> <h>[,<h>]`.

use std::f64::consts::PI;

use stampo::brodo::grid::Grid;
use stampo::q43::{Balls, Prepared, balls, corrected, prepare, stamp};
use stampo::{Settings, sensitivity, thickness_field};
use stampo_param::{Cylinder, Difference, Graph, Node, NodeId, Parameter, Transform, Union, Unit};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// The move off the lattice, in voxels (Q42's, the tests' own).
const OFF: [f64; 3] = [0.0371, 0.0529, 0.0613];
/// The step φ is walked by from a wall's middle, and the bisection's end (Q42's).
const WALK: f64 = 0.01;
const TIGHT: f64 = 1e-9;
/// The fixtures' walls' thickness.
const T: f64 = 3.0;

/// A point on a wall's middle, the wall's normal there, and its faces' distances below and
/// above it along the normal; their sum is the reference.
struct Sample {
    label: String,
    point: [f64; 3],
    normal: [f64; 3],
    below: f64,
    above: f64,
}

fn along(p: [f64; 3], n: [f64; 3], s: f64) -> [f64; 3] {
    [p[0] + s * n[0], p[1] + s * n[1], p[2] + s * n[2]]
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|x| x / l)
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `node` turned so that z goes to `n`.
fn turned(g: &mut Graph, node: NodeId, n: [f64; 3]) -> Result<NodeId, BoxError> {
    if n[0] == 0.0 && n[1] == 0.0 {
        return Ok(node);
    }
    let axis = unit([-n[1], n[0], 0.0]);
    Ok(g.add(Node::Transform(Transform::new(node).turned(axis, n[2].acos())))?)
}

/// Points on a disc's middle plane, normal `n`, at the radii and angles given.
fn on_plane(name: &str, n: [f64; 3], radii: &[f64], angles: &[f64]) -> Vec<Sample> {
    let u = unit(cross(n, if n[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }));
    let v = cross(n, u);
    let mut out = Vec::new();
    for &rho in radii {
        for &deg in angles {
            let a = f64::to_radians(deg);
            let p = [0, 1, 2].map(|i| rho * (a.cos() * u[i] + a.sin() * v[i]));
            out.push(Sample { label: format!("{name} ρ {rho} at {deg}°"), point: p, normal: n, below: 0.5 * T, above: 0.5 * T });
            if rho == 0.0 {
                break;
            }
        }
    }
    out
}

/// A fixture's graph, root and samples, or M1's part's with no samples (Q42's, below).
fn fixture(name: &str) -> Result<(Graph, NodeId, Vec<Sample>), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let slab = |g: &mut Graph, n: [f64; 3]| -> Result<NodeId, BoxError> {
        let disc = g.add(Node::Cylinder(Cylinder::new(12.0, -0.5 * T, 0.5 * T)))?;
        turned(g, disc, n)
    };
    let tilt = |deg: f64| [f64::to_radians(deg).sin(), 0.0, f64::to_radians(deg).cos()];
    let oblique = unit([1.0, 2.0, 3.0]);
    let angles = [0.0, 120.0, 240.0];
    Ok(match name {
        "slab0" | "slab22" | "slab45" | "slaboblique" => {
            let n = match name {
                "slab0" => [0.0, 0.0, 1.0],
                "slab22" => tilt(22.5),
                "slab45" => tilt(45.0),
                _ => oblique,
            };
            let root = slab(&mut g, n)?;
            (g, root, on_plane(name, n, &[0.0, 3.0, 6.0], &angles))
        }
        "tube" => {
            let outer = g.add(Node::Cylinder(Cylinder::new(8.0 + T, -8.0, 8.0)))?;
            let inner = g.add(Node::Cylinder(Cylinder::new(8.0, -9.0, 9.0)))?;
            let root = g.add(Node::Difference(Difference::new(outer, inner)))?;
            let samples = (0..12)
                .map(|k| {
                    let a = f64::from(k) * PI / 6.0;
                    let n = [a.cos(), a.sin(), 0.0];
                    Sample { label: format!("tube at {}°", 30 * k), point: n.map(|x| x * (8.0 + 0.5 * T)), normal: n, below: 0.5 * T, above: 0.5 * T }
                })
                .collect();
            (g, root, samples)
        }
        "junction" => {
            let plate = g.add(Node::Cylinder(Cylinder::new(30.0, -0.5 * T, 0.5 * T)))?;
            let hub = g.add(Node::Cylinder(Cylinder::new(10.0, -6.0, 6.0)))?;
            let both = g.add(Node::Union(Union::new(vec![plate, hub])))?;
            let root = turned(&mut g, both, oblique)?;
            let mut samples = on_plane("junction", oblique, &[13.0, 16.0, 20.0, 24.0, 27.0], &[0.0, 90.0, 180.0, 270.0]);
            for s in on_plane("junction near (not judged)", oblique, &[10.5, 11.5, 12.5], &[0.0, 90.0, 180.0, 270.0]) {
                samples.push(s);
            }
            (g, root, samples)
        }
        _ => {
            let path = format!("{}/../../crates/stampo/tests/golden/m1_{name}.json", env!("CARGO_MANIFEST_DIR"));
            let (g, root) = stampo_param::read(&std::fs::read(path)?)?;
            (g, root, Vec::new())
        }
    })
}

/// The casing's samples (Q42's).
fn casing() -> Vec<([f64; 3], [f64; 3], String)> {
    let c = (PI / 24.0).cos();
    let mut out = Vec::new();
    for deg in [60.0_f64, 120.0, 180.0, 240.0, 300.0] {
        let theta = deg.to_radians();
        let t = theta / (1.9 * PI);
        let (rho_c, s) = (46.0 + 8.0 * t, 4.0 + 5.0 * t);
        for k in [0.0_f64, 2.0, 5.0, 17.0] {
            let a = (k + 0.5) * PI / 12.0;
            let (rho, z) = (rho_c + (s + 1.5) * c * a.cos(), 4.0 + (s + 1.5) * c * a.sin());
            out.push((
                [rho * theta.cos(), rho * theta.sin(), z],
                [a.cos() * theta.cos(), a.cos() * theta.sin(), a.sin()],
                format!("casing {deg}° flat {k}"),
            ));
        }
    }
    out
}

/// The impeller's samples (Q42's).
fn impeller() -> Vec<([f64; 3], [f64; 3], String)> {
    let length = (38.0_f64 / 12.0).ln();
    let k = (PI / 3.0) / length;
    let mut out = Vec::new();
    for blade in [0_u32, 3] {
        let turn = f64::from(blade) * 2.0 * PI / 7.0;
        for r in [14.0_f64, 18.0, 22.0, 26.0, 30.0, 34.0] {
            let theta = -k * (r / 12.0).ln() + turn;
            let (er, et) = ([theta.cos(), theta.sin()], [-theta.sin(), theta.cos()]);
            let n = [k * er[0] + et[0], k * er[1] + et[1]];
            let l = (n[0] * n[0] + n[1] * n[1]).sqrt();
            out.push(([r * er[0], r * er[1], 4.0], [n[0] / l, n[1] / l, 0.0], format!("impeller blade {blade} r {r}")));
        }
    }
    out
}

/// The distance from `x` along `n` (sign `dir`) at which φ crosses zero (Q42's).
fn crossing(g: &Graph, root: NodeId, p: NodeId, x: [f64; 3], n: [f64; 3], dir: f64) -> Result<f64, BoxError> {
    let settings = Settings::new(1.0, Settings::DEFAULT_BAND)?;
    let phi = |s: f64| -> Result<f64, BoxError> { Ok(sensitivity(g, root, &settings, p, &[along(x, n, dir * s)])?[0].value) };
    if phi(0.0)? >= 0.0 {
        return Err("a wall's middle is not inside".into());
    }
    let steps: Vec<[f64; 3]> = (1..=1200).map(|i| along(x, n, dir * WALK * f64::from(i))).collect();
    let v = sensitivity(g, root, &settings, p, &steps)?;
    let i = v.iter().position(|s| s.value >= 0.0).ok_or("no crossing within 12")?;
    let (mut lo, mut hi) = (WALK * i as f64, WALK * (i + 1) as f64);
    while hi - lo > TIGHT {
        let mid = 0.5 * (lo + hi);
        if phi(mid)? < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(0.5 * (lo + hi))
}

/// M1's part's samples, their faces by the zero set (Q42's reference).
fn zero_set(g: &Graph, root: NodeId, part: &str) -> Result<Vec<Sample>, BoxError> {
    let mut gp = g.clone();
    let p = gp.add(Node::Parameter(Parameter::new("q43_unused", 1.0)))?;
    let points = if part == "volute" { casing() } else { impeller() };
    let mut out = Vec::new();
    for (x, n, label) in points {
        let (below, above) = (crossing(&gp, root, p, x, n, -1.0)?, crossing(&gp, root, p, x, n, 1.0)?);
        println!("{part} reference {label}: {:.6} thick", below + above);
        out.push(Sample { label, point: x, normal: n, below, above });
    }
    Ok(out)
}

/// The process's CPU so far, user and system, in seconds.
fn cpu() -> f64 {
    // SAFETY: getrusage writes the struct it is given and reads nothing else.
    let mut u: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) };
    let s = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 * 1e-6;
    s(u.ru_utime) + s(u.ru_stime)
}

/// Runs `f`, giving its result and its CPU.
fn timed<R>(f: impl FnOnce() -> R) -> (R, f64) {
    let c = cpu();
    let r = f();
    (r, cpu() - c)
}

/// Whether two grids hold the same voxels with the same bits; their count.
fn same(a: &Grid<f32>, b: &Grid<f32>) -> Result<(bool, u64), BoxError> {
    let (ta, tb) = (a.topology(), b.topology());
    let mut count = 0_u64;
    let mut same = ta.leaf_count() == tb.leaf_count();
    for n in ta.leaf_numbers() {
        for v in ta.leaf_voxels(n)? {
            same &= a.value_at(v)?.to_bits() == b.value_at(v)?.to_bits();
            count += 1;
        }
    }
    Ok((same, count))
}

/// One candidate's figures on the samples: the middle's worst, across least and largest.
fn judge(name: &str, label: &str, grid: &Grid<f32>, samples: &[Sample], h: f64, moved: [f64; 3]) -> Result<(), BoxError> {
    let index = |x: [f64; 3]| [0, 1, 2].map(|a| ((x[a] + moved[a]) / h - 0.5).round() as i32);
    let (mut mid_worst, mut low, mut high) = (0.0_f64, f64::INFINITY, f64::NEG_INFINITY);
    let (mut short, mut judged) = (0_u32, 0_u32);
    for s in samples {
        let reference = s.below + s.above;
        let rel = |x: f64| (x - reference) / reference;
        let mid = f64::from(grid.value_at(index(s.point))?);
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut seen = std::collections::BTreeSet::new();
        let steps = (reference / (h / 8.0)).ceil() as i32;
        for i in 0..=steps {
            let x = along(s.point, s.normal, -s.below + reference * f64::from(i) / f64::from(steps));
            let v = index(x);
            if !seen.insert(v) {
                continue;
            }
            let value = f64::from(grid.value_at(v)?);            if value > 0.0 {
                lo = lo.min(value);
                hi = hi.max(value);
            }
        }
        let judged_here = !s.label.contains("not judged");
        if judged_here {
            judged += 1;
            mid_worst = mid_worst.max(rel(mid).abs());
            low = low.min(rel(lo));
            high = high.max(rel(hi));
            if rel(lo) < -0.1 || rel(hi) > 0.1 || rel(mid).abs() > 0.1 {
                short += 1;
            }
        }
        println!("{name} {label} {}: middle {:+.4e}, across {:+.4e} to {:+.4e}", s.label, rel(mid), rel(lo), rel(hi));
    }
    println!(
        "{name} {label}: the middle off by {mid_worst:.4e} at most, across from {low:+.4e} to {high:+.4e}; {short} of {judged} points past 10 %"
    );
    Ok(())
}

/// thin_walls's depth and C's radius, twice each against the reference, at the medial ball
/// nearest each sample's point.
fn medial(name: &str, label: &str, a: &Balls, c: &Balls, samples: &[Sample], moved: [f64; 3]) {
    let (la, lc) = (a.list(), c.list());    let (mut worst_d, mut worst_r) = (0.0_f64, 0.0_f64);
    for s in samples.iter().filter(|s| !s.label.contains("not judged")) {
        let x = along(s.point, moved, 1.0);
        let near = |l: &[([f64; 3], f64, f64)]| {
            l.iter()
                .min_by(|p, q| {
                    let d = |b: &([f64; 3], f64, f64)| (0..3).map(|i| (b.0[i] - x[i]).powi(2)).sum::<f64>();
                    d(p).total_cmp(&d(q))
                })
                .copied()
        };
        let reference = s.below + s.above;
        if let Some(b) = near(&la) {
            worst_d = worst_d.max((2.0 * b.2 - reference).abs() / reference);
        }
        if let Some(b) = near(&lc) {
            worst_r = worst_r.max((2.0 * b.1 - reference).abs() / reference);
        }
    }
    println!("{name} {label}: at the medial ball nearest each point, twice its depth off by {worst_d:.4e} at most, twice C's radius by {worst_r:.4e}");
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    let [_, name, hs] = args.as_slice() else {
        return Err("usage: q43-thickness-cover <fixture> <hs>".into());
    };
    let (g, root, mut samples) = fixture(name)?;
    let m1 = samples.is_empty();
    if m1 {
        samples = zero_set(&g, root, name)?;
    }
    for h in hs.split(',') {
        let h: f64 = h.parse()?;
        for (place, off) in [("on", [0.0; 3]), ("off", OFF)] {
            let mut g = g.clone();
            let moved = off.map(|o| o * h);
            let root = g.add(Node::Transform(Transform::new(root).moved(moved)))?;
            let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
            let label = format!("h {h} {place}");
            let (prepared, c_prep): (Result<Prepared, _>, _) = timed(|| prepare(&g, root, &settings));
            let prepared = prepared?;
            let (a_balls, c_balls) = timed(|| balls(&prepared));
            let a_balls = a_balls?;
            let (fa, c_a) = timed(|| stamp(&prepared, &a_balls, 0.0));
            let (fb, c_b) = timed(|| stamp(&prepared, &a_balls, h));
            let (corr, c_corr) = timed(|| corrected(&prepared, &a_balls));
            let corr = corr?;
            let (fc, c_c) = timed(|| stamp(&prepared, &corr, 0.0));
            let (fbc, c_bc) = timed(|| stamp(&prepared, &corr, h));
            let (fa, fb, fc, fbc) = (fa?, fb?, fc?, fbc?);
            println!(
                "{name} {label}: CPU, the depths {c_prep:.1} s, the balls {c_balls:.1} s ({} of them), A's stamping {c_a:.1} s, B's {c_b:.1} s, C's correction {c_corr:.1} s, C's stamping {c_c:.1} s, B+C's {c_bc:.1} s",
                a_balls.list().len()
            );
            println!(
                "{name} {label}: the thinnest wall {:.2} voxels",
                samples.iter().filter(|s| !s.label.contains("not judged")).map(|s| s.below + s.above).fold(f64::INFINITY, f64::min) / h
            );
            if !m1 {
                let tf = thickness_field(&g, root, &settings)?;
                let (equal, count) = same(&tf.grid, &fa)?;
                println!("{name} {label}: A against thickness_field, {count} voxels, the same bits: {equal}");
            }
            for (cand, grid) in [("A", &fa), ("B", &fb), ("C", &fc), ("B+C", &fbc)] {
                judge(name, &format!("{label} {cand}"), grid, &samples, h, moved)?;
            }
            medial(name, &label, &a_balls, &corr, &samples, moved);
        }
    }
    Ok(())
}
