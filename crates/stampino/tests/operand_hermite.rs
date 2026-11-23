//! Each node taking shapes as operands, its Hermite data against its operands' alone, for an
//! operand whose field is found numerically (N, the blade thickened by 1.6): a Boolean, a
//! blend, a row, a move and a TPMS, pairings of `docs/templates/plan.md` item 10 no test
//! checked (ROADMAP.md §1). `operand_hermite_patterns.rs` holds the blade's circular pattern
//! and every operand valued from a mesh, apart for the binary's time.
//!
//! - **The law.** A crossing on an edge where one operand decides is that operand's own: at
//!   each of the node's crossings, the one candidate whose crossing on the same edge, its
//!   copy's edge for a pattern or a move, lies at the same fraction within 10⁻¹⁴ has the same
//!   normal within 10⁻⁹ rad, negated for a difference's second; bit for bit but a move's
//!   rounding when planned (2026-11-23, `out/probe-h9-*.txt`). A crossing no candidate's
//!   fraction matches, on a blend's fillet or a seam, is not checked, at most a fifth of
//!   them, 11 % when planned; each candidate matches at least 30.
//! - **The fixtures** lie off the lattice of 0.5, every plane face and radius: where a face
//!   lay on it both operands were zero at a lattice point, and the node took the other's
//!   normal, a right angle off, at 26 crossings of the blade's union and 37 of the sheet's.
//! - **A shell** of the blade has its outer crossings' normals, at the blade's fractions,
//!   the blade's own; and the blade through a shell's cavity keeps its normals there
//!   (ADR-0036, Q25); so too a wall about a voxel thick, its solid deciding at its surface
//!   (ADR-0036, Q26).
//!
//! The law is blind to an error in the operand's own Hermite data, which both sides share:
//! `hermite.rs` and each node's tests check those.

use std::collections::BTreeMap;
use std::error::Error;

use brodo::hermite::Hermite;
use brodo::tree::Axis;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{
    Blend, BlendOperation, Curve, Cylinder, Difference, Extrusion, Graph, Intersection, Law,
    LinearPattern, MeridionalMap, Node, NodeId, OnMap, Ruled, Shell, Thickening, Tpms, TpmsKind,
    Transform, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
/// How far a crossing's fraction may lie from its operand's: a move's rounding, 2.2e-16 at
/// most when planned (2026-11-23).
const FRACTION: f64 = 1e-14;
/// How far a crossing's normal may turn from its operand's, in radians: a move's rounding,
/// 3.1e-10 at most when planned.
const NORMAL: f64 = 1e-9;
/// The fewest crossings each candidate must match: 35 at least when planned.
const MATCHED: usize = 30;
/// The largest share of a node's crossings no candidate's fraction matches, a blend's
/// fillet's or a seam's: 11 % at most when planned.
const UNMATCHED: f64 = 0.2;
/// The meridional length of the blade's disc, from ρ 1.5 to 6 on z constant: ln 4, its m′.
const LENGTH: f64 = 1.386_294_361_119_890_6;

/// N: the blade of `hermite.rs` thickened by 1.6, so that within it a second operand
/// decides crossings of its own.
fn blade(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, 0.3 * LENGTH]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(Law::constant(1.6)))?;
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

/// A cylinder of `radius` from `z0` to `z1`.
fn cylinder(graph: &mut Graph, radius: f64, z0: f64, z1: f64) -> Result<NodeId, BoxError> {
    Ok(graph.add(Node::Cylinder(Cylinder::new(radius, z0, z1)))?)
}

/// A TPMS whose body is so large that it decides nothing near the shapes: the sheet alone.
fn sheet_alone(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let large = block(graph, [-8.0, -8.0, -4.0], [8.0, 8.0, 7.0])?;
    Ok(graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, large, 4.0, 1.0)))?)
}

/// A crossing's edge, its lower end and its axis, and its fraction and normal.
type Crossings = BTreeMap<([i32; 3], usize), (f64, [f64; 3])>;

fn crossings(set: &Hermite) -> Result<Crossings, BoxError> {
    let t = set.topology();
    let mut out = BTreeMap::new();
    for n in t.leaf_numbers() {
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                if let Some(c) = set.crossings().get(n, a, i) {
                    out.insert((v, axis), (f64::from(c.fraction), c.normal.map(f64::from)));
                }
            }
        }
    }
    Ok(out)
}

/// The Hermite data's crossings of `root` at voxels of H, a band of 3.
fn hermite(graph: &Graph, root: NodeId) -> Result<Crossings, BoxError> {
    let settings = Settings::new(H, 3)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    crossings(&evaluate(graph, root, &settings)?.hermite.ok_or("no Hermite data")?)
}

/// The angle between unit vectors `a` and `b`, by their cross and dot products.
fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    cross.iter().map(|c| c * c).sum::<f64>().sqrt().atan2(dot)
}

/// A candidate: an operand's crossings alone, the shift of its copy in voxels, and whether
/// its normal is negated, a difference's second.
type Candidate<'a> = (&'a Crossings, [i32; 3], bool);

/// Each crossing of `node` whose fraction exactly one candidate's crossing on the same edge
/// matches within [`FRACTION`] has that candidate's normal within [`NORMAL`]; each candidate
/// matches at least [`MATCHED`] crossings, and no more than [`UNMATCHED`] of them match none.
fn check(name: &str, node: &Crossings, candidates: &[Candidate<'_>]) {
    let mut matched = vec![0; candidates.len()];
    let mut unmatched = 0;
    for (&(v, axis), &(fraction, normal)) in node {
        let found: Vec<(usize, [f64; 3])> = candidates
            .iter()
            .enumerate()
            .filter_map(|(k, (alone, shift, negated))| {
                let at = [v[0] - shift[0], v[1] - shift[1], v[2] - shift[2]];
                let &(f, n) = alone.get(&(at, axis))?;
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
fn voxels(length: f64) -> i32 {
    (length / H).round() as i32
}

/// A union, an intersection, a difference and a blend by 0.5 of `a` and `b`, each against
/// the operands alone.
fn booleans(graph: &mut Graph, kind: &str, a: NodeId, b: NodeId) -> Result<(), BoxError> {
    let (ha, hb) = (hermite(graph, a)?, hermite(graph, b)?);
    let z = [0; 3];
    let nodes = [
        ("union", Node::Union(Union::new(vec![a, b])), false),
        ("intersection", Node::Intersection(Intersection::new(a, b)), false),
        ("difference", Node::Difference(Difference::new(a, b)), true),
        ("blend", Node::Blend(Blend::new(BlendOperation::Union, a, b, 0.5)), false),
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
fn row_and_move(graph: &mut Graph, kind: &str, operand: NodeId) -> Result<(), BoxError> {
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
fn tpms(graph: &mut Graph, kind: &str, body: NodeId) -> Result<(), BoxError> {
    let alone = sheet_alone(graph)?;
    let (ha, hb) = (hermite(graph, alone)?, hermite(graph, body)?);
    let root = graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, body, 4.0, 1.0)))?;
    check(
        &format!("{kind} tpms"),
        &hermite(graph, root)?,
        &[(&ha, [0; 3], false), (&hb, [0; 3], false)],
    );
    Ok(())
}

#[test]
fn a_boolean_or_a_blend_of_a_blade_crosses_where_its_operands_do() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph)?;
    let hub = cylinder(&mut graph, 2.9, 0.55, 2.45)?;
    booleans(&mut graph, "N", n, hub)
}

#[test]
fn a_row_or_a_move_of_a_blade_crosses_where_its_copies_do() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph)?;
    row_and_move(&mut graph, "N", n)
}

#[test]
fn a_tpms_in_a_blade_crosses_where_its_sheet_or_the_blade_does() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph)?;
    tpms(&mut graph, "N", n)
}

/// The crossings of `node` whose fraction is the operand's alone on the same edge, within
/// [`FRACTION`], and how many of them have a normal more than [`NORMAL`] off the operand's.
fn outer(node: &Crossings, alone: &Crossings) -> (usize, usize) {
    let (mut judged, mut off) = (0, 0);
    for (edge, &(fraction, normal)) in node {
        let Some(&(f, n)) = alone.get(edge) else { continue };
        if (f - fraction).abs() <= FRACTION {
            judged += 1;
            off += usize::from(angle(normal, n) > NORMAL);
        }
    }
    (judged, off)
}

/// The blade hollowed to 0.5: each outer crossing, at its operand's fraction, has its
/// operand's normal (ADR-0036, Q25). Its differences once reached the mesh's distance just
/// inside the solid, 410 of 420 a right angle off at most; 420 within 10⁻⁹ rad, none off,
/// when planned (2026-11-23, `spikes/q25-shell-normal`).
#[test]
fn a_shell_of_a_blade_crosses_outside_where_the_blade_does() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph)?;
    let root = graph.add(Node::Shell(Shell::new(n, 0.5)))?;
    let (judged, off) = outer(&hermite(&graph, root)?, &hermite(&graph, n)?);
    assert!(judged >= 300, "only {judged} outer crossings judged");
    assert_eq!(off, 0, "{off} of {judged} outer crossings off their operand's normal");
    Ok(())
}

/// The blade through a cylinder of radius 4.5 from z −1 to 4.5, hollowed to 0.5: within
/// the cavity the blade's crossings keep its normals, the shell's wall held there, not its
/// solid, whose φ took the cavity's crossings to `NoNormal` (Q25's C2). 338 of 354 matched
/// when planned, the rest at the wall.
#[test]
fn a_blade_through_a_shell_s_cavity_keeps_its_normals() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph)?;
    let solid = cylinder(&mut graph, 4.5, -1.0, 4.5)?;
    let hollowed = graph.add(Node::Shell(Shell::new(solid, 0.5)))?;
    let root = graph.add(Node::Union(Union::new(vec![hollowed, n])))?;
    let (judged, off) = outer(&hermite(&graph, root)?, &hermite(&graph, n)?);
    assert!(judged >= 300, "only {judged} of the blade's crossings judged");
    #[expect(clippy::cast_precision_loss, reason = "counts far below 2^52")]
    let share = (judged - off) as f64 / judged as f64;
    assert!(share >= 0.9, "{off} of {judged} of the blade's crossings off its normal");
    Ok(())
}

/// The blade thickened by 0.6 hollowed to 0.2 at a voxel of 0.5, a wall about a voxel thick:
/// each outer crossing has the blade's normal, the solid deciding within a thousandth of t
/// of its surface (ADR-0036, Q26). The mesh lying past t/2 inside the surface, the wall
/// jumped there and the inner surface decided 24 of 181, up to 0.705 rad off; none when
/// planned (2026-11-23, `spikes/q26-sheet-shell-normal`).
#[test]
fn a_thin_shell_of_a_blade_crosses_outside_where_the_blade_does() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, 0.3 * LENGTH]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(Law::constant(0.6)))?;
    let thin = graph.add(Node::Thickening(Thickening::new(surface, law, 1.5)))?;
    let root = graph.add(Node::Shell(Shell::new(thin, 0.2)))?;
    let (judged, off) = outer(&hermite(&graph, root)?, &hermite(&graph, thin)?);
    assert!(judged >= 150, "only {judged} outer crossings judged");
    assert_eq!(off, 0, "{off} of {judged} outer crossings off their operand's normal");
    Ok(())
}
