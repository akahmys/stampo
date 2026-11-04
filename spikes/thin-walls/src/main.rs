//! The spike of `thin_walls`'s 7 voxels (ROADMAP.md §1, Next, small spikes): why does
//! `thin_walls` at 0.6 report voxels on one of M1's impeller's trailing edges, 1.0 thick by
//! design (ADR-0025)?
//!
//! `thin-walls <n> <hub> <h> [rays]` builds the impeller as M1's template does, with `n`
//! blades and its hub if `hub` is 1, the blades alone if 0, evaluates it at a voxel of `h`
//! mm and runs `thin_walls` at 0.6. For `n` = 7 with the hub it first checks the graph is the
//! one checked in, `crates/stampino/tests/golden/m1_radial_impeller.json`, byte for byte.
//!
//! The field is then worked out again here, from the template's numbers alone: a blade's
//! surface is a logarithmic spiral ρ = r₁·e^{t·ln(r₂/r₁)}, θ = −wrap·t, run straight up from
//! z = −1 to h, so the point nearest p is the spiral's nearest in the plane, by samples and
//! golden-section search, with z clamped; φ = d − τ(t*)/2, τ the law's quadratic Bernstein
//! form; the hub's the signed distance to its polygon in (ρ, z); the union their least.
//! It is set against the grid's leaf voxels, and then gives, by the sign of φ alone, each
//! reported voxel's exact depth: along each of `rays` directions the first point where φ
//! is not negative, by steps and bisection, the least of them.

use std::error::Error;
use std::f64::consts::{PI, TAU};

use stampino::{Settings, Unit, evaluate, thin_walls};
use stampino_param::{
    CircularPattern, Curve, Graph, GraphError, Law, MeridionalMap, Node, NodeId, OnMap, Ruled,
    Template, Thickening, Union, Value, canonical, instantiate,
};

type BoxError = Box<dyn Error>;

const R1: f64 = 12.0;
const R2: f64 = 38.0;
const TOP: f64 = 8.0;
const WRAP: f64 = 60.0;
const THICKNESS: f64 = 2.0;
const HUB: [[f64; 2]; 6] = [[0.0, -3.0], [40.0, -3.0], [40.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
const MIN: f64 = 0.6;

fn value(graph: &Graph, id: NodeId) -> Result<f64, GraphError> {
    graph.number(Value::Scalar(id))
}

/// M1's `radial_impeller`, as `crates/stampino/tests/acceptance.rs` builds it, its hub left
/// out if `hub` is false.
struct Impeller {
    hub: bool,
}

impl Template for Impeller {
    fn name(&self) -> &str {
        "radial_impeller"
    }

    fn parameters(&self) -> Vec<(String, f64)> {
        [("n", 7.0), ("r1", 12.0), ("r2", 38.0), ("h", 8.0), ("wrap", 60.0), ("thickness", 2.0)]
            .into_iter()
            .map(|(name, v)| (name.to_owned(), v))
            .collect()
    }

    fn build(&self, graph: &mut Graph, parameters: &[NodeId]) -> Result<NodeId, GraphError> {
        let &[n, r1, r2, h, wrap, thickness] = parameters else { return Err(GraphError::NoNodes) };
        let [r1, r2, h, wrap, thickness] = [r1, r2, h, wrap, thickness].map(|id| value(graph, id));
        let (r1, r2, h, wrap, thickness) = (r1?, r2?, h?, wrap?, thickness?);
        let hub =
            vec![[0.0, -3.0], [40.0, -3.0], [40.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
        let hub = graph.add(Node::Revolution(stampino_param::Revolution::new(hub)))?;
        let length = (r2 / r1).ln();
        let line = Curve::polyline(vec![[0.0, 0.0], [length, -wrap.to_radians()]]);
        let line = graph.add(Node::Curve(line))?;
        let mut paths = Vec::new();
        for z in [-1.0, h] {
            let disc = graph.add(Node::Curve(Curve::polyline(vec![[r1, z], [r2, z]])))?;
            let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
            paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
        }
        let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
        let middle = 2.0 * thickness - 0.4 * thickness;
        let law = Law::new(
            2,
            vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            vec![0.3 * thickness, middle, 0.5 * thickness],
            vec![1.0; 3],
        );
        let law = graph.add(Node::Law(law))?;
        let blade = graph.add(Node::Thickening(Thickening::new(surface, law, 1.7)))?;
        let blades = graph.add(Node::CircularPattern(CircularPattern::of(blade, n)))?;
        if self.hub { graph.add(Node::Union(Union::new(vec![hub, blades]))) } else { Ok(blades) }
    }
}

/// The law's thickness at t.
fn tau(t: f64) -> f64 {
    let (a, b, c) = (0.3 * THICKNESS, 1.6 * THICKNESS, 0.5 * THICKNESS);
    a * (1.0 - t).powi(2) + 2.0 * b * t * (1.0 - t) + c * t * t
}

/// The spiral's point at t, in the plane.
fn spiral(t: f64) -> [f64; 2] {
    let rho = R1 * (t * (R2 / R1).ln()).exp();
    let theta = -WRAP.to_radians() * t;
    [rho * theta.cos(), rho * theta.sin()]
}

/// The blade field's parts at p, for the blade turned by `angle`: φ, t*, the distance.
fn blade(p: [f64; 3], angle: f64) -> (f64, f64, f64) {
    let (s, c) = (-angle).sin_cos();
    let q = [c * p[0] - s * p[1], s * p[0] + c * p[1]];
    let squared = |t: f64| {
        let a = spiral(t);
        (q[0] - a[0]).powi(2) + (q[1] - a[1]).powi(2)
    };
    let samples = 2000;
    let mut best = (0.0, f64::INFINITY);
    for k in 0..=samples {
        let t = f64::from(k) / f64::from(samples);
        let d = squared(t);
        if d < best.1 {
            best = (t, d);
        }
    }
    let step = 1.0 / f64::from(samples);
    let (mut lo, mut hi) = ((best.0 - step).max(0.0), (best.0 + step).min(1.0));
    let g = (5.0_f64.sqrt() - 1.0) / 2.0;
    for _ in 0..80 {
        let (x1, x2) = (hi - g * (hi - lo), lo + g * (hi - lo));
        if squared(x1) < squared(x2) { hi = x2 } else { lo = x1 }
    }
    let t = 0.5 * (lo + hi);
    let t = [0.0, 1.0, t].into_iter().min_by(|a, b| squared(*a).total_cmp(&squared(*b))).unwrap_or(t);
    let dz = (-1.0 - p[2]).max(p[2] - TOP).max(0.0);
    let d = (squared(t) + dz * dz).sqrt();
    (d - 0.5 * tau(t), t, d)
}

/// The hub's signed distance at p.
fn hub(p: [f64; 3]) -> f64 {
    let q = [p[0].hypot(p[1]), p[2]];
    let mut best = f64::INFINITY;
    let mut inside = false;
    for k in 0..HUB.len() {
        let (a, b) = (HUB[k], HUB[(k + 1) % HUB.len()]);
        let e = [b[0] - a[0], b[1] - a[1]];
        let w = [q[0] - a[0], q[1] - a[1]];
        let s = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0.0, 1.0);
        // The edge on the axis bounds the polygon, not the solid it turns into.
        if a[0] != 0.0 || b[0] != 0.0 {
            best = best.min((w[0] - s * e[0]).hypot(w[1] - s * e[1]));
        }
        if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < a[0] + (q[1] - a[1]) / (b[1] - a[1]) * e[0] {
            inside = !inside;
        }
    }
    if inside { -best } else { best }
}

/// The field here: the union of the blades' and the hub's.
struct Field {
    n: u32,
    hub: bool,
}

impl Field {
    fn angle(&self, k: u32) -> f64 {
        TAU * f64::from(k) / f64::from(self.n)
    }

    /// The nearest blade at p, by its field: its number and its parts.
    fn nearest(&self, p: [f64; 3]) -> (u32, (f64, f64, f64)) {
        (0..self.n)
            .map(|k| (k, blade(p, self.angle(k))))
            .min_by(|a, b| a.1.0.total_cmp(&b.1.0))
            .unwrap_or((0, (f64::INFINITY, 0.0, 0.0)))
    }

    fn phi(&self, p: [f64; 3]) -> f64 {
        let b = self.nearest(p).1.0;
        if self.hub { b.min(hub(p)) } else { b }
    }

    /// φ with blade `k` alone among the blades, for points near it.
    fn local(&self, p: [f64; 3], k: u32) -> f64 {
        let b = blade(p, self.angle(k)).0;
        if self.hub { b.min(hub(p)) } else { b }
    }
}

/// The exact depth at p inside: along each of `rays` directions, the first point where φ is
/// not negative, the least of them, by φ's sign alone.
fn depth(field: &Field, k: u32, p: [f64; 3], rays: u32) -> f64 {
    let golden = PI * (3.0 - 5.0_f64.sqrt());
    let mut least = f64::INFINITY;
    for i in 0..rays {
        let z = 1.0 - 2.0 * (f64::from(i) + 0.5) / f64::from(rays);
        let r = (1.0 - z * z).sqrt();
        let a = golden * f64::from(i);
        let u = [r * a.cos(), r * a.sin(), z];
        let at = |s: f64| [p[0] + s * u[0], p[1] + s * u[1], p[2] + s * u[2]];
        let (mut lo, mut hi) = (0.0, None);
        let step = 0.01;
        let mut s = step;
        while s <= least.min(3.0) + step {
            if field.local(at(s), k) >= 0.0 {
                hi = Some(s);
                break;
            }
            lo = s;
            s += step;
        }
        let Some(mut hi) = hi else { continue };
        for _ in 0..40 {
            let mid = 0.5 * (lo + hi);
            if field.local(at(mid), k) >= 0.0 { hi = mid } else { lo = mid }
        }
        least = least.min(hi);
    }
    least
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    let n: u32 = args.get(1).ok_or("n")?.parse()?;
    let with_hub = args.get(2).ok_or("hub: 0 or 1")?.as_str() == "1";
    let h: f64 = args.get(3).ok_or("h")?.parse()?;
    let rays: u32 = args.get(4).map(|s| s.parse()).transpose()?.unwrap_or(20_000);
    let mut graph = Graph::new();
    let root = instantiate(&mut graph, &Impeller { hub: with_hub }, &[("n", f64::from(n))])?;
    if n == 7 && with_hub {
        let golden = std::fs::read("../../crates/stampino/tests/golden/m1_radial_impeller.json")?;
        println!("graph is the one checked in: {}", golden == canonical(&graph, root)?);
    }
    let settings = Settings::new(h, Settings::DEFAULT_BAND, Unit::Millimetre)?.with_max_regions(1 << 30)?;
    let sdf = evaluate(&graph, root, &settings)?;
    let world = |v: [i32; 3]| {
        let [x, y, z] = v.map(|i| f64::from(i) + 0.5);
        sdf.meta.transform.map(|[a, b, c, t]| a * x + b * y + c * z + t)
    };
    let field = Field { n, hub: with_hub };

    // The grid against the field worked out here, at every 37th leaf voxel within the band
    // at 1 mm, as many in all at a finer voxel.
    let topology = sdf.grid.topology();
    let (mut compared, mut worst, mut at) = (0_u64, 0.0_f64, [0.0; 3]);
    let mut index = 0_u64;
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a small stride")]
    let stride = (37.0 / (h * h)).round() as u64;
    let band = 0.9 * f64::from(Settings::DEFAULT_BAND) * h;
    for leaf in topology.leaf_numbers() {
        for v in topology.leaf_voxels(leaf)? {
            index += 1;
            if index % stride != 0 {
                continue;
            }
            let p = world(v);
            let own = field.phi(p);
            if own.abs() >= band {
                continue;
            }
            let grid = f64::from(sdf.grid.value_at(v)?);
            compared += 1;
            if (grid - own).abs() > worst {
                worst = (grid - own).abs();
                at = p;
            }
        }
    }
    println!("n={n} hub={with_hub} h={h}: {compared} leaf voxels compared, worst |grid - own| {worst:.2e} at {at:.3?}");

    let thin = thin_walls(&sdf, MIN)?;
    println!("thin_walls at {MIN}: {} voxels", thin.len());
    let mut by_blade = vec![0_u32; n as usize];
    for p in &thin {
        let (k, _) = field.nearest(*p);
        by_blade[k as usize] += 1;
    }
    println!("  by blade: {by_blade:?}");
    for p in thin.iter().take(40) {
        let (k, (b, t, d)) = field.nearest(*p);
        let rho = p[0].hypot(p[1]);
        let theta = p[1].atan2(p[0]).to_degrees();
        let v = p.map(|c| (c / h - 0.5).round());
        #[expect(clippy::cast_possible_truncation, reason = "voxel indices of a small box")]
        let v = v.map(|c| c as i32);
        let grid = f64::from(sdf.grid.value_at(v)?);
        let hub_phi = hub(*p);
        let exact = depth(&field, k, *p, rays);
        // The mid-surface's point nearest p: where the wall is as thick as it is here.
        let (s, c) = field.angle(k).sin_cos();
        let a = spiral(t);
        let foot = [c * a[0] - s * a[1], s * a[0] + c * a[1], p[2].clamp(-1.0, TOP)];
        let half = depth(&field, k, foot, rays);
        println!(
            "  ({:7.3},{:7.3},{:6.3}) rho {rho:6.3} theta {theta:8.3} blade {k} t* {t:.4} tau/2 {:.4} d {d:.4} | grid phi {grid:.4} own blade {b:.4} hub {hub_phi:.3} | exact depth {exact:.4}, at the surface's nearest point {half:.4}",
            p[0], p[1], p[2], 0.5 * tau(t)
        );
    }
    Ok(())
}
