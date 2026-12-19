//! M5's acceptance (ROADMAP.md §2) of M1's casing's slope (ADR-0056) and visibility
//! (ADR-0057) at a millimetre, its graph as M1's acceptance checks it in, against arris's
//! tessellation of the B-rep `stampo-brep` builds at two chords, a twentieth and a fortieth of
//! the voxel, each triangle's corners carrying the surface's normal: the reference and the
//! rule of `spikes/q44-m1-slope-visibility`, as amended by the owner (2026-12-19). The
//! casing is measured on the lattice and moved off it by under a tenth of a voxel along each
//! axis, the reference moved with it. A binary of its own, run at the version stage alone:
//! the reference's tessellation and its trace take past a test's 80 s of CPU
//! (`scripts/audit/project.py`, ADR-0040). The impeller, its blades about a voxel thick at a
//! millimetre, is not judged (ADR-0056, ADR-0057).
//!
//! - **The slope**: each reference triangle's area, a third at each corner's normal, by its
//!   angle from d, F_ref(θ), against the product's `area_between` over the facets at k + ½°:
//!   the Lévy distance allowing 1° over the reference's area (levy1°, Q40's).
//! - **The visibility**: each facet sorted as Q14's reference sorts it, the closed form's SDF
//!   replaced by the distance to the reference's triangles, signed by the parity of the ray's
//!   crossings, to within the coarser chord (Q44's mended trace); a facet the two chords sort
//!   differently is marginal.

use std::sync::OnceLock;

use stampo::{Facet, Settings, Visibility, area_between, evaluate};
use stampo_brep::arris::Control;
use stampo_brep::arris::mesh::{MeshRequest, tessellate_with};
use stampo_param::{Graph, Node, NodeId, Representation, Transform};

type V3 = [f64; 3];

/// The voxel the casing is measured at (ADR-0058).
const H: f64 = 1.0;
/// Off the lattice by these fractions of a voxel.
const OFF: V3 = [0.0371, 0.0529, 0.0613];
/// The reference's two chords, as fractions of the voxel.
const CHORDS: [f64; 2] = [1.0 / 20.0, 1.0 / 40.0];
/// A facet within this angle of edge-on is grazing (Q14).
const GRAZING_DEG: f64 = 1.0;
/// The trace's step floor, in voxels (Q14's coarser).
const FLOOR: f64 = 1.0 / 64.0;
/// The slope's levy1° on the lattice and off it (the owner, 2026-12-19; ADR-0056), and the
/// reference's chords' sup apart, a tenth of the bound off it.
const LEVY_ON: f64 = 2.4e-2;
const LEVY_OFF: f64 = 7.026e-3;
const REF_LEVY: f64 = LEVY_OFF / 10.0;
/// The area read hidden that the reference sees (ADR-0057), with the reference's chords'
/// disagreement, at most `REF_CLASS` (the owner, 2026-12-19).
const HIDDEN: f64 = 2e-3;
const REF_CLASS: f64 = 1e-3;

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
fn weighted(n: &[V3; 3], w: V3) -> V3 {
    unit(add(add(scale(n[0], w[0]), scale(n[1], w[1])), scale(n[2], w[2])))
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
}

fn tri_box(t: &[V3; 3]) -> (V3, V3) {
    let (mut lo, mut hi) = (t[0], t[0]);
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
        let mut m = RefMesh { order: (0..tri.len()).collect(), tri, nrm, nodes: Vec::new() };
        let n = m.tri.len();
        m.build(0, n);
        m
    }

    /// The same mesh moved by `by`, its hierarchy with it.
    fn moved(&self, by: V3) -> Self {
        RefMesh {
            tri: self.tri.iter().map(|t| t.map(|p| add(p, by))).collect(),
            nrm: self.nrm.clone(),
            order: self.order.clone(),
            nodes: self
                .nodes
                .iter()
                .map(|n| BNode { lo: add(n.lo, by), hi: add(n.hi, by), ..*n })
                .collect(),
        }
    }

    fn lo(&self) -> V3 {
        self.nodes[0].lo
    }
    fn hi(&self) -> V3 {
        self.nodes[0].hi
    }

    /// Median splits on the longest axis of the centroids, four triangles to a leaf.
    // Bounded recursion: the median split halves the range, depth log2 of the triangles.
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
        let axis =
            (0..3).max_by(|&x, &y| (chi[x] - clo[x]).total_cmp(&(chi[y] - clo[y]))).unwrap_or(0);
        let mid = (start + end) / 2;
        let tri = &self.tri;
        let key = |i: usize| tri[i][0][axis] + tri[i][1][axis] + tri[i][2][axis];
        self.order[start..end]
            .select_nth_unstable_by(mid - start, |&x, &y| key(x).total_cmp(&key(y)));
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
                    if dot(d, d) < best.0 {
                        best = (dot(d, d), i, w);
                    }
                }
            } else {
                let (l, r) = (node.a, node.b);
                let dl = box_dist2(p, self.nodes[l].lo, self.nodes[l].hi);
                let dr = box_dist2(p, self.nodes[r].lo, self.nodes[r].hi);
                stack.extend(if dl < dr { [r, l] } else { [l, r] });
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
                        out.push(weighted(&self.nrm[i], w));
                    }
                }
            } else {
                stack.push(node.a);
                stack.push(node.b);
            }
        }
        out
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
            if out.last().is_some_and(|last| h.0 - last.0 < merge && h.1 == last.1) {
                continue;
            }
            out.push(h);
        }
        out
    }
}

fn box_dist2(p: V3, lo: V3, hi: V3) -> f64 {
    (0..3).map(|a| (lo[a] - p[a]).max(0.0).max(p[a] - hi[a]).powi(2)).sum()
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
    let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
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

/// The point of triangle `t` nearest `p` and its weights on the corners (Ericson's region
/// tests).
fn closest_on_triangle(p: V3, t: &[V3; 3]) -> (V3, V3) {
    let (a, b, c) = (t[0], t[1], t[2]);
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return (a, [1.0, 0.0, 0.0]);
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return (b, [0.0, 1.0, 0.0]);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return (add(a, scale(ab, v)), [1.0 - v, v, 0.0]);
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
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
    let (v, w) = (vb * denom, vc * denom);
    (add(a, add(scale(ab, v), scale(ac, w))), [1.0 - v - w, v, w])
}

/// The casing's B-rep, tessellated at `chord` with its corners, as it stands.
fn reference_mesh(g: &Graph, root: NodeId, chord: f64) -> Result<RefMesh, String> {
    let Representation::Brep(shape) = g.representation(root).map_err(|e| e.to_string())? else {
        return Err("the casing has no B-rep".into());
    };
    let built = stampo_brep::brep(&shape).map_err(|e| e.to_string())?;
    let request = MeshRequest::new(chord).with_corners();
    let (mut tri, mut nrm) = (Vec::new(), Vec::new());
    for &body in built.bodies() {
        let mesh = tessellate_with(built.model(), body, &request, &Control::NONE)
            .map_err(|e| e.to_string())?;
        assert!(mesh.is_closed(), "the reference at chord {chord} is not closed");
        let corners = mesh.corners().ok_or("no corners")?;
        for t in corners.triangles() {
            let c = t.map(|i| i as usize);
            tri.push(c.map(|i| mesh.positions()[corners.positions()[i] as usize]));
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
        let sums = pairs
            .iter()
            .scan(0.0, |s, p| {
                *s += p.1;
                Some(*s)
            })
            .collect();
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
        pairs.extend(n.iter().map(|c| (angle_deg(*c, d), a)));
    }
    Cumulative::new(pairs)
}

/// sup over the angles k + ½° of |F_est − F_ref| / A_ref, and the same allowing a shift of
/// 1° (levy1°), F_est given at those angles.
fn distribution_error(est: &[f64], rf: &Cumulative) -> (f64, f64) {
    let a = rf.total();
    let (mut sup, mut levy) = (0.0_f64, 0.0_f64);
    for (k, &e) in (0u32..).zip(est) {
        let th = f64::from(k) + 0.5;
        sup = sup.max((e - rf.at(th)).abs() / a);
        let under = rf.at(th - 1.0) - e;
        let over = e - rf.at(th + 1.0);
        levy = levy.max(under.max(over).max(0.0) / a);
    }
    (sup, levy)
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

fn hidden(c: Class) -> bool {
    matches!(c, Class::Blocked | Class::Back)
}

/// The point, and the offsets a voxel from it.
fn seven() -> [V3; 7] {
    let mut out = [[0.0; 3]; 7];
    for i in 0..3 {
        out[1 + 2 * i][i] = H;
        out[2 + 2 * i][i] = -H;
    }
    out
}

/// Q14's trace of a signed distance `v(t)` along a ray, μ a voxel: visible only if it dips
/// no deeper than `dip` before it first reaches μ, the sample reaching μ ending the first
/// phase and in neither's minimum (Q44's mended trace).
fn trace(v: &mut dyn FnMut(f64) -> f64, start: f64, lim: f64, dip: f64) -> Class {
    let mu = H;
    let mut t = start;
    let (mut phase_a, mut min_a, mut min_b) = (true, f64::INFINITY, f64::INFINITY);
    loop {
        let x = v(t);
        if x < -mu {
            return Class::Blocked;
        }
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
        t += to.max(FLOOR * H);
    }
    if !phase_a && min_a >= -dip && min_b > mu { Class::Visible } else { Class::Marginal }
}

/// The class of the facet at `p` seen from `d` by the reference mesh, to within `slack`, the
/// reference's coarser chord.
fn classify(m: &RefMesh, p: V3, d: V3, size: f64, slack: f64) -> Class {
    let s = GRAZING_DEG.to_radians().sin();
    let (mut front, mut back) = (true, true);
    for o in seven() {
        for n in m.normals_near(add(p, o), slack) {
            front &= dot(n, d) > s;
            back &= dot(n, d) < -s;
        }
    }
    if back {
        return Class::Back;
    }
    if !front {
        return Class::Grazing;
    }
    let hits = m.crossings(p, d, 1e-9 * size);
    let start_inside = hits.first().is_some_and(|c| !c.1);
    // Past the mesh's box widened by 2μ along d, the trace ends.
    let (lo, hi) = (sub(m.lo(), [2.0 * H; 3]), add(m.hi(), [2.0 * H; 3]));
    let lim = (0..3)
        .filter(|&a| d[a] != 0.0)
        .map(|a| ((lo[a] - p[a]) / d[a]).max((hi[a] - p[a]) / d[a]))
        .fold(0.0_f64, f64::max);
    let mut passed = 0usize;
    let mut v = |t: f64| {
        while passed < hits.len() && hits[passed].0 < t {
            passed += 1;
        }
        let u = m.nearest(add(p, scale(d, t))).0.sqrt();
        if start_inside ^ (passed % 2 == 1) { -u } else { u }
    };
    trace(&mut v, 1e-9 * size, lim, slack)
}

// ---------------------------------------------------------------- the product and its run

/// The directions the slope is read from: z and a generic one (Q44's).
fn slope_dirs() -> [(&'static str, V3); 2] {
    [("z", [0.0, 0.0, 1.0]), ("g", unit([1.0, 2.0, 3.0]))]
}

/// The directions the visibility is read from (Q44's).
fn vis_dirs() -> [(&'static str, V3); 4] {
    [
        ("+z", [0.0, 0.0, 1.0]),
        ("-z", [0.0, 0.0, -1.0]),
        ("+x", [1.0, 0.0, 0.0]),
        ("g", unit([1.0, 2.0, 3.0])),
    ]
}

/// One placement: its name, the product's facets and what it read of them, and the
/// reference at both chords, moved with it.
struct Placement {
    name: &'static str,
    facets: Vec<Facet>,
    seen: Vec<Vec<bool>>,
    slope: Vec<Vec<f64>>,
    meshes: [RefMesh; 2],
}

/// The product's facets, `seen` from each of `vis_dirs`, and the area by angle at k + ½°
/// from each of `slope_dirs`.
type Read = (Vec<Facet>, Vec<Vec<bool>>, Vec<Vec<f64>>);

/// The casing at a millimetre, moved by `by`, as [`Read`] holds it.
fn product(g: &Graph, root: NodeId, by: V3) -> Result<Read, String> {
    let mut g = g.clone();
    let root = g.add(Node::Transform(Transform::new(root).moved(by))).map_err(|e| e.to_string())?;
    let e = |e: stampo::EvalError| e.to_string();
    let settings = Settings::new(H, Settings::DEFAULT_BAND)
        .and_then(|s| s.with_hermite(Settings::DEFAULT_HERMITE_STEPS))
        .map_err(e)?;
    let v = Visibility::new(&evaluate(&g, root, &settings).map_err(e)?).map_err(e)?;
    let seen = vis_dirs().iter().map(|(_, d)| v.seen(*d).map_err(e)).collect::<Result<_, _>>()?;
    let mut slope = Vec::new();
    for (_, d) in slope_dirs() {
        let at = (0u32..180).map(|k| {
            area_between(v.facets(), d, -1.0, (f64::from(k) + 0.5).to_radians()).map_err(e)
        });
        slope.push(at.collect::<Result<_, _>>()?);
    }
    Ok((v.facets().to_vec(), seen, slope))
}

/// Both placements, measured once for both tests.
fn placements() -> &'static [Placement] {
    static ALL: OnceLock<Result<Vec<Placement>, String>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let path = format!("{}/../stampo/tests/golden/m1_volute.json", env!("CARGO_MANIFEST_DIR"));
        let source = std::fs::read(path).map_err(|e| e.to_string())?;
        let (g, root) = stampo_param::read(&source).map_err(|e| e.to_string())?;
        let [a, b] = CHORDS.map(|c| reference_mesh(&g, root, c * H));
        let meshes = [a?, b?];
        let mut out = Vec::new();
        for (name, off) in [("on the lattice", [0.0; 3]), ("off it", OFF)] {
            let by = off.map(|o| o * H);
            let (facets, seen, slope) = product(&g, root, by)?;
            out.push(Placement {
                name,
                facets,
                seen,
                slope,
                meshes: meshes.each_ref().map(|m| m.moved(by)),
            });
        }
        Ok(out)
    });
    match all {
        Ok(all) => all,
        Err(e) => panic!("the casing or its reference: {e}"),
    }
}

/// M1's casing's area by angle from z and from a generic direction lies within ADR-0056's
/// levy1° of the reference's at a millimetre: 2.4·10⁻² on the lattice, where a ridge on the
/// plane z = 4 takes its faces' bisector (Q45), 7.026·10⁻³ off it; Q44 measured 1.1641·10⁻²
/// and 1.5304·10⁻³. The reference's chords agree within a tenth of the latter.
#[test]
fn m1_s_casing_s_slope_holds_adr_0056_s_bounds_at_a_millimetre_against_arris() {
    for p in placements() {
        let bound = if p.name == "off it" { LEVY_OFF } else { LEVY_ON };
        for ((dn, d), est) in slope_dirs().iter().zip(&p.slope) {
            let [coarse, fine] = p.meshes.each_ref().map(|m| reference_cumulative(m, *d));
            let at: Vec<f64> = (0u32..180).map(|k| fine.at(f64::from(k) + 0.5)).collect();
            let (ref_sup, _) = distribution_error(&at, &coarse);
            assert!(
                ref_sup <= REF_LEVY,
                "{}, from {dn}: the reference's chords apart by {ref_sup:e}",
                p.name
            );
            let (_, levy) = distribution_error(est, &fine);
            assert!(levy <= bound, "{}, from {dn}: levy1° {levy:e}, the bound {bound:e}", p.name);
        }
    }
}

/// The reference's classes of `p`'s facets from `d`, marginal where the chords differ, and
/// the area they sort differently.
fn reference_classes(p: &Placement, d: V3) -> (Vec<Class>, f64) {
    let size = norm(sub(p.meshes[0].hi(), p.meshes[0].lo()));
    let by_chord = p.meshes.each_ref().map(|m| {
        p.facets.iter().map(|f| classify(m, f.point, d, size, CHORDS[0] * H)).collect::<Vec<_>>()
    });
    let mut differ = 0.0;
    let classes = p
        .facets
        .iter()
        .zip(by_chord[0].iter().zip(&by_chord[1]))
        .map(|(f, (&a, &b))| {
            if a == b {
                a
            } else {
                differ += f.area;
                Class::Marginal
            }
        })
        .collect();
    (classes, differ)
}

/// From +z, −z, +x and a generic direction, on the lattice and off it, no facet of M1's
/// casing that the reference hides is read seen, and at most 2·10⁻³ of the area is read
/// hidden that it sees, with what its chords sort differently, itself at most 10⁻³
/// (ADR-0057, the owner, 2026-12-19); Q44 measured none, 4.0130·10⁻⁴ and 4.3034·10⁻⁴.
#[test]
fn m1_s_casing_s_visibility_holds_adr_0057_s_bounds_at_a_millimetre_against_arris() {
    let (mut worst_hidden, mut worst_differ) = (0.0_f64, 0.0_f64);
    for p in placements() {
        let total: f64 = p.facets.iter().map(|f| f.area).sum();
        for ((dn, d), seen) in vis_dirs().iter().zip(&p.seen) {
            let (classes, differ) = reference_classes(p, *d);
            let (mut wrong_seen, mut wrong_hidden) = (0usize, 0.0);
            for ((f, c), s) in p.facets.iter().zip(&classes).zip(seen) {
                wrong_seen += usize::from(hidden(*c) && *s);
                if *c == Class::Visible && !*s {
                    wrong_hidden += f.area;
                }
            }
            assert_eq!(
                wrong_seen, 0,
                "{}, from {dn}: facets the reference hides read seen",
                p.name
            );
            let (differ, wrong_hidden) = (differ / total, wrong_hidden / total);
            assert!(
                differ <= REF_CLASS,
                "{}, from {dn}: the reference's chords sort {differ:e} differently",
                p.name
            );
            assert!(
                wrong_hidden <= HIDDEN,
                "{}, from {dn}: {wrong_hidden:e} read hidden that is seen",
                p.name
            );
            worst_hidden = worst_hidden.max(wrong_hidden);
            worst_differ = worst_differ.max(differ);
        }
    }
    let both = worst_hidden + worst_differ;
    assert!(both <= HIDDEN, "the worst read hidden with the chords' disagreement: {both:e}");
}
