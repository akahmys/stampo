//! M9's acceptance (ROADMAP.md §2), its SDF, Hermite data and STL, each against a reference
//! worked out apart (TESTING.md T8); the B-rep's and STEP's are `stampino-brep`'s
//! `tests/acceptance_m9.rs`, and a chamfer's sharp bevel edges `tests/chamfer.rs`'s.
//!
//! - **The path.** `Curve3d::through` 17 points of a helix of radius 4 rising 6 in a turn,
//!   at parameters spaced unevenly; it is a `Kind::Path`. The references evaluate it by de
//!   Boor's algorithm from its control points, weights and knots, written here, and find a
//!   point's nearest on it by 256 samples and a golden-section search about the nearest.
//! - **A ruled surface.** Between the curve and the curve moved up by 2, thickened by 1: at
//!   every leaf voxel the value is the distance to the ribbon, its edges included, less ½,
//!   clamped to the band and rounded, within `FIELD`.
//! - **A sweep.** A circle of radius 0.6 along the curve: where the nearest point of the
//!   path lies within its middle, a tenth of it away from either end, the value is the
//!   distance to the path less 0.6, within `FIELD` (Q33's bound, ADR-0051). Each crossing
//!   there lies where that changes sign along its edge, within `FRACTION` of a voxel, its
//!   normal within `NORMAL` of its gradient; none reached `NoNormal`, which refuses the
//!   evaluation. `dual_contouring`'s mesh is closed, each vertex there within `MESH` of a
//!   voxel of the zero set, and it is written as binary STL.
//! - **A loft.** A circle of radius 1 lofted to one of radius 2 along a straight path from
//!   z = 0.3 to 4.3: the frustum. Each crossing lies within `ZERO` of it (Q34's bound,
//!   ADR-0052) and the mesh is closed, each vertex within `MESH` of a voxel of it, and
//!   written as binary STL.
//!
//! Each bound was set before it was measured (the acceptance's plan, 2026-12-04).

/// What the tests share.
pub mod common;

use common::{angle, centre, clamped, polygon, smooth_gradient};

use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::TAU;
use std::sync::OnceLock;

use brodo::hermite::Hermite;
use brodo::tree::Axis;
use stampino::{Mesh, Sdf, Settings, Unit, dual_contouring, evaluate, write_stl};
use stampino_param::{
    Curve, Curve3d, Graph, Kind, Law, Loft, Node, NodeId, Profile, Ruled, Section, Sweep,
    Thickening,
};

type BoxError = Box<dyn Error + Send + Sync>;
type V = [f64; 3];

const H: f64 = 0.25;
const BAND: f64 = 3.0 * H;
/// A grid value's error against its reference: Q33's 10⁻⁵ (ADR-0051).
const FIELD: f64 = 1e-5;
/// A crossing's fraction's error, in voxels.
const FRACTION: f64 = 1e-6;
/// A crossing's normal's error against the reference's gradient, in radians.
const NORMAL: f64 = 1e-5;
/// How far a loft's crossing may lie from its zero set: Q34's 10⁻⁴ mm (ADR-0052).
const ZERO: f64 = 1e-4;
/// How far a mesh's vertex may lie from the zero set, in voxels.
const MESH: f64 = 0.25;
/// The helix's radius and rise in a turn.
const RADIUS: f64 = 4.0;
const RISE: f64 = 6.0;
/// The sweep's circle's radius; the ribbon's height and thickness.
const TUBE: f64 = 0.6;
const HEIGHT: f64 = 2.0;
const THICK: f64 = 1.0;
/// The loft's path's ends and its circles' radii there.
const Z: [f64; 2] = [0.3, 4.3];
const R: [f64; 2] = [1.0, 2.0];

/// 17 points of the helix at fractions of the turn spaced unevenly, closer at its start.
fn helix_points() -> Vec<V> {
    (0..=16)
        .map(|k| {
            let a = f64::from(k) / 16.0;
            let s = a + 0.15 * a * (1.0 - a);
            [RADIUS * (TAU * s).cos(), RADIUS * (TAU * s).sin(), RISE * s]
        })
        .collect()
}

/// How many spans the nearest point's first search samples [0, 1] in.
const SAMPLES: u32 = 256;

/// A rational curve in space of degree at most 3 evaluated by de Boor's algorithm on its
/// homogeneous points, and its points at `SAMPLES` + 1 parameters evenly spaced.
struct Nurbs {
    degree: usize,
    knots: Vec<f64>,
    points: Vec<[f64; 4]>,
    samples: Vec<V>,
}

impl Nurbs {
    fn of(curve: &Curve3d) -> Self {
        let points = curve
            .points()
            .iter()
            .zip(curve.weights())
            .map(|(p, w)| [p[0] * w, p[1] * w, p[2] * w, *w])
            .collect();
        let mut nurbs = Self {
            degree: usize::try_from(curve.degree()).unwrap_or(0),
            knots: curve.knots().to_vec(),
            points,
            samples: Vec::new(),
        };
        assert!(nurbs.degree <= 3, "degree {}", nurbs.degree);
        nurbs.samples =
            (0..=SAMPLES).map(|i| nurbs.at(f64::from(i) / f64::from(SAMPLES))).collect();
        nurbs
    }

    /// The point at `u`, the last span taking the last knot.
    fn at(&self, u: f64) -> V {
        let p = self.degree;
        let last = self.points.len() - 1;
        let k = (p..=last).rfind(|&k| self.knots[k] <= u).unwrap_or(p);
        let mut d = [[0.0; 4]; 4];
        for (j, slot) in d.iter_mut().enumerate().take(p + 1) {
            *slot = self.points[k - p + j];
        }
        for r in 1..=p {
            for j in (r..=p).rev() {
                let i = k - p + j;
                let span = self.knots[i + p + 1 - r] - self.knots[i];
                let a = if span > 0.0 { (u - self.knots[i]) / span } else { 0.0 };
                d[j] = [0, 1, 2, 3].map(|c| (1.0 - a) * d[j - 1][c] + a * d[j][c]);
            }
        }
        let [x, y, z, w] = d[p];
        [x / w, y / w, z / w]
    }
}

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn length(a: V) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}

/// The smallest of `distance` from a point of `curve` over [0, 1]: its least at the curve's
/// samples, then a golden-section search across the samples either side; with the
/// parameter it is at.
fn least(curve: &Nurbs, distance: &dyn Fn(V) -> f64) -> (f64, f64) {
    let at = |i: usize| f64::from(u32::try_from(i).unwrap_or(0)) / f64::from(SAMPLES);
    let near: Vec<f64> = curve.samples.iter().map(|&q| distance(q)).collect();
    let best = (0..near.len()).min_by(|&a, &b| near[a].total_cmp(&near[b])).unwrap_or(0);
    let (mut lo, mut hi) = (at(best.saturating_sub(2)), at((best + 2).min(near.len() - 1)));
    let f = |u: f64| distance(curve.at(u));
    let g = (5.0_f64.sqrt() - 1.0) / 2.0;
    let (mut a, mut b) = (hi - g * (hi - lo), lo + g * (hi - lo));
    let (mut fa, mut fb) = (f(a), f(b));
    for _ in 0..80 {
        if fa < fb {
            (hi, b, fb) = (b, a, fa);
            a = hi - g * (hi - lo);
            fa = f(a);
        } else {
            (lo, a, fa) = (a, b, fb);
            b = lo + g * (hi - lo);
            fb = f(b);
        }
    }
    let u = 0.5 * (lo + hi);
    (f(u), u)
}

/// `p`'s distance from the curve and the parameter of its nearest point.
fn to_curve(curve: &Nurbs, p: V) -> (f64, f64) {
    least(curve, &|q| length(sub(p, q)))
}

/// `p`'s distance from the segment from `a` up by `HEIGHT`.
fn to_upright(a: V, p: V) -> f64 {
    let z = (p[2] - a[2]).clamp(0.0, HEIGHT);
    length(sub(p, [a[0], a[1], a[2] + z]))
}

/// `p`'s signed distance from the frustum, by its meridian's quadrilateral: a solid of
/// revolution's distance is its section's.
fn frustum(p: V) -> f64 {
    let quad = [[0.0, Z[0]], [R[0], Z[0]], [R[1], Z[1]], [0.0, Z[1]]];
    polygon([p[0].hypot(p[1]), p[2]], &quad)
}

fn settings() -> Result<Settings, BoxError> {
    Ok(Settings::new(H, 3)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?)
}

/// A graph holding the helix through its points, and the path's node.
fn with_helix() -> Result<(Graph, NodeId, Curve3d), BoxError> {
    let curve = Curve3d::through(&helix_points())?;
    let mut graph = Graph::new(Unit::Millimetre);
    let path = graph.add(Node::Curve3d(curve.clone()))?;
    assert_eq!(graph.get(path)?.kind(), Kind::Path);
    Ok((graph, path, curve))
}

/// The curve passes through each of its points at their chord-length fractions.
#[test]
fn the_path_passes_through_its_points() -> Result<(), BoxError> {
    let points = helix_points();
    let curve = Nurbs::of(&Curve3d::through(&points)?);
    let chords: Vec<f64> = points.windows(2).map(|w| length(sub(w[1], w[0]))).collect();
    let total: f64 = chords.iter().sum();
    let mut sum = 0.0;
    for (k, p) in points.iter().enumerate() {
        let off = length(sub(curve.at(sum / total), *p));
        assert!(off < 1e-9, "point {k} missed by {off}");
        sum += chords.get(k).copied().unwrap_or(0.0);
    }
    Ok(())
}

/// Each leaf voxel's value, and how many there are; for each, `check` given its point.
fn leaf_values(sdf: &Sdf, check: &mut dyn FnMut(V, f64)) -> Result<usize, BoxError> {
    let (t, f) = (sdf.grid.topology(), sdf.grid.field());
    let mut voxels = 0;
    for n in t.leaf_numbers() {
        for (v, got) in t.leaf_voxels(n)?.zip(f.leaf(t, n)?) {
            check(centre(v, H), f64::from(*got));
            voxels += 1;
        }
    }
    Ok(voxels)
}

/// The ribbon between the helix and the helix moved up, thickened: every leaf voxel's value
/// is its distance from the ribbon less half the thickness.
#[test]
fn a_ruled_surface_between_curves_through_points_is_thickened() -> Result<(), BoxError> {
    let (mut graph, from, curve) = with_helix()?;
    let moved = Curve3d::new(
        curve.degree(),
        curve.knots().to_vec(),
        curve.points().iter().map(|p| [p[0], p[1], p[2] + HEIGHT]).collect(),
        curve.weights().to_vec(),
    );
    let to = graph.add(Node::Curve3d(moved))?;
    let surface = graph.add(Node::Ruled(Ruled::new(from, to)))?;
    let law = graph.add(Node::Law(Law::constant(THICK)))?;
    let root = graph.add(Node::Thickening(Thickening::new(surface, law, 1.0)))?;
    let sdf = evaluate(&graph, root, &settings()?)?;
    let curve = Nurbs::of(&curve);
    let mut worst: f64 = 0.0;
    let voxels = leaf_values(&sdf, &mut |p, got| {
        let (d, _) = least(&curve, &|q| to_upright(q, p));
        let want = f64::from(clamped(BAND, d - 0.5 * THICK));
        worst = worst.max((got - want).abs());
    })?;
    assert!(voxels > 1000, "{voxels} voxels");
    assert!(worst <= FIELD, "a value {worst} off");
    Ok(())
}

/// A shape's SDF and what its reference needs, made once for every test of the binary that
/// reads it.
fn once<T>(
    cell: &'static OnceLock<Result<T, String>>,
    made: fn() -> Result<T, BoxError>,
) -> Result<&'static T, BoxError> {
    cell.get_or_init(|| made().map_err(|e| e.to_string())).as_ref().map_err(|e| e.clone().into())
}

/// The sweep of a circle along the helix, evaluated with Hermite data, and the helix.
fn tube() -> Result<&'static (Sdf, Nurbs), BoxError> {
    static CELL: OnceLock<Result<(Sdf, Nurbs), String>> = OnceLock::new();
    once(&CELL, || {
        let (mut graph, path, curve) = with_helix()?;
        let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], TUBE)))?;
        let root = graph.add(Node::Sweep(Sweep::new(Profile::Curve(circle), path, 1.0)))?;
        Ok((evaluate(&graph, root, &settings()?)?, Nurbs::of(&curve)))
    })
}

/// The tube's reference where it holds, its nearest point a tenth of the path from its ends.
fn tube_field(curve: &Nurbs, p: V) -> Option<f64> {
    let (d, u) = to_curve(curve, p);
    (0.1..=0.9).contains(&u).then_some(d - TUBE)
}

#[test]
fn a_sweep_along_a_curve_through_points_is_its_tube() -> Result<(), BoxError> {
    let (sdf, curve) = tube()?;
    let (mut worst, mut checked): (f64, usize) = (0.0, 0);
    leaf_values(sdf, &mut |p, got| {
        if let Some(d) = tube_field(curve, p) {
            worst = worst.max((got - f64::from(clamped(BAND, d))).abs());
            checked += usize::from(d.abs() < BAND);
        }
    })?;
    assert!(checked > 1000, "{checked} voxels within the band checked");
    assert!(worst <= FIELD, "a value {worst} off");
    Ok(())
}

/// A crossing: its voxel, axis, fraction and normal.
struct Crossing {
    v: [i32; 3],
    axis: usize,
    fraction: f64,
    normal: V,
}

fn crossings(set: &Hermite) -> Result<Vec<Crossing>, BoxError> {
    let t = set.topology();
    let mut out = Vec::new();
    for n in t.leaf_numbers() {
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                if let Some(c) = set.crossings().get(n, a, i) {
                    out.push(Crossing {
                        v,
                        axis,
                        fraction: f64::from(c.fraction),
                        normal: c.normal.map(f64::from),
                    });
                }
            }
        }
    }
    Ok(out)
}

/// The point at fraction `f` along `axis` from voxel `v`'s corner.
fn at(v: [i32; 3], axis: usize, f: f64) -> V {
    let mut p = v.map(|c| f64::from(c) * H);
    p[axis] += f * H;
    p
}

/// Where `field` changes sign along the edge from `v` along `axis`, by bisection.
fn exact_fraction(field: &dyn Fn(V) -> f64, v: [i32; 3], axis: usize) -> f64 {
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    let inside = field(at(v, axis, 0.0)) < 0.0;
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if (field(at(v, axis, mid)) < 0.0) == inside {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

#[test]
fn a_sweep_s_crossings_lie_on_its_tube() -> Result<(), BoxError> {
    let (sdf, curve) = tube()?;
    let set = sdf.hermite.as_ref().ok_or("no Hermite data")?;
    let field = |p: V| to_curve(curve, p).0 - TUBE;
    let (mut fraction, mut normal, mut checked): (f64, f64, usize) = (0.0, 0.0, 0);
    for x in crossings(set)? {
        let ends = [at(x.v, x.axis, 0.0), at(x.v, x.axis, 1.0)];
        if ends.iter().any(|&p| tube_field(curve, p).is_none()) {
            continue;
        }
        let exact = exact_fraction(&field, x.v, x.axis);
        fraction = fraction.max((x.fraction - exact).abs());
        let p = at(x.v, x.axis, x.fraction);
        let want = smooth_gradient(&field, p).ok_or("the tube's gradient")?;
        normal = normal.max(angle(x.normal, want));
        checked += 1;
    }
    assert!(checked > 1000, "{checked} crossings checked");
    assert!(fraction <= FRACTION, "a fraction {fraction} off");
    assert!(normal <= NORMAL, "a normal {normal} rad off");
    Ok(())
}

/// Whether every edge of `mesh` is shared by exactly two of its triangles, running once each
/// way.
fn closed(mesh: &Mesh) -> bool {
    let mut edges = BTreeMap::<(u32, u32), (u32, i32)>::new();
    for t in &mesh.triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (count, way) = edges.entry((a.min(b), a.max(b))).or_default();
            *count += 1;
            *way += if a < b { 1 } else { -1 };
        }
    }
    edges.values().all(|&(count, way)| count == 2 && way == 0)
}

/// `sdf`'s mesh by `dual_contouring`, closed and written as binary STL: 84 bytes and 50 a
/// triangle.
fn meshed(sdf: &Sdf) -> Result<Mesh, BoxError> {
    let mesh = dual_contouring(sdf)?;
    assert!(closed(&mesh), "the mesh is not closed");
    let stl = write_stl(&mesh)?;
    assert_eq!(stl.len(), 84 + 50 * mesh.triangles.len(), "the STL's length");
    Ok(mesh)
}

#[test]
fn a_sweep_s_mesh_is_closed_on_its_tube() -> Result<(), BoxError> {
    let (sdf, curve) = tube()?;
    let mesh = meshed(sdf)?;
    let (mut worst, mut checked): (f64, usize) = (0.0, 0);
    for &p in &mesh.vertices {
        if let Some(d) = tube_field(curve, p) {
            worst = worst.max(d.abs() / H);
            checked += 1;
        }
    }
    assert!(checked > 500, "{checked} vertices checked");
    assert!(worst <= MESH, "a vertex {worst} voxels off");
    Ok(())
}

/// The loft of a circle of radius 1 to one of radius 2 along a straight path, with Hermite
/// data.
fn cone() -> Result<&'static Sdf, BoxError> {
    static CELL: OnceLock<Result<Sdf, String>> = OnceLock::new();
    once(&CELL, || {
        let mut graph = Graph::new(Unit::Millimetre);
        let line = Curve3d::polyline(vec![[0.0, 0.0, Z[0]], [0.0, 0.0, Z[1]]]);
        let path = graph.add(Node::Curve3d(line))?;
        let [a, b] = R.map(|r| graph.add(Node::Curve(Curve::circle([0.0, 0.0], r))));
        let sections =
            vec![Section::new(0.0, Profile::Curve(a?)), Section::new(1.0, Profile::Curve(b?))];
        let root = graph.add(Node::Loft(Loft::new(path, sections, 2.0)))?;
        Ok(evaluate(&graph, root, &settings()?)?)
    })
}

#[test]
fn a_loft_s_crossings_lie_on_its_frustum() -> Result<(), BoxError> {
    let sdf = cone()?;
    let set = sdf.hermite.as_ref().ok_or("no Hermite data")?;
    let (mut worst, mut checked): (f64, usize) = (0.0, 0);
    for x in crossings(set)? {
        worst = worst.max(frustum(at(x.v, x.axis, x.fraction)).abs());
        checked += 1;
    }
    assert!(checked > 1000, "{checked} crossings checked");
    assert!(worst <= ZERO, "a crossing {worst} mm off");
    Ok(())
}

#[test]
fn a_loft_s_mesh_is_closed_on_its_frustum() -> Result<(), BoxError> {
    let mesh = meshed(cone()?)?;
    let worst = mesh.vertices.iter().map(|&p| frustum(p).abs() / H).fold(0.0, f64::max);
    assert!(mesh.vertices.len() > 500, "{} vertices", mesh.vertices.len());
    assert!(worst <= MESH, "a vertex {worst} voxels off");
    Ok(())
}
