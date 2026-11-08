//! Q17's spike (ROADMAP.md §3): may a curve profile meet the z axis, as a sphere's half
//! circle does, and how are its poles evaluated and built?
//!
//! A profile meeting the axis is a closed curve in (ρ, z), its control points' ρ at least
//! zero, those on the axis one run of spans along it, as a polygon's may be (the owner's
//! choice, 2026-11-09). Two such curves: `sphere`, a half circle of radius 5, two rational
//! quadratic quarters, closed by a quadratic span along the axis; and `bulb`, one cubic span
//! from (0, 0) through (4, 0) and (4, 6) to (0, 6), closed by a cubic span along the axis.
//!
//! `q17-pole sdf`: the signed distance to each turned about z, from stampino's
//! `curve::signed_distance` over the whole closed curve (S-a, today's), and with the spans on
//! the axis left out of the distance (S-b), against the exact |p| − 5 over a lattice of
//! voxel centres; the gradient of each near the poles against p / |p| (S-c); and the bulb's,
//! S-b's, against the distance to a million points of its span, a method of its own, and
//! against the same of the span moved 0.1 up, the break the comparison must see (S-d).
//!
//! `q17-pole brep`: the sphere by `arris::ops::revolve`, a half circle as an arc and the
//! axis as a line (B-a); the sphere and the bulb as stampino-brep builds a curve's
//! revolution, a NURBS surface for each span turned by `NurbsSurface::revolution`, each face
//! bounded by its four sides, assembled by arris's builder as `kernel.rs` does, its sides on
//! a pole made three ways (B-b, B-c): a degenerate edge, as `kernel.rs`'s cone apex; the
//! side left out, a loop of three; and an edge of zero length, the side's row of one point.
//! Each body checked fast and fully, its volume against the exact, written as STEP to
//! `target/step/` for `check.tcl`.

use std::error::Error;
use std::f64::consts::{FRAC_1_SQRT_2, PI};

use arris::check::{Level, check};
use arris::geom::{
    Curve as Curve3, Curve2, NurbsCurve, NurbsSurface, Profile as Sketch, ProfileLoop,
    ProfileSegment, Surface,
};
use arris::math::{Axis, Control, Frame, Interval, Point2, Point3, UnitVec2, Vec2, Vec3};
use arris::ops::measure::mass_properties;
use arris::topo::builder::{
    Assembly, Builder, EdgeKey, EdgeSpec, FaceSpec, UseSpec, VertexKey, VertexSpec, effective_uses,
};
use arris::topo::entity::{BodyKind, EdgeGeometry};
use arris::topo::{Model, Orientation};
use stampino::curve::{Search, nearest, point, signed_distance};
use stampino_param::Curve;

type BoxError = Box<dyn Error>;

const R: f64 = 5.0;
const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;

/// The sphere's profile: (0, −5) to (5, 0) to (0, 5), anticlockwise, then down the axis.
fn sphere() -> Curve {
    let w = FRAC_1_SQRT_2;
    Curve::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 3.0],
        vec![[0.0, -R], [R, -R], [R, 0.0], [R, R], [0.0, R], [0.0, 0.0], [0.0, -R]],
        vec![1.0, w, 1.0, w, 1.0, 1.0, 1.0],
    )
}

/// The sphere's spans off the axis: the half circle alone.
fn sphere_off_axis() -> Curve {
    let w = FRAC_1_SQRT_2;
    Curve::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0],
        vec![[0.0, -R], [R, -R], [R, 0.0], [R, R], [0.0, R]],
        vec![1.0, w, 1.0, w, 1.0],
    )
}

const BULB: [[f64; 2]; 4] = [[0.0, 0.0], [4.0, 0.0], [4.0, 6.0], [0.0, 6.0]];

/// The bulb's profile: its cubic span, then down the axis as a cubic of collinear points.
fn bulb() -> Curve {
    let mut points = BULB.to_vec();
    points.extend([[0.0, 4.0], [0.0, 2.0], [0.0, 0.0]]);
    Curve::new(3, vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0], points, vec![1.0; 7])
}

/// The bulb's span off the axis, moved `up`.
fn bulb_off_axis(up: f64) -> Curve {
    let points = BULB.iter().map(|[r, z]| [*r, z + up]).collect();
    Curve::new(3, vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], points, vec![1.0; 4])
}

/// The field of `closed` turned about z, S-a's: its signed distance over the whole curve.
fn whole(closed: &Curve, [x, y, z]: [f64; 3]) -> Result<f64, BoxError> {
    Ok(signed_distance(closed, [x.hypot(y), z], 1.0, &Search::DEFAULT)?)
}

/// S-b's: the distance to the spans off the axis, `off`, its sign the whole curve's.
fn left_out(closed: &Curve, off: &Curve, [x, y, z]: [f64; 3]) -> Result<f64, BoxError> {
    let p = [x.hypot(y), z];
    let size = nearest(off, p, &Search::DEFAULT)?.distance;
    let sign = signed_distance(closed, p, 1.0, &Search::DEFAULT)?;
    Ok(if sign < 0.0 { -size } else { size })
}

/// Voxel centres of the lattice of H over [−7, 7]³.
fn lattice() -> Vec<[f64; 3]> {
    let n = (7.0 / H) as i32;
    let mut out = Vec::new();
    for k in -n..n {
        for j in -n..n {
            for i in -n..n {
                out.push([i, j, k].map(|c| (f64::from(c) + 0.5) * H));
            }
        }
    }
    out
}

/// The worst of `f` against `exact` over `points`: within the band, and over the points
/// inside within a voxel of the axis.
fn compare(
    name: &str,
    points: &[[f64; 3]],
    f: impl Fn([f64; 3]) -> Result<f64, BoxError>,
    exact: impl Fn([f64; 3]) -> f64,
) -> Result<(), BoxError> {
    let (mut band, mut near_axis, mut at, mut counted, mut wrong) = (0.0_f64, 0.0_f64, [0.0; 3], 0, 0);
    for &p in points {
        let (got, want) = (f(p)?, exact(p));
        let err = (got - want).abs();
        if want.abs() <= BAND {
            counted += 1;
            if err > band {
                band = err;
                at = p;
            }
            if err > 1e-6 {
                wrong += 1;
            }
        }
        if want < 0.0 && p[0].hypot(p[1]) < H {
            near_axis = near_axis.max(err);
        }
    }
    println!(
        "{name}: {counted} points in the band, worst {band:.3e} at {at:?}, {wrong} off by over 1e-6; \
         inside within a voxel of the axis, worst {near_axis:.3e}"
    );
    Ok(())
}

/// The gradient of `f` at `p` by central differences of 1e-6.
fn gradient(f: &impl Fn([f64; 3]) -> Result<f64, BoxError>, p: [f64; 3]) -> Result<[f64; 3], BoxError> {
    let e = 1e-6;
    let mut g = [0.0; 3];
    for (k, gk) in g.iter_mut().enumerate() {
        let (mut a, mut b) = (p, p);
        a[k] += e;
        b[k] -= e;
        *gk = (f(a)? - f(b)?) / (2.0 * e);
    }
    Ok(g)
}

fn sdf() -> Result<(), BoxError> {
    let points = lattice();
    let exact = |p: [f64; 3]| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt() - R;
    let (closed, off) = (sphere(), sphere_off_axis());
    compare("S-a sphere, the whole curve", &points, |p| whole(&closed, p), exact)?;
    compare("S-b sphere, the axis left out", &points, |p| left_out(&closed, &off, p), exact)?;
    // S-c: near each pole, within a voxel of it, inside and out.
    let near_poles = [
        [0.0, 0.0, 4.75],
        [0.0, 0.0, 5.25],
        [0.1, 0.0, 4.9],
        [0.25, 0.25, 4.75],
        [0.25, 0.25, 5.25],
        [0.0, 0.0, -4.75],
        [0.25, -0.25, -5.25],
        [0.0, 0.0, 0.25],
    ];
    for (name, f) in [
        ("S-a", &(|p| whole(&closed, p)) as &dyn Fn([f64; 3]) -> Result<f64, BoxError>),
        ("S-b", &|p| left_out(&closed, &off, p)),
    ] {
        let mut worst = 0.0_f64;
        let mut report = Vec::new();
        for p in near_poles {
            let g = gradient(&f, p)?;
            let n = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
            let r = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            let cos = (g[0] * p[0] + g[1] * p[1] + g[2] * p[2]) / (n * r);
            let angle = cos.clamp(-1.0, 1.0).acos().to_degrees();
            worst = worst.max(angle);
            report.push(format!("{p:?}: |g| {n:.6}, {angle:.4}°"));
        }
        println!("S-c sphere, {name}'s gradient near the poles against p / |p|: worst {worst:.3e}°");
        for line in report {
            println!("  {line}");
        }
    }
    // S-d: the bulb against a million points of its span, and of the span moved 0.1 up.
    let (closed, off) = (bulb(), bulb_off_axis(0.0));
    for (name, up) in [("S-d bulb, the axis left out, against its span's points", 0.0), ("S-d break: against the span moved 0.1 up", 0.1)] {
        let samples = 1_000_000;
        let span = bulb_off_axis(up);
        let dense: Vec<[f64; 2]> =
            (0..=samples).map(|k| point::<f64>(&span, f64::from(k) / f64::from(samples))).collect::<Result<_, _>>()?;
        let reference = |p: [f64; 3]| -> f64 {
            let q = [p[0].hypot(p[1]), p[2]];
            let d = dense.iter().map(|s| (s[0] - q[0]).hypot(s[1] - q[1])).fold(f64::INFINITY, f64::min);
            // Inside by the even-odd rule over the dense polygon closed down the axis.
            let mut inside = false;
            for w in dense.windows(2) {
                let (a, b) = (w[0], w[1]);
                if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                    inside = !inside;
                }
            }
            if inside { -d } else { d }
        };
        // A coarser lattice for the reference's cost: every point in a quarter of the box.
        let some: Vec<[f64; 3]> =
            points.iter().copied().filter(|p| p[0] >= 0.0 && p[1] >= 0.0 && p[2] > -2.0).collect();
        compare(name, &some, |p| left_out(&closed, &off, p), reference)?;
    }
    Ok(())
}

/// A body's checks, volume against `exact`, and STEP written to `target/step/<name>.stp`.
fn report(name: &str, m: &Model, body: arris::topo::Body, exact: f64) -> Result<(), BoxError> {
    let faces = m.faces(body)?.len();
    let fast = check(m, body, Level::Fast);
    let full = check(m, body, Level::Full);
    let show = |r: &arris::check::Report| if r.is_ok() { "ok".to_string() } else { format!("{r:?}") };
    println!("{name}: {faces} faces; fast {}; full {}", show(&fast), show(&full));
    match mass_properties(m, body, &Control::NONE) {
        Ok(p) => println!("  volume {:.12} against {exact:.12}, off {:.2e}", p.volume, (p.volume - exact).abs() / exact),
        Err(e) => println!("  volume refused: {e}"),
    }
    match arris::io::step::write(m, &[body]) {
        Ok(text) => {
            std::fs::create_dir_all("target/step")?;
            std::fs::write(format!("target/step/{name}.stp"), text)?;
            println!("  written to target/step/{name}.stp");
        }
        Err(e) => println!("  write refused: {e}"),
    }
    Ok(())
}

/// B-a: the half circle as an arc and the axis as a line, turned by `revolve`, in the order
/// `order` names.
fn arc_sphere(clockwise: bool) -> Result<(), BoxError> {
    let (top, bottom, side) = (Point2::new(0.0, R), Point2::new(0.0, -R), Point2::new(R, 0.0));
    let (start, segments) = if clockwise {
        (top, vec![ProfileSegment::ArcTo { to: bottom, via: side }, ProfileSegment::LineTo(top)])
    } else {
        (bottom, vec![ProfileSegment::ArcTo { to: top, via: side }, ProfileSegment::LineTo(bottom)])
    };
    let plane = Frame::new(Point3::origin(), -Vec3::y(), Vec3::x())?;
    let sketch = Sketch { plane, outer: ProfileLoop::Path { start, segments }, holes: Vec::new() };
    let mut m = Model::default();
    let name = if clockwise { "B-a-sphere-cw" } else { "B-a-sphere-ccw" };
    match arris::ops::revolve(&mut m, &sketch, Axis::z_at(Point3::origin()), 2.0 * PI, &Control::NONE) {
        Ok((body, _)) => report(name, &m, body, 4.0 / 3.0 * PI * R.powi(3)),
        Err(e) => {
            println!("{name}: revolve refused: {e}");
            Ok(())
        }
    }
}

/// How a side of a face lying on a pole is made.
#[derive(Clone, Copy, Debug)]
enum Pole {
    Degenerate,
    LeftOut,
    ZeroLength,
}

/// A span of a profile in the xz plane: degree, knots, (ρ, z) points, weights.
struct Span {
    degree: usize,
    knots: Vec<f64>,
    points: Vec<[f64; 2]>,
    weights: Vec<f64>,
}

/// The NURBS faces of `spans` turned, anticlockwise in (ρ, z) and joined end to end, each
/// span's ends on the axis or shared with its neighbour's, assembled into one solid with
/// its poles made as `pole` says.
fn nurbs_solid(m: &mut Model, spans: &[Span], pole: Pole) -> Result<arris::topo::Body, BoxError> {
    let tolerance = m.precision().default_tolerance;
    let mut vertices: Vec<Point3> = Vec::new();
    let mut vertex = |p: Point3| -> usize {
        if let Some(k) = vertices.iter().position(|q| (q - p).norm() < 1e-9) {
            return k;
        }
        vertices.push(p);
        vertices.len() - 1
    };
    // Each edge: geometry (None for degenerate), range, start, end.
    let mut edges: Vec<(Option<NurbsCurve>, Interval, usize, usize)> = Vec::new();
    let mut faces = Vec::new();
    // The circle each span shares with the next, made once: (edge index).
    let mut shared: Option<usize> = None;
    for span in spans {
        let curve = NurbsCurve::new(
            span.degree,
            span.knots.clone(),
            span.points.iter().map(|[r, z]| Point3::new(*r, 0.0, *z)).collect(),
            span.weights.clone(),
        )?;
        let s = NurbsSurface::revolution(&curve, Point3::origin(), Vec3::z_axis(), Interval::TURN)?;
        let [nu, nv] = s.counts();
        let net: Vec<&[Point3]> = s.control_points().chunks(nv).take(nu).collect();
        let wts: Vec<&[f64]> = s.weights().chunks(nv).take(nu).collect();
        let [ku, kv] = s.knots();
        let (u0, u1) = (ku[0], ku[ku.len() - 1]);
        let (v0, v1) = (kv[0], kv[kv.len() - 1]);
        let [du, dv] = s.degree();
        // The side along u at the first or last v: a circle, or a pole.
        let ring = |last: bool| -> (Vec<Point3>, Vec<f64>) {
            let pick = |r: &[Point3]| if last { r[r.len() - 1] } else { r[0] };
            let pickw = |r: &[f64]| if last { r[r.len() - 1] } else { r[0] };
            (net.iter().map(|r| pick(r)).collect(), wts.iter().map(|r| pickw(r)).collect())
        };
        let seam = NurbsCurve::new(dv, kv.to_vec(), net[0].to_vec(), wts[0].to_vec())?;
        let (bottom, top) = (span.points[0], span.points[span.points.len() - 1]);
        let start = vertex(Point3::new(bottom[0], 0.0, bottom[1]));
        let end = vertex(Point3::new(top[0], 0.0, top[1]));
        let seam_edge = edges.len();
        edges.push((Some(seam), Interval::new(v0, v1)?, start, end));
        // The four sides: (edge or none, along u, at, forwards).
        let mut side_edge = |last: bool, on_axis: bool, at_vertex: usize| -> Result<Option<usize>, BoxError> {
            if on_axis {
                return Ok(match pole {
                    Pole::LeftOut => None,
                    Pole::Degenerate => {
                        edges.push((None, Interval::new(u0, u1)?, at_vertex, at_vertex));
                        Some(edges.len() - 1)
                    }
                    Pole::ZeroLength => {
                        let (p, w) = ring(last);
                        edges.push((Some(NurbsCurve::new(du, ku.to_vec(), p, w)?), Interval::new(u0, u1)?, at_vertex, at_vertex));
                        Some(edges.len() - 1)
                    }
                });
            }
            if !last {
                if let Some(e) = shared.take() {
                    return Ok(Some(e));
                }
            }
            let (p, w) = ring(last);
            edges.push((Some(NurbsCurve::new(du, ku.to_vec(), p, w)?), Interval::new(u0, u1)?, at_vertex, at_vertex));
            Ok(Some(edges.len() - 1))
        };
        let first_v = side_edge(false, bottom[0] == 0.0, start)?;
        let last_v = side_edge(true, top[0] == 0.0, end)?;
        if top[0] != 0.0 {
            shared = last_v;
        }
        // Walked anticlockwise in (u, v): first v along u, last u along v, last v back, first u back.
        let line = |origin: Point2, d: Vec2| Curve2::Line { origin, direction: UnitVec2::new_normalize(d) };
        let mut uses = Vec::new();
        if let Some(e) = first_v {
            uses.push((e, Orientation::Forward, line(Point2::new(0.0, v0), Vec2::new(1.0, 0.0))));
        }
        uses.push((seam_edge, Orientation::Forward, line(Point2::new(u1, 0.0), Vec2::new(0.0, 1.0))));
        if let Some(e) = last_v {
            uses.push((e, Orientation::Reversed, line(Point2::new(0.0, v1), Vec2::new(1.0, 0.0))));
        }
        uses.push((seam_edge, Orientation::Reversed, line(Point2::new(u0, 0.0), Vec2::new(0.0, 1.0))));
        faces.push((s, uses));
    }
    let mut assembly = Assembly {
        vertices: vertices.iter().map(|p| VertexSpec::New { point: *p, tolerance }).collect(),
        ..Assembly::default()
    };
    for (curve, range, start, end) in edges {
        let geometry = match curve {
            Some(c) => EdgeGeometry::Curve { curve: m.add_curve(Curve3::Nurbs(c)), range },
            None => EdgeGeometry::Degenerate { range },
        };
        assembly.edges.push(EdgeSpec::New { geometry, start: VertexKey::New(start), end: VertexKey::New(end), tolerance });
    }
    let mut shell = Vec::new();
    for (s, uses) in faces {
        let stored: Vec<_> = uses.into_iter().map(|(e, o, c)| (e, o, m.add_curve2(c))).collect();
        let loops = vec![
            effective_uses(Orientation::Forward, stored)
                .into_iter()
                .map(|(edge, orientation, pcurve)| UseSpec { edge: EdgeKey::New(edge), orientation, pcurve })
                .collect(),
        ];
        shell.push(FaceSpec::New { surface: m.add_surface(Surface::Nurbs(s)), orientation: Orientation::Forward, loops, tolerance });
    }
    assembly.shells = vec![shell];
    let (builder, _) = Builder::assemble(m, tolerance, assembly)?;
    Ok(builder.finish(m, BodyKind::Solid)?.body)
}

fn brep() -> Result<(), BoxError> {
    arc_sphere(false)?;
    arc_sphere(true)?;
    let w = FRAC_1_SQRT_2;
    let quarters = || {
        vec![
            Span { degree: 2, knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], points: vec![[0.0, -R], [R, -R], [R, 0.0]], weights: vec![1.0, w, 1.0] },
            Span { degree: 2, knots: vec![1.0, 1.0, 1.0, 2.0, 2.0, 2.0], points: vec![[R, 0.0], [R, R], [0.0, R]], weights: vec![1.0, w, 1.0] },
        ]
    };
    let bulb_span = || vec![Span { degree: 3, knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], points: BULB.to_vec(), weights: vec![1.0; 4] }];
    // The bulb's volume, π ∫ ρ² z′ dt over its span, a polynomial of degree 8 in t, exact by
    // 5-point Gauss–Legendre.
    let bulb_volume = {
        let nodes = [(0.0, 128.0 / 225.0), (0.538_469_310_105_683_1, 0.478_628_670_499_366_5), (0.906_179_845_938_664, 0.236_926_885_056_189_1)];
        let at = |t: f64| {
            let b = [(1.0 - t).powi(3), 3.0 * t * (1.0 - t).powi(2), 3.0 * t * t * (1.0 - t), t.powi(3)];
            let db = [-3.0 * (1.0 - t).powi(2), 3.0 * (1.0 - t).powi(2) - 6.0 * t * (1.0 - t), 6.0 * t * (1.0 - t) - 3.0 * t * t, 3.0 * t * t];
            let rho: f64 = (0..4).map(|k| b[k] * BULB[k][0]).sum();
            let dz: f64 = (0..4).map(|k| db[k] * BULB[k][1]).sum();
            rho * rho * dz
        };
        let mut sum = 0.0;
        for (x, wgt) in nodes {
            let xs: &[f64] = if x == 0.0 { &[0.0] } else { &[-x, x] };
            for s in xs {
                sum += wgt * at(0.5 * (s + 1.0));
            }
        }
        PI * 0.5 * sum
    };
    // The bulb's area, 2π ∫ ρ |c′| dt, by Simpson's rule on 10⁶ intervals, for check.tcl's.
    let bulb_area = {
        let f = |t: f64| {
            let b = [(1.0 - t).powi(3), 3.0 * t * (1.0 - t).powi(2), 3.0 * t * t * (1.0 - t), t.powi(3)];
            let db = [-3.0 * (1.0 - t).powi(2), 3.0 * (1.0 - t).powi(2) - 6.0 * t * (1.0 - t), 6.0 * t * (1.0 - t) - 3.0 * t * t, 3.0 * t * t];
            let rho: f64 = (0..4).map(|k| b[k] * BULB[k][0]).sum();
            let dr: f64 = (0..4).map(|k| db[k] * BULB[k][0]).sum();
            let dz: f64 = (0..4).map(|k| db[k] * BULB[k][1]).sum();
            rho * dr.hypot(dz)
        };
        let n = 1_000_000;
        let h = 1.0 / f64::from(n);
        let sum: f64 = (0..=n)
            .map(|k| {
                let w = if k == 0 || k == n { 1.0 } else if k % 2 == 1 { 4.0 } else { 2.0 };
                w * f(f64::from(k) * h)
            })
            .sum();
        2.0 * PI * sum * h / 3.0
    };
    println!("the bulb's exact volume {bulb_volume:.9}, its area {bulb_area:.6}; the sphere's area {:.6}", 4.0 * PI * R * R);
    for pole in [Pole::Degenerate, Pole::LeftOut, Pole::ZeroLength] {
        for (name, spans, exact) in [
            ("B-b-sphere", quarters(), 4.0 / 3.0 * PI * R.powi(3)),
            ("B-c-bulb", bulb_span(), bulb_volume),
        ] {
            let name = format!("{name}-{pole:?}");
            let mut m = Model::default();
            match nurbs_solid(&mut m, &spans, pole) {
                Ok(body) => report(&name, &m, body, exact)?,
                Err(e) => println!("{name}: refused: {e}"),
            }
        }
    }
    Ok(())
}

fn main() -> Result<(), BoxError> {
    match std::env::args().nth(1).as_deref() {
        Some("sdf") => sdf(),
        Some("brep") => brep(),
        _ => Err("sdf or brep".into()),
    }
}
