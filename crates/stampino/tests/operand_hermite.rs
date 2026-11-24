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

/// What the operand nodes' tests share.
pub mod operands;

use std::error::Error;

use operands::hermite::{booleans, hermite, outer, row_and_move, tpms};
use operands::{blade, cylinder};
use stampino::Unit;
use stampino_param::{Graph, Node, Shell, Union};

type BoxError = Box<dyn Error + Send + Sync>;

#[test]
fn a_boolean_or_a_blend_of_a_blade_crosses_where_its_operands_do() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph, 1.6)?;
    let hub = cylinder(&mut graph, 2.9, 0.55, 2.45)?;
    booleans(&mut graph, "N", n, hub)
}

#[test]
fn a_row_or_a_move_of_a_blade_crosses_where_its_copies_do() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph, 1.6)?;
    row_and_move(&mut graph, "N", n)
}

#[test]
fn a_tpms_in_a_blade_crosses_where_its_sheet_or_the_blade_does() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph, 1.6)?;
    tpms(&mut graph, "N", n)
}

/// The blade hollowed to 0.5: each outer crossing, at its operand's fraction, has its
/// operand's normal (ADR-0036, Q25). Its differences once reached the mesh's distance just
/// inside the solid, 410 of 420 a right angle off at most; 420 within 10⁻⁹ rad, none off,
/// when planned (2026-11-23, `spikes/q25-shell-normal`).
#[test]
fn a_shell_of_a_blade_crosses_outside_where_the_blade_does() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph, 1.6)?;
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
    let n = blade(&mut graph, 1.6)?;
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
    let thin = blade(&mut graph, 0.6)?;
    let root = graph.add(Node::Shell(Shell::new(thin, 0.2)))?;
    let (judged, off) = outer(&hermite(&graph, root)?, &hermite(&graph, thin)?);
    assert!(judged >= 150, "only {judged} outer crossings judged");
    assert_eq!(off, 0, "{off} of {judged} outer crossings off their operand's normal");
    Ok(())
}
