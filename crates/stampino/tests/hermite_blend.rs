//! A blend's Hermite data (ARCHITECTURE.md §5.4, ADR-0035, amended) against the rolling
//! ball's join of its operands' distances, each by its closed form (TESTING.md T8): Q13's
//! three pairs (`spikes/q13-smooth/REPORT.md`), moved off the lattice, joined three ways by
//! a radius of 0.75, at a voxel of 0.25 and a band of 3, and each pair's hard union, the
//! comparison's own case. A beam and a plate thickened, found numerically, are joined the
//! three ways too, its normals within `NUMERIC`, by central differences (ADR-0020).
//!
//! - **The fraction.** Each crossing's is where the closed form changes sign along its
//!   edge, found by bisection in `f64`, within 10⁻⁶: an `f32`'s rounding, about 6 × 10⁻⁸,
//!   and the bisection's on φ's.
//! - **The normal.** Where the closed form is smooth, steps of 10⁻⁷ and 10⁻⁵ agreeing
//!   within 10⁻⁶ rad, the normal lies within `NORMAL` of its gradient by central
//!   differences of 10⁻⁷.
//! - **The group.** Where both of the round union's operands lie within the radius, by a
//!   margin, the crossing is the blend's own, `blend<node>:fillet`; where either lies past
//!   it by a margin, an operand's face. Each case has fillet crossings.

use std::error::Error;

use brodo::hermite::Hermite;
use brodo::tree::Axis;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{
    Blend, BlendOperation, Curve, Extrusion, Graph, Law, MeridionalMap, Node, NodeId, OnMap,
    Profile, Ruled, Thickening, Transform, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.25;
/// The pairs' move off the lattice, whose faces would otherwise hold its points.
const SHIFT: [f64; 3] = [0.03, 0.07, 0.11];
const R: f64 = 0.75;
/// A fraction's error: its f32's, about 6 × 10⁻⁸, and the bisection's on φ's.
const FRACTION: f64 = 1e-6;
/// A normal's error against the reference by central differences.
const NORMAL: f64 = 1e-6;
/// The same where an operand is found numerically, its normals by central differences of
/// 10⁻³ of a voxel: 2.3 × 10⁻⁶ at most (2026-11-13, the test's pairs).
const NUMERIC: f64 = 1e-5;
/// How far from the radius an operand must lie for a crossing's group to be checked, and
/// from the other where they tie for its normal to be.
const MARGIN: f64 = 1e-3;
/// How near zero the closed form at an edge's end puts a lattice point on the surface,
/// whose sign is the rounding's: a circle's distance by its curve is within 10⁻¹⁵ of it.
const ON_SURFACE: f64 = 1e-9;

#[derive(Clone, Copy)]
enum Solid {
    Block([f64; 6]),
    Disc([f64; 5]),
    /// A thickening found numerically: the plate |y| ≤ ½ over x in [1.5, 6] and z in
    /// [0, 3], the plane y = 0 between the line θ = 0 on the discs at z = 0 and 3 thickened
    /// by 1, moved by the offset.
    Plate([f64; 3]),
}

impl Solid {
    fn distance(self, p: [f64; 3]) -> f64 {
        match self {
            Self::Block([x0, x1, y0, y1, z0, z1]) => {
                let q = [
                    (p[0] - 0.5 * (x0 + x1)).abs() - 0.5 * (x1 - x0),
                    (p[1] - 0.5 * (y0 + y1)).abs() - 0.5 * (y1 - y0),
                    (p[2] - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0),
                ];
                let out = q.iter().map(|v| v.max(0.0).powi(2)).sum::<f64>().sqrt();
                out + q[0].max(q[1]).max(q[2]).min(0.0)
            }
            Self::Disc([cx, cy, r, z0, z1]) => {
                let q = [
                    (p[0] - cx).hypot(p[1] - cy) - r,
                    (p[2] - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0),
                ];
                q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0)
            }
            Self::Plate([x, y, z]) => {
                let (dx, dz) = ((p[0] - x).clamp(1.5, 6.0), (p[2] - z).clamp(0.0, 3.0));
                let q = [p[0] - x - dx, p[1] - y, p[2] - z - dz];
                q.iter().map(|c| c * c).sum::<f64>().sqrt() - 0.5
            }
        }
    }

    /// The solid moved off the lattice by `SHIFT`, so that no lattice point lies on a face.
    fn moved(self) -> Self {
        let [x, y, z] = SHIFT;
        match self {
            Self::Block([x0, x1, y0, y1, z0, z1]) => {
                Self::Block([x0 + x, x1 + x, y0 + y, y1 + y, z0 + z, z1 + z])
            }
            Self::Disc([cx, cy, r, z0, z1]) => Self::Disc([cx + x, cy + y, r, z0 + z, z1 + z]),
            Self::Plate([a, b, c]) => Self::Plate([a + x, b + y, c + z]),
        }
    }

    fn add(self, graph: &mut Graph) -> Result<NodeId, BoxError> {
        Ok(match self {
            Self::Block([x0, x1, y0, y1, z0, z1]) => {
                let rect = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
                graph.add(Node::Extrusion(Extrusion::new(rect, z0, z1)))?
            }
            Self::Disc([cx, cy, r, z0, z1]) => {
                let circle = graph.add(Node::Curve(Curve::circle([cx, cy], r)))?;
                graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(circle), z0, z1)))?
            }
            Self::Plate(offset) => {
                // m′ from 0 to ln 4 on a disc's map from ρ = 1.5 is ρ = 1.5·e^{m′} to 6.
                let ln4 = 4.0_f64.ln();
                let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [ln4, 0.0]])))?;
                let mut paths = Vec::new();
                for z in [0.0, 3.0] {
                    let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
                    let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
                    paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
                }
                let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
                let law = graph.add(Node::Law(Law::constant(1.0)))?;
                let plate = graph.add(Node::Thickening(Thickening::new(surface, law, 1.0)))?;
                graph.add(Node::Transform(Transform::new(plate).moved(offset)))?
            }
        })
    }
}

const PAIRS: [(&str, Solid, Solid); 3] = [
    (
        "beams",
        Solid::Block([-3.0, 3.0, -1.0, 1.0, -1.0, 1.0]),
        Solid::Block([-1.0, 1.0, -3.0, 3.0, -0.5, 1.5]),
    ),
    ("discs", Solid::Disc([0.0, 0.0, 2.0, -1.0, 3.0]), Solid::Disc([2.5, 0.0, 2.0, 0.0, 4.0])),
    (
        "beam-disc",
        Solid::Block([-3.0, 3.0, -1.0, 1.0, -1.0, 1.0]),
        Solid::Disc([2.0, 0.0, 1.5, -2.0, 2.0]),
    ),
];

/// The round union of distances, written apart from the code.
fn round(a: f64, b: f64, r: f64) -> f64 {
    let (u, v) = ((r - a).max(0.0), (r - b).max(0.0));
    a.min(b).max(r) - u.hypot(v)
}

/// The operation's round union's operands, and its value.
fn blended(operation: Option<BlendOperation>, a: f64, b: f64) -> ([f64; 2], f64) {
    match operation {
        Some(BlendOperation::Union) => ([a, b], round(a, b, R)),
        Some(BlendOperation::Difference) => ([-a, b], -round(-a, b, R)),
        Some(BlendOperation::Intersection) => ([-a, -b], -round(-a, -b, R)),
        None => ([a, b], a.min(b)),
    }
}

/// A crossing as the set holds it.
struct Crossing {
    v: [i32; 3],
    axis: usize,
    inside: bool,
    fraction: f64,
    normal: [f64; 3],
    group: String,
}

fn crossings(set: &Hermite) -> Result<Vec<Crossing>, BoxError> {
    let t = set.topology();
    let mut out = Vec::new();
    for n in t.leaf_numbers() {
        let signs = set.signs().leaf(t, n)?;
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                let Some(c) = set.crossings().get(n, a, i) else {
                    continue;
                };
                out.push(Crossing {
                    v,
                    axis,
                    inside: signs[i] == 1,
                    fraction: f64::from(c.fraction),
                    normal: c.normal.map(f64::from),
                    group: set.group_names()[usize::try_from(c.group)?].clone(),
                });
            }
        }
    }
    Ok(out)
}

fn at(v: [i32; 3], axis: usize, f: f64) -> [f64; 3] {
    let mut p = v.map(|c| f64::from(c) * H);
    p[axis] += f * H;
    p
}

/// Where `field` changes sign along the edge from `v` along `axis`, by bisection.
fn exact_fraction(field: &dyn Fn([f64; 3]) -> f64, v: [i32; 3], axis: usize) -> f64 {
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

fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let length = |v: [f64; 3]| v.iter().map(|c| c * c).sum::<f64>().sqrt();
    (dot / (length(a) * length(b))).clamp(-1.0, 1.0).acos()
}

fn gradient(f: &dyn Fn([f64; 3]) -> f64, p: [f64; 3], step: f64) -> [f64; 3] {
    [0, 1, 2].map(|a| {
        let (mut ahead, mut behind) = (p, p);
        ahead[a] += step;
        behind[a] -= step;
        (f(ahead) - f(behind)) / (2.0 * step)
    })
}

/// The reference's gradient where steps of 10⁻⁷ and 10⁻⁵ agree within 10⁻⁶ rad.
fn smooth_gradient(f: &dyn Fn([f64; 3]) -> f64, p: [f64; 3]) -> Option<[f64; 3]> {
    let fine = gradient(f, p, 1e-7);
    (angle(fine, gradient(f, p, 1e-5)) < 1e-6).then_some(fine)
}

/// What the checks of one set found: its fillet crossings, a thickening's, the normals
/// checked, and the most a fraction and a normal were off.
struct Found {
    fillet: u32,
    thickening: u32,
    normals: u32,
    fraction: f64,
    normal: f64,
}

/// Checks the set of `a` and `b` joined by `operation`, the hard union for none.
fn check(
    name: &str,
    a: Solid,
    b: Solid,
    operation: Option<BlendOperation>,
    bound: f64,
) -> Result<Found, BoxError> {
    let (a, b) = (a.moved(), b.moved());
    let mut graph = Graph::new();
    let (x, y) = (a.add(&mut graph)?, b.add(&mut graph)?);
    let root = match operation {
        Some(op) => graph.add(Node::Blend(Blend::new(op, x, y, R)))?,
        None => graph.add(Node::Union(Union::new(vec![x, y])))?,
    };
    let settings = Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?
        .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let set = evaluate(&graph, root, &settings)?.hermite.ok_or("no Hermite data")?;
    let field = |p: [f64; 3]| blended(operation, a.distance(p), b.distance(p)).1;
    let mut found = Found { fillet: 0, thickening: 0, normals: 0, fraction: 0.0, normal: 0.0 };
    for c in crossings(&set)? {
        let label = format!("{name} {operation:?} {:?} {}", c.v, c.axis);
        let ends = [field(at(c.v, c.axis, 0.0)), field(at(c.v, c.axis, 1.0))];
        if ends.iter().any(|e| e.abs() < ON_SURFACE) {
            // A lattice point on the surface: its sign is the rounding's.
            continue;
        }
        assert_eq!(ends[0] < 0.0, c.inside, "{label}: the sign");
        let exact = exact_fraction(&field, c.v, c.axis);
        let off = (c.fraction - exact).abs();
        found.fraction = found.fraction.max(off);
        assert!(off <= FRACTION, "{label}: fraction {} against {exact}", c.fraction);
        let p = at(c.v, c.axis, c.fraction);
        let ([u, w], _) = blended(operation, a.distance(p), b.distance(p));
        let rounded = operation.is_some() && u < R && w < R;
        // Where the operands tie past the rolling ball, the join has a kink, which central
        // differences across it would average.
        let kink = !rounded && (u - w).abs() < MARGIN;
        if let Some(want) = smooth_gradient(&field, p).filter(|_| !kink) {
            let off = angle(c.normal, want);
            found.normal = found.normal.max(off);
            assert!(off <= bound, "{label}: normal {:?} against {want:?}", c.normal);
            found.normals += 1;
        }
        found.thickening += u32::from(c.group.contains("thickening"));
        let fillet = format!("blend{root}:fillet");
        if operation.is_some() && u < R - MARGIN && w < R - MARGIN {
            assert_eq!(c.group, fillet, "{label}: the group");
            found.fillet += 1;
        } else if u > R + MARGIN || w > R + MARGIN {
            assert_ne!(c.group, fillet, "{label}: the group");
        }
    }
    Ok(found)
}

/// The hard union's crossings first, whose normals are the operands' faces': the
/// comparison's own error, under the bound the blends are held to.
#[test]
fn a_hard_union_s_crossings_are_its_operands() -> Result<(), BoxError> {
    for (name, a, b) in PAIRS {
        let found = check(name, a, b, None, NORMAL)?;
        assert!(found.normals > 100, "{name}: {} normals checked", found.normals);
    }
    Ok(())
}

#[test]
fn a_blend_s_crossings_are_the_rolling_ball_s() -> Result<(), BoxError> {
    for (name, a, b) in PAIRS {
        for operation in
            [BlendOperation::Union, BlendOperation::Difference, BlendOperation::Intersection]
        {
            let found = check(name, a, b, Some(operation), NORMAL)?;
            assert!(
                found.fillet > 0 && found.normals > 100,
                "{name} {operation:?}: {} fillet crossings, {} normals checked",
                found.fillet,
                found.normals
            );
        }
    }
    Ok(())
}

/// A beam blended with a thickening, found numerically, three ways: the fillet's normals,
/// and those of the thickening's faces where the blend subtracts it, by central
/// differences of the field, as its own are (the review's defect #9, ADR-0035).
#[test]
fn a_blend_of_a_shape_found_numerically_has_its_normals() -> Result<(), BoxError> {
    let plate = Solid::Plate([0.0; 3]);
    let beam = Solid::Block([2.0, 5.5, -2.5, 2.5, -0.5, 3.5]);
    for operation in
        [BlendOperation::Union, BlendOperation::Difference, BlendOperation::Intersection]
    {
        let found = check("beam-plate", beam, plate, Some(operation), NUMERIC)?;
        assert!(
            found.fillet > 0 && found.normals > 100 && found.thickening > 0,
            "{operation:?}: {} fillet crossings, {} normals checked, {} the plate's",
            found.fillet,
            found.normals,
            found.thickening
        );
    }
    Ok(())
}
