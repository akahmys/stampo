//! Whether a solid's facets are seen from a direction (ADR-0057): the ray from each facet's
//! point along the direction against the Dual Contouring mesh's triangles, the facet's own
//! quad's two left out, through a bounding-volume hierarchy over the triangles.

use super::OpError;
use super::mesh::Mesh;
use super::qef::Facet;
use super::vector::{cross, dot, sub};

/// The most triangles a leaf of the hierarchy holds.
const LEAF: usize = 4;
/// Hits nearer the ray's start than this fraction of the mesh's largest extent are not
/// counted, as `spikes/q14-visibility` measured.
const START: f64 = 1e-9;

/// A box of the hierarchy: a leaf's triangles `order[first..first + count]`, or, with a
/// count of 0, the boxes `first` and `first + 1`.
struct Node {
    lo: [f64; 3],
    hi: [f64; 3],
    first: usize,
    count: usize,
}

/// A bounding-volume hierarchy over a mesh's triangles, split at the median of their
/// centroids along each box's longest side.
pub(crate) struct Tree {
    triangles: Vec<[[f64; 3]; 3]>,
    order: Vec<u32>,
    nodes: Vec<Node>,
    start: f64,
}

impl Tree {
    /// The hierarchy over `mesh`'s triangles.
    ///
    /// # Errors
    ///
    /// [`OpError::MeshTooLarge`] if the triangles overflow `u32` or a triangle names a
    /// vertex the mesh lacks.
    pub(crate) fn new(mesh: &Mesh) -> Result<Self, OpError> {
        let mut triangles = Vec::with_capacity(mesh.triangles.len());
        for t in &mesh.triangles {
            let corner = |i: u32| mesh.vertices.get(i as usize).copied();
            let (Some(a), Some(b), Some(c)) = (corner(t[0]), corner(t[1]), corner(t[2])) else {
                return Err(OpError::MeshTooLarge);
            };
            triangles.push([a, b, c]);
        }
        let n = u32::try_from(triangles.len()).map_err(|_| OpError::MeshTooLarge)?;
        let mut tree = Self { triangles, order: (0..n).collect(), nodes: Vec::new(), start: 0.0 };
        tree.build();
        let root = tree.nodes.first().map_or([0.0; 3], |r| sub(r.hi, r.lo));
        tree.start = START * root[0].max(root[1]).max(root[2]);
        Ok(tree)
    }

    /// The bounds of `order[from..to]`'s triangles.
    fn bounds(&self, from: usize, to: usize) -> ([f64; 3], [f64; 3]) {
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for &t in &self.order[from..to] {
            for p in self.triangles[t as usize] {
                for a in 0..3 {
                    lo[a] = lo[a].min(p[a]);
                    hi[a] = hi[a].max(p[a]);
                }
            }
        }
        (lo, hi)
    }

    /// Builds the boxes from the root down, by an explicit stack.
    fn build(&mut self) {
        let n = self.order.len();
        self.nodes.push(Node { lo: [0.0; 3], hi: [0.0; 3], first: 0, count: 0 });
        let mut stack = vec![(0_usize, 0_usize, n)];
        while let Some((node, from, to)) = stack.pop() {
            let (lo, hi) = self.bounds(from, to);
            if to - from <= LEAF {
                self.nodes[node] = Node { lo, hi, first: from, count: to - from };
                continue;
            }
            let e = sub(hi, lo);
            let axis = if e[0] >= e[1] && e[0] >= e[2] {
                0
            } else if e[1] >= e[2] {
                1
            } else {
                2
            };
            let triangles = &self.triangles;
            let key = |t: &u32| triangles[*t as usize].iter().map(|p| p[axis]).sum::<f64>();
            let mid = from + (to - from) / 2;
            self.order[from..to]
                .select_nth_unstable_by(mid - from, |a, b| key(a).total_cmp(&key(b)));
            let left = self.nodes.len();
            self.nodes.push(Node { lo, hi, first: 0, count: 0 });
            self.nodes.push(Node { lo, hi, first: 0, count: 0 });
            self.nodes[node] = Node { lo, hi, first: left, count: 0 };
            stack.push((left, from, mid));
            stack.push((left + 1, mid, to));
        }
    }

    /// Whether the ray `o + t·d`, t past the start, meets a triangle other than `skip`'s.
    fn hits(&self, o: [f64; 3], d: [f64; 3], skip: [usize; 2]) -> bool {
        let inv = d.map(|x| 1.0 / x);
        let mut stack = vec![0_usize];
        while let Some(n) = stack.pop() {
            let Some(node) = self.nodes.get(n) else { continue };
            let (mut t0, mut t1) = (0.0_f64, f64::INFINITY);
            for a in 0..3 {
                let (p, q) = ((node.lo[a] - o[a]) * inv[a], (node.hi[a] - o[a]) * inv[a]);
                t0 = t0.max(p.min(q));
                t1 = t1.min(p.max(q));
            }
            if t0 > t1 {
                continue;
            }
            if node.count == 0 {
                stack.push(node.first);
                stack.push(node.first + 1);
                continue;
            }
            for &k in &self.order[node.first..node.first + node.count] {
                let k = k as usize;
                if !skip.contains(&k) && self.meets(o, d, k) {
                    return true;
                }
            }
        }
        false
    }

    /// Whether the ray `o + t·d`, t past the start, meets triangle `k` (Möller–Trumbore).
    fn meets(&self, o: [f64; 3], d: [f64; 3], k: usize) -> bool {
        let [a, b, c] = self.triangles[k];
        let (e1, e2) = (sub(b, a), sub(c, a));
        let p = cross(d, e2);
        let det = dot(e1, p);
        if det.abs() < 1e-300 {
            return false;
        }
        let s = sub(o, a);
        let u = dot(s, p) / det;
        if !(0.0..=1.0).contains(&u) {
            return false;
        }
        let q = cross(s, e1);
        let v = dot(d, q) / det;
        if v < 0.0 || u + v > 1.0 {
            return false;
        }
        dot(e2, q) / det > self.start
    }
}

/// Whether each of `facets` is seen from `d`: its normal has n·d > 0 and the ray from its
/// point along `d` meets no triangle of `tree` but its own quad's two, `2k` and `2k + 1`
/// for facet `k` (ADR-0057). Serial, in the facets' order.
pub(crate) fn seen(facets: &[Facet], tree: &Tree, d: [f64; 3]) -> Vec<bool> {
    facets
        .iter()
        .enumerate()
        .map(|(k, f)| dot(f.normal, d) > 0.0 && !tree.hits(f.point, d, [2 * k, 2 * k + 1]))
        .collect()
}
