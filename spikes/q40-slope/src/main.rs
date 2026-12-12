//! Q40: the slope of a solid's faces against a direction d, from its SDF: the area of its
//! surface by the angle its outward normal makes with d, against references worked out
//! apart from the code (closed-form SDFs and their surfaces' normals and areas).
//!
//! Modes, each through the product's own code:
//! - **dc_tri**: the triangles of `dc_mesh` (the mesh `surface_area` sums), their own normals;
//! - **dc_repaired**: the triangles of `dual_contouring`, the mesh a user is given;
//! - **hermite_quad**: each Hermite crossing's normal, weighted by its quad's area in
//!   `dc_mesh` (crossing k makes triangles 2k and 2k + 1, `grid/qef.rs`'s `collect_crossings`);
//! - **sn_tri**: the triangles of `surface_nets`, a baseline.
//!
//! Every element's error is the angle between its normal and the reference normal, the
//! gradient of the closed-form SDF at its centroid. Elements whose centroid lies within a
//! voxel of a sharp edge are the edge strip, counted apart.

use stampo::brodo::tree::Axis;
use stampo::{Mesh, Sdf, Settings, Unit, dc_mesh, dual_contouring, evaluate, surface_nets};
use stampo_param::primitives::{cone, cuboid, sphere, torus};
use stampo_param::{Cylinder, Graph, Node, NodeId, Transform, Union};

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type V3 = [f64; 3];

const MODES: [&str; 4] = ["dc_tri", "dc_repaired", "hermite_quad", "sn_tri"];
const SIZES: [f64; 4] = [12.5, 25.0, 50.0, 100.0];
const PLACEMENTS: [V3; 3] = [[0.0; 3], [0.5; 3], [0.0371, 0.0529, 0.0613]];
const THRESHOLDS_DEG: [f64; 3] = [1.0, 2.0, 5.0];
const TURN: (V3, f64) = ([1.0, 2.0, 3.0], 0.7);
/// The decision rule's bounds, set before measuring (the plan, 2026-12-12).
const RULE_ANGLE_DEG: f64 = 1.0;
const RULE_FRACTION: f64 = 0.01;
const RULE_AREA: f64 = 0.01;

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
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
    let n = norm(a);
    [a[0] / n, a[1] / n, a[2] / n]
}
fn angle_deg(a: V3, b: V3) -> f64 {
    // atan2 of |a×b| and a·b: accurate at small and large angles alike.
    norm(cross(a, b)).atan2(dot(a, b)).to_degrees()
}
/// Rodrigues' rotation about the unit `k` by `angle`.
fn rotate(v: V3, k: V3, angle: f64) -> V3 {
    let (s, c) = angle.sin_cos();
    let kxv = cross(k, v);
    let kv = dot(k, v);
    [0, 1, 2].map(|i| v[i] * c + kxv[i] * s + k[i] * kv * (1.0 - c))
}

/// A closed-form reference: its SDF and its distance to its sharp edges, in its own frame,
/// and its surface as (normal, area) samples at a quadrature of `n` steps.
struct Reference {
    sdf: Box<dyn Fn(V3) -> f64>,
    edges: Box<dyn Fn(V3) -> f64>,
    surface: Box<dyn Fn(usize) -> Vec<(V3, f64)>>,
}

/// The SDF of a profile in the (ρ, z) half-plane turned about z, its edges along the axis
/// not counted as surface: unsigned distance to the others, signed by the even-odd rule.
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
        let d = (w[0] - t * e[0]).hypot(w[1] - t * e[1]);
        best = best.min(d);
    }
    if inside { -best } else { best }
}

/// Distance in (ρ, z) to the profile's corners off the axis: its sharp circular edges.
fn revolution_edges(profile: &[[f64; 2]], p: V3) -> f64 {
    let rho = p[0].hypot(p[1]);
    profile
        .iter()
        .filter(|c| c[0] > 0.0)
        .map(|c| (rho - c[0]).hypot(p[2] - c[1]))
        .fold(f64::INFINITY, f64::min)
}

/// The surface of revolution of the profile's edges off the axis, 8`n` steps about z: each
/// edge a cone, its normal constant along it, its area π(ρ0 + ρ1)L. The profile runs
/// counter-clockwise in (ρ, z), so (dz, −dρ)/L is outward.
fn revolution_surface(profile: &[[f64; 2]], n: usize, skip: &[usize]) -> Vec<(V3, f64)> {
    let n = 8 * n;
    let mut out = Vec::new();
    let m = profile.len();
    for i in 0..m {
        if skip.contains(&i) {
            continue;
        }
        let a = profile[i];
        let b = profile[(i + 1) % m];
        if a[0] == 0.0 && b[0] == 0.0 {
            continue;
        }
        let (dr, dz) = (b[0] - a[0], b[1] - a[1]);
        let l = dr.hypot(dz);
        let (nr, nz) = (dz / l, -dr / l);
        let area = std::f64::consts::PI * (a[0] + b[0]) * l;
        for k in 0..n {
            let psi = (k as f64 + 0.5) * std::f64::consts::TAU / n as f64;
            out.push(([nr * psi.cos(), nr * psi.sin(), nz], area / n as f64));
        }
    }
    out
}

fn box_sdf(b: V3, p: V3) -> f64 {
    let q = [p[0].abs() - b[0], p[1].abs() - b[1], p[2].abs() - b[2]];
    let outside = norm([q[0].max(0.0), q[1].max(0.0), q[2].max(0.0)]);
    outside + q[0].max(q[1]).max(q[2]).min(0.0)
}

fn box_edges(b: V3, p: V3) -> f64 {
    let a = [p[0].abs(), p[1].abs(), p[2].abs()];
    (0..3)
        .map(|i| {
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            norm([a[j] - b[j], a[k] - b[k], (a[i] - b[i]).max(0.0)])
        })
        .fold(f64::INFINITY, f64::min)
}

/// A box's six faces: (normal, area), `top_less` taken from its +z face.
fn box_surface(b: V3, top_less: f64) -> Vec<(V3, f64)> {
    let mut out = Vec::new();
    for i in 0..3 {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        let area = 4.0 * b[j] * b[k];
        for s in [1.0, -1.0] {
            let mut n = [0.0; 3];
            n[i] = s;
            let less = if i == 2 && s > 0.0 { top_less } else { 0.0 };
            out.push((n, area - less));
        }
    }
    out
}

struct Fixture {
    name: String,
    /// Its largest dimension: the voxel is `size / n`.
    size: f64,
    build: Box<dyn Fn(&mut Graph) -> Result<NodeId, BoxError>>,
    turned: bool,
    reference: Reference,
    /// For a frustum, its draft angle in degrees: its side's normal makes 90° − draft with z.
    draft: Option<f64>,
}

fn fixtures() -> Vec<Fixture> {
    use std::f64::consts::{PI, TAU};
    let mut out = Vec::new();
    // Cylinder r = 1, z in [0, 2]: planes at 0° and 180° from z, a side at 90°.
    let p = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 2.0], [0.0, 2.0]];
    let (p1, p2, p3) = (p.clone(), p.clone(), p);
    out.push(Fixture {
        name: "cylinder".into(),
        size: 2.0,
        build: Box::new(|g| Ok(g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0)))?)),
        turned: false,
        reference: Reference {
            sdf: Box::new(move |x| revolution_sdf(&p1, x)),
            edges: Box::new(move |x| revolution_edges(&p2, x)),
            surface: Box::new(move |n| revolution_surface(&p3, n, &[])),
        },
        draft: None,
    });
    // Frustums r = 1 at z = 0, drafted by α up to z = 2: the case a draft angle reads.
    for alpha in [1.0_f64, 3.0, 10.0] {
        let top = 1.0 - 2.0 * alpha.to_radians().tan();
        let p = vec![[0.0, 0.0], [1.0, 0.0], [top, 2.0], [0.0, 2.0]];
        let (p1, p2, p3) = (p.clone(), p.clone(), p);
        out.push(Fixture {
            name: format!("frustum {alpha}°"),
            size: 2.0,
            build: Box::new(move |g| Ok(cone(g, 1.0, top, 2.0)?)),
            turned: false,
            reference: Reference {
                sdf: Box::new(move |x| revolution_sdf(&p1, x)),
                edges: Box::new(move |x| revolution_edges(&p2, x)),
                surface: Box::new(move |n| revolution_surface(&p3, n, &[])),
            },
            draft: Some(alpha),
        });
    }
    // Sphere r = 1: every angle, continuously.
    out.push(Fixture {
        name: "sphere".into(),
        size: 2.0,
        build: Box::new(|g| Ok(sphere(g, 1.0)?)),
        turned: false,
        reference: Reference {
            sdf: Box::new(|x| norm(x) - 1.0),
            edges: Box::new(|_| f64::INFINITY),
            surface: Box::new(|n| {
                let mut out = Vec::with_capacity(2 * n * n);
                for i in 0..n {
                    let th = (i as f64 + 0.5) * PI / n as f64;
                    let da = (PI / n as f64) * (TAU / (2 * n) as f64) * th.sin();
                    for k in 0..2 * n {
                        let psi = (k as f64 + 0.5) * TAU / (2 * n) as f64;
                        out.push(([th.sin() * psi.cos(), th.sin() * psi.sin(), th.cos()], da));
                    }
                }
                out
            }),
        },
        draft: None,
    });
    // Torus R = 1.5, a = 0.5: curvature of both signs.
    let (rr, a) = (1.5, 0.5);
    out.push(Fixture {
        name: "torus".into(),
        size: 2.0 * (rr + a),
        build: Box::new(move |g| Ok(torus(g, rr, a)?)),
        turned: false,
        reference: Reference {
            sdf: Box::new(move |x| (x[0].hypot(x[1]) - rr).hypot(x[2]) - a),
            edges: Box::new(|_| f64::INFINITY),
            surface: Box::new(move |n| {
                let mut out = Vec::with_capacity(4 * n * n);
                for i in 0..2 * n {
                    let u = (i as f64 + 0.5) * TAU / (2 * n) as f64;
                    let da =
                        a * (rr + a * u.cos()) * (TAU / (2 * n) as f64) * (TAU / (2 * n) as f64);
                    for k in 0..2 * n {
                        let psi = (k as f64 + 0.5) * TAU / (2 * n) as f64;
                        out.push(([u.cos() * psi.cos(), u.cos() * psi.sin(), u.sin()], da));
                    }
                }
                out
            }),
        },
        draft: None,
    });
    // Box 1 × 0.8 × 0.6, axis-aligned (the reference's own error) and turned (planes at
    // angles off the lattice, sharp edges).
    let b = [0.5, 0.4, 0.3];
    for turned in [false, true] {
        out.push(Fixture {
            name: if turned { "box turned".into() } else { "box".into() },
            size: 1.0,
            build: Box::new(|g| Ok(cuboid(g, [1.0, 0.8, 0.6])?)),
            turned,
            reference: Reference {
                sdf: Box::new(move |x| box_sdf(b, x)),
                edges: Box::new(move |x| box_edges(b, x)),
                surface: Box::new(move |_| box_surface(b, 0.0)),
            },
            draft: None,
        });
    }
    // Boss: box 6 × 6 × 2 (z in [−2, 0]) union cylinder r = 1.5 (z in [0, 3]): a union's
    // seam, a concave edge.
    let bb = [3.0, 3.0, 1.0];
    let cyl = vec![[0.0, 0.0], [1.5, 0.0], [1.5, 3.0], [0.0, 3.0]];
    let (c1, c2, c3) = (cyl.clone(), cyl.clone(), cyl);
    out.push(Fixture {
        name: "boss".into(),
        size: 6.0,
        build: Box::new(|g| {
            let b = cuboid(g, [6.0, 6.0, 2.0])?;
            let b = g.add(Node::Transform(Transform::new(b).moved([0.0, 0.0, -1.0])))?;
            let c = g.add(Node::Cylinder(Cylinder::new(1.5, 0.0, 3.0)))?;
            Ok(g.add(Node::Union(Union::new(vec![b, c])))?)
        }),
        turned: false,
        reference: Reference {
            sdf: Box::new(move |x| {
                box_sdf(bb, [x[0], x[1], x[2] + 1.0]).min(revolution_sdf(&c1, x))
            }),
            edges: Box::new(move |x| {
                box_edges(bb, [x[0], x[1], x[2] + 1.0]).min(revolution_edges(&c2, x))
            }),
            surface: Box::new(move |n| {
                let mut s = box_surface(bb, PI * 1.5 * 1.5);
                // The cylinder's bottom disc (edge 0) lies inside the box.
                s.extend(revolution_surface(&c3, n, &[0]));
                s
            }),
        },
        draft: None,
    });
    out
}

/// A shape placed: its local frame's map to the world and back.
struct Placed {
    turned: bool,
    moved: V3,
}

impl Placed {
    fn axis() -> V3 {
        unit(TURN.0)
    }
    fn to_local(&self, x: V3) -> V3 {
        let x = sub(x, self.moved);
        if self.turned { rotate(x, Self::axis(), -TURN.1) } else { x }
    }
    fn to_world_dir(&self, v: V3) -> V3 {
        if self.turned { rotate(v, Self::axis(), TURN.1) } else { v }
    }
}

/// The reference's normal in the world at `x`: the gradient of its SDF by central
/// differences of step `e`.
fn ref_normal(r: &Reference, at: &Placed, x: V3, e: f64) -> V3 {
    let l = at.to_local(x);
    let g = [0, 1, 2].map(|i| {
        let mut a = l;
        let mut b = l;
        a[i] += e;
        b[i] -= e;
        ((r.sdf)(a) - (r.sdf)(b)) / (2.0 * e)
    });
    at.to_world_dir(unit(g))
}

/// An element measured: its area, unit normal and centroid in the world.
struct Element {
    area: f64,
    normal: V3,
    centroid: V3,
}

fn triangles(mesh: &Mesh, offset: V3) -> Vec<Element> {
    mesh.triangles
        .iter()
        .filter_map(|t| {
            let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
            let n = cross(sub(b, a), sub(c, a));
            let len = norm(n);
            (len > 0.0).then(|| Element {
                area: 0.5 * len,
                normal: [n[0] / len, n[1] / len, n[2] / len],
                centroid: [0, 1, 2].map(|i| (a[i] + b[i] + c[i]) / 3.0 + offset[i]),
            })
        })
        .collect()
}

/// Each Hermite crossing's normal with its quad's area in `dc_mesh`, in `collect_crossings`'s
/// order, its centroid the crossing's place.
fn hermite_quads(sdf: &Sdf, h: f64, offset: V3) -> Result<Vec<Element>, BoxError> {
    let hermite = sdf.hermite.as_ref().ok_or("no hermite")?;
    let mesh = dc_mesh(hermite, h)?;
    let tri_area = |k: usize| {
        let [a, b, c] = mesh.triangles[k].map(|i| mesh.vertices[i as usize]);
        0.5 * norm(cross(sub(b, a), sub(c, a)))
    };
    let t = hermite.topology();
    let mut out = Vec::new();
    for n in t.leaf_numbers() {
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                let Some(c) = hermite.crossings().get(n, a, i) else { continue };
                let k = out.len();
                if 2 * k + 1 >= mesh.triangles.len() {
                    return Err("more crossings than quads".into());
                }
                let mut pos = [f64::from(v[0]), f64::from(v[1]), f64::from(v[2])];
                pos[axis] += f64::from(c.fraction);
                out.push(Element {
                    area: tri_area(2 * k) + tri_area(2 * k + 1),
                    normal: unit(c.normal.map(f64::from)),
                    centroid: [0, 1, 2].map(|j| pos[j] * h + offset[j]),
                });
            }
        }
    }
    if 2 * out.len() != mesh.triangles.len() {
        return Err(format!("{} crossings, {} triangles", out.len(), mesh.triangles.len()).into());
    }
    Ok(out)
}

/// The cumulative area by angle: sorted angles and their running sums.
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
    /// The area at angles up to `theta`.
    fn at(&self, theta: f64) -> f64 {
        let k = self.angles.partition_point(|&a| a <= theta);
        if k == 0 { 0.0 } else { self.sums[k - 1] }
    }
    fn total(&self) -> f64 {
        self.sums.last().copied().unwrap_or(0.0)
    }
}

/// sup over half degrees of |F_est − F_ref| / A_ref, and the same allowing a shift of
/// `slack` degrees (a Lévy distance's form).
fn distribution_error(est: &Cumulative, rf: &Cumulative, slack: f64) -> (f64, f64) {
    let a = rf.total();
    let (mut sup, mut levy) = (0.0_f64, 0.0_f64);
    for k in 0..180 {
        let th = k as f64 + 0.5;
        let e = est.at(th);
        sup = sup.max((e - rf.at(th)).abs() / a);
        let under = rf.at(th - slack) - e;
        let over = e - rf.at(th + slack);
        levy = levy.max(under.max(over).max(0.0) / a);
    }
    (sup, levy)
}

fn directions() -> [(&'static str, V3); 2] {
    [("z", [0.0, 0.0, 1.0]), ("oblique", unit([1.0, 2.0, 3.0]))]
}

/// One mode's figures on one run.
#[derive(Clone, Copy, Default)]
struct Figures {
    area_err: f64,
    /// Area off the edge strip whose normal errs past each threshold, over the whole area.
    past: [f64; 3],
    /// Past each threshold, the edge strip counted too.
    past_all: [f64; 3],
    strip: f64,
    max_off_strip: f64,
    sup: [f64; 2],
    levy: [f64; 2],
    /// For a frustum: its side's area off the strip read at or under 0° of draft, over the
    /// side's area; and the side's mean draft read, in degrees.
    wrong_sign: f64,
    mean_draft: f64,
}

impl Figures {
    fn worst(self, o: Self) -> Self {
        let m2 = |a: [f64; 2], b: [f64; 2]| [a[0].max(b[0]), a[1].max(b[1])];
        let m3 = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|i| a[i].max(b[i]));
        Self {
            area_err: self.area_err.max(o.area_err),
            past: m3(self.past, o.past),
            past_all: m3(self.past_all, o.past_all),
            strip: self.strip.max(o.strip),
            max_off_strip: self.max_off_strip.max(o.max_off_strip),
            sup: m2(self.sup, o.sup),
            levy: m2(self.levy, o.levy),
            wrong_sign: self.wrong_sign.max(o.wrong_sign),
            // The mean draft farthest from the reference is kept by the caller.
            mean_draft: o.mean_draft,
        }
    }
}

fn measure(f: &Fixture, at: &Placed, h: f64, els: &[Element], rf: &[Cumulative; 2]) -> Figures {
    let e = 1e-7 * f.size;
    let a_ref = rf[0].total();
    let mut out = Figures::default();
    let mut total = 0.0;
    let mut est: [Vec<(f64, f64)>; 2] = [Vec::new(), Vec::new()];
    let (mut side, mut side_wrong, mut side_draft) = (0.0, 0.0, 0.0);
    for el in els {
        total += el.area;
        let n_ref = ref_normal(&f.reference, at, el.centroid, e);
        let err = angle_deg(el.normal, n_ref);
        let in_strip = (f.reference.edges)(at.to_local(el.centroid)) < h;
        for (k, t) in THRESHOLDS_DEG.iter().enumerate() {
            if err > *t {
                out.past_all[k] += el.area;
                if !in_strip {
                    out.past[k] += el.area;
                }
            }
        }
        if in_strip {
            out.strip += el.area;
        } else {
            out.max_off_strip = out.max_off_strip.max(err);
        }
        for (i, (_, d)) in directions().iter().enumerate() {
            est[i].push((angle_deg(el.normal, *d), el.area));
        }
        // A frustum's side: its reference normal within 45° of horizontal and not a cap.
        if f.draft.is_some() && !in_strip && n_ref[2].abs() < 0.7 {
            side += el.area;
            let draft = el.normal[2].clamp(-1.0, 1.0).asin().to_degrees();
            side_draft += draft * el.area;
            if draft <= 0.0 {
                side_wrong += el.area;
            }
        }
    }
    out.area_err = (total - a_ref).abs() / a_ref;
    for k in 0..3 {
        out.past[k] /= total;
        out.past_all[k] /= total;
    }
    out.strip /= total;
    for i in 0..2 {
        let c = Cumulative::new(std::mem::take(&mut est[i]));
        let (s, l) = distribution_error(&c, &rf[i], RULE_ANGLE_DEG);
        out.sup[i] = s;
        out.levy[i] = l;
    }
    if side > 0.0 {
        out.wrong_sign = side_wrong / side;
        out.mean_draft = side_draft / side;
    }
    out
}

fn reference_distribution(f: &Fixture, at: &Placed, n: usize) -> [Cumulative; 2] {
    let s = (f.reference.surface)(n);
    directions().map(|(_, d)| {
        Cumulative::new(s.iter().map(|(nl, a)| (angle_deg(at.to_world_dir(*nl), d), *a)).collect())
    })
}

/// The graph of `f` placed, the SDF at voxel `h` with Hermite data, and the world offset of
/// voxel coordinates times h.
fn evaluated(f: &Fixture, h: f64, frac: V3) -> Result<(Sdf, Placed), BoxError> {
    let moved = frac.map(|c| c * h);
    let mut g = Graph::new(Unit::Millimetre);
    let mut root = (f.build)(&mut g)?;
    if f.turned {
        root = g.add(Node::Transform(Transform::new(root).turned(TURN.0, TURN.1)))?;
    }
    if moved != [0.0; 3] {
        root = g.add(Node::Transform(Transform::new(root).moved(moved)))?;
    }
    let settings =
        Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(&g, root, &settings)?;
    Ok((sdf, Placed { turned: f.turned, moved }))
}

fn translation(sdf: &Sdf) -> V3 {
    [0, 1, 2].map(|i| sdf.meta.transform[i][3])
}

/// The largest |reference SDF| at the elements' centroids, in voxels: that the elements and
/// the reference stand in one frame.
fn residual(f: &Fixture, at: &Placed, h: f64, els: &[Element]) -> f64 {
    els.iter()
        .map(|e| (f.reference.sdf)(at.to_local(e.centroid)).abs() / h)
        .fold(0.0, f64::max)
}

fn elements(mode: &str, sdf: &Sdf, h: f64) -> Result<Vec<Element>, BoxError> {
    let t = translation(sdf);
    Ok(match mode {
        "dc_tri" => triangles(&dc_mesh(sdf.hermite.as_ref().ok_or("no hermite")?, h)?, t),
        "dc_repaired" => triangles(&dual_contouring(sdf)?, t),
        "hermite_quad" => hermite_quads(sdf, h, t)?,
        "sn_tri" => triangles(&surface_nets(sdf)?, [0.0; 3]),
        other => return Err(format!("unknown mode {other}").into()),
    })
}

fn order(sizes: &[f64], values: &[f64]) -> f64 {
    let pts: Vec<(f64, f64)> = sizes
        .iter()
        .zip(values)
        .filter(|(_, v)| **v > 0.0)
        .map(|(n, v)| ((1.0 / n).ln(), v.ln()))
        .collect();
    if pts.len() < 2 {
        return f64::NAN;
    }
    let mx = pts.iter().map(|p| p.0).sum::<f64>() / pts.len() as f64;
    let my = pts.iter().map(|p| p.1).sum::<f64>() / pts.len() as f64;
    let num: f64 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let den: f64 = pts.iter().map(|p| (p.0 - mx).powi(2)).sum();
    num / den
}

fn time_cmd(name: &str, mode: &str) -> Result<(), BoxError> {
    let f = fixtures().into_iter().find(|f| f.name == name).ok_or("no such fixture")?;
    let h = f.size / 50.0;
    let (sdf, _) = evaluated(&f, h, PLACEMENTS[2])?;
    if mode == "eval" {
        println!("time {name} eval 1/50: leaves {}", sdf.grid.topology().leaf_count());
        return Ok(());
    }
    let els = elements(mode, &sdf, h)?;
    let area: f64 = els.iter().map(|e| e.area).sum();
    println!("time {name} {mode} 1/50: elements {}, area {area:.6}", els.len());
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("time") {
        let usage = "time <fixture> <eval|mode>";
        return time_cmd(args.get(2).ok_or(usage)?, args.get(3).ok_or(usage)?);
    }
    let sizes: Vec<f64> = match args.get(1).map(String::as_str) {
        Some("small") => vec![12.5],
        _ => SIZES.to_vec(),
    };

    println!("## the reference's own error");
    for f in fixtures() {
        let at = Placed { turned: f.turned, moved: [0.0; 3] };
        let coarse = reference_distribution(&f, &at, 360);
        let fine = reference_distribution(&f, &at, 720);
        let mut apart = 0.0_f64;
        for i in 0..2 {
            for k in 0..180 {
                let th = k as f64 + 0.5;
                apart = apart.max((coarse[i].at(th) - fine[i].at(th)).abs() / fine[i].total());
            }
        }
        // The reference normal on a case exact by construction: each face's centre.
        println!(
            "reference {}: area {:.9}, F at 360 and 720 steps apart by at most {:.3e} of the area",
            f.name,
            fine[0].total(),
            apart
        );
    }
    {
        let b = [0.5, 0.4, 0.3];
        let r = Reference {
            sdf: Box::new(move |x| box_sdf(b, x)),
            edges: Box::new(|_| f64::INFINITY),
            surface: Box::new(|_| Vec::new()),
        };
        let mut worst = 0.0_f64;
        for turned in [false, true] {
            let at = Placed { turned, moved: [0.0; 3] };
            for (c, n) in [
                ([0.5, 0.1, 0.05], [1.0, 0.0, 0.0]),
                ([-0.2, 0.4, 0.1], [0.0, 1.0, 0.0]),
                ([0.1, -0.15, -0.3], [0.0, 0.0, -1.0]),
            ] {
                let x = if turned { rotate(c, Placed::axis(), TURN.1) } else { c };
                let want = at.to_world_dir(n);
                worst = worst.max(angle_deg(ref_normal(&r, &at, x, 1e-7), want));
            }
        }
        println!("reference normal on box faces' points, exact by construction: worst {worst:.3e}°");
    }

    println!("## frame: residual of elements against the reference SDF, in voxels (sphere 1/25)");
    {
        let f = fixtures().into_iter().find(|f| f.name == "sphere").ok_or("no sphere")?;
        let h = f.size / 25.0;
        let (sdf, at) = evaluated(&f, h, PLACEMENTS[2])?;
        println!("sdf transform {:?}", sdf.meta.transform);
        for mode in MODES {
            let els = elements(mode, &sdf, h)?;
            println!("frame {mode}: max |φ_ref(centroid)| / h {:.4e}", residual(&f, &at, h, &els));
        }
    }

    println!("## fixtures at HEAD: each run's residual and what it exercises");
    let mut summary: Vec<(String, usize, Figures)> = Vec::new();
    for f in fixtures() {
        let mut per_size: Vec<[Figures; 4]> = Vec::new();
        for &n in &sizes {
            let h = f.size / n;
            let mut worst = [Figures::default(); 4];
            let mut drafts = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            for frac in PLACEMENTS {
                let (sdf, at) = evaluated(&f, h, frac)?;
                let rf = reference_distribution(&f, &at, 720);
                for (m, mode) in MODES.iter().enumerate() {
                    let els = elements(mode, &sdf, h)?;
                    let res = residual(&f, &at, h, &els);
                    let fig = measure(&f, &at, h, &els, &rf);
                    if res > 1.0 {
                        println!("RESIDUAL {} 1/{n} {mode} {frac:?}: {res:.3e} voxels", f.name);
                    }
                    drafts[m].push(fig.mean_draft);
                    worst[m] = worst[m].worst(fig);
                }
            }
            for m in 0..4 {
                if let Some(alpha) = f.draft {
                    // Keep the mean draft farthest from the reference.
                    worst[m].mean_draft = drafts[m]
                        .iter()
                        .copied()
                        .max_by(|a, b| (a - alpha).abs().total_cmp(&(b - alpha).abs()))
                        .unwrap_or(f64::NAN);
                }
                let w = worst[m];
                println!(
                    "{} 1/{n} {}: area_err {:.3e}, past 1/2/5° off strip {:.3e} {:.3e} {:.3e}, \
                     with strip {:.3e} {:.3e} {:.3e}, strip {:.3e}, max off strip {:.3e}°, \
                     sup z {:.3e} oblique {:.3e}, levy1° z {:.3e} oblique {:.3e}{}",
                    f.name,
                    MODES[m],
                    w.area_err,
                    w.past[0],
                    w.past[1],
                    w.past[2],
                    w.past_all[0],
                    w.past_all[1],
                    w.past_all[2],
                    w.strip,
                    w.max_off_strip,
                    w.sup[0],
                    w.sup[1],
                    w.levy[0],
                    w.levy[1],
                    if f.draft.is_some() {
                        format!(
                            ", wrong sign {:.3e}, mean draft {:.4}° (reference {:?}°)",
                            w.wrong_sign, w.mean_draft, f.draft
                        )
                    } else {
                        String::new()
                    }
                );
            }
            per_size.push(worst);
        }
        for m in 0..4 {
            let past1: Vec<f64> = per_size.iter().map(|w| w[m].past[0]).collect();
            let maxerr: Vec<f64> = per_size.iter().map(|w| w[m].max_off_strip).collect();
            println!(
                "{} {} order: past 1° {:.3}, max off strip {:.3}",
                f.name,
                MODES[m],
                order(&sizes, &past1),
                order(&sizes, &maxerr)
            );
        }
        if let Some(k) = sizes.iter().position(|&n| n == 50.0) {
            for m in 0..4 {
                summary.push((f.name.clone(), m, per_size[k][m]));
            }
        }
    }

    if summary.is_empty() {
        return Ok(());
    }
    println!("## decision at 1/50 (rule set before measuring)");
    for (m, mode) in MODES.iter().enumerate() {
        let rows: Vec<&(String, usize, Figures)> = summary.iter().filter(|r| r.1 == m).collect();
        let past = rows.iter().map(|r| r.2.past[0]).fold(0.0, f64::max);
        let area = rows.iter().map(|r| r.2.area_err).fold(0.0, f64::max);
        let wrong = rows
            .iter()
            .filter(|r| r.0 == "frustum 1°")
            .map(|r| r.2.wrong_sign)
            .fold(0.0, f64::max);
        let maxerr = rows.iter().map(|r| r.2.max_off_strip).fold(0.0, f64::max);
        let ok = past <= RULE_FRACTION && area <= RULE_AREA && wrong == 0.0;
        println!(
            "decision {mode}: past {RULE_ANGLE_DEG}° off strip worst {past:.3e} (bound \
             {RULE_FRACTION}), area worst {area:.3e} (bound {RULE_AREA}), frustum 1° wrong sign \
             {wrong:.3e} (bound 0), max off strip {maxerr:.3e}°: {}",
            if ok { "candidate" } else { "not a candidate" }
        );
    }
    Ok(())
}
