//! The redistancing spike (ROADMAP.md §3, Q3): after which operations is the SDF
//! redistanced?
//!
//! Each shape is evaluated by stampino into its narrow band, and copied into a dense box. Its
//! reference is the true distance to its zero set: the same graph evaluated at a quarter of
//! the voxel, meshed by stampino's `surface_nets`, and the distance from a point to the
//! nearest of its triangles, signed by the fine grid. Against it the spike measures:
//!
//! - **the band**: how far φ, at the voxels within the band, lies from the true distance;
//! - **an offset by r**: the surface where φ − r crosses zero, between two voxels, and how
//!   far the true distance there lies from r, with φ as evaluated (only while r stays inside
//!   the band) and with φ redistanced first;
//! - **a closing and an opening by r**: how many voxels change sign, redistanced between
//!   the two offsets (without, the second offset undoes the first exactly);
//! - **the cost**: the time and sweeps of redistancing the dense box, and the leaves brodo's
//!   `morphology::dilate` makes when M1's impeller's topology is grown for an offset.
//!
//! Redistancing is fast sweeping: the voxels with a face neighbour across the zero set keep
//! their value (or φ/|∇φ|, the second variant), and every other voxel takes the least of
//! itself and the Godunov upwind update of |∇u| = 1 from its smallest neighbour along each
//! axis, in sweeps along the 8 diagonal orders, until a whole round of 8 changes nothing.

use std::collections::HashMap;
use std::error::Error;
use std::f64::consts::PI;
use std::time::Instant;

use stampino::brodo::analysis::Connectivity;
use stampino::brodo::grid::Grid;
use stampino::brodo::morphology::dilate;
use stampino::{Settings, Unit, evaluate, surface_nets};
use stampino_param::{
    CircularPattern, Curve, Cylinder, Difference, Extrusion, Graph, Law, MeridionalMap, Node,
    NodeId, OnMap, Profile, Revolution, Ruled, Scroll, Thickening, Union, Value,
};

type BoxError = Box<dyn Error + Send + Sync>;

const BAND: u32 = Settings::DEFAULT_BAND;
/// The offsets, in voxels.
const OFFSETS: [f64; 10] = [-8.0, -4.0, -2.0, -1.0, -0.5, 0.5, 1.0, 2.0, 4.0, 8.0];
/// Voxels added around a shape's box: the band, the largest offset, and two more.
const MARGIN: f64 = 13.0;

struct Case {
    name: &'static str,
    graph: Graph,
    root: NodeId,
    h: f64,
    lo: [f64; 3],
    hi: [f64; 3],
    exact: Option<fn([f64; 3]) -> f64>,
}

/// The cylinder's distance in closed form: radius 10, z from -5 to 5.
fn cylinder([x, y, z]: [f64; 3]) -> f64 {
    let q = [x.hypot(y) - 10.0, z.abs() - 5.0];
    q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0)
}

/// A dense box of values: its lowest voxel, its size, and its values, x fastest.
#[derive(Clone)]
struct Dense {
    o: [i32; 3],
    n: [usize; 3],
    h: f64,
    v: Vec<f64>,
}

impl Dense {
    fn index(&self, i: [usize; 3]) -> usize {
        i[0] + self.n[0] * (i[1] + self.n[1] * i[2])
    }

    fn centre(&self, i: [usize; 3]) -> [f64; 3] {
        let mut p = [0.0; 3];
        for a in 0..3 {
            #[expect(clippy::cast_possible_truncation, clippy::cast_possible_wrap, reason = "small boxes")]
            let at = self.o[a] + i[a] as i32;
            p[a] = (f64::from(at) + 0.5) * self.h;
        }
        p
    }

    fn map(&self, f: impl Fn(f64) -> f64) -> Self {
        Self { v: self.v.iter().map(|&x| f(x)).collect(), ..self.clone() }
    }
}

fn dense(grid: &Grid<f32>, h: f64, lo: [f64; 3], hi: [f64; 3]) -> Result<Dense, BoxError> {
    let mut o = [0; 3];
    let mut n = [0; 3];
    for a in 0..3 {
        #[expect(clippy::cast_possible_truncation, reason = "small boxes")]
        let (b, e) = ((lo[a] / h - MARGIN).floor() as i32, (hi[a] / h + MARGIN).ceil() as i32);
        o[a] = b;
        n[a] = usize::try_from(e - b)?;
    }
    let mut v = Vec::with_capacity(n[0] * n[1] * n[2]);
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                let c = [o[0] + i32::try_from(x)?, o[1] + i32::try_from(y)?, o[2] + i32::try_from(z)?];
                v.push(f64::from(grid.value_at(c)?));
            }
        }
    }
    Ok(Dense { o, n, h, v })
}

/// The true distance to a shape's zero set: a fine mesh of it, its triangles binned in cubes.
struct Reference {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
    cell: f64,
    bins: HashMap<[i32; 3], Vec<u32>>,
    fine: Grid<f32>,
    hf: f64,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The squared distance from p to the triangle abc, by the region of the triangle's plane its
/// projection falls in (vertex, edge or face).
fn triangle(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let at = |s: f64, t: f64| {
        let q = [a[0] + s * ab[0] + t * ac[0], a[1] + s * ab[1] + t * ac[1], a[2] + s * ab[2] + t * ac[2]];
        let d = sub(p, q);
        dot(d, d)
    };
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return dot(ap, ap);
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return dot(bp, bp);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return at(d1 / (d1 - d3), 0.0);
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return dot(cp, cp);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return at(0.0, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let q = [b[0] + w * (c[0] - b[0]), b[1] + w * (c[1] - b[1]), b[2] + w * (c[2] - b[2])];
        let d = sub(p, q);
        return dot(d, d);
    }
    let denom = 1.0 / (va + vb + vc);
    at(vb * denom, vc * denom)
}

impl Reference {
    fn new(case: &Case) -> Result<Self, BoxError> {
        let hf = case.h / 4.0;
        let sdf = evaluate(&case.graph, case.root, &settings(hf, BAND)?)?;
        Self::of(sdf, hf, 4.0 * case.h)
    }

    /// The distance to `sdf`'s own surface-nets mesh, its voxel `hf`, binned in cubes `cell`.
    fn of(sdf: stampino::Sdf, hf: f64, cell: f64) -> Result<Self, BoxError> {
        let mesh = surface_nets(&sdf)?;
        let mut bins: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (t, tri) in mesh.triangles.iter().enumerate() {
            let p = tri.map(|i| mesh.vertices[i as usize]);
            let mut lo = [0; 3];
            let mut hi = [0; 3];
            for a in 0..3 {
                #[expect(clippy::cast_possible_truncation, reason = "small boxes")]
                let (l, u) = (
                    (p[0][a].min(p[1][a]).min(p[2][a]) / cell).floor() as i32,
                    (p[0][a].max(p[1][a]).max(p[2][a]) / cell).floor() as i32,
                );
                lo[a] = l;
                hi[a] = u;
            }
            for z in lo[2]..=hi[2] {
                for y in lo[1]..=hi[1] {
                    for x in lo[0]..=hi[0] {
                        bins.entry([x, y, z]).or_default().push(u32::try_from(t)?);
                    }
                }
            }
        }
        Ok(Self { vertices: mesh.vertices, triangles: mesh.triangles, cell, bins, fine: sdf.grid, hf })
    }

    /// The true signed distance at p: the nearest triangle, signed by the fine grid's voxel
    /// nearest p.
    fn at(&self, p: [f64; 3]) -> Result<f64, BoxError> {
        #[expect(clippy::cast_possible_truncation, reason = "small boxes")]
        let home = p.map(|x| (x / self.cell).floor() as i32);
        let mut best = f64::INFINITY;
        for ring in 0..64_i32 {
            for z in -ring..=ring {
                for y in -ring..=ring {
                    for x in -ring..=ring {
                        if x.abs().max(y.abs()).max(z.abs()) != ring {
                            continue;
                        }
                        if let Some(ts) = self.bins.get(&[home[0] + x, home[1] + y, home[2] + z]) {
                            for &t in ts {
                                let [a, b, c] = self.triangles[t as usize].map(|i| self.vertices[i as usize]);
                                best = best.min(triangle(p, a, b, c));
                            }
                        }
                    }
                }
            }
            if best.sqrt() <= f64::from(ring) * self.cell {
                break;
            }
        }
        #[expect(clippy::cast_possible_truncation, reason = "small boxes")]
        let v = p.map(|x| (x / self.hf - 0.5).round() as i32);
        let sign = if self.fine.value_at(v)? < 0.0 { -1.0 } else { 1.0 };
        Ok(sign * best.sqrt())
    }
}

fn settings(h: f64, band: u32) -> Result<Settings, BoxError> {
    Ok(Settings::new(h, band, Unit::Millimetre)?.with_max_regions(1 << 30)?)
}

/// The voxels with a face neighbour across the zero set (u > 0 against u ≤ 0).
fn interface(u: &Dense) -> Vec<bool> {
    let mut frozen = vec![false; u.v.len()];
    for z in 0..u.n[2] {
        for y in 0..u.n[1] {
            for x in 0..u.n[0] {
                let i = [x, y, z];
                let k = u.index(i);
                let mine = u.v[k] > 0.0;
                for a in 0..3 {
                    for s in [-1_isize, 1] {
                        let mut j = i;
                        let Some(c) = j[a].checked_add_signed(s) else { continue };
                        if c >= u.n[a] {
                            continue;
                        }
                        j[a] = c;
                        if (u.v[u.index(j)] > 0.0) != mine {
                            frozen[k] = true;
                        }
                    }
                }
            }
        }
    }
    frozen
}

#[derive(Clone, Copy, Debug)]
enum Init {
    Keep,
    Gradient,
}

/// `u` redistanced by fast sweeping, and the sweeps it took.
fn redistance(u: &Dense, init: Init) -> (Dense, u32) {
    let frozen = interface(u);
    let h = u.h;
    let mut m = vec![f64::INFINITY; u.v.len()];
    for z in 0..u.n[2] {
        for y in 0..u.n[1] {
            for x in 0..u.n[0] {
                let i = [x, y, z];
                let k = u.index(i);
                if !frozen[k] {
                    continue;
                }
                m[k] = match init {
                    Init::Keep => u.v[k].abs(),
                    Init::Gradient => {
                        let mut g = 0.0;
                        for a in 0..3 {
                            let (mut lo, mut hi) = (i, i);
                            lo[a] = lo[a].saturating_sub(1);
                            hi[a] = (hi[a] + 1).min(u.n[a] - 1);
                            #[expect(clippy::cast_precision_loss, reason = "1 or 2")]
                            let span = (hi[a] - lo[a]) as f64 * h;
                            let d = (u.v[u.index(hi)] - u.v[u.index(lo)]) / span;
                            g += d * d;
                        }
                        let g = g.sqrt();
                        if g > 1e-6 { u.v[k].abs() / g } else { u.v[k].abs() }
                    }
                };
            }
        }
    }
    let mut sweeps = 0;
    loop {
        let mut changed = false;
        for order in 0..8_u8 {
            sweeps += 1;
            let range = |a: usize| -> Vec<usize> {
                let r: Vec<usize> = (0..u.n[a]).collect();
                if order >> a & 1 == 1 { r.into_iter().rev().collect() } else { r }
            };
            let (xs, ys, zs) = (range(0), range(1), range(2));
            for &z in &zs {
                for &y in &ys {
                    for &x in &xs {
                        let i = [x, y, z];
                        let k = u.index(i);
                        if frozen[k] {
                            continue;
                        }
                        let mut n = [0.0; 3];
                        for (a, slot) in n.iter_mut().enumerate() {
                            let mut best = f64::INFINITY;
                            for s in [-1_isize, 1] {
                                let mut j = i;
                                let Some(c) = j[a].checked_add_signed(s) else { continue };
                                if c >= u.n[a] {
                                    continue;
                                }
                                j[a] = c;
                                best = best.min(m[u.index(j)]);
                            }
                            *slot = best;
                        }
                        n.sort_by(f64::total_cmp);
                        let [a, b, c] = n;
                        if !a.is_finite() {
                            continue;
                        }
                        let mut x = a + h;
                        if x > b {
                            x = 0.5 * (a + b + (2.0 * h * h - (a - b) * (a - b)).sqrt());
                            if x > c {
                                let s = a + b + c;
                                x = (s + (s * s - 3.0 * (a * a + b * b + c * c - h * h)).sqrt()) / 3.0;
                            }
                        }
                        if x < m[k] {
                            m[k] = x;
                            changed = true;
                        }
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    let v = m.iter().zip(&u.v).map(|(&d, &s)| if s > 0.0 { d } else { -d }).collect();
    (Dense { v, ..u.clone() }, sweeps)
}

/// The points where `u` crosses zero between face neighbours, linearly.
fn crossings(u: &Dense) -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for z in 0..u.n[2] {
        for y in 0..u.n[1] {
            for x in 0..u.n[0] {
                let i = [x, y, z];
                let a = u.v[u.index(i)];
                for ax in 0..3 {
                    let mut j = i;
                    j[ax] += 1;
                    if j[ax] >= u.n[ax] {
                        continue;
                    }
                    let b = u.v[u.index(j)];
                    if (a > 0.0) != (b > 0.0) {
                        let t = a / (a - b);
                        let (p, q) = (u.centre(i), u.centre(j));
                        out.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1]), p[2] + t * (q[2] - p[2])]);
                    }
                }
            }
        }
    }
    out
}

/// Most, 99th percentile and mean of a list, in voxels.
fn stats(mut e: Vec<f64>, h: f64) -> String {
    if e.is_empty() {
        return "none".into();
    }
    e.sort_by(f64::total_cmp);
    #[expect(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "counts")]
    let (p99, mean) = (e[((e.len() as f64) * 0.99) as usize], e.iter().sum::<f64>() / e.len() as f64);
    format!("n {} most {:.3} p99 {:.3} mean {:.4}", e.len(), e[e.len() - 1] / h, p99 / h, mean / h)
}

fn offset_errors(u: &Dense, r: f64, reference: &Reference) -> Result<String, BoxError> {
    offset_against(u, r, &|p| reference.at(p))
}

fn offset_against(u: &Dense, r: f64, d: &dyn Fn([f64; 3]) -> Result<f64, BoxError>) -> Result<String, BoxError> {
    let shifted = u.map(|x| x - r);
    let mut e = Vec::new();
    for p in crossings(&shifted) {
        e.push((d(p)? - r).abs());
    }
    Ok(stats(e, u.h))
}

fn cases() -> Result<Vec<Case>, BoxError> {
    let mut out = Vec::new();
    {
        let mut graph = Graph::new();
        let root = graph.add(Node::Cylinder(Cylinder::new(10.0, -5.0, 5.0)))?;
        out.push(Case { name: "cylinder r 10, z -5 to 5", graph, root, h: 0.5, lo: [-10.0, -10.0, -5.0], hi: [10.0, 10.0, 5.0], exact: Some(cylinder) });
    }
    {
        let mut graph = Graph::new();
        let a = graph.add(Node::Cylinder(Cylinder::new(10.0, -5.0, 5.0)))?;
        let b = graph.add(Node::Extrusion(Extrusion::new(vec![[0.0, -4.0], [20.0, -4.0], [20.0, 4.0], [0.0, 4.0]], -5.0, 5.0)))?;
        let root = graph.add(Node::Union(Union::new(vec![a, b])))?;
        out.push(Case { name: "union: the cylinder and a bar 8 wide to x = 20", graph, root, h: 0.5, lo: [-10.0, -10.0, -5.0], hi: [20.0, 10.0, 5.0], exact: None });
    }
    {
        let mut graph = Graph::new();
        let a = graph.add(Node::Extrusion(Extrusion::new(vec![[-15.0, -15.0], [15.0, -15.0], [15.0, 15.0], [-15.0, 15.0]], -3.0, 3.0)))?;
        let b = graph.add(Node::Cylinder(Cylinder::new(6.0, -10.0, 10.0)))?;
        let root = graph.add(Node::Difference(Difference::new(a, b)))?;
        out.push(Case { name: "difference: a plate 30 by 30 by 6 less a hole r 6", graph, root, h: 0.5, lo: [-15.0, -15.0, -3.0], hi: [15.0, 15.0, 3.0], exact: None });
    }
    {
        let mut graph = Graph::new();
        let length = 4.0_f64.ln();
        let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [length, 6.0 * length]])))?;
        let mut paths = Vec::new();
        for z in [0.0, 3.0] {
            let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
            let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
            paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
        }
        let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
        let law = graph.add(Node::Law(Law::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], vec![0.6, 3.2, 1.0], vec![1.0; 3])))?;
        let root = graph.add(Node::Thickening(Thickening::new(surface, law, 3.0)))?;
        out.push(Case { name: "thickening: a blade of thickening.rs's surface, M1's law 0.6 3.2 1.0, L 3", graph, root, h: 0.25, lo: [-8.0, -8.0, -2.0], hi: [8.0, 8.0, 5.0], exact: None });
    }
    {
        let mut graph = Graph::new();
        let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)))?;
        let centre = graph.add(Node::Law(Law::linear(10.0, 20.0)))?;
        let scale = graph.add(Node::Law(Law::linear(1.0, 10.0)))?;
        let span = [Value::Number(0.0), Value::Number(1.9 * PI)];
        let root = graph.add(Node::Scroll(Scroll::new(Profile::Curve(circle), [centre, scale], 0.0, span, 4.0)))?;
        out.push(Case { name: "scroll: the one of scroll.rs, L 4", graph, root, h: 0.5, lo: [-31.0, -31.0, -11.0], hi: [31.0, 31.0, 11.0], exact: None });
    }
    Ok(out)
}

fn impeller() -> Result<Case, BoxError> {
    let mut graph = Graph::new();
    let hub = vec![[0.0, -3.0], [40.0, -3.0], [40.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
    let hub = graph.add(Node::Revolution(Revolution::new(hub)))?;
    let length = (38.0_f64 / 12.0).ln();
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [length, -60.0_f64.to_radians()]])))?;
    let mut paths = Vec::new();
    for z in [-1.0, 8.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[12.0, z], [38.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(Law::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], vec![0.6, 3.2, 1.0], vec![1.0; 3])))?;
    let blade = graph.add(Node::Thickening(Thickening::new(surface, law, 1.7)))?;
    let blades = graph.add(Node::CircularPattern(CircularPattern::of(blade, 7.0)))?;
    let root = graph.add(Node::Union(Union::new(vec![hub, blades])))?;
    Ok(Case { name: "M1's impeller", graph, root, h: 1.0, lo: [-40.0, -40.0, -3.0], hi: [40.0, 40.0, 8.0], exact: None })
}

fn measure(case: &Case) -> Result<(), BoxError> {
    let h = case.h;
    let bw = f64::from(BAND) * h;
    println!("## {} (h {h})", case.name);
    let sdf = evaluate(&case.graph, case.root, &settings(h, BAND)?)?;
    let phi = dense(&sdf.grid, h, case.lo, case.hi)?;
    let reference = Reference::new(case)?;
    // The band: φ against the true distance, at every voxel within it.
    let (mut inside, mut outside) = (Vec::new(), Vec::new());
    for z in 0..phi.n[2] {
        for y in 0..phi.n[1] {
            for x in 0..phi.n[0] {
                let i = [x, y, z];
                let f = phi.v[phi.index(i)];
                if f.abs() < bw {
                    let e = (f - reference.at(phi.centre(i))?).abs();
                    if f < 0.0 { inside.push(e) } else { outside.push(e) }
                }
            }
        }
    }
    println!("band, |phi - d| in voxels: inside {}; outside {}", stats(inside, h), stats(outside, h));
    if let Some(exact) = case.exact {
        // The reference against the closed form, at the band's voxels and out to the largest
        // offset; and φ against it.
        let (mut reference_error, mut phi_error) = (Vec::new(), Vec::new());
        for z in 0..phi.n[2] {
            for y in 0..phi.n[1] {
                for x in 0..phi.n[0] {
                    let i = [x, y, z];
                    let p = phi.centre(i);
                    let d = exact(p);
                    if d.abs() < 9.0 * h {
                        reference_error.push((reference.at(p)? - d).abs());
                    }
                    let f = phi.v[phi.index(i)];
                    if f.abs() < bw {
                        phi_error.push((f - d).abs());
                    }
                }
            }
        }
        println!("closed form: the reference within 9 voxels {}; phi in the band {}", stats(reference_error, h), stats(phi_error, h));
    }
    let t = Instant::now();
    let (keep, sweeps) = redistance(&phi, Init::Keep);
    let took = t.elapsed();
    let (grad, sweeps_g) = redistance(&phi, Init::Gradient);
    let t = Instant::now();
    let coarse = Reference::of(sdf, h, 4.0 * h)?;
    let mut meshed = keep.clone();
    for z in 0..phi.n[2] {
        for y in 0..phi.n[1] {
            for x in 0..phi.n[0] {
                let i = [x, y, z];
                let k = phi.index(i);
                if keep.v[k].abs() < 10.0 * h {
                    meshed.v[k] = coarse.at(phi.centre(i))?;
                }
            }
        }
    }
    let took_mesh = t.elapsed();
    println!("redistanced: {} voxels, {sweeps} sweeps in {took:.2?} (kept), {sweeps_g} sweeps (gradient); the distance to its own mesh within 10 voxels in {took_mesh:.2?}", phi.v.len());
    for r in OFFSETS {
        let rw = r * h;
        let raw = if rw.abs() < bw { offset_errors(&phi, rw, &reference)? } else { "past the band".into() };
        println!(
            "offset {r:+}: as evaluated {raw}; kept {}; gradient {}; meshed {}",
            offset_errors(&keep, rw, &reference)?,
            offset_errors(&grad, rw, &reference)?,
            offset_errors(&meshed, rw, &reference)?
        );
        if let Some(exact) = case.exact {
            let d = |p: [f64; 3]| -> Result<f64, BoxError> { Ok(exact(p)) };
            let raw = if rw.abs() < bw { offset_against(&phi, rw, &d)? } else { "past the band".into() };
            println!("  against the closed form: as evaluated {raw}; kept {}; meshed {}", offset_against(&keep, rw, &d)?, offset_against(&meshed, rw, &d)?);
        }
    }
    for r in [2.0, 4.0] {
        let rw = r * h;
        let flips = |u: &Dense| u.v.iter().zip(&phi.v).filter(|(a, b)| (**a > 0.0) != (**b > 0.0)).count();
        let (out, _) = redistance(&keep.map(|x| x - rw), Init::Keep);
        let closing = out.map(|x| x + rw);
        let (inn, _) = redistance(&keep.map(|x| x + rw), Init::Keep);
        let opening = inn.map(|x| x - rw);
        println!(
            "closing by {r}: {} voxels change sign, its surface {}; opening by {r}: {} change sign",
            flips(&closing),
            offset_errors(&closing, 0.0, &reference)?,
            flips(&opening)
        );
    }
    Ok(())
}

fn cost() -> Result<(), BoxError> {
    let case = impeller()?;
    for h in [1.0, 0.5] {
        let t = Instant::now();
        let sdf = evaluate(&case.graph, case.root, &settings(h, BAND)?)?;
        let evaluated = t.elapsed();
        let phi = dense(&sdf.grid, h, case.lo, case.hi)?;
        let t = Instant::now();
        let (_, sweeps) = redistance(&phi, Init::Keep);
        let took = t.elapsed();
        let topology = sdf.grid.topology();
        let mut grown = Vec::new();
        for k in [4_u32, 8, 16] {
            let t = Instant::now();
            let (d, _) = dilate(topology, Connectivity::Six, k)?;
            grown.push(format!("k {k}: {} leaves in {:.2?}", d.leaf_count(), t.elapsed()));
        }
        println!(
            "{} at h {h}: evaluated in {evaluated:.2?}, {} leaves; dense box {} voxels redistanced, {sweeps} sweeps, in {took:.2?}; dilated {}",
            case.name,
            topology.leaf_count(),
            phi.v.len(),
            grown.join(", ")
        );
    }
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("shapes") => {
            for case in cases()? {
                measure(&case)?;
            }
            Ok(())
        }
        Some("one") => {
            let i: usize = args.get(2).ok_or("index")?.parse()?;
            let cases = cases()?;
            measure(cases.get(i).ok_or("no such case")?)
        }
        Some("cost") => cost(),
        _ => Err("shapes, one <i> or cost".into()),
    }
}
