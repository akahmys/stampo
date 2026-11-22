//! Each node taking shapes as operands, its source-node field against its law over its
//! operands' sources evaluated alone, for an operand whose field is found numerically (N, a
//! thickening) and one valued from a mesh (M, a TPMS's sheet or a shell), and a TPMS with a
//! closed-form body: the pairings of `docs/templates/plan.md` item 10 no test checked
//! (ROADMAP.md §1, measured 2026-11-22). `operand_kinds.rs` checks their SDFs.
//!
//! - **The law.** At every voxel of a box holding the shapes and the band past them, the
//!   node's source is nothing where its value is clamped to the band's, and elsewhere the
//!   source of the operand the law takes, as the operand alone has it: a union's or a
//!   blend's smaller operand, the first on a tie; an intersection's larger, the first on a
//!   tie; a difference's second where its negated value is the larger, else its first; a
//!   pattern's nearest copy, the first on a tie; a TPMS itself where its sheet, alone, lies
//!   above its body, else its body's. A row's and a move's placement is the operand's moved
//!   by the copy's step; a circular pattern's copy is set against the operand turned by a
//!   transform, by its node and placement, since a transform beneath folds the turn into
//!   the placement. Each holds bit for bit, as measured when planned (2026-11-23,
//!   `out/probe-r6.txt`).
//! - **A shell** takes itself where its inner surface decides, the solid's mesh distance d
//!   below −t/2, else its operand's source. d is set by the operand's φ evaluated at a band
//!   wide enough for t, and a voxel where φ lies within 0.08 of −t/2 is left unchecked: a
//!   thickening's φ is no distance inside, and the decision there was off by 0.0750 at most
//!   for the blade and 0.0154 for the sheet when planned.
//! - **What it tells apart.** Each operand, copy or the node itself decides at least 100
//!   voxels the law gives, so that a law taking another fails.
//!
//! The law is blind to an error in the operand's own sources, which both sides share:
//! `source.rs` and each node's tests check those.

use std::error::Error;
use std::f64::consts::TAU;

use stampino::{Settings, Source, Sourced, Unit, evaluate_with_sources};
use stampino_param::{
    Blend, BlendOperation, CircularPattern, Curve, Cylinder, Difference, Extrusion, Graph,
    Intersection, Law, LinearPattern, MeridionalMap, Node, NodeId, OnMap, Ruled, Shell, Thickening,
    Tpms, TpmsKind, Transform, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.25;
const BAND: f64 = 3.0 * H;
/// How near −t/2 a shell's operand's φ leaves a voxel unchecked: the decision by φ was off
/// by 0.0750 at most when planned (2026-11-23), and a little more.
const SHELL_MARGIN: f64 = 0.08;
/// The fewest voxels each candidate the law takes decides.
const DECIDED: usize = 100;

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

fn sourced(graph: &Graph, root: NodeId, settings: &Settings) -> Result<Sourced, BoxError> {
    Ok(evaluate_with_sources(graph, root, settings)?)
}

fn value(s: &Sourced, v: [i32; 3]) -> f64 {
    f64::from(s.sdf.grid.value_at(v).expect("every voxel has a value"))
}

fn source(s: &Sourced, v: [i32; 3]) -> Source {
    s.source_at(v).expect("every voxel has a source")
}

fn placement(s: &Sourced, v: [i32; 3]) -> Option<[[f64; 4]; 3]> {
    s.placement_at(v).expect("every voxel has a placement or none")
}

/// Beyond the band: the value the grid holds there.
fn beyond(s: &Sourced, v: [i32; 3]) -> bool {
    value(s, v) >= BAND
}

/// `v` moved back by `shift`.
fn back(v: [i32; 3], shift: [i32; 3]) -> [i32; 3] {
    [v[0] - shift[0], v[1] - shift[1], v[2] - shift[2]]
}

/// Every voxel of the box from (−34, −34, −12) to (34, 34, 28), cells of H: x and y from
/// −8.5 to 8.5, z from −3 to 7, holding every shape and the band past it.
fn voxels() -> impl Iterator<Item = [i32; 3]> {
    (-12..28).flat_map(|z| (-34..34).flat_map(move |y| (-34..34).map(move |x| [x, y, z])))
}

/// The candidate of `values` the law takes: the first of the smallest, or of the largest.
fn taken(values: &[f64], larger: bool) -> usize {
    let mut best = 0;
    for (k, value) in values.iter().enumerate() {
        let best_value = values[best];
        if (larger && *value > best_value) || (!larger && *value < best_value) {
            best = k;
        }
    }
    best
}

/// `node`'s source at every voxel of the box: nothing beyond the band, else what `law`
/// gives, a source and its candidate's number, or none for a voxel left unchecked. Each of
/// `candidates` decides at least [`DECIDED`] voxels.
fn check(
    name: &str,
    node: &Sourced,
    candidates: usize,
    law: impl Fn([i32; 3]) -> Option<(Source, usize)>,
) {
    let mut decided = vec![0; candidates];
    for v in voxels() {
        let got = source(node, v);
        if beyond(node, v) {
            assert_eq!(got, Source::Beyond, "{name} {v:?}: beyond the band");
            continue;
        }
        let Some((want, k)) = law(v) else { continue };
        assert_eq!(got, want, "{name} {v:?}: the source is not the law's");
        decided[k] += 1;
    }
    assert!(decided.iter().all(|d| *d >= DECIDED), "{name}: decided by {decided:?}");
}

/// `node`'s placement at every voxel within the band the operand's at the copy the law
/// takes, its translation moved by the copy's `shifts`, in voxels.
fn check_placements(name: &str, node: &Sourced, alone: &Sourced, shifts: &[[i32; 3]]) {
    for v in voxels() {
        if beyond(node, v) {
            continue;
        }
        let values: Vec<f64> = shifts.iter().map(|s| value(alone, back(v, *s))).collect();
        let shift = shifts[taken(&values, false)];
        let mut want = placement(alone, back(v, shift)).expect("within the band");
        for (row, step) in want.iter_mut().zip(shift) {
            row[3] += f64::from(step) * H;
        }
        assert_eq!(placement(node, v), Some(want), "{name} {v:?}: the placement");
    }
}

/// The two operands' law for a Boolean or a blend's `operation`.
fn boolean(
    operation: BlendOperation,
    (a, b): (&Sourced, &Sourced),
) -> impl Fn([i32; 3]) -> Option<(Source, usize)> {
    move |v| {
        let (va, vb) = (value(a, v), value(b, v));
        let other = match operation {
            BlendOperation::Union => vb < va,
            BlendOperation::Difference => -vb > va,
            BlendOperation::Intersection => vb > va,
        };
        Some(if other { (source(b, v), 1) } else { (source(a, v), 0) })
    }
}

/// N: the blade and a hub; M: the sheet and a cylinder.
fn pairs(graph: &mut Graph) -> Result<[(&'static str, NodeId, NodeId); 2], BoxError> {
    let n = blade(graph)?;
    let hub = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.5, 2.5)))?;
    let m = sheet(graph)?;
    let c = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 3.5)))?;
    Ok([("N", n, hub), ("M", m, c)])
}

/// A union, a difference and an intersection, hard and blended by 0.5, of each pair.
fn booleans(blended: bool) -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let s = settings(H, 3)?;
    for (kind, a, b) in pairs(&mut graph)? {
        let (sa, sb) = (sourced(&graph, a, &s)?, sourced(&graph, b, &s)?);
        for operation in
            [BlendOperation::Union, BlendOperation::Difference, BlendOperation::Intersection]
        {
            let node = match (blended, operation) {
                (true, _) => Node::Blend(Blend::new(operation, a, b, 0.5)),
                (false, BlendOperation::Union) => Node::Union(Union::new(vec![a, b])),
                (false, BlendOperation::Difference) => Node::Difference(Difference::new(a, b)),
                (false, BlendOperation::Intersection) => {
                    Node::Intersection(Intersection::new(a, b))
                }
            };
            let root = graph.add(node)?;
            let name = format!("{kind} {operation:?}, blended {blended}");
            check(&name, &sourced(&graph, root, &s)?, 2, boolean(operation, (&sa, &sb)));
        }
    }
    Ok(())
}

#[test]
fn a_boolean_s_source_is_the_operand_its_law_takes() -> Result<(), BoxError> {
    booleans(false)
}

#[test]
fn a_blend_s_source_is_the_operand_its_hard_boolean_takes() -> Result<(), BoxError> {
    booleans(true)
}

/// Three copies 1.5 apart along z, six voxels, of the blade and of a shell.
#[test]
fn a_row_s_source_is_its_nearest_copy_moved() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let operands = [("N", blade(&mut graph)?), ("M", shell(&mut graph, 1.5, 3.0, 3.0)?)];
    let s = settings(H, 3)?;
    let shifts = [[0, 0, 0], [0, 0, 6], [0, 0, 12]];
    for (kind, operand) in operands {
        let row = LinearPattern::new(operand, [0.0, 0.0, 1.5], 3.0);
        let root = graph.add(Node::LinearPattern(row))?;
        let (alone, node) = (sourced(&graph, operand, &s)?, sourced(&graph, root, &s)?);
        let law = |v| {
            let values: Vec<f64> = shifts.iter().map(|d| value(&alone, back(v, *d))).collect();
            let k = taken(&values, false);
            Some((source(&alone, back(v, shifts[k])), k))
        };
        check(&format!("{kind} row"), &node, 3, law);
        check_placements(&format!("{kind} row"), &node, &alone, &shifts);
    }
    Ok(())
}

/// Five copies about z of the blade and of a shell, against each turned by a transform: the
/// blade's copies keep their turns as their sources' angles, the shell's, a transform
/// beneath, fold them into their placements.
#[test]
fn a_circular_pattern_s_source_is_its_nearest_copy() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let operands = [("N", blade(&mut graph)?), ("M", shell(&mut graph, 1.5, 3.0, 3.0)?)];
    let s = settings(H, 3)?;
    for (kind, operand) in operands {
        let root = graph.add(Node::CircularPattern(CircularPattern::new(operand, 5)))?;
        let mut copies = Vec::new();
        for k in 0..5 {
            let angle = TAU * f64::from(k) / 5.0;
            let turned = Transform::new(operand).turned([0.0, 0.0, 1.0], angle);
            let turned = graph.add(Node::Transform(turned))?;
            copies.push(sourced(&graph, turned, &s)?);
        }
        let node = sourced(&graph, root, &s)?;
        let name = format!("{kind} circular pattern");
        let angles: Vec<f64> = (0..5_u32).map(|k| TAU * f64::from(k) / 5.0).collect();
        let mut decided = [0; 5];
        for v in voxels() {
            if beyond(&node, v) {
                assert_eq!(source(&node, v), Source::Beyond, "{name} {v:?}: beyond the band");
                continue;
            }
            let values: Vec<f64> = copies.iter().map(|c| value(c, v)).collect();
            let k = taken(&values, false);
            let (Source::Shape { node: got, angle }, Source::Shape { node: want, .. }) =
                (source(&node, v), source(&copies[k], v))
            else {
                panic!("{name} {v:?}: no shape within the band");
            };
            assert_eq!(got, want, "{name} {v:?}: the node");
            assert_eq!(
                placement(&node, v),
                placement(&copies[k], v),
                "{name} {v:?}: the placement"
            );
            if kind == "N" {
                assert_eq!(angle.to_bits(), angles[k].to_bits(), "{name} {v:?}: the angle");
            }
            decided[k] += 1;
        }
        assert!(decided.iter().all(|d| *d >= DECIDED), "{name}: decided by {decided:?}");
    }
    Ok(())
}

/// The blade and a shell moved by (1, −0.5, 0.25), whole voxels.
#[test]
fn a_moved_shape_s_source_is_its_operand_s_moved() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let operands = [("N", blade(&mut graph)?), ("M", shell(&mut graph, 1.5, 3.0, 3.0)?)];
    let s = settings(H, 3)?;
    let shift = [4, -2, 1];
    for (kind, operand) in operands {
        let root = graph.add(Node::Transform(Transform::new(operand).moved([1.0, -0.5, 0.25])))?;
        let (alone, node) = (sourced(&graph, operand, &s)?, sourced(&graph, root, &s)?);
        check(&format!("{kind} moved"), &node, 1, |v| Some((source(&alone, back(v, shift)), 0)));
        check_placements(&format!("{kind} moved"), &node, &alone, &[shift]);
    }
    Ok(())
}

/// The blade and the sheet hollowed to 0.2: the shell itself where φ, at a band of 12, lies
/// below −0.1 past the margin, the operand's source where above it.
#[test]
fn a_shell_s_source_is_itself_inside_its_wall() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let operands = [("N", blade(&mut graph)?), ("M", sheet(&mut graph)?)];
    let (s, wide) = (settings(H, 3)?, settings(H, 12)?);
    for (kind, operand) in operands {
        let root = graph.add(Node::Shell(Shell::new(operand, 0.2)))?;
        let (alone, node) = (sourced(&graph, operand, &wide)?, sourced(&graph, root, &s)?);
        let law = |v| {
            let phi = value(&alone, v);
            if (phi + 0.1).abs() <= SHELL_MARGIN {
                None
            } else if phi < -0.1 {
                Some((Source::Shape { node: root, angle: 0.0 }, 1))
            } else {
                Some((source(&alone, v), 0))
            }
        };
        check(&format!("{kind} shell"), &node, 2, law);
    }
    Ok(())
}

/// A gyroid of period 2 and thickness 0.4 in a cylinder, the blade and a shell: the TPMS
/// itself where the sheet alone lies above the body, the body's source elsewhere.
#[test]
fn a_tpms_s_source_is_itself_where_its_sheet_decides() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let bodies = [
        ("C", graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 3.5)))?),
        ("N", blade(&mut graph)?),
        ("M", shell(&mut graph, 4.0, 4.0, 0.0)?),
    ];
    let s = settings(H, 3)?;
    let alone = sheet_alone(&mut graph)?;
    let alone = sourced(&graph, alone, &s)?;
    for (kind, body) in bodies {
        let root = graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, body, 2.0, 0.4)))?;
        let (body_alone, node) = (sourced(&graph, body, &s)?, sourced(&graph, root, &s)?);
        let law = |v| {
            Some(if value(&alone, v) > value(&body_alone, v) {
                (Source::Shape { node: root, angle: 0.0 }, 1)
            } else {
                (source(&body_alone, v), 0)
            })
        };
        check(&format!("{kind} tpms"), &node, 2, law);
    }
    Ok(())
}
