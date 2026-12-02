//! Q35, part 2: the `distance` chamfer through the product, `Node::Blend`'s round join
//! replaced by min(a, b, (a + b − c)/√2) and its band by (1 + 1/√2)·c (`chamfer.patch`,
//! applied to a copy by `run.sh`): its Hermite data on the bevel and `dual_contouring`'s
//! vertices against the chamfer of the operands' exact distances, beside the hard Boolean's.

use std::error::Error;
use std::f64::consts::{FRAC_1_SQRT_2, PI};

use stampino::brodo::hermite::Hermite;
use stampino::brodo::tree::Axis;
use stampino::{Settings, Unit, dual_contouring, evaluate};
use stampino_param::{
    Blend, BlendOperation, Curve, Difference, Extrusion, Graph, Intersection, Node, NodeId,
    Profile, Transform, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.25;
const C: f64 = 0.45;

type V = [f64; 3];

fn turn_z(p: V, angle: f64) -> V {
    let (s, c) = angle.sin_cos();
    [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]]
}
fn turn_y(p: V, angle: f64) -> V {
    let (s, c) = angle.sin_cos();
    [c * p[0] + s * p[2], p[1], -s * p[0] + c * p[2]]
}

/// An operand with a closed-form distance.
#[derive(Clone, Copy)]
enum Solid {
    /// A box [x0, x1, y0, y1, z0, z1].
    Block([f64; 6]),
    /// A box turned about z by an angle.
    TurnedZ([f64; 6], f64),
    /// A box turned about y by an angle.
    TurnedY([f64; 6], f64),
    /// A cylinder along z: radius, z0, z1.
    Disc([f64; 3]),
}

fn block(b: [f64; 6], p: V) -> f64 {
    let [x0, x1, y0, y1, z0, z1] = b;
    let q = [
        (p[0] - 0.5 * (x0 + x1)).abs() - 0.5 * (x1 - x0),
        (p[1] - 0.5 * (y0 + y1)).abs() - 0.5 * (y1 - y0),
        (p[2] - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0),
    ];
    let out = q.iter().map(|v| v.max(0.0).powi(2)).sum::<f64>().sqrt();
    out + q[0].max(q[1]).max(q[2]).min(0.0)
}

impl Solid {
    fn distance(self, p: V) -> f64 {
        match self {
            Self::Block(b) => block(b, p),
            Self::TurnedZ(b, angle) => block(b, turn_z(p, -angle)),
            Self::TurnedY(b, angle) => block(b, turn_y(p, -angle)),
            Self::Disc([r, z0, z1]) => {
                let q = [p[0].hypot(p[1]) - r, (p[2] - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0)];
                q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0)
            }
        }
    }

    fn add(self, graph: &mut Graph) -> Result<NodeId, BoxError> {
        let rect = |[x0, x1, y0, y1, z0, z1]: [f64; 6], graph: &mut Graph| {
            let r = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
            graph.add(Node::Extrusion(Extrusion::new(r, z0, z1)))
        };
        Ok(match self {
            Self::Block(b) => rect(b, graph)?,
            Self::TurnedZ(b, angle) => {
                let n = rect(b, graph)?;
                graph.add(Node::Transform(Transform::new(n).turned([0.0, 0.0, 1.0], angle)))?
            }
            Self::TurnedY(b, angle) => {
                let n = rect(b, graph)?;
                graph.add(Node::Transform(Transform::new(n).turned([0.0, 1.0, 0.0], angle)))?
            }
            Self::Disc([r, z0, z1]) => {
                let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], r)))?;
                graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(circle), z0, z1)))?
            }
        })
    }
}

/// The union-form operands of `op`: union(a, b), −union(−a, b), −union(−a, −b).
fn union_form(op: BlendOperation, a: f64, b: f64) -> (f64, f64, f64) {
    match op {
        BlendOperation::Union => (a, b, 1.0),
        BlendOperation::Difference => (-a, b, -1.0),
        BlendOperation::Intersection => (-a, -b, -1.0),
    }
}

/// The chamfer of exact distances, or the hard Boolean for `chamfered` false, and the
/// union form's three terms (x, y, bevel).
fn field(op: BlendOperation, chamfered: bool, a: f64, b: f64) -> (f64, [f64; 3]) {
    let (x, y, sign) = union_form(op, a, b);
    let bevel = if chamfered { (x + y - C) * FRAC_1_SQRT_2 } else { f64::INFINITY };
    (sign * x.min(y).min(bevel), [x, y, bevel])
}

fn gradient(f: &dyn Fn(V) -> f64, p: V, step: f64) -> V {
    let mut g = [0.0; 3];
    for (i, gi) in g.iter_mut().enumerate() {
        let (mut q, mut r) = (p, p);
        q[i] += step;
        r[i] -= step;
        *gi = (f(q) - f(r)) / (2.0 * step);
    }
    g
}

fn norm(v: V) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn angle(n: [f32; 3], want: V) -> f64 {
    let n = n.map(f64::from);
    let d = (n[0] * want[0] + n[1] * want[1] + n[2] * want[2]) / (norm(n) * norm(want));
    d.clamp(-1.0, 1.0).acos()
}

fn at(v: [i32; 3], axis: usize, f: f64) -> V {
    let mut p = v.map(|c| f64::from(c) * H);
    p[axis] += f * H;
    p
}

struct Found {
    bevel_crossings: usize,
    bevel_group: usize,
    normal: f64,
    fraction: f64,
    sign_errors: usize,
}

fn hermite(
    set: &Hermite,
    op: BlendOperation,
    chamfered: bool,
    a: Solid,
    b: Solid,
) -> Result<Found, BoxError> {
    let phi = |p: V| field(op, chamfered, a.distance(p), b.distance(p)).0;
    let t = set.topology();
    let mut found =
        Found { bevel_crossings: 0, bevel_group: 0, normal: 0.0, fraction: 0.0, sign_errors: 0 };
    for n in t.leaf_numbers() {
        let signs = set.signs().leaf(t, n)?;
        for (axis, ax) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                let Some(c) = set.crossings().get(n, ax, i) else {
                    continue;
                };
                let ends = [phi(at(v, axis, 0.0)), phi(at(v, axis, 1.0))];
                if ends.iter().any(|e| e.abs() < 1e-6) {
                    continue;
                }
                if (ends[0] < 0.0) != (signs[i] == 1) {
                    found.sign_errors += 1;
                }
                let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
                let inside = ends[0] < 0.0;
                for _ in 0..80 {
                    let mid = 0.5 * (lo + hi);
                    if (phi(at(v, axis, mid)) < 0.0) == inside {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let exact = 0.5 * (lo + hi);
                found.fraction = found.fraction.max((f64::from(c.fraction) - exact).abs());
                // A crossing the bevel decides, clear of its edges and the operands' own.
                let p = at(v, axis, exact);
                let (_, [x, y, bevel]) = field(op, chamfered, a.distance(p), b.distance(p));
                let margin = 0.02;
                let ga = gradient(&|q| a.distance(q), p, 1e-6);
                let gb = gradient(&|q| b.distance(q), p, 1e-6);
                let smooth = (norm(ga) - 1.0).abs() < 1e-6 && (norm(gb) - 1.0).abs() < 1e-6;
                if chamfered && bevel < x.min(y) - margin && smooth {
                    found.bevel_crossings += 1;
                    let group = &set.group_names()[usize::try_from(c.group)?];
                    found.bevel_group += usize::from(group.contains("fillet"));
                    let want = gradient(&phi, p, 1e-6);
                    found.normal = found.normal.max(angle(c.normal, want));
                }
            }
        }
    }
    Ok(found)
}

fn case(name: &str, op: BlendOperation, a: Solid, b: Solid) -> Result<(), BoxError> {
    for chamfered in [false, true] {
        let mut graph = Graph::new(Unit::Millimetre);
        let (x, y) = (a.add(&mut graph)?, b.add(&mut graph)?);
        let root = match (chamfered, op) {
            (true, _) => graph.add(Node::Blend(Blend::new(op, x, y, C)))?,
            (false, BlendOperation::Union) => graph.add(Node::Union(Union::new(vec![x, y])))?,
            (false, BlendOperation::Difference) => {
                graph.add(Node::Difference(Difference::new(x, y)))?
            }
            (false, BlendOperation::Intersection) => {
                graph.add(Node::Intersection(Intersection::new(x, y)))?
            }
        };
        let settings = Settings::new(H, Settings::DEFAULT_BAND)?
            .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let sdf = evaluate(&graph, root, &settings)?;
        let set = sdf.hermite.as_ref().ok_or("no Hermite data")?;
        let found = hermite(set, op, chamfered, a, b)?;
        let mesh = dual_contouring(&sdf)?;
        // Each vertex's distance from the zero set, |φ|/|∇φ| of the exact field, overall and
        // where two of the union form's terms tie within h/2 (an edge: a bevel's for the
        // chamfer, the operands' for the hard Boolean).
        let phi = |p: V| field(op, chamfered, a.distance(p), b.distance(p)).0;
        let (mut all, mut edge, mut edges) = (0.0_f64, 0.0_f64, 0usize);
        let (mut past, mut worst) = (0usize, [0.0; 3]);
        let (mut clear_edge, mut clear_edges, mut clear_worst) = (0.0_f64, 0usize, [0.0; 3]);
        for &v in &mesh.vertices {
            let g = norm(gradient(&phi, v, 1e-6)).max(FRAC_1_SQRT_2);
            let d = phi(v).abs() / g;
            if d > all {
                worst = v;
            }
            all = all.max(d);
            past += usize::from(d > 0.1 * H);
            let (_, [x, y, bevel]) = field(op, chamfered, a.distance(v), b.distance(v));
            let mut terms = [x, y, bevel];
            terms.sort_by(f64::total_cmp);
            let operand_edge = !chamfered && (x - y).abs() < 0.5 * H;
            let bevel_edge =
                chamfered && terms[1] - terms[0] < 0.5 * H && (bevel - terms[0]).abs() < 0.5 * H;
            // Clear: the third term past h, and each operand's gradient the same within h,
            // its nearest feature a face, not an edge or corner of its own.
            let flat = |s: Solid| {
                let g0 = gradient(&|q| s.distance(q), v, 1e-6);
                (0..3).all(|i| {
                    [-H, -0.5 * H, 0.5 * H, H].iter().all(|&o| {
                        let mut q = v;
                        q[i] += o;
                        let g = gradient(&|q| s.distance(q), q, 1e-6);
                        // A cylinder's of radius 2 turns by h/4 at most; an edge's by 30° or more.
                        g[0] * g0[0] + g[1] * g0[1] + g[2] * g0[2] > 0.99
                    })
                })
            };
            let clear = terms[2] - terms[1] > H && flat(a) && flat(b);
            if operand_edge || bevel_edge {
                edges += 1;
                edge = edge.max(d);
                if clear {
                    clear_edges += 1;
                    if d > clear_edge {
                        clear_worst = v;
                    }
                    clear_edge = clear_edge.max(d);
                }
            }
        }
        println!(
            "  {name} {op:?} {}: sign errors {}, fraction off max {:.3e}, bevel crossings {} \
             ({} in a fillet group), bevel normal off max {:.3e} rad; DC {} vertices, {} \
             triangles, off the zero set max {:.4} h, at {edges} edge vertices max {:.4} h",
            if chamfered { "chamfer" } else { "hard" },
            found.sign_errors,
            found.fraction,
            found.bevel_crossings,
            found.bevel_group,
            found.normal,
            mesh.vertices.len(),
            mesh.triangles.len(),
            all / H,
            edge / H,
        );
        let (_, terms) = field(op, chamfered, a.distance(worst), b.distance(worst));
        println!(
            "    vertices past 0.1 h: {past}; the farthest at ({:.4}, {:.4}, {:.4}), union-form \
             terms ({:.4}, {:.4}, {:.4}); at {clear_edges} edge vertices clear of corners and \
             the operands' own edges max {:.4} h at ({:.4}, {:.4}, {:.4})",
            worst[0],
            worst[1],
            worst[2],
            terms[0],
            terms[1],
            terms[2],
            clear_edge / H,
            clear_worst[0],
            clear_worst[1],
            clear_worst[2]
        );
    }
    Ok(())
}

pub fn run() -> Result<(), BoxError> {
    println!("## Part 2: the distance chamfer through the product, c = {C}, h = {H}");
    // Union: an L whose concave edges are chamfered; no face of one lies in the other's.
    let ua = Solid::Block([-2.03, 0.13, -2.07, 2.07, -1.53, 1.47]);
    let ub = Solid::Block([-1.83, 2.13, -1.93, 0.07, -1.03, 0.97]);
    case("L", BlendOperation::Union, ua, ub)?;
    // Difference: a slot cut through a block, its convex edges chamfered.
    let da = Solid::Block([-2.03, 2.03, -2.07, 2.07, -1.53, 0.47]);
    let db = Solid::Block([-0.61, 0.59, -3.01, 2.99, -0.43, 1.51]);
    case("slot", BlendOperation::Difference, da, db)?;
    // Intersection: a block and a slab turned 30° about z, corners of 60° and 120°.
    let ia = Solid::Block([-2.03, 2.03, -2.07, 2.07, -1.53, 1.47]);
    let ib = Solid::TurnedZ([-1.17, 1.23, -5.01, 4.99, -5.03, 4.97], PI / 6.0);
    case("slab", BlendOperation::Intersection, ia, ib)?;
    // Intersection: a cylinder cut by a half-space tilted 30° about y.
    let ca = Solid::Disc([2.0, -2.53, 2.47]);
    let cb = Solid::TurnedY([-9.01, 8.99, -9.03, 8.97, -9.07, 0.37], PI / 6.0);
    case("cylinder", BlendOperation::Intersection, ca, cb)?;
    Ok(())
}
