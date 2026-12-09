//! A shell's wall against its law over its operand evaluated alone, for an operand whose
//! field is found numerically (N, a thickening) and one valued from a mesh (M, a TPMS's
//! sheet), as `operand_kinds.rs` states it, apart from it for the binary's time (ADR-0040).

/// What the operand nodes' tests share.
pub mod operands;

use operands::kinds::{H, at, check, grid};
use operands::{blade, settings, sheet};

use std::error::Error;

use stampino::{Unit, redistance};
use stampino_param::{Graph, Node, Shell};

type BoxError = Box<dyn Error + Send + Sync>;

/// The most a shell's wall lies off max(d_QEF, −d_QEF − t) from `redistance`: `f32` rounding
/// (measured 2.98e-8 at most, 2026-11-29).
const SHELL_TOLERANCE: f64 = 1e-6;

/// A blade and a sheet hollowed to 0.2, their operands evaluated at a band of 12 voxels, 3,
/// past the wall and its band.
#[test]
fn a_shell_of_a_blade_or_a_sheet_is_its_wall() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let n = blade(&mut graph, 0.6)?;
    let m = sheet(&mut graph, [-5.0, -5.0, -2.0], [5.0, 5.0, 5.0])?;
    let (s, wide) = (settings(H, 3)?, settings(H, 12)?);
    for (name, operand) in [("N shell", n), ("M shell", m)] {
        let root = graph.add(Node::Shell(Shell::new(operand, 0.2)))?;
        let (alone, node) = (redistance(&graph, operand, &wide)?.grid, grid(&graph, root, &s)?);
        let wall = |v| at(&alone, v).max(-at(&alone, v) - 0.2);
        check(name, &node, SHELL_TOLERANCE, wall, |v| at(&alone, v));
    }
    Ok(())
}
