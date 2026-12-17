//! Q43b: why Q43's B+C leaves inside voxels at a wall's face uncovered along the lattice's
//! axes and reads M1's walls thick, and whether a medial set taken otherwise than as the
//! 26 neighbours' maxima covers them.
//!
//! The candidates, each from one depth grid (`copy.patch`), each ball covering within its
//! radius and a voxel, |p − c| ≤ r + h, its value 2r:
//!
//! - **B+C**: Q43's, its balls the 26 neighbours' deepest voxels, each corrected across the
//!   medial surface: n = (m − q(m))/d(m), q(m) the nearest point on the Hermite-QEF
//!   surface; over the neighbours m′ inside with n · n′ < 0, r* = max(d, (d + d′ + (m′ −
//!   m) · n)/2), the centre moved to m + (r* − d) n.
//! - **D**: the 26 neighbours' deepest voxels and every inside voxel with an inside
//!   neighbour whose normal meets its own with n · n′ < 0, each corrected as C.
//! - **D′**: as D, its set and its correction taken over n · n′ < −0.5 only.
//!
//! The fixtures, Q43's: discs 3 thick (a slab), their axis along z, at 22.5° and 45° from
//! it, and along (1, 2, 3); a tube 3 thick about z; a disc 3 thick on a hub 12 thick,
//! along (1, 2, 3), its points 3 at least from the hub (a junction); and M1's casing and
//! impeller against their zero sets as Q42 takes them.
//!
//! At each point on a wall's middle, the value at the voxel holding it, and the least and
//! largest over the inside voxels holding the points of its normal between its faces, each
//! against the reference (Q43's measure). Beside it, the causes: at each voxel past 10 %,
//! how far the nearest ball of 2r within 10 % of the reference falls short of reaching it;
//! at each point, the medial voxels on its normal's voxels and the distance from its
//! normal to the nearest; and at the 26 neighbours' ball nearest each point, the angle
//! ∠(n, −n′) of the neighbour that set C's radius. Usage:
//! `q43b-thickness-medial <fixture> <h>[,<h>]`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::f64::consts::PI;

use stampo::brodo::grid::Grid;
use stampo::q43::{
    Balls, Detail, Prepared, balls, corrected, corrected_by, medial_set, normals, prepare, stamp,
};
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
/// The rule's bound, relative to the reference.
const BOUND: f64 = 0.1;
/// D′'s bound on n · n′: the faces within 60° of facing each other.
const TAU_NEAR: f64 = -0.5;

/// A point on a wall's middle, the wall's normal there, and its faces' distances below and
/// above it along the normal; their sum is the reference.
struct Sample {
    label: String,
    point: [f64; 3],
    normal: [f64; 3],
    below: f64,
    above: f64,
}

impl Sample {
    fn judged(&self) -> bool {
        !self.label.contains("not judged")
    }

    fn reference(&self) -> f64 {
        self.below + self.above
    }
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

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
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

/// A fixture's graph, root and samples, or M1's part's with no samples (Q43's).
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
    let p = gp.add(Node::Parameter(Parameter::new("q43b_unused", 1.0)))?;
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

/// The geometry of one run: the voxel size and the move off the lattice.
#[derive(Clone, Copy)]
struct Frame {
    h: f64,
    moved: [f64; 3],
}

impl Frame {
    /// The voxel holding `x`, a point of the unmoved part.
    fn index(self, x: [f64; 3]) -> [i32; 3] {
        [0, 1, 2].map(|a| ((x[a] + self.moved[a]) / self.h - 0.5).round() as i32)
    }

    /// Voxel `v`'s centre, in the moved part's coordinates.
    fn centre(self, v: [i32; 3]) -> [f64; 3] {
        v.map(|i| (f64::from(i) + 0.5) * self.h)
    }

    /// `x` of the unmoved part, moved.
    fn moved(self, x: [f64; 3]) -> [f64; 3] {
        along(x, self.moved, 1.0)
    }

    /// The voxels holding the points of a sample's normal between its faces, in order
    /// (Q43's walk).
    fn line(self, s: &Sample) -> Vec<[i32; 3]> {
        let reference = s.reference();
        let steps = (reference / (self.h / 8.0)).ceil() as i32;
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for i in 0..=steps {
            let x = along(s.point, s.normal, -s.below + reference * f64::from(i) / f64::from(steps));
            let v = self.index(x);
            if seen.insert(v) {
                out.push(v);
            }
        }
        out
    }
}

/// An inside voxel across a judged point's wall whose value lies past the bound.
struct Fail {
    sample: usize,
    voxel: [i32; 3],
    rel: f64,
}

/// One candidate's figures on the samples (Q43's): the middle's worst, across least and
/// largest; and the voxels past the bound.
fn judge(name: &str, label: &str, grid: &Grid<f32>, samples: &[Sample], f: Frame) -> Result<Vec<Fail>, BoxError> {
    let (mut mid_worst, mut low, mut high) = (0.0_f64, f64::INFINITY, f64::NEG_INFINITY);
    let (mut short, mut judged) = (0_u32, 0_u32);
    let mut fails = Vec::new();
    for (k, s) in samples.iter().enumerate() {
        let reference = s.reference();
        let rel = |x: f64| (x - reference) / reference;
        let mid = f64::from(grid.value_at(f.index(s.point))?);
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for v in f.line(s) {
            let value = f64::from(grid.value_at(v)?);
            if value > 0.0 {
                lo = lo.min(value);
                hi = hi.max(value);
                if s.judged() && rel(value).abs() > BOUND {
                    fails.push(Fail { sample: k, voxel: v, rel: rel(value) });
                }
            }
        }
        if s.judged() {
            judged += 1;
            mid_worst = mid_worst.max(rel(mid).abs());
            low = low.min(rel(lo));
            high = high.max(rel(hi));
            if rel(lo) < -BOUND || rel(hi) > BOUND || rel(mid).abs() > BOUND {
                short += 1;
            }
        }
        println!("{name} {label} {}: middle {:+.4e}, across {:+.4e} to {:+.4e}", s.label, rel(mid), rel(lo), rel(hi));
    }
    println!(
        "{name} {label}: the middle off by {mid_worst:.4e} at most, across from {low:+.4e} to {high:+.4e}; {short} of {judged} points past 10 %"
    );
    Ok(fails)
}

/// The distance from `c` to the segment from `a` to `b`.
fn to_segment(c: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab = [0, 1, 2].map(|i| b[i] - a[i]);
    let ac = [0, 1, 2].map(|i| c[i] - a[i]);
    let len2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    let t = ((ac[0] * ab[0] + ac[1] * ab[1] + ac[2] * ab[2]) / len2).clamp(0.0, 1.0);
    dist(c, along(a, ab, t))
}

/// Cause 1, at each point: of a set's voxels, those among its normal's voxels, and the
/// distance from its normal between its faces to the nearest, in voxels.
fn on_line(name: &str, label: &str, set: &str, voxels: &HashSet<[i32; 3]>, samples: &[Sample], f: Frame) {
    for s in samples.iter().filter(|s| s.judged()) {
        let line = f.line(s);
        let held = line.iter().filter(|v| voxels.contains(*v)).count();
        let (a, b) = (f.moved(along(s.point, s.normal, -s.below)), f.moved(along(s.point, s.normal, s.above)));
        let near = voxels.iter().map(|&v| to_segment(f.centre(v), a, b)).fold(f64::INFINITY, f64::min) / f.h;
        println!("{name} {label} {set} {}: {held} of the normal's {} voxels medial, the nearest medial voxel {near:.4} voxels from the normal", s.label, line.len());
    }
}

/// Cause 1, at each voxel past the bound: how far the nearest ball whose 2r lies within the
/// bound falls short of reaching it, |p − c| − (r + h), in voxels; for a voxel read over,
/// the ball whose value it took and the angle ∠(n, −n′) that set its radius. Then the
/// count of voxels short at points whose normal holds a 26 neighbours' medial voxel, which
/// a break of the medial set does not explain.
fn causes(name: &str, label: &str, fails: &[Fail], list: &[Detail], samples: &[Sample], medial26: &HashSet<[i32; 3]>, f: Frame) {
    let (mut short, mut over, mut unbroken) = (0_u32, 0_u32, 0_u32);
    for fail in fails {
        let s = &samples[fail.sample];
        let reference = s.reference();
        let p = f.centre(fail.voxel);
        if fail.rel < 0.0 {
            short += 1;
            let lacking = list
                .iter()
                .filter(|b| (2.0 * b.1 - reference).abs() <= BOUND * reference)
                .map(|b| dist(p, b.0) - (b.1 + f.h))
                .fold(f64::INFINITY, f64::min)
                / f.h;
            let held = f.line(s).iter().filter(|v| medial26.contains(*v)).count();
            unbroken += u32::from(held > 0);
            println!(
                "{name} {label} {} voxel {:?}: read {:+.4e}, the nearest ball within 10 % {lacking:+.4} voxels short of it; the normal's voxels hold {held} of the 26 neighbours' medial voxels",
                s.label, fail.voxel, fail.rel
            );
        } else {
            over += 1;
            let giver = list.iter().find(|b| dist(p, b.0) <= b.1 + f.h);
            if let Some(b) = giver {
                println!(
                    "{name} {label} {} voxel {:?}: read {:+.4e}, from the ball at voxel {:?} of depth {:.4} and radius {:.4}, its neighbour at ∠(n, −n′) {}",
                    s.label,
                    fail.voxel,
                    fail.rel,
                    b.3,
                    b.2,
                    b.1,
                    angle(b.4)
                );
            }
        }
    }
    println!("{name} {label}: {short} voxels read short, {unbroken} of them at a point whose normal's voxels hold a 26 neighbours' medial voxel; {over} read over");
}

/// ∠(n, −n′) in degrees, from n · n′, or "none" where no neighbour set the radius.
fn angle(dot: f64) -> String {
    if dot.is_nan() { "none".to_owned() } else { format!("{:.2}°", (-dot).clamp(-1.0, 1.0).acos().to_degrees()) }
}

/// Cause 2, at the 26 neighbours' ball nearest each point: twice its depth and twice C's
/// radius against the reference, and the angle ∠(n, −n′) of the neighbour that set C's
/// radius. Then thin_walls's depth and each candidate's radius at the ball nearest each
/// point, as Q43 sets them.
fn radii(name: &str, label: &str, a: &Balls, c: &Balls, sets: &[(&str, &Balls)], samples: &[Sample], f: Frame) {
    let by_voxel: HashMap<[i32; 3], Detail> = c.detail().into_iter().map(|b| (b.3, b)).collect();
    let la = a.detail();
    let nearest = |l: &[Detail], x: [f64; 3]| l.iter().min_by(|p, q| dist(p.0, x).total_cmp(&dist(q.0, x))).copied();
    let (mut over, mut wide, mut worst_far, mut widest) = (0_u32, 0_u32, 0.0_f64, 0.0_f64);
    for s in samples.iter().filter(|s| s.judged()) {
        let x = f.moved(s.point);
        let reference = s.reference();
        let Some(b) = nearest(&la, x) else { continue };
        let Some(cb) = by_voxel.get(&b.3) else { continue };
        let (rd, rc) = ((2.0 * b.2 - reference) / reference, (2.0 * cb.1 - reference) / reference);
        // C reads over where twice its radius lies above the reference by more than twice
        // the depth lies off it.
        if rc > rd.abs() {
            over += 1;
            if !cb.4.is_nan() {
                let a = (-cb.4).clamp(-1.0, 1.0).acos().to_degrees();
                widest = widest.max(a);
                wide += u32::from(a > 60.0);
            }
        }
        worst_far = worst_far.max(dist(b.0, x) / f.h);
        println!(
            "{name} {label} {}: the nearest 26 neighbours' ball at voxel {:?}, {:.4} voxels off; twice its depth {rd:+.4e}, twice C's radius {rc:+.4e}, set at ∠(n, −n′) {}",
            s.label,
            b.3,
            dist(b.0, x) / f.h,
            angle(cb.4)
        );
    }
    println!("{name} {label}: twice C's radius over the reference by more than twice the depth lies off it at {over} points, at {wide} of them set by a neighbour past 60°, the widest {widest:.2}°; the nearest ball {worst_far:.4} voxels off at most");
    let mut line = format!("{name} {label}: at the ball nearest each point, twice the depth off by");
    let worst = |l: &[Detail], radius: bool| {
        let mut w = 0.0_f64;
        for s in samples.iter().filter(|s| s.judged()) {
            if let Some(b) = nearest(l, f.moved(s.point)) {
                let v = if radius { b.1 } else { b.2 };
                w = w.max((2.0 * v - s.reference()).abs() / s.reference());
            }
        }
        w
    };
    line += &format!(" {:.4e} at most, twice C's radius by {:.4e}", worst(&la, false), worst(&c.detail(), true));
    for (set, b) in sets {
        line += &format!(", {set}'s by {:.4e}", worst(&b.detail(), true));
    }
    println!("{line}");
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    let [_, name, hs] = args.as_slice() else {
        return Err("usage: q43b-thickness-medial <fixture> <hs>".into());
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
            let f = Frame { h, moved };
            let label = format!("h {h} {place}");
            let (prepared, c_prep): (Result<Prepared, _>, _) = timed(|| prepare(&g, root, &settings));
            let prepared = prepared?;
            let (a_balls, c_balls) = timed(|| balls(&prepared));
            let a_balls = a_balls?;
            let (c, c_corr) = timed(|| corrected(&prepared, &a_balls));
            let c = c?;
            let (fbc, c_bc) = timed(|| stamp(&prepared, &c, h));
            let (nrm, c_nrm) = timed(|| normals(&prepared));
            let nrm = nrm?;
            let (d_set, c_dset) = timed(|| medial_set(&prepared, &nrm, 0.0));
            let d_set = d_set?;
            let (d, c_dcorr) = timed(|| corrected_by(&prepared, &nrm, &d_set, 0.0));
            let d = d?;
            let (fd, c_d) = timed(|| stamp(&prepared, &d, h));
            let (dn_set, c_dnset) = timed(|| medial_set(&prepared, &nrm, TAU_NEAR));
            let dn_set = dn_set?;
            let (dn, c_dncorr) = timed(|| corrected_by(&prepared, &nrm, &dn_set, TAU_NEAR));
            let dn = dn?;
            let (fdn, c_dn) = timed(|| stamp(&prepared, &dn, h));
            let (fbc, fd, fdn) = (fbc?, fd?, fdn?);
            println!(
                "{name} {label}: CPU, the depths {c_prep:.1} s, the 26 neighbours' balls {c_balls:.1} s, C's correction {c_corr:.1} s, B+C's stamping {c_bc:.1} s; the normals {c_nrm:.1} s; D's set {c_dset:.1} s, its correction {c_dcorr:.1} s, its stamping {c_d:.1} s; D′'s set {c_dnset:.1} s, its correction {c_dncorr:.1} s, its stamping {c_dn:.1} s"
            );
            println!(
                "{name} {label}: balls, the 26 neighbours' {}, D's {}, D′'s {}",
                a_balls.detail().len(),
                d_set.detail().len(),
                dn_set.detail().len()
            );
            println!(
                "{name} {label}: the thinnest wall {:.2} voxels",
                samples.iter().filter(|s| s.judged()).map(Sample::reference).fold(f64::INFINITY, f64::min) / h
            );
            if !m1 {
                let fa = stamp(&prepared, &a_balls, 0.0)?;
                let tf = thickness_field(&g, root, &settings)?;
                let (equal, count) = same(&tf.grid, &fa)?;
                println!("{name} {label}: the 26 neighbours' balls stamped against thickness_field, {count} voxels, the same bits: {equal}");
            }
            let medial26: HashSet<[i32; 3]> = a_balls.detail().iter().map(|b| b.3).collect();
            on_line(name, &label, "26 neighbours'", &medial26, &samples, f);
            for (set, b) in [("D's", &d_set), ("D′'s", &dn_set)] {
                let voxels: HashSet<[i32; 3]> = b.detail().iter().map(|b| b.3).collect();
                on_line(name, &label, set, &voxels, &samples, f);
            }
            for (cand, grid, list) in [("B+C", &fbc, &c), ("D", &fd, &d), ("D′", &fdn, &dn)] {
                let l = format!("{label} {cand}");
                let fails = judge(name, &l, grid, &samples, f)?;
                causes(name, &l, &fails, &list.detail(), &samples, &medial26, f);
            }
            radii(name, &label, &a_balls, &c, &[("D", &d), ("D′", &dn)], &samples, f);
        }
    }
    Ok(())
}
