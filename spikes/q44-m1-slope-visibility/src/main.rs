//! Q44: M1's parts' slope (ADR-0056) and visibility (ADR-0057) against a reference worked out
//! apart from the code, at the voxel ADR-0058 set, and what a test of each takes.
//!
//! **The reference** is arris's tessellation of the B-rep `stampo-brep` builds (the impeller
//! fused, the casing one solid, as Q41's), asked for its corners (`MeshRequest::with_corners`):
//! each triangle's corners carry the surface's own outward normal there.
//!
//! - **Slope**: each triangle's area, split in three, stands at its corners' normals; the
//!   area by angle with d, F_ref(θ), is set against the product's, `area_between` over
//!   `Visibility::facets`, by Q40's measures: sup over angles of |F − F_ref| / A_ref, and
//!   the same allowing a shift of 1° (levy1°).
//! - **Visibility**: each facet sorted as Q14's reference sorts it, the closed form's SDF
//!   replaced by the distance to the reference's triangles, signed by the ray's crossings of
//!   them: **back** where the reference's normal (its corners' normals at the nearest point,
//!   weighted by place) at the facet and at the six points a voxel from it all face away from
//!   d by more than 1°, **grazing** where they neither all face towards d by more than 1° nor
//!   all away; else the ray is traced with μ one voxel, **blocked** where it goes deeper than
//!   μ, **visible** where it reaches μ from the surface without going inside and stays
//!   farther than μ after, else **marginal**. Two of Q14's choices are taken to within the
//!   reference's coarser chord, as finely as it tells: at each of the seven points the
//!   normals of every triangle within the chord of the nearest, and a ray dipping inside by
//!   no more than the chord before it reaches μ not taken into the solid (Q14 took 10⁻³ of
//!   a voxel, its closed forms exact). The sample reaching μ ends the first phase and is in
//!   neither's minimum. All three were mended after the first run on the casing (REPORT.md).
//!
//! Its error, by two chords, a twentieth and a fortieth of the voxel: the two F_ref's sup
//! apart, and the area of facets the two sort differently, which is then marginal. On Q14's
//! spool at 1/50 the reference is set against Q14's own, the closed form traced
//! (`spool` mode): no facet visible by one and blocked or back by the other.
//!
//! The product's facets and `seen`, at the voxel asked, the part on the lattice and moved off
//! it by `OFF` of a voxel, the reference moved with it; the process's CPU (getrusage) around
//! the product's work alone.
//!
//! Usage: `q44-m1-slope-visibility <part> <h>` or `q44-m1-slope-visibility spool`.

use std::time::Instant;

use stampo::{Facet, Settings, Visibility, area_between, evaluate};
use stampo_brep::arris::Control;
use stampo_brep::arris::mesh::{MeshRequest, tessellate_with};
use stampo_param::{Cylinder, Graph, Node, NodeId, Representation, Transform, Union, Unit};

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type V3 = [f64; 3];

/// The move off the lattice, in voxels, the tests' own.
const OFF: V3 = [0.0371, 0.0529, 0.0613];
/// A facet within this angle of edge-on is grazing (Q14).
const GRAZING_DEG: f64 = 1.0;
/// The trace's step floor, in voxels (Q14's coarser).
const FLOOR: f64 = 1.0 / 64.0;
/// The reference's two chords, as fractions of the voxel.
const CHORDS: [f64; 2] = [1.0 / 20.0, 1.0 / 40.0];
/// The rule (the plan, approved 2026-12-19): the casing's levy1° at most ADR-0056's figure
/// for the shapes but the torus at 1/50; none hidden read seen and at most ADR-0057's
/// `2e-3` of the area read hidden that is visible; the casing's product work at most half of
/// a test's 80 s of CPU.
const RULE_LEVY: f64 = 7.026e-3;
const RULE_HIDDEN: f64 = 2e-3;
const RULE_CPU: f64 = 40.0;
/// The most of the reference's own error the rule accepts: a tenth of each bound.
const REF_LEVY: f64 = RULE_LEVY / 10.0;
const REF_CLASS: f64 = RULE_HIDDEN / 10.0;
/// The rule as amended by the owner after measuring (2026-12-19): on the lattice the
/// casing's levy1° at most 2.4·10⁻², its worst there, 1.1641·10⁻², within half of it, off
/// it still `RULE_LEVY`; the reference's chords sorting at most half of `RULE_HIDDEN`
/// differently, the product's worst wrongly hidden with it within that bound.
const AMENDED_LEVY_ON: f64 = 2.4e-2;
const AMENDED_REF_CLASS: f64 = RULE_HIDDEN / 2.0;
/// Q41's areas by arris's quadrature (its OUTPUT.txt, "as is").
const Q41_AREAS: [(&str, f64); 2] =
    [("volute", 28970.952652268), ("radial_impeller", 15494.669580159)];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}
fn unit(a: V3) -> V3 {
    scale(a, 1.0 / norm(a))
}
fn angle_deg(n: V3, d: V3) -> f64 {
    norm(cross(n, d)).atan2(dot(n, d)).to_degrees()
}

fn cpu() -> f64 {
    // SAFETY: getrusage writes the struct it is given and reads nothing else.
    let mut u: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) };
    let s = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 * 1e-6;
    s(u.ru_utime) + s(u.ru_stime)
}

// ---------------------------------------------------------------- the reference's mesh

struct BNode {
    lo: V3,
    hi: V3,
    /// A leaf's first index into `order` and its count; an inner node's children.
    a: usize,
    b: usize,
    leaf: bool,
}

/// The reference's triangles, their corners' outward normals, and a hierarchy over them.
struct RefMesh {
    tri: Vec<[V3; 3]>,
    nrm: Vec<[V3; 3]>,
    order: Vec<usize>,
    nodes: Vec<BNode>,
    lo: V3,
    hi: V3,
}

fn tri_box(t: &[V3; 3]) -> (V3, V3) {
    let mut lo = t[0];
    let mut hi = t[0];
    for p in &t[1..] {
        for a in 0..3 {
            lo[a] = lo[a].min(p[a]);
            hi[a] = hi[a].max(p[a]);
        }
    }
    (lo, hi)
}

impl RefMesh {
    fn new(tri: Vec<[V3; 3]>, nrm: Vec<[V3; 3]>) -> Self {
        let mut m = RefMesh {
            order: (0..tri.len()).collect(),
            tri,
            nrm,
            nodes: Vec::new(),
            lo: [f64::INFINITY; 3],
            hi: [f64::NEG_INFINITY; 3],
        };
        let n = m.tri.len();
        m.build(0, n);
        m.lo = m.nodes[0].lo;
        m.hi = m.nodes[0].hi;
        m
    }

    /// Median splits on the longest axis of the centroids, four triangles to a leaf.
    fn build(&mut self, start: usize, end: usize) -> usize {
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        let (mut clo, mut chi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for &i in &self.order[start..end] {
            let (l, h) = tri_box(&self.tri[i]);
            let c = scale(add(add(self.tri[i][0], self.tri[i][1]), self.tri[i][2]), 1.0 / 3.0);
            for a in 0..3 {
                lo[a] = lo[a].min(l[a]);
                hi[a] = hi[a].max(h[a]);
                clo[a] = clo[a].min(c[a]);
                chi[a] = chi[a].max(c[a]);
            }
        }
        let id = self.nodes.len();
        self.nodes.push(BNode { lo, hi, a: start, b: end - start, leaf: true });
        if end - start <= 4 {
            return id;
        }
        let axis = (0..3).max_by(|&x, &y| (chi[x] - clo[x]).total_cmp(&(chi[y] - clo[y]))).unwrap_or(0);
        let mid = (start + end) / 2;
        let tri = &self.tri;
        let key = |i: usize| tri[i][0][axis] + tri[i][1][axis] + tri[i][2][axis];
        self.order[start..end].select_nth_unstable_by(mid - start, |&x, &y| key(x).total_cmp(&key(y)));
        let left = self.build(start, mid);
        let right = self.build(mid, end);
        self.nodes[id] = BNode { lo, hi, a: left, b: right, leaf: false };
        id
    }

    /// The nearest point of the mesh to `p`: its squared distance, triangle and weights.
    fn nearest(&self, p: V3) -> (f64, usize, V3) {
        let mut best = (f64::INFINITY, 0, [1.0, 0.0, 0.0]);
        let mut stack = vec![0usize];
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if box_dist2(p, node.lo, node.hi) >= best.0 {
                continue;
            }
            if node.leaf {
                for &i in &self.order[node.a..node.a + node.b] {
                    let (q, w) = closest_on_triangle(p, &self.tri[i]);
                    let d = sub(p, q);
                    let d2 = dot(d, d);
                    if d2 < best.0 {
                        best = (d2, i, w);
                    }
                }
            } else {
                let (l, r) = (node.a, node.b);
                let dl = box_dist2(p, self.nodes[l].lo, self.nodes[l].hi);
                let dr = box_dist2(p, self.nodes[r].lo, self.nodes[r].hi);
                if dl < dr {
                    stack.push(r);
                    stack.push(l);
                } else {
                    stack.push(l);
                    stack.push(r);
                }
            }
        }
        best
    }

    /// The reference's unit normals at the points of every triangle within `slack` of the
    /// nearest's distance from `p`: both faces' where `p` is as near an edge's two sides as
    /// the reference can tell.
    fn normals_near(&self, p: V3, slack: f64) -> Vec<V3> {
        let near = self.nearest(p).0.sqrt() + slack;
        let reach = near * near;
        let mut out = Vec::new();
        let mut stack = vec![0usize];
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if box_dist2(p, node.lo, node.hi) > reach {
                continue;
            }
            if node.leaf {
                for &i in &self.order[node.a..node.a + node.b] {
                    let (q, w) = closest_on_triangle(p, &self.tri[i]);
                    let d = sub(p, q);
                    if dot(d, d) <= reach {
                        let n = self.nrm[i];
                        out.push(unit(add(add(scale(n[0], w[0]), scale(n[1], w[1])), scale(n[2], w[2]))));
                    }
                }
            } else {
                stack.push(node.a);
                stack.push(node.b);
            }
        }
        out
    }

    /// The reference's unit normal at the mesh's point nearest `p`.
    fn normal_near(&self, p: V3) -> V3 {
        let (_, i, w) = self.nearest(p);
        let n = self.nrm[i];
        unit(add(add(scale(n[0], w[0]), scale(n[1], w[1])), scale(n[2], w[2])))
    }

    /// Every crossing of the ray `o + t d`, t > 0: its t and whether it enters the solid, by
    /// the triangle's corners' outward normals; crossings within `merge` of each other alike
    /// in direction are one (a ray through an edge or a vertex).
    fn crossings(&self, o: V3, d: V3, merge: f64) -> Vec<(f64, bool)> {
        let inv = d.map(|x| 1.0 / x);
        let mut hits = Vec::new();
        let mut stack = vec![0usize];
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n];
            if !ray_box(o, inv, node.lo, node.hi) {
                continue;
            }
            if node.leaf {
                for &i in &self.order[node.a..node.a + node.b] {
                    if let Some(t) = ray_triangle(o, d, &self.tri[i]) {
                        let m = add(add(self.nrm[i][0], self.nrm[i][1]), self.nrm[i][2]);
                        hits.push((t, dot(m, d) < 0.0));
                    }
                }
            } else {
                stack.push(node.a);
                stack.push(node.b);
            }
        }
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out: Vec<(f64, bool)> = Vec::with_capacity(hits.len());
        for h in hits {
            if let Some(last) = out.last() {
                if h.0 - last.0 < merge && h.1 == last.1 {
                    continue;
                }
            }
            out.push(h);
        }
        out
    }

    fn area(&self) -> f64 {
        self.tri.iter().map(|t| 0.5 * norm(cross(sub(t[1], t[0]), sub(t[2], t[0])))).sum()
    }
}

fn box_dist2(p: V3, lo: V3, hi: V3) -> f64 {
    let mut s = 0.0;
    for a in 0..3 {
        let d = (lo[a] - p[a]).max(0.0).max(p[a] - hi[a]);
        s += d * d;
    }
    s
}

fn ray_box(o: V3, inv: V3, lo: V3, hi: V3) -> bool {
    let (mut t0, mut t1) = (0.0_f64, f64::INFINITY);
    for a in 0..3 {
        let (mut ta, mut tb) = ((lo[a] - o[a]) * inv[a], (hi[a] - o[a]) * inv[a]);
        if ta > tb {
            std::mem::swap(&mut ta, &mut tb);
        }
        if ta.is_nan() || tb.is_nan() {
            if o[a] < lo[a] || o[a] > hi[a] {
                return false;
            }
            continue;
        }
        t0 = t0.max(ta);
        t1 = t1.min(tb);
    }
    t0 <= t1
}

/// The t > 0 at which the ray meets the triangle (Möller–Trumbore), edges included.
fn ray_triangle(o: V3, d: V3, t: &[V3; 3]) -> Option<f64> {
    let e1 = sub(t[1], t[0]);
    let e2 = sub(t[2], t[0]);
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-300 {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub(o, t[0]);
    let u = dot(s, p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(s, e1);
    let v = dot(d, q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let tt = dot(e2, q) * inv;
    (tt > 0.0).then_some(tt)
}

/// The point of triangle `t` nearest `p` and its weights on the corners (Ericson's
/// region tests).
fn closest_on_triangle(p: V3, t: &[V3; 3]) -> (V3, V3) {
    let (a, b, c) = (t[0], t[1], t[2]);
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return (a, [1.0, 0.0, 0.0]);
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return (b, [0.0, 1.0, 0.0]);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return (add(a, scale(ab, v)), [1.0 - v, v, 0.0]);
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return (c, [0.0, 0.0, 1.0]);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return (add(a, scale(ac, w)), [1.0 - w, 0.0, w]);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (add(b, scale(sub(c, b), w)), [0.0, 1.0 - w, w]);
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    (add(a, add(scale(ab, v), scale(ac, w))), [1.0 - v - w, v, w])
}

/// The B-rep of `g` at `root`, fused, tessellated at `chord` with its corners, moved by
/// `moved`.
fn reference_mesh(g: &Graph, root: NodeId, chord: f64, moved: V3) -> Result<RefMesh, BoxError> {
    let Representation::Brep(shape) = g.representation(root)? else { return Err("no B-rep".into()) };
    let built = stampo_brep::brep(&shape)?;
    let fused = if built.bodies().len() > 1 { built.fused()? } else { built };
    let (mut tri, mut nrm) = (Vec::new(), Vec::new());
    let request = MeshRequest::new(chord).with_corners();
    for &body in fused.bodies() {
        let mesh = tessellate_with(fused.model(), body, &request, &Control::NONE)?;
        println!(
            "  reference body: of {} bodies, {} triangles, closed {}, signed volume {:?}",
            fused.bodies().len(),
            mesh.triangles().len(),
            mesh.is_closed(),
            mesh.signed_volume()
        );
        let corners = mesh.corners().ok_or("no corners")?;
        for t in corners.triangles() {
            let c = t.map(|i| i as usize);
            tri.push(c.map(|i| add(mesh.positions()[corners.positions()[i] as usize], moved)));
            nrm.push(c.map(|i| corners.normals()[i]));
        }
    }
    Ok(RefMesh::new(tri, nrm))
}

// ---------------------------------------------------------------- the area by angle

/// The cumulative area by angle, degrees: sorted angles and their running sums (Q40's).
struct Cumulative {
    angles: Vec<f64>,
    sums: Vec<f64>,
}

impl Cumulative {
    fn new(mut pairs: Vec<(f64, f64)>) -> Self {
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut s = 0.0;
        let mut sums = Vec::with_capacity(pairs.len());
        for p in &pairs {
            s += p.1;
            sums.push(s);
        }
        Self { angles: pairs.iter().map(|p| p.0).collect(), sums }
    }
    fn at(&self, theta: f64) -> f64 {
        let k = self.angles.partition_point(|&a| a <= theta);
        if k == 0 { 0.0 } else { self.sums[k - 1] }
    }
    fn total(&self) -> f64 {
        self.sums.last().copied().unwrap_or(0.0)
    }
}

/// The reference's area by angle with `d`: each triangle's third at each corner's normal.
fn reference_cumulative(m: &RefMesh, d: V3) -> Cumulative {
    let mut pairs = Vec::with_capacity(3 * m.tri.len());
    for (t, n) in m.tri.iter().zip(&m.nrm) {
        let a = 0.5 * norm(cross(sub(t[1], t[0]), sub(t[2], t[0]))) / 3.0;
        for c in n {
            pairs.push((angle_deg(*c, d), a));
        }
    }
    Cumulative::new(pairs)
}

/// sup over the angles k + ½° of |F_est − F_ref| / A_ref, and the same allowing a shift of
/// 1° (Q40's levy1°), F_est given at those angles.
fn distribution_error(est: &[f64], rf: &Cumulative) -> (f64, f64) {
    let a = rf.total();
    let (mut sup, mut levy) = (0.0_f64, 0.0_f64);
    for (k, &e) in est.iter().enumerate() {
        let th = k as f64 + 0.5;
        sup = sup.max((e - rf.at(th)).abs() / a);
        let under = rf.at(th - 1.0) - e;
        let over = e - rf.at(th + 1.0);
        levy = levy.max(under.max(over).max(0.0) / a);
    }
    (sup, levy)
}

/// The product's area by angle with `d`, by `area_between`, at the angles k + ½°.
fn product_cumulative(fs: &[Facet], d: V3) -> Result<Vec<f64>, BoxError> {
    let mut out = Vec::with_capacity(180);
    for k in 0..180 {
        let th = (k as f64 + 0.5).to_radians();
        out.push(area_between(fs, d, -1.0, th)?);
    }
    Ok(out)
}

// ---------------------------------------------------------------- the reference's classes

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Class {
    Visible,
    Blocked,
    Back,
    Grazing,
    Marginal,
}

const CLASSES: [Class; 5] = [Class::Visible, Class::Blocked, Class::Back, Class::Grazing, Class::Marginal];

fn hidden(c: Class) -> bool {
    matches!(c, Class::Blocked | Class::Back)
}

/// The offsets a voxel from a point, and the point.
fn seven(h: f64) -> Vec<V3> {
    let mut offsets = vec![[0.0; 3]];
    for i in 0..3 {
        for sg in [1.0, -1.0] {
            let mut o = [0.0; 3];
            o[i] = sg * h;
            offsets.push(o);
        }
    }
    offsets
}

/// Q14's trace of a signed distance `v(t)` along a ray: visible only if it dips no deeper
/// than `dip` before it first reaches μ.
fn trace(v: &mut dyn FnMut(f64) -> f64, mu: f64, h: f64, start: f64, lim: f64, dip: f64) -> Class {
    let mut t = start;
    let (mut phase_a, mut min_a, mut min_b) = (true, f64::INFINITY, f64::INFINITY);
    loop {
        let x = v(t);
        if x < -mu {
            return Class::Blocked;
        }
        // The sample that reaches μ ends the first phase and is in neither: a step lands on
        // μ itself where the distance grows as the ray does, off a plane face, and a ray
        // reaching μ there is not one passing within μ after (the first run's flat faces,
        // read marginal so).
        if phase_a && x >= mu {
            phase_a = false;
        } else if phase_a {
            min_a = min_a.min(x);
        } else {
            min_b = min_b.min(x);
        }
        if t > lim {
            break;
        }
        let to = (x + mu).abs().min(x.abs()).min((x - mu).abs()).min((x - 2.0 * mu).abs());
        t += to.max(FLOOR * h);
    }
    if !phase_a && min_a >= -dip && min_b > mu { Class::Visible } else { Class::Marginal }
}

/// The class of the facet at `p` seen from `d` by the reference mesh, at voxel `h`, to
/// within `slack`, the reference's coarser chord: the normals of every triangle within it of
/// the nearest are taken, and a ray dipping no deeper than it at its start is not taken
/// into the solid (Q14 took 10⁻³ of a voxel, its closed forms exact).
fn classify_mesh(m: &RefMesh, p: V3, d: V3, h: f64, size: f64, slack: f64) -> Class {
    let s = GRAZING_DEG.to_radians().sin();
    let (mut front, mut back) = (true, true);
    for o in seven(h) {
        for n in m.normals_near(add(p, o), slack) {
            let c = dot(n, d);
            front &= c > s;
            back &= c < -s;
        }
    }
    if back {
        return Class::Back;
    }
    if !front {
        return Class::Grazing;
    }
    let mu = h;
    let hits = m.crossings(p, d, 1e-9 * size);
    let start_inside = hits.first().is_some_and(|c| !c.1);
    // Past the mesh's box widened by 2μ along d, the trace ends.
    let lo = sub(m.lo, [2.0 * mu; 3]);
    let hi = add(m.hi, [2.0 * mu; 3]);
    let mut lim = 0.0_f64;
    for a in 0..3 {
        if d[a] != 0.0 {
            let (ta, tb) = ((lo[a] - p[a]) / d[a], (hi[a] - p[a]) / d[a]);
            lim = lim.max(ta.max(tb));
        }
    }
    let mut passed = 0usize;
    let mut v = |t: f64| {
        while passed < hits.len() && hits[passed].0 < t {
            passed += 1;
        }
        let inside = start_inside ^ (passed % 2 == 1);
        let u = m.nearest(add(p, scale(d, t))).0.sqrt();
        if inside { -u } else { u }
    };
    trace(&mut v, mu, h, 1e-9 * size, lim, slack)
}

// ---------------------------------------------------------------- the product

struct Product {
    facets: Vec<Facet>,
    seen: Vec<Vec<bool>>,
    slope: Vec<Vec<f64>>,
    cpu: [f64; 3],
}

/// The product's facets, `seen` from each of `vis`, and the area by angle with each of
/// `slope`, at voxel `h`; the CPU of the SDF and `Visibility::new`, of `seen`, and of the
/// area by angle.
fn product(g: &Graph, root: NodeId, h: f64, vis: &[(&str, V3)], slope: &[(&str, V3)]) -> Result<Product, BoxError> {
    let c0 = cpu();
    let settings = Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(g, root, &settings)?;
    let v = Visibility::new(&sdf)?;
    let c1 = cpu();
    let mut seen = Vec::new();
    for (_, d) in vis {
        seen.push(v.seen(*d)?);
    }
    let c2 = cpu();
    let mut sl = Vec::new();
    for (_, d) in slope {
        sl.push(product_cumulative(v.facets(), *d)?);
    }
    let c3 = cpu();
    Ok(Product { facets: v.facets().to_vec(), seen, slope: sl, cpu: [c1 - c0, c2 - c1, c3 - c2] })
}

fn moved(g: &Graph, root: NodeId, by: V3) -> Result<(Graph, NodeId), BoxError> {
    let mut g = g.clone();
    let root = g.add(Node::Transform(Transform::new(root).moved(by)))?;
    Ok((g, root))
}

fn slope_dirs() -> Vec<(&'static str, V3)> {
    vec![("z", [0.0, 0.0, 1.0]), ("g", unit([1.0, 2.0, 3.0]))]
}

fn vis_dirs() -> Vec<(&'static str, V3)> {
    vec![
        ("+z", [0.0, 0.0, 1.0]),
        ("-z", [0.0, 0.0, -1.0]),
        ("+x", [1.0, 0.0, 0.0]),
        ("g", unit([1.0, 2.0, 3.0])),
    ]
}

/// The area of each class, over the facets' area.
fn class_areas(fs: &[Facet], cs: &[Class]) -> [f64; 5] {
    let total: f64 = fs.iter().map(|f| f.area).sum();
    let mut out = [0.0; 5];
    for (f, c) in fs.iter().zip(cs) {
        let k = CLASSES.iter().position(|x| x == c).unwrap_or(4);
        out[k] += f.area;
    }
    out.map(|a| a / total)
}

fn part(name: &str, h: f64) -> Result<(), BoxError> {
    let path = format!("{}/../../crates/stampo/tests/golden/m1_{name}.json", env!("CARGO_MANIFEST_DIR"));
    let (g, root) = stampo_param::read(&std::fs::read(path)?)?;
    let judged = name == "volute";
    let q41 = Q41_AREAS.iter().find(|a| a.0 == name).map(|a| a.1).ok_or("no Q41 area")?;
    let (vis, slope) = (vis_dirs(), slope_dirs());
    let mut verdict = [true; 4];
    let mut amended = [true; 4];
    let mut worst = [0.0_f64; 4];
    let (mut worst_off_levy, mut worst_differ) = (0.0_f64, 0.0_f64);
    for (place, off) in [("on", [0.0; 3]), ("off", OFF)] {
        let by = off.map(|o| o * h);
        let (gm, rm) = moved(&g, root, by)?;
        let p = product(&gm, rm, h, &vis, &slope)?;
        let total: f64 = p.facets.iter().map(|f| f.area).sum();
        let cpu_all = p.cpu.iter().sum::<f64>();
        println!(
            "{name} h {h} {place}: {} facets, area {total:.6} ({:.4e} from Q41's), product CPU {cpu_all:.1} s (SDF and Visibility::new {:.1} s, seen x{} {:.1} s, area by angle x{} {:.1} s)",
            p.facets.len(),
            (total - q41) / q41,
            p.cpu[0],
            vis.len(),
            p.cpu[1],
            slope.len(),
            p.cpu[2]
        );
        if judged && place == "on" {
            // The test takes both placements; the rule bounds the two together.
            worst[3] = cpu_all;
        } else if judged {
            worst[3] += cpu_all;
        }
        let mut meshes = Vec::new();
        for frac in CHORDS {
            let t = Instant::now();
            let m = reference_mesh(&g, root, frac * h, by)?;
            let a = m.area();
            println!(
                "{name} h {h} {place} reference chord {:.4}: {} triangles, area {a:.6} ({:.4e} from Q41's) ({:.1} s)",
                frac * h,
                m.tri.len(),
                (a - q41) / q41,
                t.elapsed().as_secs_f64()
            );
            meshes.push(m);
        }
        // Each facet's normal against the reference's at its point (Q40's "past 1°"), apart
        // where the reference's normals a voxel around it differ by more than 1° (an edge's
        // strip).
        let (mut past_strip, mut past_off, mut strip) = (0.0, 0.0, 0.0);
        let mut worst_off = 0.0_f64;
        // The area past 1° by the plane z = const its facet lies on, to a micrometre, and
        // the angles from z there, the facets' and the reference's.
        let mut planes: std::collections::BTreeMap<i64, (f64, [f64; 4])> = std::collections::BTreeMap::new();
        for f in &p.facets {
            let n0 = meshes[1].normal_near(f.point);
            let in_strip = seven(h)
                .iter()
                .any(|o| angle_deg(meshes[1].normal_near(add(f.point, *o)), n0) > 1.0);
            let err = angle_deg(f.normal, n0);
            if err > 1.0 {
                let z = [0.0, 0.0, 1.0];
                let e = planes.entry((f.point[2] * 1e6).round() as i64).or_insert((0.0, [180.0, 0.0, 180.0, 0.0]));
                let (a, b) = (angle_deg(f.normal, z), angle_deg(n0, z));
                e.0 += f.area;
                e.1 = [e.1[0].min(a), e.1[1].max(a), e.1[2].min(b), e.1[3].max(b)];
            }
            if in_strip {
                strip += f.area;
                if err > 1.0 {
                    past_strip += f.area;
                }
            } else {
                worst_off = worst_off.max(err);
                if err > 1.0 {
                    past_off += f.area;
                }
            }
        }
        println!(
            "{name} h {h} {place} normals: past 1° off the edges' strip {:.4e}, in it {:.4e}, the strip {:.4e} of the area; off it the worst {worst_off:.4}°",
            past_off / total,
            past_strip / total,
            strip / total
        );
        let past = past_off + past_strip;
        if let Some((z, (a, r))) = planes.iter().max_by(|x, y| x.1.0.total_cmp(&y.1.0)) {
            println!(
                "{name} h {h} {place} past 1°: {:.4e} of the area, {:.4e} of it on the plane z = {:.6}, its facets at {:.2}° to {:.2}° from z where the reference's normals are at {:.2}° to {:.2}°",
                past / total,
                a / past,
                *z as f64 * 1e-6,
                r[0],
                r[1],
                r[2],
                r[3]
            );
        }
        // The slope.
        for ((dn, d), est) in slope.iter().zip(&p.slope) {
            let rf: Vec<Cumulative> = meshes.iter().map(|m| reference_cumulative(m, *d)).collect();
            let at: Vec<f64> = (0..180).map(|k| rf[1].at(k as f64 + 0.5)).collect();
            let (ref_sup, ref_levy) = distribution_error(&at, &rf[0]);
            let (sup, levy) = distribution_error(est, &rf[1]);
            println!(
                "{name} h {h} {place} slope {dn}: levy1° {levy:.4e}, sup {sup:.4e}; the reference's chords apart: sup {ref_sup:.4e}, levy1° {ref_levy:.4e}"
            );
            if judged {
                verdict[0] &= levy <= RULE_LEVY && ref_sup <= REF_LEVY;
                let bound = if place == "on" { AMENDED_LEVY_ON } else { RULE_LEVY };
                amended[0] &= levy <= bound && ref_sup <= REF_LEVY;
                worst[0] = worst[0].max(levy);
                if place == "off" {
                    worst_off_levy = worst_off_levy.max(levy);
                }
            }
        }
        // The visibility.
        for ((dn, d), seen) in vis.iter().zip(&p.seen) {
            let t = Instant::now();
            let size = norm(sub(meshes[0].hi, meshes[0].lo));
            let by_chord: Vec<Vec<Class>> = meshes
                .iter()
                .map(|m| p.facets.iter().map(|f| classify_mesh(m, f.point, *d, h, size, CHORDS[0] * h)).collect())
                .collect();
            let (mut differ, mut against) = (0.0, 0.0);
            let mut cs = Vec::with_capacity(p.facets.len());
            for (i, f) in p.facets.iter().enumerate() {
                let (a, b) = (by_chord[0][i], by_chord[1][i]);
                if (a == Class::Visible && hidden(b)) || (hidden(a) && b == Class::Visible) {
                    against += f.area;
                }
                if a == b {
                    cs.push(a);
                } else {
                    differ += f.area;
                    cs.push(Class::Marginal);
                }
            }
            let (mut wrong_seen, mut wrong_seen_n, mut wrong_hidden) = (0.0, 0usize, 0.0);
            for ((f, c), s) in p.facets.iter().zip(&cs).zip(seen) {
                if hidden(*c) && *s {
                    wrong_seen += f.area;
                    wrong_seen_n += 1;
                }
                if *c == Class::Visible && !*s {
                    wrong_hidden += f.area;
                }
            }
            let ca = class_areas(&p.facets, &cs);
            let seen_area: f64 = p.facets.iter().zip(seen).filter(|x| *x.1).map(|x| x.0.area).sum();
            println!(
                "{name} h {h} {place} seen {dn}: the reference visible {:.4e}, blocked {:.4e}, back {:.4e}, grazing {:.4e}, marginal {:.4e} of the area, its chords sorting {:.4e} differently, {:.4e} visible by one and hidden by the other; read seen {:.4e}; wrongly seen {wrong_seen_n} facets, {:.4e}; wrongly hidden {:.4e} ({:.1} s)",
                ca[0],
                ca[1],
                ca[2],
                ca[3],
                ca[4],
                differ / total,
                against / total,
                seen_area / total,
                wrong_seen / total,
                wrong_hidden / total,
                t.elapsed().as_secs_f64()
            );
            if judged {
                verdict[1] &= wrong_seen_n == 0;
                verdict[2] &= wrong_hidden / total <= RULE_HIDDEN && differ / total <= REF_CLASS;
                amended[2] &= wrong_hidden / total <= RULE_HIDDEN && differ / total <= AMENDED_REF_CLASS;
                worst_differ = worst_differ.max(differ / total);
                worst[1] = worst[1].max(wrong_seen / total);
                worst[2] = worst[2].max(wrong_hidden / total);
            }
        }
    }
    if judged {
        verdict[3] = worst[3] <= RULE_CPU;
        amended[1] = verdict[1];
        amended[3] = verdict[3];
        amended[2] &= worst[2] + worst_differ <= RULE_HIDDEN;
        let said = |m: bool| if m { "met" } else { "NOT MET" };
        println!(
            "{name} h {h} rule as set: slope {} (levy1° at most {:.4e}, the bound {RULE_LEVY:.4e}); none hidden read seen {} (at most {:.4e}); wrongly hidden {} (at most {:.4e}, the bound {RULE_HIDDEN:.0e}; the reference's chords sorting {worst_differ:.4e} differently at most, the bound {REF_CLASS:.0e}); CPU {} ({:.1} s for both placements, the bound {RULE_CPU:.0} s)",
            said(verdict[0]),
            worst[0],
            said(verdict[1]),
            worst[1],
            said(verdict[2]),
            worst[2],
            said(verdict[3]),
            worst[3]
        );
        println!(
            "{name} h {h} rule as amended (the owner, 2026-12-19): slope {} (on the lattice at most {:.4e}, the bound {AMENDED_LEVY_ON:.1e}; off it at most {worst_off_levy:.4e}, the bound {RULE_LEVY:.4e}); none hidden read seen {}; wrongly hidden {} (the reference's chords at most {worst_differ:.4e}, the bound {AMENDED_REF_CLASS:.0e}; with the worst wrongly hidden {:.4e}, the bound {RULE_HIDDEN:.0e}); CPU {}",
            said(amended[0]),
            worst[0],
            said(amended[1]),
            said(amended[2]),
            worst[2] + worst_differ,
            said(amended[3])
        );
    } else {
        println!("{name} h {h}: reported, not judged (the owner, 2026-12-19)");
    }
    Ok(())
}

// ---------------------------------------------------------------- Q14's spool

/// Q14's spool: discs r 1 (z 0–0.3) and r 0.7 (z 1–1.6) on a shaft r 0.35.
const SPOOL: [[f64; 2]; 8] = [
    [0.0, 0.0],
    [1.0, 0.0],
    [1.0, 0.3],
    [0.35, 0.3],
    [0.35, 1.0],
    [0.7, 1.0],
    [0.7, 1.6],
    [0.0, 1.6],
];

/// The SDF of a profile in the (ρ, z) half-plane turned about z (Q14's). Exact.
fn revolution_sdf(profile: &[[f64; 2]], p: V3) -> f64 {
    let rho = p[0].hypot(p[1]);
    let q = [rho, p[2]];
    let n = profile.len();
    let mut best = f64::INFINITY;
    let mut inside = false;
    for i in 0..n {
        let a = profile[i];
        let b = profile[(i + 1) % n];
        if (a[1] > q[1]) != (b[1] > q[1]) {
            let x = a[0] + (q[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if q[0] < x {
                inside = !inside;
            }
        }
        if a[0] == 0.0 && b[0] == 0.0 {
            continue;
        }
        let e = [b[0] - a[0], b[1] - a[1]];
        let w = [q[0] - a[0], q[1] - a[1]];
        let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0.0, 1.0);
        best = best.min((w[0] - t * e[0]).hypot(w[1] - t * e[1]));
    }
    if inside { -best } else { best }
}

/// Q14's reference on the spool: its closed form, traced at its finer floor.
fn classify_closed(p: V3, d: V3, h: f64, moved: V3) -> Class {
    let sdf = |x: V3| revolution_sdf(&SPOOL, sub(x, moved));
    let s = GRAZING_DEG.to_radians().sin();
    let e = 1e-7 * 2.0;
    let (mut front, mut back) = (true, true);
    for o in seven(h) {
        let l = add(p, o);
        let g = unit([0, 1, 2].map(|i| {
            let (mut a, mut b) = (l, l);
            a[i] += e;
            b[i] -= e;
            (sdf(a) - sdf(b)) / (2.0 * e)
        }));
        let c = dot(g, d);
        front &= c > s;
        back &= c < -s;
    }
    if back {
        return Class::Back;
    }
    if !front {
        return Class::Grazing;
    }
    let lim = norm(sub(p, moved)) + 4.0;
    let mut v = |t: f64| sdf(add(p, scale(d, t)));
    trace(&mut v, h, h, 1e-9 * 2.0, lim, 1e-3 * h)
}

fn spool() -> Result<(), BoxError> {
    let h = 2.0 / 50.0;
    let mut g = Graph::new(Unit::Millimetre);
    let a = g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 0.3)))?;
    let b = g.add(Node::Cylinder(Cylinder::new(0.35, 0.2, 1.1)))?;
    let c = g.add(Node::Cylinder(Cylinder::new(0.7, 1.0, 1.6)))?;
    let root = g.add(Node::Union(Union::new(vec![a, b, c])))?;
    let dirs = [("z", [0.0, 0.0, 1.0]), ("generic", unit([0.31, -0.52, 0.79]))];
    for (place, off) in [("on", [0.0; 3]), ("off", OFF)] {
        let by = off.map(|o| o * h);
        let (gm, rm) = moved(&g, root, by)?;
        let p = product(&gm, rm, h, &dirs, &[])?;
        let meshes: Vec<RefMesh> =
            CHORDS.iter().map(|f| reference_mesh(&g, root, f * h, by)).collect::<Result<_, _>>()?;
        // The discs' faces and the three sides the union leaves.
        let pi = std::f64::consts::PI;
        let area = pi * 1.0 + 2.0 * pi * 0.3 + pi * (1.0 - 0.35 * 0.35) + 2.0 * pi * 0.35 * 0.7
            + pi * (0.49 - 0.35 * 0.35) + 2.0 * pi * 0.7 * 0.6 + pi * 0.49;
        for m in &meshes {
            println!(
                "spool {place} reference: {} triangles, area {:.6}, the closed form's {area:.6}",
                m.tri.len(),
                m.area()
            );
        }
        let total: f64 = p.facets.iter().map(|f| f.area).sum();
        for (dn, d) in dirs {
            for (k, m) in meshes.iter().enumerate() {
                let (mut against, mut same) = (0usize, 0.0);
                let mut cm = Vec::new();
                let mut cc = Vec::new();
                for f in &p.facets {
                    let x = classify_mesh(m, f.point, d, h, 2.0, CHORDS[0] * h);
                    let y = classify_closed(f.point, d, h, by);
                    if (x == Class::Visible && hidden(y)) || (hidden(x) && y == Class::Visible) {
                        against += 1;
                    }
                    if x == y {
                        same += f.area;
                    }
                    cm.push(x);
                    cc.push(y);
                }
                let (am, ac) = (class_areas(&p.facets, &cm), class_areas(&p.facets, &cc));
                println!(
                    "spool {place} {dn} chord {:.4}: {} facets; visible by one and blocked or back by the other: {against}; sorted alike {:.4e} of the area; the mesh's visible {:.4e} blocked {:.4e} back {:.4e} grazing {:.4e} marginal {:.4e}; the closed form's visible {:.4e} blocked {:.4e} back {:.4e} grazing {:.4e} marginal {:.4e}",
                    CHORDS[k] * h,
                    p.facets.len(),
                    same / total,
                    am[0], am[1], am[2], am[3], am[4],
                    ac[0], ac[1], ac[2], ac[3], ac[4]
                );
            }
        }
    }
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    match args.as_slice() {
        [_, s] if s == "spool" => spool(),
        [_, name, h] => part(name, h.parse()?),
        _ => Err("usage: q44-m1-slope-visibility <part> <h> | spool".into()),
    }
}
