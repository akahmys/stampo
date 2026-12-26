//! Offsets, openings and closings as graph nodes (`Node::Offset`, `Node::Opening`,
//! `Node::Closing`, ARCHITECTURE.md §5.1, ADR-0032, ADR-0045).

/// What the tests share.
pub mod common;

use std::error::Error;

use stampo::brodo::tree::Axis;
use stampo::{EvalError, Sdf, Settings, Unit, evaluate};
use stampo_param::{
    Closing, Cylinder, Difference, Extrusion, Graph, GraphError, Node, NodeId, Offset, Opening,
    Requirement, Shell, Transform, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;

fn settings() -> Result<Settings, BoxError> {
    common::settings(H)
}

fn cylinder_distance(p: [f64; 3]) -> f64 {
    shrunk(p, 0.0)
}

fn shrunk([x, y, z]: [f64; 3], s: f64) -> f64 {
    let q = [x.hypot(y) - (10.0 - s), z.abs() - (10.0 - s)];
    q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0)
}

fn centre(v: [i32; 3]) -> [f64; 3] {
    common::centre(v, H)
}

fn max_error(out: &Sdf, exact: impl Fn([f64; 3]) -> f64) -> Result<f64, BoxError> {
    let band = f64::from(out.grid.field().background());
    let mut most = 0.0_f64;
    for z in -34..34 {
        for y in -34..34 {
            for x in -34..34 {
                let v = [x, y, z];
                let expected = exact(centre(v)).clamp(-band, band);
                let got = f64::from(out.grid.value_at(v)?);
                most = most.max((got - expected).abs());
            }
        }
    }
    Ok(most)
}

fn every_leaf_in_band(sdf: &Sdf) -> Result<bool, BoxError> {
    let band = sdf.grid.field().background();
    let t = sdf.grid.topology();
    for n in t.leaf_numbers() {
        if !sdf.grid.field().leaf(t, n)?.iter().any(|v| v.abs() < band) {
            return Ok(false);
        }
    }
    Ok(true)
}

#[test]
fn a_cylinder_offset_is_its_distance_less_r() -> Result<(), BoxError> {
    let s = settings()?;
    for voxels in [1.0, 4.0, -1.0, -4.0, -8.0] {
        let r = voxels * H;
        let mut graph = Graph::new(Unit::Millimetre);
        let c = graph.add(Node::Cylinder(Cylinder::new(10.0, -10.0, 10.0)))?;
        let root = graph.add(Node::Offset(Offset::new(c, r)))?;
        let out = evaluate(&graph, root, &s)?;
        let err = max_error(&out, |p| cylinder_distance(p) - r)?;
        assert!(err <= 0.02 * H, "r = {r}: off by {err}");
        assert!(every_leaf_in_band(&out)?, "r = {r}: a leaf holds no voxel within the band");
        assert!(out.meta.extra.contains_key("stampo.graph_hash"));
    }
    Ok(())
}

#[test]
fn a_cylinder_closed_is_itself_and_opened_is_rounded() -> Result<(), BoxError> {
    let s = settings()?;
    for r in [0.5, 2.0] {
        let mut graph = Graph::new(Unit::Millimetre);
        let c = graph.add(Node::Cylinder(Cylinder::new(10.0, -10.0, 10.0)))?;
        let closed_id = graph.add(Node::Closing(Closing::new(c, r)))?;
        let opened_id = graph.add(Node::Opening(Opening::new(c, r)))?;
        let closed = evaluate(&graph, closed_id, &s)?;
        let opened = evaluate(&graph, opened_id, &s)?;
        let err_c = max_error(&closed, cylinder_distance)?;
        let err_o = max_error(&opened, |p| shrunk(p, r) - r)?;
        let bound_c = if r < 1.0 { 0.5 * H } else { 0.1 * H };
        assert!(err_c <= bound_c, "closing r = {r}: off by {err_c}");
        assert!(err_o <= 0.1 * H, "opening r = {r}: off by {err_o}");
    }
    Ok(())
}

fn block(
    graph: &mut Graph,
    [x0, y0, z0]: [f64; 3],
    [x1, y1, z1]: [f64; 3],
) -> Result<NodeId, BoxError> {
    let profile = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    Ok(graph.add(Node::Extrusion(Extrusion::new(profile, z0, z1)))?)
}

#[test]
fn a_closing_fills_a_gap_and_an_opening_does_not() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let a = block(&mut graph, [-6.0, -3.0, -3.0], [-0.5, 3.0, 3.0])?;
    let b = block(&mut graph, [0.5, -3.0, -3.0], [6.0, 3.0, 3.0])?;
    let u = graph.add(Node::Union(Union::new(vec![a, b])))?;
    let c = graph.add(Node::Closing(Closing::new(u, 1.0)))?;
    let o = graph.add(Node::Opening(Opening::new(u, 1.0)))?;
    let s = settings()?;
    let gap = [0, 0, 0];
    assert!(evaluate(&graph, u, &s)?.grid.value_at(gap)? > 0.0);
    assert!(evaluate(&graph, c, &s)?.grid.value_at(gap)? < 0.0, "the closing left the gap");
    assert!(evaluate(&graph, o, &s)?.grid.value_at(gap)? > 0.0, "the opening filled the gap");
    Ok(())
}

#[test]
fn an_opening_removes_a_thin_fin_and_keeps_the_block() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let a = block(&mut graph, [-6.0, -3.0, -3.0], [0.0, 3.0, 3.0])?;
    let b = block(&mut graph, [0.0, -0.3, -3.0], [4.0, 0.3, 3.0])?;
    let u = graph.add(Node::Union(Union::new(vec![a, b])))?;
    let o = graph.add(Node::Opening(Opening::new(u, 0.5)))?;
    let s = settings()?;
    let (fin, deep) = ([4, 0, 0], [-7, 0, 0]);
    assert!(evaluate(&graph, u, &s)?.grid.value_at(fin)? < 0.0);
    let opened = evaluate(&graph, o, &s)?;
    assert!(opened.grid.value_at(fin)? > 0.0, "the opening kept the fin");
    assert!(opened.grid.value_at(deep)? < 0.0, "the opening removed the block");
    Ok(())
}

/// Q30 core property: an inward offset by 0.5 (under the band) of two touching boxes does
/// not part their union seam, and an outward offset of a flush-cut difference does not lid
/// the cut.
#[test]
fn union_seam_and_difference_cut_stay_intact_under_offset() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let a = block(&mut graph, [-4.0, -2.0, -2.0], [0.2, 2.0, 2.0])?;
    let b = block(&mut graph, [-0.2, -2.0, -2.0], [4.0, 2.0, 2.0])?;
    let u = graph.add(Node::Union(Union::new(vec![a, b])))?;
    let eroded = graph.add(Node::Offset(Offset::new(u, -0.5)))?;
    let s = settings()?;
    let out = evaluate(&graph, eroded, &s)?;
    // Centre voxel (0.25, 0.25, 0.25) is 1.75 inside the 8x4x4 box; after -0.5 offset it must
    // still be deeply inside (-1.25), not parted at the seam.
    let seam_val = f64::from(out.grid.value_at([0, 0, 0])?);
    assert!((seam_val - (-1.25)).abs() <= 1e-5, "seam parted: {seam_val}");

    // Flush-cut difference: box [-4,4]^3 minus [0,4]x[-4,4]^2 = [-4,0]x[-4,4]^2.
    let big = block(&mut graph, [-4.0, -4.0, -4.0], [4.0, 4.0, 4.0])?;
    let cut = block(&mut graph, [0.0, -4.0, -4.0], [4.0, 4.0, 4.0])?;
    let diff = graph.add(Node::Difference(Difference::new(big, cut)))?;
    let dilated = graph.add(Node::Offset(Offset::new(diff, 0.5)))?;
    let out_d = evaluate(&graph, dilated, &s)?;
    // Voxel [4, 0, 0] is at x = 2.25 (distance 2.25 from x = 0 face; after +0.5 offset it is
    // +1.75 clamped to +1.5 band), must be outside (> 0), not lidded.
    assert!(out_d.grid.value_at([4, 0, 0])? > 0.0, "flush cut was lidded");
    Ok(())
}

/// Hermite data and nesting: Offset, Opening, Closing and Shell(Opening) all produce valid
/// Hermite data and scale with Transform.
#[test]
fn hermite_nesting_and_scaling_work_for_offset_opening_closing() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(5.0, -5.0, 5.0)))?;
    let off = graph.add(Node::Offset(Offset::new(c, 0.5)))?;
    let open = graph.add(Node::Opening(Opening::new(c, 0.5)))?;
    let close = graph.add(Node::Closing(Closing::new(c, 0.5)))?;
    let shelled = graph.add(Node::Shell(Shell::new(open, 1.0)))?;
    let half = graph.add(Node::Cylinder(Cylinder::new(2.5, -2.5, 2.5)))?;
    let half_off = graph.add(Node::Offset(Offset::new(half, 0.25)))?;
    let scaled = graph.add(Node::Transform(Transform::new(half_off).scaled(2.0)))?;

    let s = settings()?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    for (name, root) in
        [("offset", off), ("opening", open), ("closing", close), ("shell(opening)", shelled)]
    {
        let sdf = evaluate(&graph, root, &s)?;
        assert!(sdf.hermite.is_some(), "{name}: no Hermite data");
    }
    let a = evaluate(&graph, off, &settings()?)?;
    let b = evaluate(&graph, scaled, &settings()?)?;
    for z in -14..14 {
        for y in -14..14 {
            for x in -14..14 {
                let v = [x, y, z];
                let va = f64::from(a.grid.value_at(v)?);
                let vb = f64::from(b.grid.value_at(v)?);
                assert!((va - vb).abs() <= 1e-5, "scaled mismatch at {v:?}: {va} vs {vb}");
            }
        }
    }
    Ok(())
}

#[test]
fn an_offset_is_the_same_bytes_twice() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(10.0, -10.0, 10.0)))?;
    let root = graph.add(Node::Offset(Offset::new(c, 2.0)))?;
    let s = settings()?;
    let (a, b) = (evaluate(&graph, root, &s)?, evaluate(&graph, root, &s)?);
    assert_eq!(a.grid.topology().leaf_count(), b.grid.topology().leaf_count());
    for z in -34..34 {
        for y in -34..34 {
            for x in -34..34 {
                assert_eq!(
                    a.grid.value_at([x, y, z])?.to_bits(),
                    b.grid.value_at([x, y, z])?.to_bits()
                );
            }
        }
    }
    Ok(())
}

#[test]
fn an_offset_refuses_what_it_cannot_do() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(10.0, -10.0, 10.0)))?;
    assert!(matches!(
        graph.add(Node::Offset(Offset::new(c, f64::NAN))),
        Err(GraphError::InvalidParameter {
            parameter: "distance",
            requirement: Requirement::Finite,
            ..
        })
    ));
    assert!(matches!(
        graph.add(Node::Closing(Closing::new(c, 0.0))),
        Err(GraphError::InvalidParameter {
            parameter: "radius",
            requirement: Requirement::Positive,
            ..
        })
    ));
    assert!(matches!(
        graph.add(Node::Opening(Opening::new(c, -1.0))),
        Err(GraphError::InvalidParameter {
            parameter: "radius",
            requirement: Requirement::Positive,
            ..
        })
    ));
    let root = graph.add(Node::Offset(Offset::new(c, 2.0)))?;
    let tight = settings()?.with_max_regions(1)?;
    assert!(matches!(
        evaluate(&graph, root, &tight),
        Err(EvalError::OverBudget { .. } | EvalError::OffsetOverBudget { .. })
    ));
    Ok(())
}

/// The crossings on the barrel of a cylinder of radius `r` from z = 0 to 10 in `out`, those on
/// an edge their normal has no part along, and the farthest a barrel's normal is off the
/// radius, in radians.
fn barrel(out: &Sdf, r: f64, h: f64) -> Result<(usize, usize, f64), BoxError> {
    let set = out.hermite.as_ref().ok_or("no Hermite data")?;
    let t = set.topology();
    let (mut count, mut along, mut most) = (0, 0, 0.0_f64);
    for n in t.leaf_numbers() {
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                let Some(c) = set.crossings().get(n, a, i) else { continue };
                let mut p = v.map(|k| f64::from(k) * h);
                p[axis] += f64::from(c.fraction) * h;
                let rho = p[0].hypot(p[1]);
                if (rho - r).abs() > 0.1 * h || p[2] < 0.1 || p[2] > 9.9 {
                    continue;
                }
                let radial = [p[0] / rho, p[1] / rho, 0.0];
                most = most.max(common::angle(c.normal.map(f64::from), radial));
                count += 1;
                along += usize::from(c.normal[axis].abs() < 1e-6);
            }
        }
    }
    Ok((count, along, most))
}

/// An offset or a closing whose barrel passes through lattice points, so that an edge there
/// runs along it, was refused its Hermite data (`EvalError::NoNormal`): the part of the
/// normal along the edge, an `f32`'s rounding, read as pointing the wrong way (ADR-0032).
#[test]
fn a_barrel_through_lattice_points_keeps_its_normals() -> Result<(), BoxError> {
    let mut refused = Vec::new();
    let (r, d, h) = (2.0, 1.0, 0.5);
    for closing in [false, true] {
        let mut graph = Graph::new(Unit::Millimetre);
        let c = graph.add(Node::Cylinder(Cylinder::new(r, 0.0, 10.0)))?;
        let (node, surface) = if closing {
            (Node::Closing(Closing::new(c, d)), r)
        } else {
            (Node::Offset(Offset::new(c, d)), r + d)
        };
        let root = graph.add(node)?;
        let settings = common::settings(h)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let label = format!("radius {r} by {d} at {h}, closing {closing}");
        let out = match evaluate(&graph, root, &settings) {
            Ok(out) => out,
            Err(e) => {
                refused.push(format!("{label}: {e}"));
                continue;
            }
        };
        let (count, along, most) = barrel(&out, surface, h)?;
        assert!(count > 100, "{label}: {count} crossings on the barrel");
        // A closing's own first step is this offset.
        assert!(closing || along > 0, "{label}: no edge runs along the barrel");
        assert!(most <= 0.1, "{label}: a normal {most} rad off the radius");
    }
    assert!(refused.is_empty(), "refused: {refused:?}");
    Ok(())
}
