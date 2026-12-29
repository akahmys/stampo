//! Hermite data beside the SDF (ARCHITECTURE.md §5.4, ADR-0020), read by brodo's format, its
//! `docs/formats.md` §4, version 3 (brodo v1.0.0, read 2026-11-08): point v at the corner of
//! voxel v, owning its +x, +y and +z edges; a crossing's fraction its place from the edge's
//! lower end, in [0, 1], its normal the surface's outward unit normal, its group an id into
//! the sign grid's table; an edge with no crossing holds none. Each set is written with its
//! own metadata, without `brodo.sdf.version`, and found by brodo's reader, which checks it
//! whole: its crossings as many as its masks state, no node reached twice (§4.2, rules 3
//! and 10).
//!
//! References are worked out apart from the code (TESTING.md T8): a turned cube's crossings
//! as where a lattice edge leaves the slabs between its faces, a revolved polygon's on the
//! z edges as where a line of constant ρ meets the polygon's edges, and signs as inside the
//! cylinder or the box by their own inequalities.

/// What the tests share.
pub mod common;

use common::{angle, smooth_gradient};

use std::error::Error;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

use brodo::cache::{WriteOptions, from_bytes, to_bytes};
use brodo::error::HermiteError;
use brodo::hermite::{Hermite, HermiteView};
use brodo::meta::{GridMeta, SDF_KEY};
use brodo::tree::Axis;
use brodo::view::ViewLocation;
use stampo::surface::Ruled as SurfaceOf;
use stampo::{EvalError, Settings, Unit, evaluate};
use stampo_param::{
    CircularPattern, Composite, Curve, Cylinder, Difference, Extrusion, Graph, Intersection, Law,
    LinearPattern, MeridionalMap, Node, NodeId, OnMap, Parameter, Profile, Requirement, Revolution,
    Ruled, Scroll, Thickening, Transform, Union, Value,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.25;
/// A fraction's error: its f32's, about 6 × 10⁻⁸, and the bisection's on φ's rounding.
const FRACTION: f64 = 1e-6;
/// A normal's error: its f32 components' rounding.
const NORMAL: f64 = 1e-6;

fn settings() -> Result<Settings, EvalError> {
    Settings::new(H, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)
}

fn hermite(graph: &Graph, root: NodeId) -> Result<Hermite, BoxError> {
    hermite_at(graph, root, H)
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

/// Every crossing of `set`: the edges its leaf points own that hold one.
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

fn corner(v: [i32; 3]) -> [f64; 3] {
    v.map(|c| f64::from(c) * H)
}

fn close(a: [f64; 3], b: [f64; 3], tolerance: f64) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tolerance)
}

fn square(c: [f64; 2], s: f64, angle: f64) -> Vec<[f64; 2]> {
    let (sn, co) = angle.sin_cos();
    [[-s, -s], [s, -s], [s, s], [-s, s]]
        .iter()
        .map(|[x, y]| [c[0] + co * x - sn * y, c[1] + sn * x + co * y])
        .collect()
}

/// Where the edge from `v` along `axis` leaves, if `v` is inside, or enters the box
/// |u|, |w| ≤ s, z in `z`, (u, w) the plane turned back by `angle`: by the slabs' intervals.
fn box_crossing(v: [i32; 3], axis: usize, inside: bool, s: f64, angle: f64, z: [f64; 2]) -> f64 {
    let (sn, c) = angle.sin_cos();
    let frame = |[x, y, z]: [f64; 3]| [c * x + sn * y, -sn * x + c * y, z];
    let mut step = [0.0; 3];
    step[axis] = H;
    let (q, dq) = (frame(corner(v)), frame(step));
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for (k, [a, b]) in [[-s, s], [-s, s], z].into_iter().enumerate() {
        if dq[k].abs() > 1e-12 {
            let (t0, t1) = ((a - q[k]) / dq[k], (b - q[k]) / dq[k]);
            lo = lo.max(t0.min(t1));
            hi = hi.min(t0.max(t1));
        }
    }
    if inside { hi } else { lo }
}

/// A cube 4 wide turned by 0.3 rad about z, z from 0.1 to 4.1 (h1): each crossing where its
/// edge leaves the box's slabs, and away from the cube's edges the face's normal and name.
#[test]
fn a_cube_turned_about_z_crosses_where_its_faces_are() -> Result<(), BoxError> {
    let (s, angle, z) = (2.0, 0.3, [0.1, 4.1]);
    let mut graph = Graph::new(Unit::Millimetre);
    let root =
        graph.add(Node::Extrusion(Extrusion::new(square([0.0; 2], s, angle), z[0], z[1])))?;
    let (sn, c) = angle.sin_cos();
    let mut faces_checked = 0;
    for x in crossings(&hermite(&graph, root)?)? {
        let exact = box_crossing(x.v, x.axis, x.inside, s, angle, z);
        assert!(
            (x.fraction - exact).abs() <= FRACTION,
            "{:?} {}: {} against {exact}",
            x.v,
            x.axis,
            x.fraction
        );
        let mut p = corner(x.v);
        p[x.axis] += exact * H;
        let (u, w) = (c * p[0] + sn * p[1], -sn * p[0] + c * p[1]);
        let mut faces = [
            ((w + s).abs(), "side 0", [sn, -c, 0.0]),
            ((u - s).abs(), "side 1", [c, sn, 0.0]),
            ((w - s).abs(), "side 2", [-sn, c, 0.0]),
            ((u + s).abs(), "side 3", [-c, -sn, 0.0]),
            ((p[2] - z[0]).abs(), "bottom", [0.0, 0.0, -1.0]),
            ((p[2] - z[1]).abs(), "top", [0.0, 0.0, 1.0]),
        ];
        faces.sort_by(|a, b| a.0.total_cmp(&b.0));
        let ((_, name, normal), (second, _, _)) = (faces[0], faces[1]);
        if second > 1e-3 {
            assert!(
                close(x.normal, normal, NORMAL),
                "{:?}: {:?} against {normal:?}",
                x.v,
                x.normal
            );
            assert_eq!(x.group, format!("extrusion{root}:{name}"), "{:?}", x.v);
            faces_checked += 1;
        }
    }
    assert!(faces_checked > 1000, "{faces_checked} crossings on a face");
    Ok(())
}

/// A 16-gon of radius 1 about ρ = 3, z = 0, turned about z (h2): on each z edge, the crossing
/// where its line of constant ρ meets the polygon's one edge it crosses there, and away from
/// the vertices that edge's normal and name. Within rounding of its inner vertex the
/// gradient points the wrong way and the face's own normal is taken (ADR-0020).
#[test]
fn a_revolved_polygon_crosses_where_its_edges_are() -> Result<(), BoxError> {
    let section: Vec<[f64; 2]> = (0..16)
        .map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 16.0;
            [3.0 + a.cos(), a.sin()]
        })
        .collect();
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Revolution(Revolution::new(section.clone())))?;
    let mut checked = 0;
    for x in crossings(&hermite(&graph, root)?)?.iter().filter(|x| x.axis == 2) {
        let p = corner(x.v);
        let rho = p[0].hypot(p[1]);
        let mut hits = Vec::new();
        for (k, (a, b)) in section.iter().zip(section.iter().cycle().skip(1)).enumerate() {
            if (a[0] - rho) * (b[0] - rho) < 0.0 {
                let s = (rho - a[0]) / (b[0] - a[0]);
                let at = a[1] + s * (b[1] - a[1]);
                if at >= p[2] && at <= p[2] + H {
                    hits.push((k, s, at, [b[1] - a[1], a[0] - b[0]]));
                }
            }
        }
        let [(k, s, at, [n_rho, nz])] = hits[..] else {
            continue;
        };
        let exact = (at - p[2]) / H;
        assert!(
            (x.fraction - exact).abs() <= FRACTION,
            "{:?}: {} against {exact}",
            x.v,
            x.fraction
        );
        if s > 1e-6 && s < 1.0 - 1e-6 {
            let length = n_rho.hypot(nz);
            let want = [n_rho * p[0] / rho / length, n_rho * p[1] / rho / length, nz / length];
            assert!(close(x.normal, want, NORMAL), "{:?}: {:?} against {want:?}", x.v, x.normal);
            assert_eq!(x.group, format!("revolution{root}:edge {k}"));
            checked += 1;
        }
    }
    assert!(checked > 100, "{checked} z crossings checked");
    Ok(())
}

/// A union of a cylinder and a turned box: every leaf point's sign is inside either by their
/// own inequalities, where no surface is within 10⁻⁹; its groups name both shapes' faces.
#[test]
fn a_union_s_signs_and_groups_are_its_shapes() -> Result<(), BoxError> {
    let (s, angle, centre) = (2.5, 0.2, [2.0, 1.0]);
    let mut graph = Graph::new(Unit::Millimetre);
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
    let block = graph.add(Node::Extrusion(Extrusion::new(square(centre, s, angle), 1.0, 7.0)))?;
    let union = graph.add(Node::Union(Union::new(vec![block, cylinder])))?;
    let set = hermite(&graph, union)?;
    let (sn, c) = angle.sin_cos();
    let (t, mut compared) = (set.topology(), 0);
    for n in t.leaf_numbers() {
        for (v, sign) in t.leaf_voxels(n)?.zip(set.signs().leaf(t, n)?) {
            let [x, y, z] = corner(v);
            let (u, w) = (
                c * (x - centre[0]) + sn * (y - centre[1]),
                -sn * (x - centre[0]) + c * (y - centre[1]),
            );
            let rho = x.hypot(y);
            let margins = [rho - 3.0, z, z - 6.0, u - s, u + s, w - s, w + s, z - 1.0, z - 7.0];
            if margins.iter().any(|m| m.abs() < 1e-9) {
                continue;
            }
            let in_cylinder = rho < 3.0 && z > 0.0 && z < 6.0;
            let in_block = u.abs() < s && w.abs() < s && z > 1.0 && z < 7.0;
            assert_eq!(*sign == 1, in_cylinder || in_block, "{v:?}");
            compared += 1;
        }
    }
    assert!(compared > 10_000, "{compared} points compared");
    let names = &set.group_names()[1..];
    let ours = |shape: String| names.iter().filter(|n| n.starts_with(&shape)).count();
    assert!(
        ours(format!("cylinder{cylinder}:")) >= 2 && ours(format!("extrusion{block}:")) >= 4,
        "{names:?}"
    );
    assert_eq!(
        ours(format!("cylinder{cylinder}:")) + ours(format!("extrusion{block}:")),
        names.len()
    );
    Ok(())
}

/// Two blocks stacked, x and y from −2 to 2, one z from −2 to 0 and one from 0 to 2: on the
/// face z = 0 they share, inside the union, each block's own value is zero, so that the
/// middle of a crossing's bracket there lies on the upper block's bottom face, the field
/// flat along the edge. Every crossing on a side, x or y ±2, has the side's own normal and
/// is named for a side, the normal and face taken at the bracket's outside end where the
/// middle's term does not rise (ADR-0044 item 4); on z = 0, 15 lattice points along each
/// of the four sides, y or x from −1.75 to 1.75, each one crossing. No group of the Hermite
/// data or the named mesh is the shared face, the lower block's top or the upper's bottom,
/// at that placement or moved by half a voxel, where the named mesh's edges, between voxels'
/// centres, cross the faces.
#[test]
fn a_crossing_on_a_shared_face_takes_its_side_s_normal() -> Result<(), BoxError> {
    let set = stacked(0.0)?;
    stacked(0.5 * H)?;
    let (mut sides, mut shared) = (0, 0);
    for c in crossings(&set)? {
        let mut q = corner(c.v);
        q[c.axis] += c.fraction * H;
        let across = [0, 1].into_iter().find(|&a| a != c.axis).unwrap_or(0);
        if c.axis == 2 || (q[c.axis].abs() - 2.0).abs() > FRACTION || q[across].abs() >= 2.0 {
            continue;
        }
        if q[2].abs() >= 2.0 {
            continue;
        }
        let mut want = [0.0; 3];
        want[c.axis] = q[c.axis].signum();
        assert!(close(c.normal, want, NORMAL), "{q:?} axis {}: {:?}", c.axis, c.normal);
        assert!(c.group.contains(":side "), "{q:?} axis {}: {}", c.axis, c.group);
        sides += 1;
        shared += usize::from(q[2].to_bits() == 0.0_f64.to_bits());
    }
    assert_eq!(shared, 60, "{sides} crossings on the sides");
    Ok(())
}

/// The two blocks stacked, moved by `shift` along each axis: their Hermite data, each group
/// of it and of their named mesh asserted not their shared face.
fn stacked(shift: f64) -> Result<Hermite, BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let square = square([shift, shift], 2.0, 0.0);
    let below = graph.add(Node::Extrusion(Extrusion::new(square.clone(), shift - 2.0, shift)))?;
    let above = graph.add(Node::Extrusion(Extrusion::new(square, shift, shift + 2.0)))?;
    let stack = graph.add(Node::Union(Union::new(vec![below, above])))?;
    let set = hermite(&graph, stack)?;
    let (_, named) = stampo::named_mesh(&graph, stack, &settings()?)?;
    let inside = [format!("extrusion{below}:top"), format!("extrusion{above}:bottom")];
    for name in set.group_names().iter().chain(named.names()) {
        assert!(!inside.contains(name), "{shift}: {name} among {:?}", named.names());
    }
    Ok(set)
}

/// Groups are named by their paths: a pattern's copies within a composite apart, and a shape
/// two composites reach by the first one's (ADR-0020); a difference's both shapes named, and
/// an intersection's; a shape two transforms place, by each transform.
#[test]
fn groups_are_named_by_their_paths() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let pin = graph.add(Node::Extrusion(Extrusion::new(square([4.0, 0.5], 1.0, 0.0), 0.0, 3.0)))?;
    let pattern = graph.add(Node::CircularPattern(CircularPattern::new(pin, 3)))?;
    let r = graph.add(Node::Parameter(Parameter::new("r", 1.0)))?;
    let ring = graph.add(Node::Composite(Composite::new("ring", vec![r, pattern])))?;
    let names = hermite(&graph, ring)?.group_names().to_vec();
    for k in 0..3 {
        let copy = format!("ring{ring}/copy {k} of {pattern}/extrusion{pin}:");
        assert!(names.iter().any(|n| n.starts_with(&copy)), "{copy} not in {names:?}");
    }
    assert!(names[1..].iter().all(|n| n.starts_with(&format!("ring{ring}/copy "))), "{names:?}");
    let a = graph.add(Node::Composite(Composite::new("a", vec![r, pin])))?;
    let b = graph.add(Node::Composite(Composite::new("b", vec![r, pin])))?;
    let both = graph.add(Node::Union(Union::new(vec![a, b])))?;
    let names = hermite(&graph, both)?.group_names().to_vec();
    assert!(
        names[1..].iter().all(|n| n.starts_with(&format!("a{a}/extrusion{pin}:"))),
        "{names:?}"
    );
    // Radius 4 reaches into the pin, whose nearest corner, (3, −0.5), is 3.04 from the axis.
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(4.0, -1.0, 2.0)))?;
    let cut = graph.add(Node::Difference(Difference::new(pin, cylinder)))?;
    let names = hermite(&graph, cut)?.group_names().to_vec();
    assert!(names.iter().any(|n| n.starts_with(&format!("cylinder{cylinder}:side"))), "{names:?}");
    assert!(names.iter().any(|n| n.starts_with(&format!("extrusion{pin}:side"))), "{names:?}");
    let common = graph.add(Node::Intersection(Intersection::new(pin, cylinder)))?;
    let names = hermite(&graph, common)?.group_names().to_vec();
    assert!(names.iter().any(|n| n.starts_with(&format!("cylinder{cylinder}:side"))), "{names:?}");
    assert!(names.iter().any(|n| n.starts_with(&format!("extrusion{pin}:side"))), "{names:?}");
    let row = graph.add(Node::LinearPattern(LinearPattern::new(pin, [0.0, 0.0, 5.0], 2.0)))?;
    let made = hermite(&graph, row);
    assert!(made.is_ok(), "a row's copies named apart: {made:?}");
    let names = made?.group_names().to_vec();
    for k in 0..2 {
        let copy = format!("copy {k} of {row}/extrusion{pin}:");
        assert!(names.iter().any(|n| n.starts_with(&copy)), "{copy} not in {names:?}");
    }
    let up = graph.add(Node::Transform(Transform::new(pin).moved([0.0, 0.0, 5.0])))?;
    let down = graph.add(Node::Transform(Transform::new(pin).moved([0.0, 0.0, -5.0])))?;
    let both = graph.add(Node::Union(Union::new(vec![up, down])))?;
    let made = hermite(&graph, both);
    assert!(made.is_ok(), "the copies the transforms place named apart: {made:?}");
    let names = made?.group_names().to_vec();
    for t in [up, down] {
        let moved = format!("moved by {t}/extrusion{pin}:");
        assert!(names.iter().any(|n| n.starts_with(&moved)), "{moved} not in {names:?}");
    }
    Ok(())
}

/// A chain of single copies whose path fits `MAX_PATH` names its shape by its whole path;
/// one of 30 000 is refused as its path passes it, before any name is made (ADR-0043): one
/// path a node, their lengths growing with the depth, had held 0.9 GB at 10 000 deep and
/// more than 4 GB at 99 998 (2026-11-04), and one path names of 2^16 faces of about 100 GB.
#[test]
fn a_deep_chain_is_named_by_its_path_or_refused() -> Result<(), BoxError> {
    let chained = |depth: usize| -> Result<(Graph, NodeId, NodeId, String), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0)))?;
        let mut chain = vec![cylinder];
        for _ in 0..depth {
            let operand = chain.last().copied().ok_or("no operand")?;
            chain.push(graph.add(Node::CircularPattern(CircularPattern::new(operand, 1)))?);
        }
        let root = chain.last().copied().ok_or("no root")?;
        let path = chain[1..].iter().rev().map(|id| format!("copy 0 of {id}/")).collect();
        Ok((graph, root, cylinder, path))
    };
    let mut depth = 1;
    while chained(depth + 1)?.3.len() <= stampo::MAX_PATH {
        depth += 1;
    }
    let (graph, root, cylinder, path) = chained(depth)?;
    let named = format!("{path}cylinder{cylinder}:");
    let names = hermite(&graph, root)?.group_names().to_vec();
    assert!(names.len() > 1, "no group past the first, {names:?}");
    assert!(names[1..].iter().all(|n| n.starts_with(&named)), "{} groups", names.len());
    let (graph, root, _, _) = chained(30_000)?;
    let refused = hermite(&graph, root).err();
    let refused = refused.as_ref().and_then(|e| e.downcast_ref::<EvalError>());
    assert!(matches!(refused, Some(EvalError::PathTooLong { .. })), "{refused:?}");
    Ok(())
}

/// The bisection's steps are a setting, and too few is an error, not a crossing.
#[test]
fn too_few_steps_are_refused() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0)))?;
    let plain = Settings::new(H, Settings::DEFAULT_BAND)?;
    assert!(evaluate(&graph, cylinder, &plain)?.hermite.is_none());
    let invalid =
        EvalError::InvalidSetting { setting: "hermite_steps", requirement: Requirement::Positive };
    assert_eq!(plain.with_hermite(0), Err(invalid));
    let one = plain.with_hermite(1)?;
    assert_eq!(evaluate(&graph, cylinder, &one).err(), Some(EvalError::NotConverged { steps: 1 }));
    Ok(())
}

/// A difference less a thickening has Hermite data (CHANGELOG.md, 0.6.0, ADR-0020): the
/// blade's field, changing faster than the distance, takes its gradient by the whole
/// field's central differences where it decides a crossing, which failed as `NoNormal`
/// before; a hub of radius 5 less the blade, at a voxel of 0.25.
#[test]
fn a_difference_less_a_thickening_has_hermite_data() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let (blade, _) = blade(&mut graph, 0.3, Law::constant(0.6), 1.5)?;
    let hub = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.5, 2.5)))?;
    let cut = graph.add(Node::Difference(Difference::new(hub, blade)))?;
    let made = hermite_at(&graph, cut, 0.25);
    assert!(made.is_ok(), "the difference's Hermite data: {:?}", made.err());
    Ok(())
}

/// A thickening whose law varies has its normals within 2 × 10⁻⁶ rad of its field's gradient
/// worked out apart (ADR-0020, amended 2026-11-22, spikes/q23-thickening-law): the nearest
/// point's t*, which the law is read at, is narrowed by its squared distance's slope, so
/// that the central differences of 10⁻³ of a voxel see no noise of τ′·δt/2. The blade at
/// k 0.3, its law 0.2 to 2.0, at a voxel of 0.25, every eighth crossing where the reference
/// is smooth, 167 of them: 4.16 × 10⁻⁷ rad at most measured (2026-11-22); 1.16 × 10⁻⁵ with
/// t* not narrowed, and 6.56 × 10⁻⁶ when a narrowed t* was kept only if its squared distance
/// was no larger, the rounding of a flat minimum refusing it.
#[test]
fn a_varying_law_s_normals_are_its_field_s() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let law = Law::linear(0.2, 2.0);
    let (root, surface) = blade(&mut graph, 0.3, law.clone(), 1.5)?;
    let set = hermite_at(&graph, root, H)?;
    let reference = Thickness::new(SurfaceOf::of(&graph, surface)?, &law)?;
    let (mut checked, mut worst) = (0, 0.0_f64);
    for c in crossings(&set)?.iter().step_by(8) {
        let mut p = corner(c.v);
        p[c.axis] += c.fraction * H;
        let (fine, coarse) = (reference.gradient(p, 1e-5)?, reference.gradient(p, 1e-3)?);
        if angle_between(fine, coarse) < 1e-5 {
            checked += 1;
            worst = worst.max(angle_between(c.normal, fine));
        }
    }
    assert!(checked > 100, "{checked} crossings where the reference is smooth");
    assert!(worst < 2e-6, "a normal {worst} rad off the field's gradient");
    Ok(())
}

/// The angle between two vectors, in radians.
fn angle_between(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dot: f64 = (0..3).map(|k| a[k] * b[k]).sum();
    let n = |v: [f64; 3]| v.iter().map(|c| c * c).sum::<f64>().sqrt();
    (dot / (n(a) * n(b))).clamp(-1.0, 1.0).acos()
}

/// A thickening's field by its definition, φ = d − τ(t*)/2, its nearest point found apart
/// from stampo's search: the surface sampled on a grid of (s, t), the best sample's
/// neighbourhood halved 30 times, then t narrowed where the squared distance's slope by t,
/// at the nearest s in closed form, changes sign; the surface's points and the law's values
/// are stampo's, the definition's parts.
struct Thickness<'a> {
    surface: SurfaceOf<'a>,
    law: &'a Law,
    samples: Vec<(f64, f64, [f64; 3])>,
}

impl<'a> Thickness<'a> {
    fn new(surface: SurfaceOf<'a>, law: &'a Law) -> Result<Self, BoxError> {
        let mut samples = Vec::new();
        for i in 0..=24_u32 {
            for j in 0..=240_u32 {
                let (s, t) = (f64::from(i) / 24.0, f64::from(j) / 240.0);
                samples.push((s, t, surface.point(s, t)?));
            }
        }
        Ok(Self { surface, law, samples })
    }

    fn phi(&self, p: [f64; 3]) -> Result<f64, BoxError> {
        let far = |q: [f64; 3]| (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f64>();
        let (mut s, mut t, mut best) = (0.0, 0.0, f64::INFINITY);
        for &(si, ti, q) in &self.samples {
            if far(q) < best {
                (s, t, best) = (si, ti, far(q));
            }
        }
        let (mut hs, mut ht) = (1.0 / 24.0, 1.0 / 240.0);
        for _ in 0..30 {
            let (mut bs, mut bt) = (s, t);
            for a in -4..=4 {
                for b in -4..=4 {
                    let si = (s + f64::from(a) * hs / 4.0).clamp(0.0, 1.0);
                    let ti = (t + f64::from(b) * ht / 4.0).clamp(0.0, 1.0);
                    let d = far(self.surface.point(si, ti)?);
                    if d < best {
                        (bs, bt, best) = (si, ti, d);
                    }
                }
            }
            (s, t, hs, ht) = (bs, bt, hs / 2.0, ht / 2.0);
        }
        let foot = |t: f64| -> Result<f64, BoxError> {
            let (a, b) = (self.surface.point(0.0, t)?, self.surface.point(1.0, t)?);
            let d = [0, 1, 2].map(|i| b[i] - a[i]);
            let along: f64 = (0..3).map(|i| (p[i] - a[i]) * d[i]).sum();
            Ok((along / d.iter().map(|c| c * c).sum::<f64>()).clamp(0.0, 1.0))
        };
        let slope = |t: f64| -> Result<f64, BoxError> {
            let s = foot(t)?;
            let (lo, hi) = ((t - 1e-6).max(0.0), (t + 1e-6).min(1.0));
            let (q, q0, q1) =
                (self.surface.point(s, t)?, self.surface.point(s, lo)?, self.surface.point(s, hi)?);
            Ok((0..3).map(|i| (q[i] - p[i]) * (q1[i] - q0[i])).sum::<f64>())
        };
        let (mut lo, mut hi) = ((t - 1e-6).max(0.0), (t + 1e-6).min(1.0));
        if slope(lo)? < 0.0 && slope(hi)? > 0.0 {
            for _ in 0..55 {
                let mid = 0.5 * (lo + hi);
                if slope(mid)? < 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            t = 0.5 * (lo + hi);
            best = far(self.surface.point(foot(t)?, t)?);
        }
        let _ = s;
        Ok(best.sqrt() - stampo::law::value(self.law, t)? / 2.0)
    }

    fn gradient(&self, p: [f64; 3], step: f64) -> Result<[f64; 3], BoxError> {
        let mut g = [0.0; 3];
        for (k, gk) in g.iter_mut().enumerate() {
            let (mut a, mut b) = (p, p);
            a[k] += step;
            b[k] -= step;
            *gk = (self.phi(a)? - self.phi(b)?) / (2.0 * step);
        }
        Ok(g)
    }
}

/// The ln 4 of the blades' m′: ρ from 1.5 to 6 on discs, ρ = 1.5·e^{m′}.
const LENGTH: f64 = 1.386_294_361_119_890_6;

/// The thickening by `law` of the surface between the lines θ = k·m′ on the discs at z = 0
/// and 3, ρ from 1.5 to 6, its paths from z = 0 (s = 0) to z = 3 (s = 1): the surface node too.
fn blade(
    graph: &mut Graph,
    k: f64,
    law: Law,
    lipschitz: f64,
) -> Result<(NodeId, NodeId), BoxError> {
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, k * LENGTH]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(law))?;
    Ok((graph.add(Node::Thickening(Thickening::new(surface, law, lipschitz)))?, surface))
}

/// Hermite data at voxels of `h`, written as brodo's cache file with its metadata and found
/// by brodo's reader, which checks a set whole (its formats §4.2, rules 3 and 11 among them).
fn hermite_at(graph: &Graph, root: NodeId, h: f64) -> Result<Hermite, BoxError> {
    let settings =
        Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(graph, root, &settings)?;
    let meta = sdf.hermite_meta();
    let set = sdf.hermite.ok_or("no Hermite data")?;
    let bytes = to_bytes(&set.entries("set", &meta)?, &WriteOptions::new())?;
    HermiteView::find(&from_bytes(&bytes)?, "set")
        .map_err(|e| format!("brodo's reader refused the set: {e}"))?;
    Ok(set)
}

/// A crossing's point at voxels of `h`.
fn crossing_at(x: &Crossing, h: f64) -> [f64; 3] {
    let mut p = x.v.map(|c| f64::from(c) * h);
    p[x.axis] += x.fraction * h;
    p
}

/// How far a normal may be from its reference by central differences, whose own error it is.
const DIFFERENCED: f64 = 1e-6;

/// A plate thickened evenly by 1: the rectangle x from 1.5 to 6, y = 0, z from 0 to 3, grown
/// by a ball of 0.5. Each normal is the grown rectangle's where that is smooth; each group
/// the surface's side, S_s × S_t along +y, or the edge its nearest point lies on.
#[test]
fn a_thickened_plate_has_its_sides_and_edges() -> Result<(), BoxError> {
    // At 0.5 no crossing past the ends is off the surface's plane.
    let h = 0.3;
    let mut graph = Graph::new(Unit::Millimetre);
    let (root, _) = blade(&mut graph, 0.0, Law::constant(1.0), 1.0)?;
    let field = |[x, y, z]: [f64; 3]| {
        let q = [x.clamp(1.5, 6.0), 0.0, z.clamp(0.0, 3.0)];
        ((x - q[0]).powi(2) + (y - q[1]).powi(2) + (z - q[2]).powi(2)).sqrt() - 0.5
    };
    let (mut normals, mut groups) = (0, 0);
    for x in crossings(&hermite_at(&graph, root, h)?)? {
        let p = crossing_at(&x, h);
        if let Some(want) = smooth_gradient(&field, p) {
            assert!(angle(x.normal, want) <= DIFFERENCED, "{p:?}: {:?} against {want:?}", x.normal);
            normals += 1;
        }
        let [px, py, pz] = p;
        let margins = [px - 1.5, px - 6.0, pz, pz - 3.0, py];
        if margins.iter().all(|m| m.abs() > 1e-3) {
            let face = match () {
                () if pz < 0.0 => "edge s0",
                () if pz > 3.0 => "edge s1",
                () if px < 1.5 => "edge t0",
                () if px > 6.0 => "edge t1",
                () if py > 0.0 => "side +",
                () => "side −",
            };
            assert_eq!(x.group, format!("thickening{root}:{face}"), "{p:?}");
            groups += 1;
        }
    }
    assert!(normals > 100 && groups > 50, "{normals} normals, {groups} groups checked");
    Ok(())
}

/// A blade thickened from 0.4 to 1.2 along t: its normal is not the direction from the
/// surface's nearest point, (p − S)/d, by the part of the thickness's change, τ′(t*)/2 ∇t*,
/// which central differences keep. And within a cylinder, it gives no crossing of its own.
#[test]
fn a_blade_thickened_unevenly_keeps_its_thickness_s_change() -> Result<(), BoxError> {
    let h = 0.5;
    let mut graph = Graph::new(Unit::Millimetre);
    let (root, surface) = blade(&mut graph, 0.7, Law::linear(0.4, 1.2), 1.3)?;
    let ruled = stampo::surface::Ruled::of(&graph, surface)?;
    let mut most: f64 = 0.0;
    for x in crossings(&hermite_at(&graph, root, h)?)? {
        let p = crossing_at(&x, h);
        let near = ruled.nearest(p)?;
        if near.s > 0.0 && near.s < 1.0 && near.t > 0.0 && near.t < 1.0 {
            most = most.max(angle(x.normal, [0, 1, 2].map(|i| p[i] - near.point[i])));
        }
    }
    assert!(most > 0.01, "the normal is at most {most} rad from (p − S)/d");
    let outer = graph.add(Node::Cylinder(Cylinder::new(7.0, -1.0, 4.0)))?;
    let hidden = graph.add(Node::Union(Union::new(vec![outer, root])))?;
    let names = hermite_at(&graph, hidden, h)?.group_names().to_vec();
    assert!(names[1..].iter().all(|n| n.starts_with(&format!("cylinder{outer}:"))), "{names:?}");
    Ok(())
}

/// The scroll of a circle growing from radius 1 to 2.5, its centre from ρ = 10 to 12.5, three
/// quarters of a turn from θ = 0: its field in closed form, the profile's distance there
/// joined with the excess over the nearer end, and the face that decides, by the circle's
/// quarter in the profile's plane, or the end.
fn scroll_field([x, y, z]: [f64; 3], range: f64) -> (f64, String) {
    let rho = x.hypot(y);
    let alpha = y.atan2(x).rem_euclid(TAU);
    let (t, plane, excess, start) = if alpha <= range {
        let near = alpha.min(range - alpha).min(FRAC_PI_2);
        (alpha / range, rho, -rho * near.sin(), alpha <= range - alpha)
    } else {
        let (end, start) = (alpha - range, TAU - alpha);
        let (t, beta) = if end <= start { (1.0, end) } else { (0.0, start) };
        let beta = beta.min(FRAC_PI_2);
        (t, rho * beta.cos(), rho * beta.sin(), end > start)
    };
    let (u, w) = (plane - (10.0 + 2.5 * t), z);
    let d = u.hypot(w) - (1.0 + 1.5 * t);
    let value = if d > 0.0 && excess > 0.0 { d.hypot(excess) } else { d.max(excess) };
    let quarter = w.atan2(u).rem_euclid(TAU) / FRAC_PI_2;
    let face = match () {
        () if (d - excess).abs() < 1e-3 => String::new(),
        () if d >= excess && (quarter - quarter.round()).abs() < 1e-6 => String::new(),
        () if d >= excess => format!("side {}", quarter.floor()),
        () if start => "start".to_owned(),
        () => "end".to_owned(),
    };
    (value, face)
}

/// A scroll's normals are its closed form's where that is smooth, and its groups the
/// face deciding there.
#[test]
fn a_scroll_has_its_sides_and_ends() -> Result<(), BoxError> {
    let (h, range) = (1.0, 1.5 * PI);
    let mut graph = Graph::new(Unit::Millimetre);
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)))?;
    let [rho, scale] =
        [Law::linear(10.0, 12.5), Law::linear(1.0, 2.5)].map(|l| graph.add(Node::Law(l)));
    let root = graph.add(Node::Scroll(Scroll::new(
        Profile::Curve(circle),
        [rho?, scale?],
        0.0,
        [Value::Number(0.0), Value::Number(range)],
        1.5,
    )))?;
    let field = |p: [f64; 3]| scroll_field(p, range).0;
    let (mut normals, mut faces) = (0, std::collections::BTreeSet::new());
    for x in crossings(&hermite_at(&graph, root, h)?)? {
        let p = crossing_at(&x, h);
        let face = scroll_field(p, range).1;
        // Where two faces tie, the normal is one's, the differences' their mean.
        if let Some(want) = smooth_gradient(&field, p).filter(|_| !face.is_empty()) {
            assert!(angle(x.normal, want) <= DIFFERENCED, "{p:?}: {:?} against {want:?}", x.normal);
            normals += 1;
        }
        if !face.is_empty() {
            assert_eq!(x.group, format!("scroll{root}:{face}"), "{p:?}");
            faces.insert(face);
        }
    }
    assert!(normals > 500, "{normals} normals checked");
    assert!(faces.contains("start") && faces.contains("end") && faces.len() == 6, "{faces:?}");
    Ok(())
}

/// A set's metadata is the SDF's but for its name and its convention (brodo's formats §4.1):
/// named `hermite`, without `brodo.sdf.version`, which the SDF's holds; written with the
/// SDF's own, the set is refused as `ClaimsSdf`.
#[test]
fn a_set_s_metadata_is_the_sdf_s_but_its_convention() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    let sdf = evaluate(&graph, root, &settings()?)?;
    let meta = sdf.hermite_meta();
    assert_eq!(meta.name, "hermite");
    assert!(sdf.meta.extra.contains_key(SDF_KEY), "the SDF states no convention");
    let mut rest = sdf.meta.extra.clone();
    rest.remove(SDF_KEY);
    assert_eq!(meta.extra, rest, "free pairs other than the convention's differ");
    let bits = |m: &GridMeta| {
        let numbers = m.voxel_size.iter().chain(m.transform.iter().flatten());
        (numbers.map(|x| x.to_bits()).collect::<Vec<_>>(), m.unit.clone())
    };
    assert_eq!(bits(&meta), bits(&sdf.meta), "the lattice or the unit differs");
    let set = sdf.hermite.as_ref().ok_or("no Hermite data")?;
    assert!(matches!(set.entries("set", &sdf.meta), Err(HermiteError::ClaimsSdf)));
    set.entries("set", &meta)?;
    Ok(())
}

/// The bytes of a set written as brodo's cache file, made in a pool of `threads` threads.
fn written(threads: usize) -> Result<(Vec<u8>, Vec<u8>), BoxError> {
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build()?;
    pool.install(|| -> Result<(Vec<u8>, Vec<u8>), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
        let pin =
            graph.add(Node::Extrusion(Extrusion::new(square([4.0, 0.5], 1.0, 0.1), 0.0, 3.0)))?;
        let pattern = graph.add(Node::CircularPattern(CircularPattern::new(pin, 5)))?;
        let root = graph.add(Node::Union(Union::new(vec![cylinder, pattern])))?;
        let sdf = evaluate(&graph, root, &settings()?)?;
        let meta = sdf.hermite_meta();
        let set = sdf.hermite.ok_or("no Hermite data")?;
        let plain = evaluate(&graph, root, &Settings::new(H, Settings::DEFAULT_BAND)?)?;
        let frozen = |g: &brodo::grid::Grid<f32>| brodo::frozen::freeze(g.topology(), g.field());
        assert_eq!(
            frozen(&sdf.grid)?.as_bytes(),
            frozen(&plain.grid)?.as_bytes(),
            "the SDF changed"
        );
        let bytes = to_bytes(&set.entries("set", &meta)?, &WriteOptions::new())?;
        Ok((bytes, frozen(&sdf.grid)?.as_bytes().to_vec()))
    })
}

/// Written and read back by §4, the set is the one made, at any thread count; on the
/// cylinder's top, at z = 6 on a lattice plane, a z edge's fraction is 1 and its normal +z.
#[test]
fn a_set_read_back_is_the_one_made_at_any_thread_count() -> Result<(), BoxError> {
    let (bytes, sdf) = written(1)?;
    assert_eq!(written(4)?, (bytes.clone(), sdf), "the bytes differ with four threads");
    let file = from_bytes(&bytes)?;
    let view = HermiteView::find(&file, "set")?;
    let mut on_top = 0;
    for x in [-4, 0, 5] {
        for y in [-3, 2, 6] {
            let v = [x, y, 23];
            assert_eq!(view.signs().get(v)?, 1, "{v:?} is inside");
            let ViewLocation::Leaf(leaf) = view.signs().locate(v)? else {
                return Err(format!("{v:?} is in no leaf").into());
            };
            let place = v[0].rem_euclid(8) + 8 * v[1].rem_euclid(8) + 64 * v[2].rem_euclid(8);
            let z = view.crossing(leaf, Axis::Z, usize::try_from(place)?)?;
            let z = z.ok_or_else(|| format!("{v:?}: no crossing on its z edge"))?;
            assert!((f64::from(z.fraction) - 1.0).abs() <= FRACTION, "{v:?}");
            assert!(close(z.normal.map(f64::from), [0.0, 0.0, 1.0], NORMAL), "{v:?}");
            let name = &view.group_names()[usize::try_from(z.group)?];
            assert!(name.starts_with("cylinder") && name.ends_with(":top"), "{v:?}: {name}");
            on_top += 1;
        }
    }
    assert_eq!(on_top, 9);
    Ok(())
}

/// The parameters in [0, 1] where the edge from `v` along `axis`, as p + t·h, meets the circle
/// of `radius` about `centre` in its plane: the roots of a quadratic in t.
fn circle_crossings(v: [i32; 3], axis: usize, centre: [f64; 2], radius: f64) -> Vec<f64> {
    let p = corner(v);
    let (w, d) = (
        [p[0] - centre[0], p[1] - centre[1]],
        [f64::from(u8::from(axis == 0)), f64::from(u8::from(axis == 1))],
    );
    let (a, b, c) =
        (H * H, 2.0 * H * (w[0] * d[0] + w[1] * d[1]), w[0] * w[0] + w[1] * w[1] - radius * radius);
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return Vec::new();
    }
    [(-b - disc.sqrt()) / (2.0 * a), (-b + disc.sqrt()) / (2.0 * a)]
        .into_iter()
        .filter(|t| (0.0..=1.0).contains(t))
        .collect()
}

/// A circle of radius 2 about (0.3, 0.1) extruded from z = 0 to 2: on the x and y edges, each
/// crossing where the edge's line meets the circle, its normal radial and its group the
/// quarter, the circle's span, its angle lies in, away from the rims and the spans' ends.
#[test]
fn an_extruded_circle_crosses_where_the_circle_is() -> Result<(), BoxError> {
    let (centre, radius) = ([0.3, 0.1], 2.0);
    let mut graph = Graph::new(Unit::Millimetre);
    let circle = graph.add(Node::Curve(Curve::circle(centre, radius)))?;
    let root = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(circle), 0.0, 2.0)))?;
    let mut checked = 0;
    for x in crossings(&hermite(&graph, root)?)?.iter().filter(|x| x.axis < 2) {
        let z = corner(x.v)[2];
        let [t] = circle_crossings(x.v, x.axis, centre, radius)[..] else {
            continue;
        };
        if z < 1e-3 || z > 2.0 - 1e-3 {
            continue;
        }
        assert!(
            (x.fraction - t).abs() <= FRACTION,
            "{:?} {}: {} against {t}",
            x.v,
            x.axis,
            x.fraction
        );
        let mut p = corner(x.v);
        p[x.axis] += t * H;
        let radial = [(p[0] - centre[0]) / radius, (p[1] - centre[1]) / radius, 0.0];
        assert!(close(x.normal, radial, NORMAL), "{:?}: {:?} against {radial:?}", x.v, x.normal);
        let quarters = radial[1].atan2(radial[0]).rem_euclid(std::f64::consts::TAU)
            / std::f64::consts::FRAC_PI_2;
        if (quarters - quarters.round()).abs() > 1e-6 {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a quarter, 0 to 3"
            )]
            let k = quarters.floor() as u32;
            assert_eq!(x.group, format!("extrusion{root}:side {k}"), "{:?}", x.v);
        }
        checked += 1;
    }
    assert!(checked > 100, "{checked} crossings checked");
    Ok(())
}

/// A circle of radius 1 about ρ = 3, z = 0, turned about z: a torus. On its z edges the
/// crossing at z = ±√(1 − (ρ − 3)²); at every crossing the torus's normal, along
/// (ρ − 3, z) in its half-plane.
#[test]
fn a_revolved_circle_is_a_torus() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let section = graph.add(Node::Curve(Curve::circle([3.0, 0.0], 1.0)))?;
    let root = graph.add(Node::Revolution(Revolution::of(Profile::Curve(section))))?;
    let (mut on_z, mut normals) = (0, 0);
    for x in crossings(&hermite(&graph, root)?)? {
        let mut p = corner(x.v);
        let rho = p[0].hypot(p[1]);
        if x.axis == 2 && (rho - 3.0).abs() < 1.0 {
            let half = (1.0 - (rho - 3.0).powi(2)).sqrt();
            let within: Vec<f64> =
                [-half, half].into_iter().filter(|z| *z >= p[2] && *z <= p[2] + H).collect();
            if let [z] = within[..] {
                let exact = (z - p[2]) / H;
                assert!(
                    (x.fraction - exact).abs() <= FRACTION,
                    "{:?}: {} against {exact}",
                    x.v,
                    x.fraction
                );
                on_z += 1;
            }
        }
        p[x.axis] += x.fraction * H;
        let rho = p[0].hypot(p[1]);
        let (a, b) = (rho - 3.0, p[2]);
        let length = a.hypot(b);
        let want = [a * p[0] / rho / length, a * p[1] / rho / length, b / length];
        assert!(
            close(x.normal, want, NORMAL),
            "{:?} {}: {:?} against {want:?}",
            x.v,
            x.axis,
            x.normal
        );
        normals += 1;
    }
    assert!(on_z > 100 && normals > 1000, "{on_z} z crossings, {normals} normals");
    Ok(())
}

/// The crossings of a set, by edge.
fn by_edge(
    set: &Hermite,
) -> Result<std::collections::BTreeMap<([i32; 3], usize), Crossing>, BoxError> {
    Ok(crossings(set)?.into_iter().map(|x| ((x.v, x.axis), x)).collect())
}

/// A square as a closed polyline curve and as a polygon, extruded, anticlockwise and
/// clockwise: the same crossings, the same normals, corners included, and the same faces,
/// the curve's spans being the polygon's edges.
#[test]
fn a_polyline_profile_crosses_as_its_polygon_does() -> Result<(), BoxError> {
    for clockwise in [false, true] {
        let mut corners = square([0.2, 0.1], 1.5, 0.25);
        if clockwise {
            corners.reverse();
        }
        let mut closed = corners.clone();
        closed.push(corners[0]);
        let mut graph = Graph::new(Unit::Millimetre);
        let polygon = graph.add(Node::Extrusion(Extrusion::new(corners, 0.0, 2.0)))?;
        let line = graph.add(Node::Curve(Curve::polyline(closed)))?;
        let curve = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(line), 0.0, 2.0)))?;
        let (want, got) =
            (by_edge(&hermite(&graph, polygon)?)?, by_edge(&hermite(&graph, curve)?)?);
        assert_eq!(want.len(), got.len(), "clockwise {clockwise}");
        for (edge, w) in &want {
            let g = got.get(edge).ok_or("an edge crossed by one only")?;
            assert!(
                (g.fraction - w.fraction).abs() <= FRACTION,
                "{edge:?}: {} against {}",
                g.fraction,
                w.fraction
            );
            assert!(
                close(g.normal, w.normal, NORMAL),
                "{edge:?}: {:?} against {:?}",
                g.normal,
                w.normal
            );
            let face = |name: &str| name.split(':').nth(1).map(str::to_owned);
            assert_eq!(face(&g.group), face(&w.group), "{edge:?}");
        }
    }
    Ok(())
}
