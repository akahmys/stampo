//! Each crossing of an operand node set against its operands' own, as the two binaries of
//! `operand_hermite*.rs` check it (their module documentation).

use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::TAU;

use brodo::hermite::Hermite;
use brodo::tree::Axis;
use stampino::{Settings, evaluate};
use stampino_param::{
    Blend, BlendOperation, Chamfer, CircularPattern, Difference, Graph, Intersection,
    LinearPattern, Node, NodeId, Tpms, TpmsKind, Transform, Union,
};

use super::sheet_alone;

type BoxError = Box<dyn Error + Send + Sync>;

/// The voxel's size.
pub const H: f64 = 0.5;
/// How far a crossing's fraction may lie from its operand's: a move's rounding, 2.2e-16 at
/// most when planned (2026-11-23).
pub const FRACTION: f64 = 1e-14;
/// How far a crossing's normal may turn from its operand's, in radians: a move's rounding,
/// or a QEF-redistanced blend operand's 1-ULP bisection shift (`2.81e-8` rad measured, Q31).
pub const NORMAL: f64 = 1e-7;
/// The fewest crossings each candidate must match: 35 at least when planned.
pub const MATCHED: usize = 30;
/// The largest share of a node's crossings no candidate's fraction matches, a blend's
/// fillet's, a chamfer's bevel's or a seam's: 11 % at most when planned.
pub const UNMATCHED: f64 = 0.2;

/// A crossing's edge, its lower end and its axis, and its fraction, normal and whether it
/// belongs to a blend's fillet or a chamfer's bevel.
pub type Crossings = BTreeMap<([i32; 3], usize), (f64, [f64; 3], bool)>;

/// Every crossing of `set`, by its edge.
pub fn crossings(set: &Hermite) -> Result<Crossings, BoxError> {
    let t = set.topology();
    let mut out = BTreeMap::new();
    for n in t.leaf_numbers() {
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                if let Some(c) = set.crossings().get(n, a, i) {
                    let fillet = usize::try_from(c.group)
                        .ok()
                        .and_then(|i| set.group_names().get(i))
                        .is_some_and(|name| name.ends_with(":fillet") || name.ends_with(":bevel"));
                    out.insert((v, axis), (f64::from(c.fraction), c.normal.map(f64::from), fillet));
                }
            }
        }
    }
    Ok(out)
}

/// The Hermite data's crossings of `root` at voxels of H, a band of 3.
pub fn hermite(graph: &Graph, root: NodeId) -> Result<Crossings, BoxError> {
    let settings = Settings::new(H, 3)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    crossings(&evaluate(graph, root, &settings)?.hermite.ok_or("no Hermite data")?)
}

/// The angle between unit vectors `a` and `b`, by their cross and dot products.
pub fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    cross.iter().map(|c| c * c).sum::<f64>().sqrt().atan2(dot)
}

/// A candidate: an operand's crossings alone, the shift of its copy in voxels, and whether
/// its normal is negated, a difference's second.
pub type Candidate<'a> = (&'a Crossings, [i32; 3], bool);

/// Each crossing of `node` whose fraction exactly one candidate's crossing on the same edge
/// matches within [`FRACTION`] has that candidate's normal within [`NORMAL`]; each candidate
/// matches at least [`MATCHED`] crossings, and no more than [`UNMATCHED`] of them match none.
pub fn check(name: &str, node: &Crossings, candidates: &[Candidate<'_>]) {
    let mut matched = vec![0; candidates.len()];
    let mut unmatched = 0;
    for (&(v, axis), &(fraction, normal, fillet)) in node {
        if fillet {
            unmatched += 1;
            continue;
        }
        let found: Vec<(usize, [f64; 3])> = candidates
            .iter()
            .enumerate()
            .filter_map(|(k, (alone, shift, negated))| {
                let at = [v[0] - shift[0], v[1] - shift[1], v[2] - shift[2]];
                let &(f, n, _) = alone.get(&(at, axis))?;
                let n = if *negated { n.map(|c| -c) } else { n };
                ((f - fraction).abs() <= FRACTION).then_some((k, n))
            })
            .collect();
        match found.as_slice() {
            [] => unmatched += 1,
            [(k, want)] => {
                let off = angle(normal, *want);
                assert!(off <= NORMAL, "{name} {v:?} axis {axis}: the normal is {off} rad off");
                matched[*k] += 1;
            }
            _ => panic!("{name} {v:?} axis {axis}: two candidates cross alike"),
        }
    }
    assert!(matched.iter().all(|m| *m >= MATCHED), "{name}: matched {matched:?}");
    #[expect(clippy::cast_precision_loss, reason = "counts far below 2^52")]
    let share = unmatched as f64 / node.len() as f64;
    assert!(share <= UNMATCHED, "{name}: {unmatched} of {} crossings match none", node.len());
}

/// The voxels nearest `length`, a multiple of H.
#[expect(clippy::cast_possible_truncation, reason = "small whole multiples of H")]
pub fn voxels(length: f64) -> i32 {
    (length / H).round() as i32
}

/// A union, an intersection, a difference, a blend by 0.5 and a chamfer by 0.5 of `a` and
/// `b`, each against the operands alone.
pub fn booleans(graph: &mut Graph, kind: &str, a: NodeId, b: NodeId) -> Result<(), BoxError> {
    let (ha, hb) = (hermite(graph, a)?, hermite(graph, b)?);
    let z = [0; 3];
    let nodes = [
        ("union", Node::Union(Union::new(vec![a, b])), false),
        ("intersection", Node::Intersection(Intersection::new(a, b)), false),
        ("difference", Node::Difference(Difference::new(a, b)), true),
        ("blend", Node::Blend(Blend::new(BlendOperation::Union, a, b, 0.5)), false),
        ("chamfer", Node::Chamfer(Chamfer::new(BlendOperation::Union, a, b, 0.5)), false),
    ];
    for (name, node, negated) in nodes {
        let root = graph.add(node)?;
        check(
            &format!("{kind} {name}"),
            &hermite(graph, root)?,
            &[(&ha, z, false), (&hb, z, negated)],
        );
    }
    Ok(())
}

/// Three copies 3.5 apart along z and a move by (1, −0.5, 1.5) of `operand`.
pub fn row_and_move(graph: &mut Graph, kind: &str, operand: NodeId) -> Result<(), BoxError> {
    let alone = hermite(graph, operand)?;
    let row = graph.add(Node::LinearPattern(LinearPattern::new(operand, [0.0, 0.0, 3.5], 3.0)))?;
    let step = voxels(3.5);
    let copies = [
        (&alone, [0, 0, 0], false),
        (&alone, [0, 0, step], false),
        (&alone, [0, 0, 2 * step], false),
    ];
    check(&format!("{kind} row"), &hermite(graph, row)?, &copies);
    let moved = graph.add(Node::Transform(Transform::new(operand).moved([1.0, -0.5, 1.5])))?;
    let shift = [voxels(1.0), voxels(-0.5), voxels(1.5)];
    check(&format!("{kind} move"), &hermite(graph, moved)?, &[(&alone, shift, false)]);
    Ok(())
}

/// A gyroid of period 4 and thickness 1 in `body`, against the sheet alone and the body.
pub fn tpms(graph: &mut Graph, kind: &str, body: NodeId) -> Result<(), BoxError> {
    let alone = sheet_alone(graph, 4.0, 1.0)?;
    let (ha, hb) = (hermite(graph, alone)?, hermite(graph, body)?);
    let root = graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, body, 4.0, 1.0)))?;
    check(
        &format!("{kind} tpms"),
        &hermite(graph, root)?,
        &[(&ha, [0; 3], false), (&hb, [0; 3], false)],
    );
    Ok(())
}

/// The crossings of `node` whose fraction is the operand's alone on the same edge, within
/// [`FRACTION`], and how many of them have a normal more than [`NORMAL`] off the operand's.
pub fn outer(node: &Crossings, alone: &Crossings) -> (usize, usize) {
    let (mut judged, mut off) = (0, 0);
    for (edge, &(fraction, normal, _)) in node {
        let Some(&(f, n, _)) = alone.get(edge) else { continue };
        if (f - fraction).abs() <= FRACTION {
            judged += 1;
            off += usize::from(angle(normal, n) > NORMAL);
        }
    }
    (judged, off)
}

/// Five copies of `operand` about z, against each turned by a transform.
pub fn circular(graph: &mut Graph, kind: &str, operand: NodeId) -> Result<(), BoxError> {
    let root = graph.add(Node::CircularPattern(CircularPattern::new(operand, 5)))?;
    let mut turned = Vec::new();
    for k in 0..5 {
        let t = Transform::new(operand).turned([0.0, 0.0, 1.0], TAU * f64::from(k) / 5.0);
        let t = graph.add(Node::Transform(t))?;
        turned.push(hermite(graph, t)?);
    }
    let copies: Vec<Candidate<'_>> = turned.iter().map(|c| (c, [0; 3], false)).collect();
    check(&format!("{kind} circular pattern"), &hermite(graph, root)?, &copies);
    Ok(())
}
