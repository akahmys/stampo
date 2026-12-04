//! A mesh's nearest point to a point, its triangles binned in cubes (ADR-0032): the search an
//! offset, a redistanced grid, a shell, a thickness field and a TPMS's sheet take their
//! distance from.

use std::collections::BTreeMap;

use super::mesh::Mesh;
use super::vector::{along, dot, sub};

/// The nearest triangle of a mesh, its triangles binned in cubes.
pub(crate) struct Nearest {
    mesh: Mesh,
    cell: f64,
    bins: BTreeMap<[i64; 3], Vec<u32>>,
}

impl Nearest {
    pub(crate) fn new(mesh: Mesh, cell: f64) -> Self {
        let mut bins: BTreeMap<[i64; 3], Vec<u32>> = BTreeMap::new();
        for (t, tri) in (0_u32..).zip(&mesh.triangles) {
            let p = tri.map(|i| mesh.vertices[i as usize]);
            let lo: [i64; 3] = [0, 1, 2].map(|a| bin(p[0][a].min(p[1][a]).min(p[2][a]), cell));
            let hi: [i64; 3] = [0, 1, 2].map(|a| bin(p[0][a].max(p[1][a]).max(p[2][a]), cell));
            for z in lo[2]..=hi[2] {
                for y in lo[1]..=hi[1] {
                    for x in lo[0]..=hi[0] {
                        bins.entry([x, y, z]).or_default().push(t);
                    }
                }
            }
        }
        Self { mesh, cell, bins }
    }

    /// The distance from `p` to the nearest triangle, or `cap` if none lies nearer.
    pub(crate) fn distance(&self, p: [f64; 3], cap: f64) -> f64 {
        self.nearest(p, cap).0
    }

    /// The distance from `p` to the nearest triangle and that triangle's point nearest
    /// `p`, or `cap` and none if no triangle lies nearer.
    ///
    /// The search is exact whatever the cubes' side: it walks rings of cubes outwards, skips
    /// a cube or a triangle whose box lies no nearer than the best, and ends when the outside
    /// of the cubes searched lies no nearer, so the side sets only how fast (ADR-0032).
    pub(crate) fn nearest(&self, p: [f64; 3], cap: f64) -> (f64, Option<[f64; 3]>) {
        let mut foot = None;
        let home = p.map(|x| bin(x, self.cell));
        let mut best = cap * cap;
        let rings = (cap / self.cell).ceil() + 1.0;
        let mut ring = 0_i64;
        while (ring as f64) <= rings {
            for z in -ring..=ring {
                for y in -ring..=ring {
                    // Within the ring's faces in z and y every cube along x, else its ends.
                    let step = if z.abs() == ring || y.abs() == ring { 1 } else { 2 * ring };
                    let mut x = -ring;
                    while x <= ring {
                        let key = [home[0] + x, home[1] + y, home[2] + z];
                        x += step;
                        let lo = key.map(|k| k as f64 * self.cell);
                        let hi = key.map(|k| (k + 1) as f64 * self.cell);
                        if gap(p, lo, hi) >= best {
                            continue;
                        }
                        let Some(ts) = self.bins.get(&key) else {
                            continue;
                        };
                        for &t in ts {
                            let [a, b, c] = self.mesh.triangles[t as usize]
                                .map(|i| self.mesh.vertices[i as usize]);
                            let lo = [0, 1, 2].map(|k| a[k].min(b[k]).min(c[k]));
                            let hi = [0, 1, 2].map(|k| a[k].max(b[k]).max(c[k]));
                            if gap(p, lo, hi) >= best {
                                continue;
                            }
                            let (squared, q) = triangle(p, a, b, c);
                            if squared < best {
                                best = squared;
                                foot = Some(q);
                            }
                        }
                    }
                }
            }
            // A triangle not yet tested lies wholly outside the cubes searched.
            let out = self.inside(p, home, ring);
            if best <= out * out {
                break;
            }
            ring += 1;
        }
        (best.sqrt(), foot)
    }

    /// How far `p` lies inside the outside of the cubes within `ring` of the cube `home`.
    fn inside(&self, p: [f64; 3], home: [i64; 3], ring: i64) -> f64 {
        [0, 1, 2]
            .map(|a| {
                let lo = (home[a] - ring) as f64 * self.cell;
                let hi = (home[a] + ring + 1) as f64 * self.cell;
                (p[a] - lo).min(hi - p[a])
            })
            .into_iter()
            .fold(f64::INFINITY, f64::min)
    }
}

/// The squared distance from `p` to the box from `lo` to `hi`, 0 within it.
fn gap(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> f64 {
    let d = [0, 1, 2].map(|a| (lo[a] - p[a]).max(p[a] - hi[a]).max(0.0));
    dot(d, d)
}

/// The cube of side `cell` holding `x`, along one axis.
fn bin(x: f64, cell: f64) -> i64 {
    #[expect(clippy::cast_possible_truncation, reason = "a mesh's coordinates lie in brodo's grid")]
    let b = (x / cell).floor() as i64;
    b
}

/// The squared distance from `p` to the triangle abc and the triangle's nearest point, by
/// the region of its plane that point lies in: a vertex, an edge or the face.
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
        let q = along(b, sub(c, b), w);
        let d = sub(p, q);
        return (dot(d, d), q);
    }
    let denom = 1.0 / (va + vb + vc);
    at(vb * denom, vc * denom)
}
