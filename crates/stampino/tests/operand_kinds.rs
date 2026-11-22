//! Each node taking shapes as operands, its SDF against its composition law over its operands
//! evaluated alone, for an operand whose field is found numerically (N, a thickening) and one
//! valued from a mesh (M, a TPMS's sheet or a shell): the pairings of `docs/templates/plan.md`
//! item 10 no test checked (ROADMAP.md §1, measured 2026-11-22). Closed-form operands have
//! tests of their own against closed forms.
//!
//! - **The law.** At every voxel of a box holding the shapes and the band past them,
//!   background and tiles included, the node's value is the law's over its operands' values
//!   alone, clamped to the band and rounded to `f32`: a union the smaller, a difference
//!   max(a, −b), an intersection the larger, a pattern the smallest of its copies, each copy
//!   evaluated alone, a move the operand's grid moved by whole voxels, a scale by 2 twice
//!   the operand's at half the voxel, a blend the rolling ball's join, a TPMS the larger of
//!   its sheet, cut by a body that never decides, and its body. Each holds bit for bit, as
//!   measured when planned (2026-11-22, `out/probe-s1.txt`).
//! - **A shell's wall** is max(a, −a − t) from its operand evaluated at a band wide enough
//!   for t, within 0.07: the wall comes from the operand's mesh, whose flat triangles lie off
//!   a curved surface, 0.0582 at most for the blade and 0.0631 for the sheet when planned.
//! - **What it tells apart.** Each case holds voxels within the band where a wrong law, the
//!   operand alone or another Boolean, differs from the right one past twice the tolerance,
//!   so that the test fails it.
//!
//! The law is blind to an error in the operand's own field, which both sides share: each
//! kind of field has tests of its own for that. So too a TPMS's sheet, which its reference
//! takes through the same cut: the law checks how the body enters it, `tpms.rs` the sheet.

use std::error::Error;

use brodo::grid::Grid;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{
    Blend, BlendOperation, CircularPattern, Curve, Cylinder, Difference, Extrusion, Graph,
    Intersection, Law, LinearPattern, MeridionalMap, Node, NodeId, OnMap, Ruled, Shell, Thickening,
    Tpms, TpmsKind, Transform, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.25;
const BAND: f64 = 3.0 * H;
/// The most a shell's wall lies off max(a, −a − t), its mesh's triangles cutting the
/// curved surface: 0.0631 at most when planned (2026-11-22), and a little more.
const SHELL_TOLERANCE: f64 = 0.07;
/// The fewest voxels within the band where the wrong law is told apart.
const APART: usize = 100;
/// The meridional length of the blade's disc, from ρ 1.5 to 6 on z constant: ln 4, its m′.
const LENGTH: f64 = 1.386_294_361_119_890_6;

fn settings(h: f64, band: u32) -> Result<Settings, BoxError> {
    Ok(Settings::new(h, band)?)
}

/// N: the blade of `hermite.rs`, the thickening by 0.6 of the surface between the lines
/// θ = 0.3·m′ on the discs at z = 0 and 3, ρ from 1.5 to 6.
fn blade(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, 0.3 * LENGTH]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(Law::constant(0.6)))?;
    Ok(graph.add(Node::Thickening(Thickening::new(surface, law, 1.5)))?)
}

/// A box from (x0, y0, z0) to (x1, y1, z1).
fn block(
    graph: &mut Graph,
    [x0, y0, z0]: [f64; 3],
    [x1, y1, z1]: [f64; 3],
) -> Result<NodeId, BoxError> {
    let square = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    Ok(graph.add(Node::Extrusion(Extrusion::new(square, z0, z1)))?)
}

/// M: a gyroid's sheet of period 4 and thickness 1 in a box 10 by 10 by 7.
fn sheet(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let cube = block(graph, [-5.0, -5.0, -2.0], [5.0, 5.0, 5.0])?;
    Ok(graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, cube, 4.0, 1.0)))?)
}

/// M where a sheet cannot be placed: a cylinder of `radius` from z 0 to `height`, moved by
/// `x`, hollowed to a wall of 0.5.
fn shell(graph: &mut Graph, radius: f64, height: f64, x: f64) -> Result<NodeId, BoxError> {
    let solid = graph.add(Node::Cylinder(Cylinder::new(radius, 0.0, height)))?;
    let moved = graph.add(Node::Transform(Transform::new(solid).moved([x, 0.0, 0.0])))?;
    Ok(graph.add(Node::Shell(Shell::new(moved, 0.5)))?)
}

/// A TPMS whose body is so large that it decides nothing near `body`: the sheet alone there.
fn sheet_alone(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let large = block(graph, [-8.0, -8.0, -4.0], [8.0, 8.0, 7.0])?;
    Ok(graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, large, 2.0, 0.4)))?)
}

fn grid(graph: &Graph, root: NodeId, settings: &Settings) -> Result<Grid<f32>, BoxError> {
    Ok(evaluate(graph, root, settings)?.grid)
}

fn at(grid: &Grid<f32>, v: [i32; 3]) -> f64 {
    f64::from(grid.value_at(v).expect("every voxel has a value"))
}

/// A value as the grid holds it: clamped to the band and rounded to `f32`.
fn held(value: f64) -> f64 {
    #[expect(clippy::cast_possible_truncation, reason = "the grid holds f32")]
    let rounded = value.clamp(-BAND, BAND) as f32;
    f64::from(rounded)
}

/// Every voxel of the box from (−34, −34, −12) to (34, 34, 28), cells of H: x and y from
/// −8.5 to 8.5, z from −3 to 7, holding every shape and the band past it.
fn voxels() -> impl Iterator<Item = [i32; 3]> {
    (-12..28).flat_map(|z| (-34..34).flat_map(move |y| (-34..34).map(move |x| [x, y, z])))
}

/// `node`'s value at every voxel of the box within `tolerance` of `law`'s, and at least
/// [`APART`] voxels within the band where `wrong` lies off `law` past twice it.
fn check(
    name: &str,
    node: &Grid<f32>,
    tolerance: f64,
    law: impl Fn([i32; 3]) -> f64,
    wrong: impl Fn([i32; 3]) -> f64,
) {
    let apart_by = 2.0 * tolerance.max(1e-6);
    let mut apart = 0;
    for v in voxels() {
        let want = held(law(v));
        let got = at(node, v);
        assert!((got - want).abs() <= tolerance, "{name} {v:?}: {got} where the law gives {want}");
        if want.abs() < BAND && (held(wrong(v)) - want).abs() > apart_by {
            apart += 1;
        }
    }
    assert!(apart >= APART, "{name}: only {apart} voxels tell the wrong law apart");
}

fn round(a: f64, b: f64, r: f64) -> f64 {
    let (u, w) = ((r - a).max(0.0), (r - b).max(0.0));
    a.min(b).max(r) - u.hypot(w)
}

/// The smallest of `grids`' values at `v`, each moved by its `shift`.
fn least(grids: &[(&Grid<f32>, [i32; 3])], v: [i32; 3]) -> f64 {
    grids
        .iter()
        .map(|(g, s)| at(g, [v[0] - s[0], v[1] - s[1], v[2] - s[2]]))
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn a_union_of_a_sheet_is_the_smaller() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let (m, c) = (sheet(&mut graph)?, graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 3.5)))?);
    let root = graph.add(Node::Union(Union::new(vec![m, c])))?;
    let s = settings(H, 3)?;
    let (gm, gc, node) = (grid(&graph, m, &s)?, grid(&graph, c, &s)?, grid(&graph, root, &s)?);
    check("M union", &node, 0.0, |v| at(&gm, v).min(at(&gc, v)), |v| at(&gm, v));
    Ok(())
}

#[test]
fn a_difference_of_a_sheet_is_the_larger_of_it_and_the_second_negated() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let (m, c) = (sheet(&mut graph)?, graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 3.5)))?);
    let root = graph.add(Node::Difference(Difference::new(m, c)))?;
    let s = settings(H, 3)?;
    let (gm, gc, node) = (grid(&graph, m, &s)?, grid(&graph, c, &s)?, grid(&graph, root, &s)?);
    check("M difference", &node, 0.0, |v| at(&gm, v).max(-at(&gc, v)), |v| at(&gm, v));
    Ok(())
}

#[test]
fn an_intersection_of_a_blade_or_a_sheet_is_the_larger() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph)?;
    let m = sheet(&mut graph)?;
    let hub = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.5, 2.5)))?;
    let c = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 3.5)))?;
    let s = settings(H, 3)?;
    for (name, a, b) in [("N intersection", n, hub), ("M intersection", m, c)] {
        let root = graph.add(Node::Intersection(Intersection::new(a, b)))?;
        let (ga, gb, node) = (grid(&graph, a, &s)?, grid(&graph, b, &s)?, grid(&graph, root, &s)?);
        check(name, &node, 0.0, |v| at(&ga, v).max(at(&gb, v)), |v| at(&ga, v).min(at(&gb, v)));
    }
    Ok(())
}

/// Three copies 1.5 apart along z, six voxels: copy k is the operand moved by 6k voxels.
#[test]
fn a_row_of_a_blade_or_a_shell_is_its_nearest_copy() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph)?;
    let m = shell(&mut graph, 1.5, 3.0, 3.0)?;
    let s = settings(H, 3)?;
    for (name, operand) in [("N row", n), ("M row", m)] {
        let root =
            graph.add(Node::LinearPattern(LinearPattern::new(operand, [0.0, 0.0, 1.5], 3.0)))?;
        let (alone, node) = (grid(&graph, operand, &s)?, grid(&graph, root, &s)?);
        let copies = [(&alone, [0, 0, 0]), (&alone, [0, 0, 6]), (&alone, [0, 0, 12])];
        check(name, &node, 0.0, |v| least(&copies, v), |v| at(&alone, v));
    }
    Ok(())
}

/// Five copies of a shell about z, against each turned by a transform and evaluated alone.
#[test]
fn a_circular_pattern_of_a_shell_is_its_nearest_copy() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let m = shell(&mut graph, 1.5, 3.0, 3.0)?;
    let root = graph.add(Node::CircularPattern(CircularPattern::new(m, 5)))?;
    let s = settings(H, 3)?;
    let mut copies = Vec::new();
    for k in 0..5 {
        let angle = std::f64::consts::TAU * f64::from(k) / 5.0;
        let turned =
            graph.add(Node::Transform(Transform::new(m).turned([0.0, 0.0, 1.0], angle)))?;
        copies.push(grid(&graph, turned, &s)?);
    }
    let (alone, node) = (grid(&graph, m, &s)?, grid(&graph, root, &s)?);
    let shifted: Vec<_> = copies.iter().map(|g| (g, [0, 0, 0])).collect();
    check("M circular pattern", &node, 0.0, |v| least(&shifted, v), |v| at(&alone, v));
    Ok(())
}

/// A blade moved by (1, −0.5, 0.25), whole voxels, and scaled by 2: twice its value at half
/// the voxel, voxel for voxel, since (v + ½)·H / 2 is voxel v's centre at H / 2.
#[test]
fn a_transformed_blade_is_its_grid_moved_or_scaled() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph)?;
    let moved = graph.add(Node::Transform(Transform::new(n).moved([1.0, -0.5, 0.25])))?;
    let scaled = graph.add(Node::Transform(Transform::new(n).scaled(2.0)))?;
    let s = settings(H, 3)?;
    let alone = grid(&graph, n, &s)?;
    let node = grid(&graph, moved, &s)?;
    check("N moved", &node, 0.0, |v| least(&[(&alone, [4, -2, 1])], v), |v| at(&alone, v));
    let half = grid(&graph, n, &settings(H / 2.0, 3)?)?;
    let node = grid(&graph, scaled, &s)?;
    check("N scaled", &node, 0.0, |v| 2.0 * at(&half, v), |v| at(&alone, v));
    Ok(())
}

/// A blade and a hub joined by a rolling ball of 0.5, within the band.
#[test]
fn a_blend_of_a_blade_is_the_rolling_ball_s_join() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph)?;
    let hub = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.5, 2.5)))?;
    let root = graph.add(Node::Blend(Blend::new(BlendOperation::Union, n, hub, 0.5)))?;
    let s = settings(H, 3)?;
    let (gn, gh, node) = (grid(&graph, n, &s)?, grid(&graph, hub, &s)?, grid(&graph, root, &s)?);
    check(
        "N blend",
        &node,
        0.0,
        |v| round(at(&gn, v), at(&gh, v), 0.5),
        |v| at(&gn, v).min(at(&gh, v)),
    );
    Ok(())
}

/// A blade and a sheet hollowed to 0.2, their operands evaluated at a band of 12 voxels, 3,
/// past the wall and its band.
#[test]
fn a_shell_of_a_blade_or_a_sheet_is_its_wall() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph)?;
    let m = sheet(&mut graph)?;
    let (s, wide) = (settings(H, 3)?, settings(H, 12)?);
    for (name, operand) in [("N shell", n), ("M shell", m)] {
        let root = graph.add(Node::Shell(Shell::new(operand, 0.2)))?;
        let (alone, node) = (grid(&graph, operand, &wide)?, grid(&graph, root, &s)?);
        let wall = |v| at(&alone, v).max(-at(&alone, v) - 0.2);
        check(name, &node, SHELL_TOLERANCE, wall, |v| at(&alone, v));
    }
    Ok(())
}

/// A gyroid of period 2 and thickness 0.4 cut by a blade and by a shell: the larger of the
/// sheet alone and the body.
#[test]
fn a_tpms_in_a_blade_or_a_shell_is_its_sheet_cut_by_it() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph)?;
    let m = shell(&mut graph, 4.0, 4.0, 0.0)?;
    let alone = sheet_alone(&mut graph)?;
    let s = settings(H, 3)?;
    let ga = grid(&graph, alone, &s)?;
    for (name, body) in [("N tpms", n), ("M tpms", m)] {
        let root = graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, body, 2.0, 0.4)))?;
        let (gb, node) = (grid(&graph, body, &s)?, grid(&graph, root, &s)?);
        check(name, &node, 0.0, |v| at(&ga, v).max(at(&gb, v)), |v| at(&gb, v));
    }
    Ok(())
}
