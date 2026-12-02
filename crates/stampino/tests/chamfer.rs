//! A chamfer's SDF, Hermite data and mesh (ADR-0054) against the bevel's join of its operands'
//! distances, each by its closed form (TESTING.md T8): Q35's four fixtures
//! (`spikes/q35-chamfer/REPORT.md`), an L's union, a slot's difference, a slab turned 30°
//! intersected with a box and a cylinder cut by a half-space tilted 30°, each face off the
//! lattice of 0.25, at a band of 3 voxels; the L and the slot again with distances apart,
//! and the L with a distance wider than the band.
//!
//! - **The field.** At every voxel of the grid's leaves the value is the reference's,
//!   clamped to the band and rounded to `f32`, within `FIELD`: the operands' `f32`
//!   rounding through the join. Each case holds voxels within the band where the hard
//!   Boolean, or the distances swapped, lies off the reference past twice it.
//! - **The fraction.** Each crossing's is where the reference changes sign along its edge,
//!   found by bisection in `f64`, within 10⁻⁶: an `f32`'s rounding, about 6 × 10⁻⁸, and the
//!   bisection's on φ's.
//! - **The normal.** Where the reference is smooth, steps of 10⁻⁷ and 10⁻⁵ agreeing within
//!   10⁻⁶ rad, the normal lies within `NORMAL` of its gradient by central differences; and
//!   where each operand's is, a unit vector within 10⁻⁶, which an operand's own kink, a
//!   box's medial plane, averaging two faces, is not.
//! - **The group.** Where the bevel's term lies below both of the union form's operands by
//!   a margin, the crossing is the chamfer's own, `chamfer<node>:bevel`; where it lies above
//!   the smaller by a margin, an operand's face. Each chamfer has bevel crossings.
//! - **The mesh.** `dual_contouring`'s mesh is closed, its bevel's edges kept sharp: each
//!   vertex where the bevel meets an operand, clear of corners, lies within `EDGE` of a
//!   voxel of the reference's zero set, as the hard Boolean's flat edges do, and every
//!   vertex within `ALL` (the M9 acceptance, Q35).

/// What the tests share.
pub mod common;

use common::{angle, centre, clamped, gradient, smooth_gradient};

use std::collections::BTreeMap;
use std::error::Error;

use brodo::hermite::Hermite;
use brodo::tree::Axis;
use stampino::{Mesh, Sdf, Settings, Unit, dual_contouring, evaluate};
use stampino_param::{
    BlendOperation, Chamfer, Curve, Difference, Extrusion, Graph, Intersection, Node, NodeId,
    Profile, Transform, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.25;
const BAND: f64 = 3.0 * H;
/// Q35's distance.
const C: f64 = 0.45;
/// A grid value's error: the operands' `f32` rounding through the join.
const FIELD: f64 = 1e-6;
/// A fraction's error: its f32's, about 6 × 10⁻⁸, and the bisection's on φ's.
const FRACTION: f64 = 1e-6;
/// A normal's error against the reference by central differences.
const NORMAL: f64 = 1e-6;
/// How far an edge vertex of a mesh may lie from the zero set, in voxels: the M9
/// acceptance's tenth of a voxel (Q35, ADR-0054).
const EDGE: f64 = 0.1;
/// How far any vertex of a chamfer's mesh may lie from the zero set, in voxels: `0.2081` at
/// most when planned, where a bevel ends against a third face (2026-12-02).
const ALL: f64 = 0.25;
/// The least dot product of an operand's unit gradients within h of a vertex for it to lie
/// clear of the operand's own edges and corners.
const FLAT: f64 = 0.99;
/// How far apart two of the union form's terms must lie for a crossing's group, or its
/// normal by central differences, to be checked.
const MARGIN: f64 = 1e-3;
/// How near zero the reference at an edge's end puts a lattice point on the surface, whose
/// sign is the rounding's.
const ON_SURFACE: f64 = 1e-9;
/// The fewest voxels within the band where a wrong join is told apart.
const APART: usize = 50;

type V = [f64; 3];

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

fn turn_z(p: V, angle: f64) -> V {
    let (s, c) = angle.sin_cos();
    [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]]
}

fn turn_y(p: V, angle: f64) -> V {
    let (s, c) = angle.sin_cos();
    [c * p[0] + s * p[2], p[1], -s * p[0] + c * p[2]]
}

fn block([x0, x1, y0, y1, z0, z1]: [f64; 6], p: V) -> f64 {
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

/// A case: its name, the operation, its operands, and its distances.
type Case = (&'static str, BlendOperation, Solid, Solid, [f64; 2]);

const L: (Solid, Solid) = (
    Solid::Block([-2.03, 0.13, -2.07, 2.07, -1.53, 1.47]),
    Solid::Block([-1.83, 2.13, -1.93, 0.07, -1.03, 0.97]),
);
const SLOT: (Solid, Solid) = (
    Solid::Block([-2.03, 2.03, -2.07, 2.07, -1.53, 0.47]),
    Solid::Block([-0.61, 0.59, -3.01, 2.99, -0.43, 1.51]),
);

fn cases() -> [Case; 7] {
    let thirty = core::f64::consts::FRAC_PI_6;
    let slab = Solid::TurnedZ([-1.17, 1.23, -5.01, 4.99, -5.03, 4.97], thirty);
    let half = Solid::TurnedY([-9.01, 8.99, -9.03, 8.97, -9.07, 0.37], thirty);
    [
        ("L", BlendOperation::Union, L.0, L.1, [C, C]),
        ("slot", BlendOperation::Difference, SLOT.0, SLOT.1, [C, C]),
        ("slab", BlendOperation::Intersection, L.0, slab, [C, C]),
        ("cylinder", BlendOperation::Intersection, Solid::Disc([2.0, -2.53, 2.47]), half, [C, C]),
        ("L apart", BlendOperation::Union, L.0, L.1, [0.6, 0.3]),
        ("slot apart", BlendOperation::Difference, SLOT.0, SLOT.1, [0.3, 0.6]),
        ("L wide", BlendOperation::Union, L.0, L.1, [1.2, 1.2]),
    ]
}

/// The union form's operands of `operation`, and the sign it is taken back by.
const fn union_form(operation: BlendOperation, a: f64, b: f64) -> (f64, f64, f64) {
    match operation {
        BlendOperation::Union => (a, b, 1.0),
        BlendOperation::Difference => (-a, b, -1.0),
        BlendOperation::Intersection => (-a, -b, -1.0),
    }
}

/// The bevel's term at `c1` on the first's face and `c2` on the second's, written apart from
/// the code: the signed distance to the line through (0, c1) and (c2, 0) of the plane
/// (x, y), positive away from the origin.
fn bevel(x: f64, y: f64, [c1, c2]: [f64; 2]) -> f64 {
    (c1 * x + c2 * y - c1 * c2) / c1.hypot(c2)
}

/// The chamfer of `a` and `b`, or the hard Boolean for no distances, and the union form's
/// three terms (x, y, the bevel's).
fn joined(operation: BlendOperation, c: Option<[f64; 2]>, a: f64, b: f64) -> (f64, [f64; 3]) {
    let (x, y, sign) = union_form(operation, a, b);
    let cut = c.map_or(f64::INFINITY, |c| bevel(x, y, c));
    (sign * x.min(y).min(cut), [x, y, cut])
}

fn graph_of(case: &Case, chamfered: bool) -> Result<(Graph, NodeId), BoxError> {
    let &(_, operation, a, b, c) = case;
    let mut graph = Graph::new(Unit::Millimetre);
    let (x, y) = (a.add(&mut graph)?, b.add(&mut graph)?);
    let root = match (chamfered, operation) {
        (true, _) => graph.add(Node::Chamfer(Chamfer::asymmetric(operation, [x, y], c)))?,
        (false, BlendOperation::Union) => graph.add(Node::Union(Union::new(vec![x, y])))?,
        (false, BlendOperation::Difference) => {
            graph.add(Node::Difference(Difference::new(x, y)))?
        }
        (false, BlendOperation::Intersection) => {
            graph.add(Node::Intersection(Intersection::new(x, y)))?
        }
    };
    Ok((graph, root))
}

fn evaluated(case: &Case, chamfered: bool) -> Result<(Sdf, NodeId), BoxError> {
    let (graph, root) = graph_of(case, chamfered)?;
    let settings = Settings::new(H, 3)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    Ok((evaluate(&graph, root, &settings)?, root))
}

/// The reference's zero set meets the first's face at `c1` from the second's: at a point
/// on the L's first face, `c1` from its second, the bevel's term is zero.
#[test]
fn the_reference_s_bevel_meets_each_face_at_its_distance() {
    let [c1, c2] = [0.6, 0.3];
    assert!(bevel(0.0, c1, [c1, c2]).abs() < ON_SURFACE, "on the first's face");
    assert!(bevel(c2, 0.0, [c1, c2]).abs() < ON_SURFACE, "on the second's face");
}

/// Every leaf voxel's value is the reference's, clamped and rounded, and the hard Boolean
/// and, for distances apart, the distances swapped are told apart.
#[test]
fn a_chamfer_s_field_is_the_bevel_s_join() -> Result<(), BoxError> {
    for case in cases() {
        let (name, operation, a, b, c) = case;
        let (sdf, _) = evaluated(&case, true)?;
        let (t, f) = (sdf.grid.topology(), sdf.grid.field());
        let (mut hard, mut swapped, mut voxels) = (0, 0, 0);
        for n in t.leaf_numbers() {
            for (v, got) in t.leaf_voxels(n)?.zip(f.leaf(t, n)?) {
                let p = centre(v, H);
                let (da, db) = (a.distance(p), b.distance(p));
                let want = f64::from(clamped(BAND, joined(operation, Some(c), da, db).0));
                let off = (f64::from(*got) - want).abs();
                assert!(off <= FIELD, "{name} {v:?}: {got} where the reference is {want}");
                let apart = |w: f64| {
                    want.abs() < BAND && (f64::from(clamped(BAND, w)) - want).abs() > 2.0 * FIELD
                };
                hard += usize::from(apart(joined(operation, None, da, db).0));
                swapped += usize::from(apart(joined(operation, Some([c[1], c[0]]), da, db).0));
                voxels += 1;
            }
        }
        assert!(voxels > 1000, "{name}: {voxels} voxels");
        assert!(hard >= APART, "{name}: only {hard} voxels tell the hard Boolean apart");
        if (c[0] - c[1]).abs() > 0.0 {
            assert!(swapped >= APART, "{name}: only {swapped} voxels tell the swap apart");
        }
    }
    Ok(())
}

/// The L's chamfer scaled by 2: its value at every leaf voxel is twice the reference's at
/// half the point, its distances scaled with it, and the distances left unscaled are told
/// apart.
#[test]
fn a_scaled_chamfer_scales_its_distances() -> Result<(), BoxError> {
    let case = cases()[0];
    let (_, operation, a, b, c) = case;
    let (mut graph, root) = graph_of(&case, true)?;
    let scaled = graph.add(Node::Transform(Transform::new(root).scaled(2.0)))?;
    let sdf = evaluate(&graph, scaled, &Settings::new(H, 3)?)?;
    let (t, f) = (sdf.grid.topology(), sdf.grid.field());
    let reference = |p: V, c: [f64; 2]| {
        let q = p.map(|x| 0.5 * x);
        2.0 * joined(operation, Some(c), a.distance(q), b.distance(q)).0
    };
    let mut unscaled = 0;
    for n in t.leaf_numbers() {
        for (v, got) in t.leaf_voxels(n)?.zip(f.leaf(t, n)?) {
            let p = centre(v, H);
            let want = f64::from(clamped(BAND, reference(p, c)));
            let off = (f64::from(*got) - want).abs();
            assert!(off <= 2.0 * FIELD, "{v:?}: {got} where the reference is {want}");
            let wrong = f64::from(clamped(BAND, reference(p, c.map(|d| 0.5 * d))));
            unscaled += usize::from(want.abs() < BAND && (wrong - want).abs() > 4.0 * FIELD);
        }
    }
    assert!(unscaled >= APART, "only {unscaled} voxels tell unscaled distances apart");
    Ok(())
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

/// What the checks of one set found: its bevel crossings, the normals checked, and the
/// most a fraction and a normal were off.
struct Found {
    bevel: u32,
    normals: u32,
    fraction: f64,
    normal: f64,
}

/// Checks the Hermite data of `case`, chamfered or by the hard Boolean.
fn check(case: &Case, chamfered: bool) -> Result<Found, BoxError> {
    let &(name, operation, a, b, c) = case;
    let (sdf, root) = evaluated(case, chamfered)?;
    let set = sdf.hermite.ok_or("no Hermite data")?;
    let c = chamfered.then_some(c);
    let field = |p: V| joined(operation, c, a.distance(p), b.distance(p)).0;
    let own = format!("chamfer{root}:bevel");
    let mut found = Found { bevel: 0, normals: 0, fraction: 0.0, normal: 0.0 };
    for x in crossings(&set)? {
        let label = format!("{name} {chamfered} {:?} {}", x.v, x.axis);
        let ends = [field(at(x.v, x.axis, 0.0)), field(at(x.v, x.axis, 1.0))];
        if ends.iter().any(|e| e.abs() < ON_SURFACE) {
            continue;
        }
        assert_eq!(ends[0] < 0.0, x.inside, "{label}: the sign");
        let exact = exact_fraction(&field, x.v, x.axis);
        let off = (x.fraction - exact).abs();
        found.fraction = found.fraction.max(off);
        assert!(off <= FRACTION, "{label}: fraction {} against {exact}", x.fraction);
        let p = at(x.v, x.axis, x.fraction);
        let (_, [u, w, cut]) = joined(operation, c, a.distance(p), b.distance(p));
        let least = u.min(w);
        // Where two of the three terms tie, the join has a kink, which central differences
        // across it would average.
        let kink = (cut - least).abs() < MARGIN || (cut > least && (u - w).abs() < MARGIN);
        let unit = |s: Solid| {
            let g = gradient(&|q| s.distance(q), p, 1e-7);
            (g.iter().map(|x| x * x).sum::<f64>().sqrt() - 1.0).abs() < 1e-6
        };
        let kink = kink || !unit(a) || !unit(b);
        if let Some(want) = smooth_gradient(&field, p).filter(|_| !kink) {
            let off = angle(x.normal, want);
            found.normal = found.normal.max(off);
            assert!(off <= NORMAL, "{label}: normal {:?} against {want:?}", x.normal);
            found.normals += 1;
        }
        if cut < least - MARGIN {
            assert_eq!(x.group, own, "{label}: the group");
            found.bevel += 1;
        } else if cut > least + MARGIN {
            assert_ne!(x.group, own, "{label}: the group");
        }
    }
    Ok(found)
}

/// The hard Booleans' crossings first, whose normals are the operands' faces': the
/// comparison's own error, under the bound the chamfers are held to.
#[test]
fn a_hard_boolean_s_crossings_are_its_operands() -> Result<(), BoxError> {
    for case in cases() {
        let found = check(&case, false)?;
        assert!(found.normals > 100, "{}: {} normals checked", case.0, found.normals);
    }
    Ok(())
}

#[test]
fn a_chamfer_s_crossings_are_the_bevel_s() -> Result<(), BoxError> {
    for case in cases() {
        let found = check(&case, true)?;
        assert!(
            found.bevel > 50 && found.normals > 100,
            "{}: {} bevel crossings, {} normals checked",
            case.0,
            found.bevel,
            found.normals
        );
    }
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

/// What a mesh's check found: its edge vertices clear of corners, and the most any vertex
/// and any of those lie off the reference's zero set, in voxels.
struct Meshed {
    edges: usize,
    all: f64,
    edge: f64,
}

/// `case`'s mesh by `dual_contouring`, chamfered or by the hard Boolean, closed: each
/// vertex's distance from the reference's zero set, |φ| / |∇φ|, its gradient by central
/// differences and no less than ½; an edge vertex is one where the bevel's term and one
/// operand's lie within h/2 for a chamfer, the two operands' for the hard Boolean, the third
/// term past h, and clear of corners where each operand's gradient within h of it turns by
/// less than an edge's would (a cylinder of radius 2 turns by h/4 at most, an edge by 30°).
fn meshed(case: &Case, chamfered: bool) -> Result<Meshed, BoxError> {
    let &(name, operation, a, b, c) = case;
    let (sdf, _) = evaluated(case, chamfered)?;
    let mesh = dual_contouring(&sdf)?;
    assert!(closed(&mesh), "{name} {chamfered}: the mesh is not closed");
    let c = chamfered.then_some(c);
    let phi = |p: V| joined(operation, c, a.distance(p), b.distance(p)).0;
    let mut found = Meshed { edges: 0, all: 0.0, edge: 0.0 };
    for &v in &mesh.vertices {
        let g = gradient(&phi, v, 1e-6);
        let off = phi(v).abs() / g.iter().map(|x| x * x).sum::<f64>().sqrt().max(0.5) / H;
        found.all = found.all.max(off);
        let (_, [x, y, cut]) = joined(operation, c, a.distance(v), b.distance(v));
        let edge = if c.is_some() {
            ((cut - x).abs() < 0.5 * H && y - x.max(cut) > H)
                || ((cut - y).abs() < 0.5 * H && x - y.max(cut) > H)
        } else {
            (x - y).abs() < 0.5 * H
        };
        let flat = |s: Solid| {
            let g0 = gradient(&|q| s.distance(q), v, 1e-6);
            (0..3).all(|i| {
                [-H, -0.5 * H, 0.5 * H, H].iter().all(|&o| {
                    let mut q = v;
                    q[i] += o;
                    let g = gradient(&|q| s.distance(q), q, 1e-6);
                    g[0] * g0[0] + g[1] * g0[1] + g[2] * g0[2] > FLAT
                })
            })
        };
        if edge && flat(a) && flat(b) {
            found.edges += 1;
            found.edge = found.edge.max(off);
        }
    }
    Ok(found)
}

/// The hard Booleans' meshes first: their edges' vertices, flat ones, lie on the zero set,
/// the comparison's own case; a cylinder's curved edge lies off it by `0.2113` of a voxel
/// (when planned, 2026-12-02), which no bound here holds.
#[test]
fn a_hard_boolean_s_mesh_keeps_its_edges() -> Result<(), BoxError> {
    for case in cases().into_iter().filter(|case| case.0 != "cylinder") {
        let found = meshed(&case, false)?;
        assert!(found.edges >= 18, "{}: only {} edge vertices", case.0, found.edges);
        assert!(found.edge <= EDGE, "{}: an edge vertex {} voxels off", case.0, found.edge);
    }
    Ok(())
}

/// The M9 acceptance's sharp bevel edges: every chamfer's mesh closed, its bevel's edge
/// vertices clear of corners within `EDGE` of the zero set (`0.0992` of a voxel at most, the
/// cylinder's, `0.0700` on planes, when planned), and every vertex within `ALL`, those past
/// a tenth of a voxel where a bevel ends against a third face or an operand's own edge.
#[test]
fn a_chamfer_s_mesh_keeps_its_bevel_edges() -> Result<(), BoxError> {
    for case in cases() {
        let found = meshed(&case, true)?;
        assert!(found.edges >= 40, "{}: only {} edge vertices", case.0, found.edges);
        assert!(found.edge <= EDGE, "{}: a bevel's edge vertex {} voxels off", case.0, found.edge);
        assert!(found.all <= ALL, "{}: a vertex {} voxels off", case.0, found.all);
    }
    Ok(())
}
