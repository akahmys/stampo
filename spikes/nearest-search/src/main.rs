//! The spike of the nearest triangle's search (ADR-0024, M4's review; ADR-0032): how much
//! faster can `Nearest::nearest` find the same nearest triangle, bit for bit?
//!
//! `nearest-search <case>` builds a solid with stampino, meshes it with `surface_nets`, and
//! asks every variant below the same points, at the reach a shell asks them at: every leaf
//! voxel inside the solid, as a shell's wall does, and points near its surface at sevenths
//! of a voxel, as a crossing's bisection does. Each variant's time, triangles tested and
//! results are set against V0's, the distance's bits and the foot's.
//!
//! - V0: `crates/stampino/src/offset.rs`'s search at 68338cb, copied as it stands: cubes of
//!   a leaf's side, ring k walked over all (2k+1)³ cubes, the inner ones skipped.
//! - V1: the same cubes in the same order, only those on ring k walked.
//! - V2: V1, a triangle skipped when the squared distance to its box is not below the best.
//! - V3: V2 with cubes of 4h, 2h and h.
//! - V4: V2, its search started from the last point's answer: the distance changes no
//!   faster than the point moves, so it is at most d₀ + |Δp|, the reach taken as that with
//!   a margin of 10⁻⁹ of it, the answer the same since every triangle as near is still
//!   searched, in the same order. Started afresh at each leaf, as a leaf's voxels are
//!   searched in turn and the leaves in parallel.
//! - V5: a tree of the triangles' boxes (`Bvh`), each triangle tested once.
//! - V6: V2 with cubes of 8h, 4h and 2h, a ring's cube skipped when the squared distance to
//!   it is not below the best, and the search ended when the squared distance from the point
//!   to the outside of the cubes searched is not below it, not at ring k · side: ring 0 can
//!   then end it. A triangle not yet tested lies wholly outside, so the answer's distance
//!   is the same; a cube skipped at a distance equal to the best may change which of two
//!   triangles as near is found first.
//! - V5L, V6L: V5 and V6 8h answering a fixed rule, the nearest triangle and of those as
//!   near the lowest numbered, so that the order a search goes in decides nothing; pruned
//!   only when a lower bound of every computed squared distance behind the box, allowing for
//!   rounding (`lower`), is above the best, ties kept.
//!
//! `nearest-search <case> oracle` sets V0, V5L and V6L against a brute force over every
//! triangle under that rule, on blocks of consecutive points; counts the points with two or
//! more triangles as near, and how often consecutive such points take triangles of the same
//! plane; and counts `triangle`'s face branch leaving the triangle (`straying`).

use std::collections::BTreeMap;
use std::error::Error;
use std::time::Instant;

use stampino::{Mesh, Settings, Unit, evaluate, surface_nets};
use stampino_param::primitives::cuboid;
use stampino_param::{Cylinder, Graph, LinearPattern, Node};

type BoxError = Box<dyn Error>;

const LEAF_EDGE: f64 = 8.0;
/// The most seconds a variant searches one set of points for.
const LIMIT: f64 = 120.0;

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn bin(x: f64, cell: f64) -> i64 {
    (x / cell).floor() as i64
}

/// `offset.rs`'s `triangle`, copied as it stands.
fn triangle(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> (f64, [f64; 3]) {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let at = |s: f64, t: f64| {
        let q = [0, 1, 2].map(|k| a[k] + s * ab[k] + t * ac[k]);
        let d = sub(p, q);
        (dot(d, d), q)
    };
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return (dot(ap, ap), a);
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return (dot(bp, bp), b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return at(d1 / (d1 - d3), 0.0);
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return (dot(cp, cp), c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return at(0.0, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let q = [0, 1, 2].map(|k| b[k] + w * (c[k] - b[k]));
        let d = sub(p, q);
        return (dot(d, d), q);
    }
    let denom = 1.0 / (va + vb + vc);
    at(vb * denom, vc * denom)
}

/// The unit roundoff of f64.
const U: f64 = f64::EPSILON / 2.0;

/// γₙ = nu / (1 − nu), the bound of n roundings (Higham).
fn gamma(n: f64) -> f64 {
    n * U / (1.0 - n * U)
}

/// A lower bound of every computed squared distance from p to a triangle lying wholly
/// where the computed squared gap from p is `gap`, the mesh's coordinates at most `m` in
/// size: the true gap is at least √(gap / (1 + γ₈)); a computed foot lies within E = 64·u·m
/// of its triangle, so the true distance to it is at least the gap less E; and the
/// computed squared distance at least (1 − γ₈) times the square of that. Holds while
/// `triangle`'s foot lies on its triangle, which `straying` counts.
fn lower(gap: f64, m: f64) -> f64 {
    let g = (gap / (1.0 + gamma(8.0))).sqrt() - 64.0 * U * m;
    if g <= 0.0 { 0.0 } else { g * g * (1.0 - gamma(8.0)) }
}

/// Whether `triangle`'s face branch, for p, takes barycentrics off the triangle or not
/// finite: the condition `lower` rests on.
fn straying(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> bool {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return false;
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return false;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return false;
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return false;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return false;
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return false;
    }
    let denom = 1.0 / (va + vb + vc);
    let (s, t) = (vb * denom, vc * denom);
    !(s.is_finite() && t.is_finite() && s >= 0.0 && t >= 0.0 && s + t <= 1.0 + 4.0 * U)
}

/// The rule V5L and V6L answer: `t` at `squared` replaces the best if nearer, or as near
/// and lower numbered.
fn better(squared: f64, t: u32, best: f64, best_t: Option<u32>) -> bool {
    squared < best || (squared == best && best_t.is_some_and(|b| t < b))
}

#[derive(Clone, Copy, PartialEq)]
enum Walk {
    /// Every cube of ring k's cube, the inner skipped (V0).
    Whole,
    /// Ring k's cubes alone, in the same order (V1).
    Ring,
}

struct Index {
    mesh: Mesh,
    cell: f64,
    bins: BTreeMap<[i64; 3], Vec<u32>>,
    boxes: Vec<([f64; 3], [f64; 3])>,
    walk: Walk,
    bound: bool,
    /// V6's end of the search and skipping of cubes.
    fine: bool,
    /// V5L's and V6L's rule and bound: the mesh's largest coordinate.
    low: Option<f64>,
}

impl Index {
    /// `offset.rs`'s `Nearest::new`, with each triangle's box kept.
    fn new(mesh: Mesh, cell: f64, walk: Walk, bound: bool, fine: bool, low: Option<f64>) -> Self {
        let mut bins: BTreeMap<[i64; 3], Vec<u32>> = BTreeMap::new();
        let mut boxes = Vec::with_capacity(mesh.triangles.len());
        for (t, tri) in (0_u32..).zip(&mesh.triangles) {
            let p = tri.map(|i| mesh.vertices[i as usize]);
            let lo = [0, 1, 2].map(|a| p[0][a].min(p[1][a]).min(p[2][a]));
            let hi = [0, 1, 2].map(|a| p[0][a].max(p[1][a]).max(p[2][a]));
            boxes.push((lo, hi));
            let (blo, bhi) = (lo.map(|x| bin(x, cell)), hi.map(|x| bin(x, cell)));
            for z in blo[2]..=bhi[2] {
                for y in blo[1]..=bhi[1] {
                    for x in blo[0]..=bhi[0] {
                        bins.entry([x, y, z]).or_default().push(t);
                    }
                }
            }
        }
        Self { mesh, cell, bins, boxes, walk, bound, fine, low }
    }

    /// `offset.rs`'s `Nearest::nearest`, its walk and its test per triangle as chosen; the
    /// triangles tested are added to `tested`.
    fn nearest(&self, p: [f64; 3], cap: f64, tested: &mut u64) -> (f64, Option<[f64; 3]>) {
        let mut foot = None;
        let mut best_t: Option<u32> = None;
        // Whether what lies at a computed squared gap may be skipped.
        let far = |gap: f64, best: f64| match self.low {
            Some(m) => lower(gap, m) > best,
            None => gap >= best,
        };
        let home = p.map(|x| bin(x, self.cell));
        let mut best = cap * cap;
        let rings = (cap / self.cell).ceil() + 1.0;
        let mut ring = 0_i64;
        while (ring as f64) <= rings {
            for z in -ring..=ring {
                for y in -ring..=ring {
                    let face = z.abs() == ring || y.abs() == ring;
                    let mut x = -ring;
                    while x <= ring {
                        let on = x.abs().max(y.abs()).max(z.abs()) == ring;
                        let next = if self.walk == Walk::Ring && !face && x == -ring {
                            ring
                        } else {
                            x + 1
                        };
                        let key = [home[0] + x, home[1] + y, home[2] + z];
                        let near = !self.fine || {
                            let gap = [0, 1, 2].map(|a| {
                                let (lo, hi) = (key[a] as f64 * self.cell, (key[a] + 1) as f64 * self.cell);
                                (lo - p[a]).max(p[a] - hi).max(0.0)
                            });
                            !far(dot(gap, gap), best)
                        };
                        if on && near {
                            if let Some(ts) = self.bins.get(&key) {
                                for &t in ts {
                                    if self.bound {
                                        let (lo, hi) = self.boxes[t as usize];
                                        let gap = [0, 1, 2].map(|a| (lo[a] - p[a]).max(p[a] - hi[a]).max(0.0));
                                        if far(dot(gap, gap), best) {
                                            continue;
                                        }
                                    }
                                    *tested += 1;
                                    let [a, b, c] = self.mesh.triangles[t as usize]
                                        .map(|i| self.mesh.vertices[i as usize]);
                                    let (squared, q) = triangle(p, a, b, c);
                                    let takes = match self.low {
                                        Some(_) => better(squared, t, best, best_t),
                                        None => squared < best,
                                    };
                                    if takes {
                                        best = squared;
                                        foot = Some(q);
                                        best_t = Some(t);
                                    }
                                }
                            }
                        }
                        x = next;
                    }
                }
            }
            if self.fine {
                // The squared distance from p to the outside of the cubes searched.
                let out = [0, 1, 2]
                    .map(|a| {
                        let (lo, hi) = ((home[a] - ring) as f64 * self.cell, (home[a] + ring + 1) as f64 * self.cell);
                        (p[a] - lo).min(hi - p[a])
                    })
                    .into_iter()
                    .fold(f64::INFINITY, f64::min);
                let done = match self.low {
                    Some(m) => lower(out * out, m) > best,
                    None => best <= out * out,
                };
                if done {
                    break;
                }
            } else if best.sqrt() <= ring as f64 * self.cell {
                break;
            }
            ring += 1;
        }
        (best.sqrt(), foot)
    }

    /// The cubes holding a triangle, and the triangles held counted once a cube.
    fn size(&self) -> (usize, usize) {
        (self.bins.len(), self.bins.values().map(Vec::len).sum())
    }
}

/// V5: a tree of the triangles' boxes, split at the median of their centres along the
/// longest side of a node's box, at most 4 triangles a leaf; searched nearer child first,
/// a node skipped when the squared distance to its box is not below the best.
struct Bvh {
    nodes: Vec<BvhNode>,
    order: Vec<u32>,
}

struct BvhNode {
    lo: [f64; 3],
    hi: [f64; 3],
    /// A leaf's run of `order`, or an inner node's two children.
    kind: BvhKind,
}

enum BvhKind {
    Leaf(usize, usize),
    Inner(usize, usize),
}

fn box_gap(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> f64 {
    let gap = [0, 1, 2].map(|a| (lo[a] - p[a]).max(p[a] - hi[a]).max(0.0));
    dot(gap, gap)
}

impl Bvh {
    fn new(mesh: &Mesh) -> Self {
        let boxes: Vec<([f64; 3], [f64; 3])> = mesh
            .triangles
            .iter()
            .map(|tri| {
                let p = tri.map(|i| mesh.vertices[i as usize]);
                (
                    [0, 1, 2].map(|a| p[0][a].min(p[1][a]).min(p[2][a])),
                    [0, 1, 2].map(|a| p[0][a].max(p[1][a]).max(p[2][a])),
                )
            })
            .collect();
        let mut order: Vec<u32> = (0..mesh.triangles.len() as u32).collect();
        let mut nodes = Vec::new();
        Self::build(&boxes, &mut order, 0, mesh.triangles.len(), &mut nodes);
        Self { nodes, order }
    }

    fn build(boxes: &[([f64; 3], [f64; 3])], order: &mut [u32], start: usize, end: usize, nodes: &mut Vec<BvhNode>) -> usize {
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for &t in &order[start..end] {
            let (l, h) = boxes[t as usize];
            lo = [0, 1, 2].map(|a| lo[a].min(l[a]));
            hi = [0, 1, 2].map(|a| hi[a].max(h[a]));
        }
        let at = nodes.len();
        nodes.push(BvhNode { lo, hi, kind: BvhKind::Leaf(start, end) });
        if end - start <= 4 {
            return at;
        }
        let axis = (0..3).max_by(|&a, &b| (hi[a] - lo[a]).total_cmp(&(hi[b] - lo[b]))).unwrap_or(0);
        let centre = |t: u32| boxes[t as usize].0[axis] + boxes[t as usize].1[axis];
        order[start..end].sort_by(|&a, &b| centre(a).total_cmp(&centre(b)).then(a.cmp(&b)));
        let mid = start + (end - start) / 2;
        let left = Self::build(boxes, order, start, mid, nodes);
        let right = Self::build(boxes, order, mid, end, nodes);
        nodes[at].kind = BvhKind::Inner(left, right);
        at
    }

    fn nearest(&self, mesh: &Mesh, p: [f64; 3], cap: f64, low: Option<f64>, tested: &mut u64) -> (f64, Option<[f64; 3]>) {
        let (mut best, mut foot, mut best_t) = (cap * cap, None, None::<u32>);
        let mut stack = vec![0_usize];
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            let gap = box_gap(p, node.lo, node.hi);
            let skip = match low {
                Some(m) => lower(gap, m) > best,
                None => gap >= best,
            };
            if skip {
                continue;
            }
            match node.kind {
                BvhKind::Leaf(start, end) => {
                    for &t in &self.order[start..end] {
                        *tested += 1;
                        let [a, b, c] = mesh.triangles[t as usize].map(|i| mesh.vertices[i as usize]);
                        let (squared, q) = triangle(p, a, b, c);
                        let takes = match low {
                            Some(_) => better(squared, t, best, best_t),
                            None => squared < best,
                        };
                        if takes {
                            best = squared;
                            foot = Some(q);
                            best_t = Some(t);
                        }
                    }
                }
                BvhKind::Inner(left, right) => {
                    let (l, r) = (&self.nodes[left], &self.nodes[right]);
                    // The nearer last, so that it is searched first.
                    if box_gap(p, l.lo, l.hi) <= box_gap(p, r.lo, r.hi) {
                        stack.extend([right, left]);
                    } else {
                        stack.extend([left, right]);
                    }
                }
            }
        }
        (best.sqrt(), foot)
    }
}

/// A solid, its voxel and the reach a shell of it asks its points at (its wall and band).
fn case(name: &str) -> Result<(Graph, stampino_param::NodeId, f64, f64), BoxError> {
    let mut g = Graph::new();
    Ok(match name {
        "box-1" => (g.clone(), cuboid(&mut g, [100.0, 100.0, 100.0])?, 1.0, 1.0 + 3.0),
        "box-100" => (g.clone(), cuboid(&mut g, [100.0, 100.0, 100.0])?, 1.0, 100.0 + 3.0),
        "row-100" => {
            let c = cuboid(&mut g, [2.0, 2.0, 2.0])?;
            let row = g.add(Node::LinearPattern(LinearPattern::new(c, [3.0, 0.0, 0.0], 100.0)))?;
            (g.clone(), row, 0.25, 0.5 + 0.75)
        }
        "cylinder" => {
            let c = g.add(Node::Cylinder(Cylinder::new(30.0, -20.0, 20.0)))?;
            (g.clone(), c, 0.5, 2.0 + 1.5)
        }
        _ => return Err(format!("no case {name}").into()),
    })
    .map(|(_, root, h, reach)| (g, root, h, reach))
}

fn main() -> Result<(), BoxError> {
    let name = std::env::args().nth(1).ok_or("usage: nearest-search <case>")?;
    let (graph, root, h, reach) = case(&name)?;
    let sdf = evaluate(&graph, root, &Settings::new(h, Settings::DEFAULT_BAND, Unit::Millimetre)?)?;
    let mesh = surface_nets(&sdf)?;
    let t = sdf.grid.topology();
    let world = |v: [f64; 3]| -> [f64; 3] {
        let [x, y, z] = v.map(|i| i + 0.5);
        sdf.meta.transform.map(|[a, b, c, d]| a * x + b * y + c * z + d)
    };
    // The wall's points: every leaf voxel inside; the crossings': near the surface, at
    // sevenths of a voxel along x.
    // Each point with whether it is its leaf's first, where V4 starts afresh.
    let (mut wall, mut near) = (Vec::new(), Vec::new());
    for n in t.leaf_numbers() {
        let (mut first_wall, mut first_near) = (true, true);
        for (v, value) in t.leaf_voxels(n)?.zip(sdf.grid.field().leaf(t, n)?.iter()) {
            let v = v.map(f64::from);
            if *value < 0.0 {
                wall.push((world(v), first_wall));
                first_wall = false;
            }
            if value.abs() < h as f32 {
                for k in 1..7 {
                    near.push((world([v[0] + f64::from(k) / 7.0, v[1], v[2]]), first_near));
                    first_near = false;
                }
            }
        }
    }
    println!(
        "{name}: h {h}, reach {reach}, {} triangles, {} wall points, {} near points",
        mesh.triangles.len(),
        wall.len(),
        near.len()
    );
    let leaf = LEAF_EDGE * h;
    // The mesh's largest coordinate, for `lower`.
    let m = mesh.vertices.iter().flatten().fold(0.0_f64, |m, x| m.max(x.abs()));
    let only: Vec<String> = std::env::args().skip(2).collect();
    if only.first().is_some_and(|o| o == "oracle") {
        return oracle(&mesh, leaf, m, reach, &wall, &near);
    }
    let variants = [
        ("V0 8h", leaf, Walk::Whole, false, false, false, false),
        ("V1 8h", leaf, Walk::Ring, false, false, false, false),
        ("V2 8h", leaf, Walk::Ring, true, false, false, false),
        ("V3 4h", 4.0 * h, Walk::Ring, true, false, false, false),
        ("V3 2h", 2.0 * h, Walk::Ring, true, false, false, false),
        ("V3 h", h, Walk::Ring, true, false, false, false),
        ("V4 8h", leaf, Walk::Ring, true, true, false, false),
        ("V5 bvh", leaf, Walk::Ring, true, false, false, false),
        ("V6 8h", leaf, Walk::Ring, true, false, true, false),
        ("V6 4h", 4.0 * h, Walk::Ring, true, false, true, false),
        ("V6 2h", 2.0 * h, Walk::Ring, true, false, true, false),
        ("V5L bvh", leaf, Walk::Ring, true, false, false, true),
        ("V6L 8h", leaf, Walk::Ring, true, false, true, true),
    ];
    for (set, points) in [("wall", &wall), ("near", &near)] {
        let mut base: Vec<(u64, Option<[u64; 3]>)> = Vec::new();
        let mut by_rule: Vec<(u64, Option<[u64; 3]>)> = Vec::new();
        for (label, cell, walk, bound, warm, fine, low) in variants {
            if !only.is_empty() && !label.starts_with("V0") && !only.iter().any(|o| label.starts_with(o.as_str())) {
                continue;
            }
            let index = Index::new(mesh.clone(), cell, walk, bound, fine, low.then_some(m));
            let (cubes, held) = index.size();
            let tree = label.starts_with("V5").then(|| Bvh::new(&mesh));
            let mut last: Option<([f64; 3], f64)> = None;
            let (mut tested, start) = (0_u64, Instant::now());
            let mut got: Vec<(u64, Option<[u64; 3]>)> = Vec::with_capacity(points.len());
            for &(p, first) in points.iter() {
                if start.elapsed().as_secs_f64() > LIMIT {
                    break;
                }
                if first {
                    last = None;
                }
                let cap = match last {
                    Some((q, d0)) if warm && d0 < reach => {
                        let moved = dot(sub(p, q), sub(p, q)).sqrt();
                        ((d0 + moved) * (1.0 + 1e-9)).min(reach)
                    }
                    _ => reach,
                };
                let (d, q) = match &tree {
                    Some(tree) => tree.nearest(&mesh, p, cap, low.then_some(m), &mut tested),
                    None => index.nearest(p, cap, &mut tested),
                };
                // A search within less than the reach that finds nothing would answer the
                // smaller reach: the bound says it cannot, and the comparison would show it.
                let d = if q.is_none() { reach } else { d };
                last = Some((p, d));
                got.push((d.to_bits(), q.map(|q| q.map(f64::to_bits))));
            }
            let took = start.elapsed().as_secs_f64();
            if base.is_empty() {
                base = got.clone();
            }
            let compared = got.len().min(base.len());
            let distances = got.iter().zip(&base).filter(|(a, b)| a.0 != b.0).count();
            let feet = got.iter().zip(&base).filter(|(a, b)| a.1 != b.1).count();
            // How far a foot unlike V0's lies from V0's, and how far the direction from it,
            // a shell's inner normal, turns, in degrees.
            let (mut apart, mut turned) = (0.0_f64, 0.0_f64);
            for ((&(p, _), a), b) in points.iter().zip(&got).zip(&base) {
                if let (Some(qa), Some(qb)) = (a.1, b.1) {
                    if qa != qb {
                        let (qa, qb) = (qa.map(f64::from_bits), qb.map(f64::from_bits));
                        apart = apart.max(dot(sub(qa, qb), sub(qa, qb)).sqrt());
                        let (na, nb) = (sub(p, qa), sub(p, qb));
                        let cos = dot(na, nb) / (dot(na, na) * dot(nb, nb)).sqrt();
                        turned = turned.max(cos.clamp(-1.0, 1.0).acos().to_degrees());
                    }
                }
            }
            println!(
                "  {set} {label}: {took:.2} s for {} of {} points, {:.0} triangles a search; of {compared} compared, {distances} distances and {feet} feet unlike V0's, {apart:.3e} apart at most, the normal turned {turned:.3e}° at most; {cubes} cubes holding {held} triangles",
                got.len(),
                points.len(),
                tested as f64 / got.len().max(1) as f64
            );
            // V5L and V6L answer one rule: they must agree on every point either reached.
            if low {
                if by_rule.is_empty() {
                    by_rule = got.clone();
                } else {
                    let unlike = got.iter().zip(&by_rule).filter(|(a, b)| a != b).count();
                    let both = got.len().min(by_rule.len());
                    println!("  {set} {label} against V5L: {unlike} of {both} answers unlike");
                }
            }
        }
    }
    Ok(())
}

/// The plane's unit normal of triangle `t`.
fn plane(mesh: &Mesh, t: u32) -> [f64; 3] {
    let [a, b, c] = mesh.triangles[t as usize].map(|i| mesh.vertices[i as usize]);
    let (u, v) = (sub(b, a), sub(c, a));
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let l = dot(n, n).sqrt();
    n.map(|x| x / l)
}

/// V0, V5L and V6L against a brute force over every triangle under the rule, on blocks of
/// 50 consecutive points spread over each set, about 5000 points a set.
fn oracle(mesh: &Mesh, leaf: f64, m: f64, reach: f64, wall: &[([f64; 3], bool)], near: &[([f64; 3], bool)]) -> Result<(), BoxError> {
    let v0 = Index::new(mesh.clone(), leaf, Walk::Whole, false, false, None);
    let v6l = Index::new(mesh.clone(), leaf, Walk::Ring, true, true, Some(m));
    let tree = Bvh::new(mesh);
    let mut tested = 0_u64;
    for (set, points) in [("wall", wall), ("near", near)] {
        let every = (points.len() / 100).max(50);
        let chosen: Vec<[f64; 3]> = points
            .iter()
            .enumerate()
            .filter(|(i, _)| i % every < 50)
            .map(|(_, (p, _))| *p)
            .collect();
        let (mut unlike_v0, mut unlike_v5l, mut unlike_v6l) = ((0, 0), (0, 0), (0, 0));
        let (mut tied, mut strays, mut strays_at_min, mut nan) = (0_usize, 0_u64, 0_usize, 0_u64);
        // Consecutive tied points taking triangles of one plane, by V0's choice and the rule's.
        let (mut pairs, mut same_v0, mut same_rule) = (0_usize, 0_usize, 0_usize);
        let mut last: Option<(usize, [f64; 3], [f64; 3])> = None;
        for (i, &p) in chosen.iter().enumerate() {
            let (mut best, mut best_t, mut foot) = (reach * reach, None::<u32>, None);
            let mut all = Vec::with_capacity(mesh.triangles.len());
            for (t, tri) in (0_u32..).zip(&mesh.triangles) {
                let [a, b, c] = tri.map(|k| mesh.vertices[k as usize]);
                let (squared, q) = triangle(p, a, b, c);
                if squared.is_nan() {
                    nan += 1;
                }
                let stray = straying(p, a, b, c);
                strays += u64::from(stray);
                all.push((squared, q, stray));
                if squared < best {
                    (best, best_t, foot) = (squared, Some(t), Some(q));
                }
            }
            let want = (best.sqrt().to_bits(), foot.map(|q: [f64; 3]| q.map(f64::to_bits)));
            let mins: Vec<u32> = (0_u32..).zip(&all).filter(|(_, x)| best_t.is_some() && x.0 == best).map(|(t, _)| t).collect();
            strays_at_min += mins.iter().filter(|t| all[**t as usize].2).count();
            let check = |got: (f64, Option<[f64; 3]>), unlike: &mut (usize, usize)| {
                let got = (got.0.to_bits(), got.1.map(|q| q.map(f64::to_bits)));
                unlike.0 += usize::from(got.0 != want.0);
                unlike.1 += usize::from(got.1 != want.1);
                got
            };
            let by_v0 = check(v0.nearest(p, reach, &mut tested), &mut unlike_v0);
            check(tree.nearest(mesh, p, reach, Some(m), &mut tested), &mut unlike_v5l);
            check(v6l.nearest(p, reach, &mut tested), &mut unlike_v6l);
            if mins.len() >= 2 {
                tied += 1;
                // V0's triangle among those as near, by its foot.
                let v0_t = mins.iter().copied().find(|t| Some(all[*t as usize].1.map(f64::to_bits)) == by_v0.1);
                if let (Some(v0_t), Some(rule_t)) = (v0_t, best_t) {
                    let (n0, nr) = (plane(mesh, v0_t), plane(mesh, rule_t));
                    if let Some((j, l0, lr)) = last {
                        if j + 1 == i {
                            pairs += 1;
                            same_v0 += usize::from(dot(n0, l0).abs() >= 0.999);
                            same_rule += usize::from(dot(nr, lr).abs() >= 0.999);
                        }
                    }
                    last = Some((i, n0, nr));
                }
            }
        }
        println!(
            "  {set} oracle: {} points; unlike the brute force (distances, feet): V0 {unlike_v0:?}, V5L {unlike_v5l:?}, V6L {unlike_v6l:?}; {tied} points with triangles as near; consecutive tied pairs {pairs}, of one plane by V0's choice {same_v0}, by the rule's {same_rule}; face branch off its triangle {strays} times, {strays_at_min} at the nearest; NaN distances {nan}",
            chosen.len()
        );
    }
    Ok(())
}
