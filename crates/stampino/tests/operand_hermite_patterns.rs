//! Each node taking shapes as operands, its Hermite data against its operands' alone: the
//! blade's circular pattern (N, the blade thickened by 1.6), and every node with an operand
//! valued from a mesh (M, a gyroid's sheet, or a shell where a sheet cannot be placed),
//! pairings of `docs/templates/plan.md` item 10 no test checked (ROADMAP.md §1).
//! `operand_hermite.rs` holds the blade's other nodes, apart for the binary's time.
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
//! - **A shell** of the blade is `operand_hermite.rs`'s; a sheet's shell, its wall about a
//!   voxel thick, has its outer crossings' normals its sheet's (ADR-0036, Q26).
//!
//! The law is blind to an error in the operand's own Hermite data, which both sides share:
//! `hermite.rs` and each node's tests check those.

/// What the operand nodes' tests share.
pub mod operands;

use std::error::Error;

use operands::hermite::{booleans, circular, hermite, outer, row_and_move, tpms};
use operands::{blade, cylinder, sheet, shell};
use stampino::Unit;
use stampino_param::{Graph, Node, Shell};

type BoxError = Box<dyn Error + Send + Sync>;

#[test]
fn a_circular_pattern_of_a_blade_crosses_where_its_copies_do() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph, 1.6)?;
    circular(&mut graph, "N", n)
}

/// The sheet and a cylinder reaching past its box, so that the cylinder decides crossings.
#[test]
fn a_boolean_or_a_blend_of_a_sheet_crosses_where_its_operands_do() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let m = sheet(&mut graph, [-4.9, -4.9, -1.9], [4.9, 4.9, 4.9])?;
    let c = cylinder(&mut graph, 2.9, 2.1, 7.4)?;
    booleans(&mut graph, "M", m, c)
}

#[test]
fn a_pattern_or_a_move_of_a_shell_crosses_where_its_copies_do() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let m = shell(&mut graph, 1.5, 3.0, 3.0)?;
    row_and_move(&mut graph, "M", m)?;
    circular(&mut graph, "M", m)
}

/// A cylinder of radius 3.9 from z −0.9 to 4.9 hollowed to 1.5: a wall thick enough that
/// the sheet decides crossings within it.
#[test]
fn a_tpms_in_a_shell_crosses_where_its_sheet_or_the_shell_does() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let solid = cylinder(&mut graph, 3.9, -0.9, 4.9)?;
    let body = graph.add(Node::Shell(Shell::new(solid, 1.5)))?;
    tpms(&mut graph, "M", body)
}

/// The sheet hollowed to 0.2 at a voxel of 0.5, a wall about a voxel thick: its Hermite
/// data is made, and each outer crossing has the sheet's normal, the solid deciding within
/// a thousandth of t of its surface (ADR-0036, Q26). Where the mesh lay past t/2 inside the
/// surface the wall jumped there, the inner surface deciding the crossing on the jump: a
/// sheet so hollowed was refused as `NoNormal`, another's normals lay off.
#[test]
fn a_thin_shell_of_a_sheet_crosses_outside_where_the_sheet_does() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let m = sheet(&mut graph, [-4.9, -4.9, -1.9], [4.9, 4.9, 4.9])?;
    let root = graph.add(Node::Shell(Shell::new(m, 0.2)))?;
    let (judged, off) = outer(&hermite(&graph, root)?, &hermite(&graph, m)?);
    assert!(judged >= 1000, "only {judged} outer crossings judged");
    assert_eq!(off, 0, "{off} of {judged} outer crossings off their operand's normal");
    Ok(())
}
