//! Q42: M1's parts' wall thickness field against their design, the design's thickness taken
//! two ways and set against each other first, and the voxel at which the field meets it.
//!
//! The design's thickness at a point on a wall's middle, taken two ways:
//!
//! - **closed form**: the casing's walls lie between two regular 24-gons about one centre,
//!   circumradii s and s + 3, so that across a flat they are 3·cos(π/24) thick; a blade is
//!   the law τ(t) = 0.6(1 − t)² + 3.2·2t(1 − t) + 1.0·t² thick, t = ln(r/12)/ln(38/12) at
//!   radius r, as M1's template writes it.
//! - **the field's zero set**: from the point, along the wall's normal both ways, φ (the
//!   part's pointwise field, `stampo::sensitivity`'s value) stepped until it is no longer
//!   negative and bisected, the two crossings' distance apart.
//!
//! The field's figures: `thickness_field` at each voxel asked, the part on the lattice and
//! moved off it by `OFF` of a voxel, the points moved alike; at each point, the value at the
//! voxel holding it, and the least and largest over the inside voxels holding the points of
//! its normal between the crossings, each against the zero set's thickness.
//!
//! Usage: `q42-m1-thickness-design <part> <h>[,<h>]`.

use std::f64::consts::PI;
use std::time::Instant;

use stampo::{Settings, sensitivity, thickness_field};
use stampo_param::{Graph, Node, NodeId, Parameter, Transform};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// The move off the lattice, in voxels.
const OFF: [f64; 3] = [0.0371, 0.0529, 0.0613];
/// The step φ is walked by from a wall's middle, and the bisection's end, in millimetres.
const WALK: f64 = 0.01;
const TIGHT: f64 = 1e-9;

/// A point on a wall's middle, the wall's normal there, and its thickness by closed form.
struct Sample {
    label: String,
    point: [f64; 3],
    normal: [f64; 3],
    closed: f64,
}

/// The casing's samples: at each angle of its turn, the middle of the flats facing +ρ, up,
/// down and between, away from its ends and the slot. Its laws: ρc = 46 + 8t, s = 4 + 5t,
/// t the angle's fraction of 1.9π; its profile's vertex k at angle kπ/12 in (ρ, z).
fn casing() -> Vec<Sample> {
    let c = (PI / 24.0).cos();
    let mut out = Vec::new();
    for deg in [60.0_f64, 120.0, 180.0, 240.0, 300.0] {
        let theta = deg.to_radians();
        let t = theta / (1.9 * PI);
        let (rho_c, s) = (46.0 + 8.0 * t, 4.0 + 5.0 * t);
        for k in [0.0_f64, 2.0, 5.0, 17.0] {
            let a = (k + 0.5) * PI / 12.0;
            let (rho, z) = (rho_c + (s + 1.5) * c * a.cos(), 4.0 + (s + 1.5) * c * a.sin());
            out.push(Sample {
                label: format!("casing {deg}° flat {k}"),
                point: [rho * theta.cos(), rho * theta.sin(), z],
                normal: [a.cos() * theta.cos(), a.cos() * theta.sin(), a.sin()],
                closed: 3.0 * c,
            });
        }
    }
    out
}

/// The impeller's samples: on blades 0 and 3 at half their height, z 4, at each radius. A
/// blade's middle runs at θ = −(π/3)·ln(r/12)/ln(38/12), its normal across the spiral.
fn impeller() -> Vec<Sample> {
    let length = (38.0_f64 / 12.0).ln();
    let k = (PI / 3.0) / length;
    let mut out = Vec::new();
    for blade in [0_u32, 3] {
        let turn = f64::from(blade) * 2.0 * PI / 7.0;
        for r in [14.0_f64, 18.0, 22.0, 26.0, 30.0, 34.0] {
            let m = (r / 12.0).ln();
            let theta = -k * m + turn;
            let t = m / length;
            let tau = 0.6 * (1.0 - t).powi(2) + 3.2 * 2.0 * t * (1.0 - t) + 1.0 * t * t;
            let (er, et) = ([theta.cos(), theta.sin()], [-theta.sin(), theta.cos()]);
            // The spiral's tangent is e_r − k·e_θ per unit of ln r; its normal k·e_r + e_θ.
            let n = [k * er[0] + et[0], k * er[1] + et[1]];
            let l = (n[0] * n[0] + n[1] * n[1]).sqrt();
            out.push(Sample {
                label: format!("impeller blade {blade} r {r}"),
                point: [r * er[0], r * er[1], 4.0],
                normal: [n[0] / l, n[1] / l, 0.0],
                closed: tau,
            });
        }
    }
    out
}

/// The process's CPU so far, user and system, in seconds.
fn cpu() -> f64 {
    // SAFETY: getrusage writes the struct it is given and reads nothing else.
    let mut u: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) };
    let s = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 * 1e-6;
    s(u.ru_utime) + s(u.ru_stime)
}

fn along(p: [f64; 3], n: [f64; 3], s: f64) -> [f64; 3] {
    [p[0] + s * n[0], p[1] + s * n[1], p[2] + s * n[2]]
}

/// The distance from `p` along `n` (sign `dir`) at which φ crosses zero.
fn crossing(g: &Graph, root: NodeId, p: NodeId, x: [f64; 3], n: [f64; 3], dir: f64) -> Result<f64, BoxError> {
    let settings = Settings::new(1.0, Settings::DEFAULT_BAND)?;
    let phi = |s: f64| -> Result<f64, BoxError> {
        Ok(sensitivity(g, root, &settings, p, &[along(x, n, dir * s)])?[0].value)
    };
    if phi(0.0)? >= 0.0 {
        return Err("a wall's middle is not inside".into());
    }
    // Walked in batches, then bisected.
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

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    let [_, part, hs] = args.as_slice() else {
        return Err("usage: q42-m1-thickness-design <part> <hs>".into());
    };
    let path = format!("{}/../../crates/stampo/tests/golden/m1_{part}.json", env!("CARGO_MANIFEST_DIR"));
    let (g, root) = stampo_param::read(&std::fs::read(path)?)?;
    let samples = if part == "volute" { casing() } else { impeller() };

    // The design's thickness, two ways; each sample's crossings from its middle.
    let t = Instant::now();
    let mut gp = g.clone();
    let p = gp.add(Node::Parameter(Parameter::new("q42_unused", 1.0)))?;
    let mut spans = Vec::new();
    let mut worst = 0.0_f64;
    for s in &samples {
        let (a, b) = (crossing(&gp, root, p, s.point, s.normal, -1.0)?, crossing(&gp, root, p, s.point, s.normal, 1.0)?);
        let zero = a + b;
        worst = worst.max((zero - s.closed).abs() / zero);
        println!(
            "{part} design {}: closed form {:.6}, zero set {:.6} ({:.6} below, {:.6} above the middle)",
            s.label, s.closed, zero, a, b
        );
        spans.push((a, b, zero));
    }
    println!("{part} design: the closed form and the zero set apart by {worst:.6e} of it at most ({:.1} s)", t.elapsed().as_secs_f64());

    for h in hs.split(',') {
        let h: f64 = h.parse()?;
        for (place, off) in [("on", [0.0; 3]), ("off", OFF)] {
            let mut g = g.clone();
            let moved = off.map(|o| o * h);
            let root = g.add(Node::Transform(Transform::new(root).moved(moved)))?;
            let (t, c) = (Instant::now(), cpu());
            let tf = thickness_field(&g, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?;
            let (took, used) = (t.elapsed().as_secs_f64(), cpu() - c);
            let at = |x: [f64; 3]| -> Result<f64, BoxError> {
                let v = [0, 1, 2].map(|a| ((x[a] + moved[a]) / h - 0.5).round() as i32);
                Ok(f64::from(tf.grid.value_at(v)?))
            };
            let (mut mid_worst, mut low_worst, mut high_worst) = (0.0_f64, f64::INFINITY, f64::NEG_INFINITY);
            for (s, &(a, b, zero)) in samples.iter().zip(&spans) {
                let mid = at(s.point)?;
                let (mut lo, mut hi, mut voxels) = (f64::INFINITY, f64::NEG_INFINITY, 0_u32);
                let mut seen = std::collections::BTreeSet::new();
                let n = ((a + b) / (h / 8.0)).ceil() as i32;
                for i in 0..=n {
                    let x = along(s.point, s.normal, -a + (a + b) * f64::from(i) / f64::from(n));
                    let v = [0, 1, 2].map(|q| ((x[q] + moved[q]) / h - 0.5).round() as i32);
                    if !seen.insert(v) {
                        continue;
                    }
                    let value = f64::from(tf.grid.value_at(v)?);
                    if value > 0.0 {
                        lo = lo.min(value);
                        hi = hi.max(value);
                        voxels += 1;
                    }
                }
                let rel = |x: f64| (x - zero) / zero;
                mid_worst = mid_worst.max(rel(mid).abs());
                low_worst = low_worst.min(rel(lo));
                high_worst = high_worst.max(rel(hi));
                println!(
                    "{part} h {h} {place} {}: middle {mid:.4} ({:+.4e}), across {voxels} inside voxels from {lo:.4} ({:+.4e}) to {hi:.4} ({:+.4e})",
                    s.label,
                    rel(mid),
                    rel(lo),
                    rel(hi)
                );
            }
            println!(
                "{part} h {h} {place}: the thinnest wall {:.2} voxels; the middle off by {mid_worst:.4e} at most, across from {low_worst:+.4e} to {high_worst:+.4e} (the field {took:.1} s, {used:.1} s of CPU)",
                spans.iter().map(|s| s.2).fold(f64::INFINITY, f64::min) / h
            );
        }
    }
    Ok(())
}
