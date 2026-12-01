//! Q34 spike: a loft through closed sections placed on a path (ADR-0051's frame), their
//! correspondence, the interpolation between them (I1 linear, I2 cubic), the field M1 (the
//! sweep's way: the path's nearest point, the section there, the end faces), and bicubic
//! B-rep assembly in arris. Every section is a closed NURBS curve in its plane, a polygon a
//! curve of degree 1; sections correspond control point by control point, all of one degree
//! and one knot vector (scope a).

use std::env;
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, PI};

use arris::check::{Level, check};
use arris::geom::{Curve as ArrisCurve, Curve2, NurbsCurve, NurbsCurve2, NurbsSurface, Surface};
use arris::math::{Control, Frame, Interval, Point2, Point3, Precision, UnitVec2, Vec2, Vec3};
use arris::ops::measure::mass_properties;
use arris::topo::builder::{
    Assembly, Builder, EdgeKey, EdgeSpec, FaceSpec, UseSpec, VertexKey, VertexSpec,
};
use arris::topo::entity::{BodyKind, EdgeGeometry};
use arris::topo::{Model, Orientation};
use stampino::curve::{Search, point, signed_distance};
use stampino::path::Path;
use stampino::sweep::{Station, Swept};
use stampino_param::{
    Curve, Curve3d, Graph, Interpolation, Law, Node, NodeId, Profile, Sweep, Unit, crosses,
};

type V3 = [f64; 3];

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

/// A closed plane NURBS curve: degree, knots, control points, weights.
#[derive(Clone, Debug)]
struct Section {
    degree: u32,
    knots: Vec<f64>,
    points: Vec<[f64; 2]>,
    weights: Vec<f64>,
}

impl Section {
    fn curve(&self) -> Curve {
        Curve::new(self.degree, self.knots.clone(), self.points.clone(), self.weights.clone())
    }
    /// The distinct knot spans, as [a, b] in the curve's parameter.
    fn spans(&self) -> Vec<[f64; 2]> {
        let mut out = Vec::new();
        for w in self.knots.windows(2) {
            if w[1] > w[0] {
                out.push([w[0], w[1]]);
            }
        }
        out
    }
}

/// A closed polygon, anticlockwise, as a curve of degree 1 on uniform knots.
fn polygon(corners: &[[f64; 2]]) -> Section {
    let n = corners.len();
    let mut points = corners.to_vec();
    points.push(corners[0]);
    let mut knots = vec![0.0, 0.0];
    knots.extend((1..n).map(|i| i as f64 / n as f64));
    knots.extend([1.0, 1.0]);
    Section { degree: 1, knots, weights: vec![1.0; n + 1], points }
}

/// The square of half-side `a`, turned by `angle`, anticlockwise.
fn square(a: f64, angle: f64) -> Section {
    let (s, c) = angle.sin_cos();
    let corners = [[-a, -a], [a, -a], [a, a], [-a, a]];
    polygon(&corners.map(|[x, y]| [c * x - s * y, s * x + c * y]))
}

/// The circle of radius `r`, four rational quarters from (r, 0), anticlockwise.
fn circle(r: f64) -> Section {
    let w = FRAC_1_SQRT_2;
    Section {
        degree: 2,
        knots: vec![0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0],
        points: vec![
            [r, 0.0],
            [r, r],
            [0.0, r],
            [-r, r],
            [-r, 0.0],
            [-r, -r],
            [0.0, -r],
            [r, -r],
            [r, 0.0],
        ],
        weights: vec![1.0, w, 1.0, w, 1.0, w, 1.0, w, 1.0],
    }
}

/// The diamond of corners (±s, 0), (0, ±s), its edges raised to degree 2 on the circle's
/// knots: each edge's middle its middle control point, so that it corresponds to `circle`.
fn diamond(s: f64) -> Section {
    let c = [[s, 0.0], [0.0, s], [-s, 0.0], [0.0, -s]];
    let mut points = Vec::new();
    for k in 0..4 {
        let (a, b) = (c[k], c[(k + 1) % 4]);
        points.push(a);
        points.push([0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]);
    }
    points.push(c[0]);
    Section {
        degree: 2,
        knots: vec![0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0],
        points,
        weights: vec![1.0; 9],
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Interp {
    Linear,
    Cubic,
}

/// A fixture: its name, path, sections at fractions of the path, and an exact volume.
struct Fixture {
    name: &'static str,
    path: Curve3d,
    sections: Vec<(f64, Section)>,
    volume: Option<f64>,
}

/// The fixture named `name`, made afresh.
fn fixture_named(name: &str) -> Fixture {
    fixtures().into_iter().find(|f| f.name == name).unwrap()
}

fn straight(z0: f64, z1: f64) -> Curve3d {
    Curve3d::polyline(vec![[0.0, 0.0, z0], [0.0, 0.0, z1]])
}

fn quarter_arc(r: f64) -> Curve3d {
    Curve3d::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        vec![[r, 0.0, 0.0], [r, r, 0.0], [0.0, r, 0.0]],
        vec![1.0, FRAC_1_SQRT_2, 1.0],
    )
}

fn fixtures() -> Vec<Fixture> {
    vec![
        Fixture {
            name: "F1_prism",
            path: straight(0.3, 4.3),
            sections: vec![(0.0, square(1.0, 0.0)), (1.0, square(1.0, 0.0))],
            volume: Some(16.0),
        },
        Fixture {
            name: "F2_frustum",
            path: straight(0.3, 4.3),
            sections: vec![(0.0, square(1.0, 0.0)), (1.0, square(2.0, 0.0))],
            // h/3 (A1 + A2 + √(A1 A2)), sides 2 and 4, h 4.
            volume: Some(4.0 / 3.0 * (4.0 + 16.0 + 8.0)),
        },
        Fixture {
            name: "F3_twisted",
            path: straight(0.0, 4.0),
            sections: vec![
                (0.0, square(1.0, 0.0)),
                (0.5, square(1.0, FRAC_PI_4)),
                (1.0, square(1.0, FRAC_PI_2)),
            ],
            volume: None,
        },
        Fixture {
            name: "F4_uneven",
            path: straight(0.0, 4.0),
            sections: vec![
                (0.0, square(1.0, 0.0)),
                (0.1, square(1.5, 0.0)),
                (1.0, square(2.0, 0.0)),
            ],
            volume: None,
        },
        Fixture {
            name: "F5_arc",
            path: quarter_arc(10.0),
            sections: vec![
                (0.0, square(1.0, 0.0)),
                (0.5, square(1.5, 0.0)),
                (1.0, square(1.0, 0.0)),
            ],
            volume: None,
        },
        Fixture {
            name: "F6_circle_diamond",
            path: straight(0.0, 4.0),
            sections: vec![(0.0, circle(1.5)), (1.0, diamond(1.5))],
            volume: None,
        },
    ]
}

/// The sections' homogeneous control coordinates (w·x, w·y, w) interpolated along t: each a
/// law of t, linear between sections (I1) or a cubic through them (I2).
struct Morph {
    template: Section,
    laws: Vec<Law>,
}

impl Morph {
    fn new(sections: &[(f64, Section)], interp: Interp) -> Self {
        let template = sections[0].1.clone();
        let ts: Vec<f64> = sections.iter().map(|(t, _)| *t).collect();
        let count = template.points.len();
        let mut laws = Vec::with_capacity(3 * count);
        for j in 0..count {
            for c in 0..3 {
                let values: Vec<f64> = sections
                    .iter()
                    .map(|(_, s)| {
                        let w = s.weights[j];
                        if c == 2 { w } else { w * s.points[j][c] }
                    })
                    .collect();
                let law = match interp {
                    Interp::Linear => {
                        let mut knots = vec![ts[0]];
                        knots.extend(ts.iter().copied());
                        knots.push(ts[ts.len() - 1]);
                        Law::new(1, knots, values, vec![1.0; ts.len()])
                    }
                    Interp::Cubic => {
                        let fit = Interpolation::new(&ts).unwrap();
                        let pts: Vec<[f64; 1]> = values.iter().map(|v| [*v]).collect();
                        let ctrl: Vec<f64> = fit.solve(&pts).unwrap().iter().map(|p| p[0]).collect();
                        let n = ctrl.len();
                        Law::new(fit.degree() as u32, fit.knots().to_vec(), ctrl, vec![1.0; n])
                    }
                };
                laws.push(law);
            }
        }
        Self { template, laws }
    }

    /// The section at the fraction `t`.
    fn at(&self, t: f64) -> Section {
        let count = self.template.points.len();
        let mut points = Vec::with_capacity(count);
        let mut weights = Vec::with_capacity(count);
        for j in 0..count {
            let v = |c: usize| stampino::law::value::<f64>(&self.laws[3 * j + c], t).unwrap();
            let w = v(2);
            points.push([v(0) / w, v(1) / w]);
            weights.push(w);
        }
        Section { degree: self.template.degree, knots: self.template.knots.clone(), points, weights }
    }
}

/// A loft ready to evaluate: its path, its frame (the sweep's), its morph, its sections'
/// turn and the fractions it may bend at.
struct Loft<'g> {
    path: Path<'g>,
    swept: Swept<'g>,
    morph: Morph,
    turn: f64,
    breaks: Vec<f64>,
}

/// A graph holding the path and a sweep along it, whose frame the loft takes.
fn frame_graph(path: &Curve3d) -> (Graph, NodeId, NodeId) {
    let mut graph = Graph::new(Unit::Millimetre);
    let p = graph.add(Node::Curve3d(path.clone())).unwrap();
    let sq = vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let s = graph.add(Node::Sweep(Sweep::new(Profile::Polygon(sq), p, 1.0))).unwrap();
    (graph, p, s)
}

/// Twice the signed area of the control polygon: its turn's sign.
fn turn_of(s: &Section) -> f64 {
    let p = &s.points;
    let mut a = 0.0;
    for k in 0..p.len() - 1 {
        a += p[k][0] * p[k + 1][1] - p[k + 1][0] * p[k][1];
    }
    if a > 0.0 { 1.0 } else { -1.0 }
}

const SEARCH: Search = Search::DEFAULT;

impl<'g> Loft<'g> {
    fn new(graph: &'g Graph, path: NodeId, sweep: NodeId, f: &Fixture, interp: Interp) -> Self {
        let Ok(Node::Curve3d(c)) = graph.get(path) else { panic!() };
        let Ok(Node::Sweep(s)) = graph.get(sweep) else { panic!() };
        let mut breaks: Vec<f64> = f.sections.iter().map(|(t, _)| *t).collect();
        let k = c.knots();
        breaks.extend(k.iter().filter(|x| **x > k[0] && **x < k[k.len() - 1]));
        breaks.sort_by(f64::total_cmp);
        breaks.dedup();
        Self {
            path: Path::from_curve3d(c),
            swept: Swept::new(graph, s).unwrap(),
            morph: Morph::new(&f.sections, interp),
            turn: turn_of(&f.sections[0].1),
            breaks,
        }
    }

    fn station(&self, t: f64) -> Station {
        self.swept.station(t).unwrap()
    }

    /// The reference surface: the section at t, at its parameter s, placed in the frame.
    fn surface(&self, s: f64, t: f64) -> V3 {
        let c = self.morph.at(t).curve();
        let q: [f64; 2] = point(&c, s).unwrap();
        self.station(t).place(q)
    }

    fn local(st: &Station, p: V3) -> (f64, [f64; 2]) {
        let d = sub(p, st.origin);
        (dot(d, st.tangent), [dot(d, st.u), dot(d, st.v)])
    }

    fn section_distance(&self, t: f64, q: [f64; 2]) -> f64 {
        signed_distance(&self.morph.at(t).curve(), q, self.turn, &SEARCH).unwrap()
    }

    fn to_end(&self, p: V3, t: f64) -> f64 {
        let st = self.station(t);
        let (along, q) = Self::local(&st, p);
        along.hypot(self.section_distance(t, q).max(0.0))
    }

    /// M1: the section at the path's nearest point, joined with the excess over the ends.
    fn field(&self, p: V3) -> f64 {
        let mut near = self.path.nearest(p, &SEARCH).unwrap();
        for end in [0.0, 1.0] {
            let at = self.path.point(end).unwrap();
            if norm(sub(p, at)) <= near.distance {
                near.t = end;
                near.distance = norm(sub(p, at));
            }
        }
        let st = self.station(near.t);
        let (along, q) = Self::local(&st, p);
        let d = self.section_distance(near.t, q);
        let excess = if near.t <= 0.0 && along < 0.0 {
            -along
        } else if near.t >= 1.0 && along > 0.0 {
            along
        } else {
            -self.to_end(p, 0.0).min(self.to_end(p, 1.0))
        };
        if d > 0.0 && excess > 0.0 { d.hypot(excess) } else { d.max(excess) }
    }
}

// ---- The reference: the surface S(s, t) and its end faces triangulated. ----

/// The closed triangulation of the loft at `ns` points across and `nt` along each piece
/// between its breaks, so that a crease at a section is a row of it, each end a fan from its
/// points' mean.
fn reference_mesh(loft: &Loft<'_>, ns: usize, per_piece: usize) -> Vec<[V3; 3]> {
    let mut ts = vec![0.0];
    for w in loft.breaks.windows(2) {
        ts.extend((1..=per_piece).map(|j| w[0] + (w[1] - w[0]) * j as f64 / per_piece as f64));
    }
    let nt = ts.len() - 1;
    let grid: Vec<Vec<V3>> = ts
        .iter()
        .map(|&t| {
            let c = loft.morph.at(t).curve();
            let st = loft.station(t);
            (0..ns)
                .map(|i| {
                    let q: [f64; 2] = point(&c, i as f64 / ns as f64).unwrap();
                    st.place(q)
                })
                .collect()
        })
        .collect();
    let mut tris = Vec::new();
    for j in 0..nt {
        for i in 0..ns {
            let (a, b) = (grid[j][i], grid[j][(i + 1) % ns]);
            let (c, d) = (grid[j + 1][(i + 1) % ns], grid[j + 1][i]);
            tris.push([a, b, c]);
            tris.push([a, c, d]);
        }
    }
    for (j, flip) in [(0, true), (nt, false)] {
        let ring = &grid[j];
        let mut m = [0.0; 3];
        for p in ring {
            for k in 0..3 {
                m[k] += p[k] / ns as f64;
            }
        }
        for i in 0..ns {
            let (a, b) = (ring[i], ring[(i + 1) % ns]);
            tris.push(if flip { [m, b, a] } else { [m, a, b] });
        }
    }
    tris
}

/// The distance from `p` to the triangle `t`.
fn tri_distance(p: V3, [a, b, c]: [V3; 3]) -> f64 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return norm(ap);
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return norm(bp);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return norm(sub(p, [a[0] + v * ab[0], a[1] + v * ab[1], a[2] + v * ab[2]]));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return norm(cp);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return norm(sub(p, [a[0] + w * ac[0], a[1] + w * ac[1], a[2] + w * ac[2]]));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let bc = sub(c, b);
        return norm(sub(p, [b[0] + w * bc[0], b[1] + w * bc[1], b[2] + w * bc[2]]));
    }
    let n = cross(ab, ac);
    dot(ap, n).abs() / norm(n)
}

/// The winding number of the closed triangulation about `p`, by the triangles' solid
/// angles (Van Oosterom and Strackee): about 1 inside, 0 outside.
fn winding(p: V3, tris: &[[V3; 3]]) -> f64 {
    let mut sum = 0.0;
    for &[a, b, c] in tris {
        let (ra, rb, rc) = (sub(a, p), sub(b, p), sub(c, p));
        let (la, lb, lc) = (norm(ra), norm(rb), norm(rc));
        let num = dot(ra, cross(rb, rc));
        let den = la * lb * lc + dot(ra, rb) * lc + dot(ra, rc) * lb + dot(rb, rc) * la;
        sum += 2.0 * num.atan2(den);
    }
    sum / (4.0 * PI)
}

// ---- Part 1: correspondence and interpolation. ----

fn run_morph() {
    println!("## Part 1: correspondence and interpolation (I1 linear, I2 cubic)");
    for f in fixtures() {
        let spans = f.sections[0].1.spans().len();
        let same = f.sections.iter().all(|(_, s)| {
            s.degree == f.sections[0].1.degree && s.knots == f.sections[0].1.knots
        });
        let rational = f.sections.iter().any(|(_, s)| s.weights.iter().any(|w| *w != 1.0));
        println!(
            "morph {}: sections={} spans={spans} compatible={same} rational={rational}",
            f.name,
            f.sections.len()
        );
        for interp in [Interp::Linear, Interp::Cubic] {
            let morph = Morph::new(&f.sections, interp);
            let (mut crossing, mut over) = (0usize, 0.0_f64);
            for k in 0..=400 {
                let t = k as f64 / 400.0;
                let sec = morph.at(t);
                let pts = &sec.points[..sec.points.len() - 1];
                if crosses(pts) {
                    crossing += 1;
                }
                // The control points' farthest reach against the envelope of the two
                // sections about t: how far past both it goes, as a fraction of the larger.
                let reach = |s: &Section| s.points.iter().map(|p| p[0].hypot(p[1])).fold(0.0, f64::max);
                let i = f.sections.iter().rposition(|(ti, _)| *ti <= t).unwrap().min(f.sections.len() - 2);
                let env = reach(&f.sections[i].1).max(reach(&f.sections[i + 1].1));
                over = over.max((reach(&sec) - env) / env);
            }
            let first = morph.at(0.25).points[0];
            let angle = first[1].atan2(first[0]).to_degrees();
            println!(
                "morph {} {interp:?}: crossing_t={crossing} overshoot={over:.4} corner0_angle_at_t0.25={angle:.4}",
                f.name
            );
        }
    }
}

// ---- Part 2: the field M1 against the reference. ----

fn run_field() {
    println!("## Part 2: field M1 against the reference surface and triangulation");
    for (f, interp) in fixtures().into_iter().flat_map(|f| {
        let two = [Interp::Linear, Interp::Cubic];
        // Two sections: the cubic through them is the line.
        let n = if f.sections.len() > 2 { 2 } else { 1 };
        two.into_iter().take(n).map(move |i| (fixture_named(f.name), i))
    }) {
        let (graph, p, s) = frame_graph(&f.path);
        let loft = Loft::new(&graph, p, s, &f, interp);
        if f.name == "F5_arc" {
            let (a, b) = (loft.station(0.0).tangent, loft.station(1.0).tangent);
            println!("field {}: path_turn_deg={:.4}", f.name, dot(a, b).clamp(-1.0, 1.0).acos().to_degrees());
        }
        // The zero set: |M1| at points of the surface between the reference's grid.
        let mut zero_err = 0.0_f64;
        for j in 0..=60 {
            let t = (j as f64 + 0.37) / 61.0;
            for i in 0..97 {
                let sp = (i as f64 + 0.41) / 97.0;
                zero_err = zero_err.max(loft.field(loft.surface(sp, t)).abs());
            }
        }
        // The reference's own error: two triangulations' distances and windings agreeing,
        // 256 and 128 points across, and 256 and 128 along in all.
        let pieces = loft.breaks.len() - 1;
        let fine = reference_mesh(&loft, 256, 256 / pieces);
        let coarse = reference_mesh(&loft, 128, 128 / pieces);
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for t in &fine {
            for v in t {
                for k in 0..3 {
                    lo[k] = lo[k].min(v[k]);
                    hi[k] = hi[k].max(v[k]);
                }
            }
        }
        let n = 14;
        let (mut ref_err, mut wind_disagree, mut sign_errors, mut judged) = (0.0_f64, 0, 0, 0);
        let (mut max_grad, mut prism_err) = (0.0_f64, 0.0_f64);
        for a in 0..n {
            for b in 0..n {
                for c in 0..n {
                    let q = [a, b, c].map(|i| i as f64 / (n - 1) as f64 + 0.013);
                    let p = [0, 1, 2].map(|k| lo[k] - 1.0 + q[k] * (hi[k] - lo[k] + 2.0));
                    let dist = |m: &[[V3; 3]]| m.iter().map(|t| tri_distance(p, *t)).fold(f64::INFINITY, f64::min);
                    let (df, dc) = (dist(&fine), dist(&coarse));
                    let (wf, wc) = (winding(p, &fine), winding(p, &coarse));
                    ref_err = ref_err.max((df - dc).abs());
                    if (wf > 0.5) != (wc > 0.5) {
                        wind_disagree += 1;
                    }
                    let m1 = loft.field(p);
                    if df > 1e-3 {
                        judged += 1;
                        if (m1 < 0.0) != (wf > 0.5) {
                            sign_errors += 1;
                        }
                    }
                    if m1.abs() < 0.5 {
                        let e = 1e-5;
                        let g = [0, 1, 2].map(|k| {
                            let (mut u, mut v) = (p, p);
                            u[k] += e;
                            v[k] -= e;
                            (loft.field(u) - loft.field(v)) / (2.0 * e)
                        });
                        max_grad = max_grad.max(norm(g));
                    }
                    if f.name == "F1_prism" {
                        // The prism's closed form: the square's distance joined with z's.
                        let sq = (p[0].abs() - 1.0).max(0.0).hypot((p[1].abs() - 1.0).max(0.0))
                            + (p[0].abs() - 1.0).max(p[1].abs() - 1.0).min(0.0);
                        let ez = (0.3 - p[2]).max(p[2] - 4.3);
                        let exact = if sq > 0.0 && ez > 0.0 { sq.hypot(ez) } else { sq.max(ez) };
                        prism_err = prism_err.max((m1 - exact).abs());
                    }
                }
            }
        }
        println!(
            "field {} {interp:?}: zero_set_err={zero_err:.3e} ref_err={ref_err:.3e} winding_disagree={wind_disagree} judged={judged} sign_errors={sign_errors} max_grad={max_grad:.4}",
            f.name
        );
        if f.name == "F1_prism" {
            println!("field {}: closed_form_err={prism_err:.3e}", f.name);
        }
    }
}

// ---- Part 3: the B-rep. ----

/// A bicubic (or lower) spline through `grid[i][j]` at uniform parameters, i along u.
fn fit_surface(grid: &[Vec<V3>]) -> NurbsSurface {
    let (nu, nv) = (grid.len(), grid[0].len());
    let uu: Vec<f64> = (0..nu).map(|i| i as f64 / (nu - 1) as f64).collect();
    let vv: Vec<f64> = (0..nv).map(|j| j as f64 / (nv - 1) as f64).collect();
    let (iu, iv) = (Interpolation::new(&uu).unwrap(), Interpolation::new(&vv).unwrap());
    let rows: Vec<Vec<V3>> = grid.iter().map(|r| iv.solve(r).unwrap()).collect();
    let mut ctrl = vec![vec![[0.0; 3]; nv]; nu];
    for j in 0..nv {
        let col: Vec<V3> = (0..nu).map(|i| rows[i][j]).collect();
        for (i, p) in iu.solve(&col).unwrap().into_iter().enumerate() {
            ctrl[i][j] = p;
        }
    }
    let flat: Vec<Point3> = ctrl.iter().flatten().map(|&[x, y, z]| Point3::new(x, y, z)).collect();
    NurbsSurface::new(
        [iu.degree(), iv.degree()],
        [iu.knots().to_vec(), iv.knots().to_vec()],
        flat,
        vec![1.0; nu * nv],
    )
    .unwrap()
}

/// A patch's row at v's first (`last` false) or last control index, or column at u's.
fn edge_of(s: &NurbsSurface, along_u: bool, last: bool) -> NurbsCurve {
    let [nu, nv] = s.counts();
    let pts = s.control_points();
    let (deg, knots, ctrl): (usize, Vec<f64>, Vec<Point3>) = if along_u {
        let j = if last { nv - 1 } else { 0 };
        (s.degree()[0], s.knots()[0].to_vec(), (0..nu).map(|i| pts[i * nv + j]).collect())
    } else {
        let i = if last { nu - 1 } else { 0 };
        (s.degree()[1], s.knots()[1].to_vec(), (0..nv).map(|j| pts[i * nv + j]).collect())
    };
    let n = ctrl.len();
    NurbsCurve::new(deg, knots, ctrl, vec![1.0; n]).unwrap()
}

/// Points across a curve's knot span.
const ACROSS: usize = 17;
/// Points along each piece of the path.
const ALONG: usize = 17;

/// The loft as an arris solid: a patch for each knot span of the sections and each piece
/// between the breaks, plane ends; with its largest deviation from the surface at the
/// midpoints between the points fitted through.
fn build_brep(loft: &Loft<'_>) -> (Model, arris::topo::Body, f64) {
    let spans = loft.morph.template.spans();
    let across = if loft.morph.template.degree == 1 { 2 } else { ACROSS };
    let (kk, pp) = (spans.len(), loft.breaks.len() - 1);
    let mut patches = vec![vec![None; kk]; pp];
    let mut max_dev = 0.0_f64;
    for m in 0..pp {
        let (t0, t1) = (loft.breaks[m], loft.breaks[m + 1]);
        for (k, &[s0, s1]) in spans.iter().enumerate() {
            let s_of = |u: f64| s0 + (s1 - s0) * u;
            let t_of = |v: f64| t0 + (t1 - t0) * v;
            let grid: Vec<Vec<V3>> = (0..across)
                .map(|i| {
                    let u = i as f64 / (across - 1) as f64;
                    (0..ALONG).map(|j| loft.surface(s_of(u), t_of(j as f64 / (ALONG - 1) as f64))).collect()
                })
                .collect();
            let surf = fit_surface(&grid);
            for i in 0..across - 1 {
                for j in 0..ALONG - 1 {
                    let (u, v) = ((i as f64 + 0.5) / (across - 1) as f64, (j as f64 + 0.5) / (ALONG - 1) as f64);
                    let got = surf.eval(u, v).point;
                    let want = loft.surface(s_of(u), t_of(v));
                    max_dev = max_dev.max(norm(sub([got.x, got.y, got.z], want)));
                }
            }
            patches[m][k] = Some(surf);
        }
    }
    let patch = |m: usize, k: usize| patches[m][k % kk].as_ref().unwrap();

    let mut model = Model::new(Precision::default()).unwrap();
    let tol = model.precision().default_tolerance;
    // Vertex (b, k): the span k's start at break b.
    let vtx = |b: usize, k: usize| b * kk + (k % kk);
    let mut vertices = Vec::new();
    for b in 0..=pp {
        for &[s0, _] in &spans {
            let p = loft.surface(s0, loft.breaks[b]);
            vertices.push(VertexSpec::New { point: Point3::new(p[0], p[1], p[2]), tolerance: tol });
        }
    }
    let mut edges = Vec::new();
    let mut add_edge = |model: &mut Model, c: NurbsCurve, a: usize, b: usize| {
        let id = model.add_curve(ArrisCurve::Nurbs(c));
        edges.push(EdgeSpec::New {
            geometry: EdgeGeometry::Curve { curve: id, range: Interval::new(0.0, 1.0).unwrap() },
            start: VertexKey::New(a),
            end: VertexKey::New(b),
            tolerance: tol,
        });
        edges.len() - 1
    };
    // Longitudinal edges L[m][k] from (m, k) to (m + 1, k), u = 0 of patch (m, k).
    let mut long = vec![vec![0; kk]; pp];
    for m in 0..pp {
        for k in 0..kk {
            long[m][k] = add_edge(&mut model, edge_of(patch(m, k), false, false), vtx(m, k), vtx(m + 1, k));
        }
    }
    // Cross edges C[b][k] from (b, k) to (b, k + 1), v = 0 of patch (b, k), or v = 1 of
    // the last piece's at the last break.
    let mut crossing = vec![vec![0; kk]; pp + 1];
    for b in 0..=pp {
        for k in 0..kk {
            let c = if b < pp { edge_of(patch(b, k), true, false) } else { edge_of(patch(pp - 1, k), true, true) };
            crossing[b][k] = add_edge(&mut model, c, vtx(b, k), vtx(b, k + 1));
        }
    }
    let line = |model: &mut Model, o: [f64; 2], d: [f64; 2]| {
        model.add_curve2(Curve2::Line {
            origin: Point2::new(o[0], o[1]),
            direction: UnitVec2::new_normalize(Vec2::new(d[0], d[1])),
        })
    };
    let mut faces = Vec::new();
    for m in 0..pp {
        for k in 0..kk {
            let sid = model.add_surface(Surface::Nurbs(patch(m, k).clone()));
            let (bottom, right) = (line(&mut model, [0.0, 0.0], [1.0, 0.0]), line(&mut model, [1.0, 0.0], [0.0, 1.0]));
            let (top, left) = (line(&mut model, [0.0, 1.0], [1.0, 0.0]), line(&mut model, [0.0, 0.0], [0.0, 1.0]));
            faces.push(FaceSpec::New {
                surface: sid,
                orientation: Orientation::Forward,
                loops: vec![vec![
                    UseSpec { edge: EdgeKey::New(crossing[m][k]), orientation: Orientation::Forward, pcurve: bottom },
                    UseSpec { edge: EdgeKey::New(long[m][(k + 1) % kk]), orientation: Orientation::Forward, pcurve: right },
                    UseSpec { edge: EdgeKey::New(crossing[m + 1][k]), orientation: Orientation::Reversed, pcurve: top },
                    UseSpec { edge: EdgeKey::New(long[m][k]), orientation: Orientation::Reversed, pcurve: left },
                ]],
                tolerance: tol,
            });
        }
    }
    // The ends: planes normal to the path, back along it at the start, their edges the
    // cross edges drawn on them by their control points.
    for (b, back) in [(0, true), (pp, false)] {
        let st = loft.station(loft.breaks[b]);
        let sign = if back { -1.0 } else { 1.0 };
        let z = st.tangent.map(|c| sign * c);
        let frame = Frame::new(
            Point3::new(st.origin[0], st.origin[1], st.origin[2]),
            Vec3::new(z[0], z[1], z[2]),
            Vec3::new(st.u[0], st.u[1], st.u[2]),
        )
        .unwrap();
        let y = cross(z, st.u);
        let sid = model.add_surface(Surface::Plane { frame });
        let order: Vec<usize> = if back { (0..kk).rev().collect() } else { (0..kk).collect() };
        let mut uses = Vec::new();
        for k in order {
            let c = if b < pp { edge_of(patch(b, k), true, false) } else { edge_of(patch(pp - 1, k), true, true) };
            let pts: Vec<Point2> = c
                .control_points()
                .iter()
                .map(|p| {
                    let d = sub([p.x, p.y, p.z], st.origin);
                    Point2::new(dot(d, st.u), dot(d, y))
                })
                .collect();
            let n = pts.len();
            let p2 = NurbsCurve2::new(c.degree(), c.knots().to_vec(), pts, vec![1.0; n]).unwrap();
            let pid = model.add_curve2(Curve2::Nurbs(p2));
            uses.push(UseSpec {
                edge: EdgeKey::New(crossing[b][k]),
                orientation: if back { Orientation::Reversed } else { Orientation::Forward },
                pcurve: pid,
            });
        }
        faces.push(FaceSpec::New { surface: sid, orientation: Orientation::Forward, loops: vec![uses], tolerance: tol });
    }
    let assembly = Assembly { vertices, edges, shells: vec![faces], ..Assembly::default() };
    let (builder, _) = Builder::assemble(&mut model, tol, assembly).unwrap();
    let built = builder.finish(&mut model, BodyKind::Solid).unwrap();
    (model, built.body, max_dev)
}

fn run_brep() {
    println!("## Part 3: B-rep, arris Level::Full and mass_properties");
    for (f, interp) in fixtures().into_iter().flat_map(|f| {
        let n = if f.sections.len() > 2 { 2 } else { 1 };
        [Interp::Linear, Interp::Cubic].into_iter().take(n).map(move |i| (fixture_named(f.name), i))
    }) {
        let (graph, p, s) = frame_graph(&f.path);
        let loft = Loft::new(&graph, p, s, &f, interp);
        let (model, body, max_dev) = build_brep(&loft);
        let fast_ok = check(&model, body, Level::Fast).is_ok();
        let full = check(&model, body, Level::Full);
        let full_ok = full.is_ok();
        if !full_ok {
            println!("brep {}: full_check_report={full:?}", f.name);
        }
        let vol = mass_properties(&model, body, &Control::NONE).unwrap().volume;
        let tail = f.volume.map_or(String::new(), |ev| format!(" exact={ev:.6} rel_err={:.3e}", (vol - ev).abs() / ev));
        println!(
            "brep {} {interp:?}: pieces={} max_dev={max_dev:.3e} fast_ok={fast_ok} full_ok={full_ok} vol={vol:.6}{tail}",
            f.name,
            loft.breaks.len() - 1
        );
    }
}

fn main() {
    match env::args().nth(1).as_deref() {
        Some("morph") => run_morph(),
        Some("field") | Some("time_field") => run_field(),
        Some("brep") | Some("time_brep") => run_brep(),
        _ => {
            run_morph();
            run_field();
            run_brep();
        }
    }
}
