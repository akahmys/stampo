//! A chamfer's source-node field against its hard Boolean's law over its operands' sources
//! evaluated alone, for an operand whose field is found numerically (N, a thickening) and
//! one valued from a mesh (M, a TPMS's sheet), as `operand_sources.rs` checks a blend's,
//! apart from it for the binary's time (ADR-0054).

/// What the operand nodes' tests share.
pub mod operands;

use operands::sources::{Join, booleans};

use std::error::Error;

type BoxError = Box<dyn Error + Send + Sync>;

#[test]
fn a_chamfer_s_source_is_the_operand_its_hard_boolean_takes() -> Result<(), BoxError> {
    booleans(Join::Chamfer)
}
