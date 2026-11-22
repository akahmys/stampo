//! Q23: does a thickening whose law varies, its field φ = d − τ(t*)/2 jumping where the
//! nearest point's t* does, give a wrong SDF, Hermite crossing or normal? The blade of
//! `crates/stampino/tests/hermite.rs`, its law constant, linear or bent, is evaluated by
//! stampino; the reference is the field's definition worked out apart from stampino's
//! search: the nearest point of the ruled surface by sampling it on a grid of (s, t) and
//! narrowing the best sample's neighbourhood, the surface's points and the law's values
//! taken from stampino (`surface::Ruled::point`, `law::value`), the definition's parts.
//!
//! Every figure is set against the same reference by the same measure at the same kind of
//! point (docs/templates/spike.md item 1): voxels at their centres, crossings on their
//! edges, normals where the reference's gradient is smooth.

use std::time::Instant;

use stampino::brodo::hermite::Hermite;
use stampino::brodo::tree::Axis;
use stampino::surface::Ruled as Surface;
use stampino::{Settings, evaluate, law};
use stampino_param::{
    Curve, Graph, Law, MeridionalMap, Node, NodeId, OnMap, Ruled, Thickening, Unit,
};

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// The ln 4 of the blades' m′: ρ from 1.5 to 6 on discs, ρ = 1.5·e^{m′}.
const LENGTH: f64 = 1.386_294_361_119_890_6;

/// hermite.rs's blade: the surface between the lines θ = k·m′ on the discs at z = 0 and 3,
/// thickened by `law` with Lipschitz constant `l`; the graph, the thickening, the surface.
pub fn blade(k: f64, law: Law, l: f64) -> Result<(Graph, NodeId, NodeId), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, k * LENGTH]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(law))?;
    let root = graph.add(Node::Thickening(Thickening::new(surface, law, l)))?;
    Ok((graph, root, surface))
}

/// The field's definition: φ = d − τ(t*)/2 by a sampled nearest point, and t*.
pub struct Reference<'a> {
    surface: Surface<'a>,
    law: &'a Law,
    samples: Vec<(f64, f64, [f64; 3])>,
}

const NS: usize = 24;
const NT: usize = 240;

impl<'a> Reference<'a> {
    pub fn new(surface: Surface<'a>, law: &'a Law) -> Result<Self, BoxError> {
        let mut samples = Vec::new();
        for i in 0..=NS {
            for j in 0..=NT {
                let (s, t) = (i as f64 / NS as f64, j as f64 / NT as f64);
                samples.push((s, t, surface.point(s, t)?));
            }
        }
        Ok(Self { surface, law, samples })
    }

    fn distance2(a: [f64; 3], b: [f64; 3]) -> f64 {
        (0..3).map(|k| (a[k] - b[k]).powi(2)).sum()
    }

    /// The nearest point's (s, t) and distance: the best sample, its neighbourhood of a
    /// sample's spacing sampled 9 × 9 and halved 30 times about the best.
    pub fn nearest(&self, p: [f64; 3]) -> Result<(f64, f64, f64), BoxError> {
        let (mut s, mut t, mut best) = (0.0, 0.0, f64::INFINITY);
        for &(si, ti, q) in &self.samples {
            let d = Self::distance2(p, q);
            if d < best {
                (s, t, best) = (si, ti, d);
            }
        }
        let (mut hs, mut ht) = (1.0 / NS as f64, 1.0 / NT as f64);
        for _ in 0..30 {
            let (mut bs, mut bt) = (s, t);
            for a in -4..=4 {
                for b in -4..=4 {
                    let si = (s + f64::from(a) * hs / 4.0).clamp(0.0, 1.0);
                    let ti = (t + f64::from(b) * ht / 4.0).clamp(0.0, 1.0);
                    let d = Self::distance2(p, self.surface.point(si, ti)?);
                    if d < best {
                        (bs, bt, best) = (si, ti, d);
                    }
                }
            }
            (s, t) = (bs, bt);
            hs /= 2.0;
            ht /= 2.0;
        }
        // Values alone place t only within about the square root of a float's precision,
        // the squared distance being flat at its least: t is narrowed where its derivative by
        // t, at the nearest s in closed form, changes sign (the second run, 2026-11-22).
        let foot = |t: f64| -> Result<f64, BoxError> {
            let (a, b) = (self.surface.point(0.0, t)?, self.surface.point(1.0, t)?);
            let d = [0, 1, 2].map(|i| b[i] - a[i]);
            let length: f64 = d.iter().map(|c| c * c).sum();
            let along: f64 = (0..3).map(|i| (p[i] - a[i]) * d[i]).sum();
            Ok((along / length).clamp(0.0, 1.0))
        };
        let slope = |t: f64| -> Result<f64, BoxError> {
            let s = foot(t)?;
            let q = self.surface.point(s, t)?;
            let delta = 1e-6;
            let (lo, hi) = ((t - delta).max(0.0), (t + delta).min(1.0));
            let (q0, q1) = (self.surface.point(s, lo)?, self.surface.point(s, hi)?);
            Ok((0..3).map(|i| (q[i] - p[i]) * (q1[i] - q0[i]) / (hi - lo)).sum::<f64>())
        };
        let (mut lo, mut hi) = ((t - 1e-6).max(0.0), (t + 1e-6).min(1.0));
        if slope(lo)? < 0.0 && slope(hi)? > 0.0 {
            for _ in 0..55 {
                let mid = 0.5 * (lo + hi);
                if slope(mid)? < 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            t = 0.5 * (lo + hi);
            s = foot(t)?;
            best = Self::distance2(p, self.surface.point(s, t)?);
        }
        Ok((s, t, best.sqrt()))
    }

    pub fn phi(&self, p: [f64; 3]) -> Result<(f64, f64), BoxError> {
        let (_, t, d) = self.nearest(p)?;
        Ok((d - law::value::<f64>(self.law, t)? / 2.0, t))
    }

    pub fn gradient(&self, p: [f64; 3], step: f64) -> Result<[f64; 3], BoxError> {
        let mut g = [0.0; 3];
        for (k, gk) in g.iter_mut().enumerate() {
            let (mut a, mut b) = (p, p);
            a[k] += step;
            b[k] -= step;
            *gk = (self.phi(a)?.0 - self.phi(b)?.0) / (2.0 * step);
        }
        Ok(g)
    }
}

pub fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dot: f64 = (0..3).map(|k| a[k] * b[k]).sum();
    let n = |v: [f64; 3]| v.iter().map(|c| c * c).sum::<f64>().sqrt();
    (dot / (n(a) * n(b))).clamp(-1.0, 1.0).acos()
}

/// One case's counts: voxels missed and of the wrong sign, every `every`-th voxel of a box
/// about the blade at its centre, every crossing, its largest offset
/// from the reference's zero along their edge, the largest normal angle where smooth, and
/// crossings whose gradient's length passes 2, how many by a jump of t*.
fn case(name: &str, k: f64, law: Law, h: f64, every: usize) -> Result<String, BoxError> {
    let (graph, root, surface_id) = blade(k, law.clone(), 1.5)?;
    let settings = Settings::new(h, 3)?.with_hermite(160)?;
    let sdf = evaluate(&graph, root, &settings)?;
    let reference = Reference::new(Surface::of(&graph, surface_id)?, &law)?;
    let band = 3.0 * h;
    // Voxels: every `every`-th leaf voxel and the background and tiles around them, by the
    // grid's own topology, each centre against the reference.
    let t = sdf.grid.topology();
    let (mut checked, mut missed, mut wrong_sign) = (0, 0, 0);
    let (lo, hi) = ([-8, -8, -4], [26, 26, 16]);
    let scale = (0.5 / h) as i32;
    let mut index = 0usize;
    for z in lo[2] * scale..hi[2] * scale {
        for y in lo[1] * scale..hi[1] * scale {
            for x in lo[0] * scale..hi[0] * scale {
                index += 1;
                if index % every != 0 {
                    continue;
                }
                let v = [x, y, z];
                let p = v.map(|i| (f64::from(i) + 0.5) * h);
                let (r, _) = reference.phi(p)?;
                let got = f64::from(sdf.grid.value_at(v)?);
                checked += 1;
                let clamped = got.abs() >= band - 1e-6;
                missed += usize::from(r.abs() < band - h && clamped);
                wrong_sign += usize::from(r.abs() > 1e-3 * h && (r < 0.0) != (got < 0.0));
            }
        }
    }
    let _ = t;
    // Crossings.
    let set: Hermite = sdf.hermite.ok_or("no Hermite data")?;
    let t = set.topology();
    let (mut crossings, mut no_zero, mut offset, mut normal_worst, mut smooth) =
        (0, 0, 0.0_f64, 0.0_f64, 0);
    let (mut steep, mut steep_by_jump) = (0, 0);
    for n in t.leaf_numbers() {
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                let Some(c) = set.crossings().get(n, a, i) else { continue };
                crossings += 1;
                let corner = v.map(|k| f64::from(k) * h);
                let at = |f: f64| {
                    let mut q = corner;
                    q[axis] += f * h;
                    q
                };
                let p = at(f64::from(c.fraction));
                // The reference's zero along the edge, by bisection.
                let (r0, r1) = (reference.phi(at(0.0))?.0, reference.phi(at(1.0))?.0);
                if (r0 < 0.0) == (r1 < 0.0) {
                    no_zero += 1;
                } else {
                    let (mut a0, mut a1) = (0.0, 1.0);
                    for _ in 0..34 {
                        let m = 0.5 * (a0 + a1);
                        if (reference.phi(at(m))?.0 < 0.0) == (r0 < 0.0) {
                            a0 = m;
                        } else {
                            a1 = m;
                        }
                    }
                    offset = offset.max((0.5 * (a0 + a1) - f64::from(c.fraction)).abs() * h);
                }
                let fine = reference.gradient(p, 1e-5)?;
                let coarse = reference.gradient(p, 1e-3)?;
                if angle(fine, coarse) < 1e-5 {
                    smooth += 1;
                    normal_worst = normal_worst.max(angle(c.normal.map(f64::from), fine));
                }
                let length = fine.iter().map(|g| g * g).sum::<f64>().sqrt();
                if length > 2.0 {
                    steep += 1;
                    let (_, t0) = reference.phi(p)?;
                    let jumped = (0..3).any(|k| {
                        let mut q = p;
                        q[k] += 1e-3;
                        reference.phi(q).map(|(_, t1)| (t1 - t0).abs() > 0.05).unwrap_or(false)
                    });
                    steep_by_jump += usize::from(jumped);
                }
            }
        }
    }
    Ok(format!(
        "{name}, k {k}, h {h}: voxels {checked} checked, {missed} missed, {wrong_sign} of the wrong sign; \
         crossings {crossings}, all checked: {no_zero} with no reference zero, \
         offset {offset:e}, normals {smooth} smooth worst {normal_worst:e} rad, \
         gradient past 2 at {steep}, by a jump of t* {steep_by_jump}"
    ))
}

fn main() -> Result<(), BoxError> {
    let every: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(1);
    let laws = [
        ("constant 0.6", Law::constant(0.6)),
        ("linear 0.2 to 1.2", Law::linear(0.2, 1.2)),
        ("linear 0.2 to 2.0", Law::linear(0.2, 2.0)),
        (
            "bent 0.3, 1.2, 0.4",
            Law::new(1, vec![0.0, 0.0, 0.5, 1.0, 1.0], vec![0.3, 1.2, 0.4], vec![1.0; 3]),
        ),
    ];
    for k in [0.3, 1.0] {
        for h in [0.5, 0.25] {
            for (name, law) in &laws {
                let start = Instant::now();
                let found = case(name, k, law.clone(), h, every)?;
                println!("{found} ({} ms)", start.elapsed().as_millis());
            }
        }
    }
    Ok(())
}
