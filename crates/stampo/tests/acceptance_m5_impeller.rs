//! M5's acceptance (ROADMAP.md §2) of M1's impeller's area, its graph as M1's acceptance
//! checks it in, measured at a millimetre against arris's area over the fused B-rep
//! `stampo-brep` builds (ADR-0058, `spikes/q41-m1-parts-reference`, `OUTPUT.txt`'s third
//! `reference:` line, 2026-12-17). A binary of its own, run at the version stage alone: its
//! Hermite data at a millimetre take past a test's 80 s of CPU (`scripts/audit/project.py`,
//! ADR-0040). Its mass properties at a millimetre are `tests/mass.rs`'s.

/// What the tests share.
pub mod common;

use stampo::{Settings, evaluate, surface_area};
use stampo_param::{Node, Transform};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// The voxel the impeller is measured at (ADR-0058).
const H: f64 = 1.0;
/// Off the lattice by these fractions of a voxel.
const OFF: [f64; 3] = [0.0371, 0.0529, 0.0613];
/// The area's bound, the impeller's blades thinner than two voxels (ADR-0058).
const AREA: f64 = 0.021;
/// The impeller's area by arris, fused.
const IMPELLER_AREA: f64 = 15494.669580159;

/// The impeller's area at a millimetre lies within 2.1 % of arris's, on the lattice and off
/// it: the spike measured it off by 1.042·10⁻² and 9.76·10⁻³ (ADR-0058).
#[test]
fn m1_s_impeller_s_area_is_within_its_bound_at_a_millimetre_against_arris() -> Result<(), BoxError>
{
    let path = format!("{}/tests/golden/m1_radial_impeller.json", env!("CARGO_MANIFEST_DIR"));
    let source = std::fs::read(path)?;
    for (place, off) in [("on the lattice", [0.0; 3]), ("off it", OFF)] {
        let (mut g, root) = stampo_param::read(&source)?;
        let root = g.add(Node::Transform(Transform::new(root).moved(off.map(|o| o * H))))?;
        let settings = common::settings(H)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let a =
            (surface_area(&evaluate(&g, root, &settings)?)? - IMPELLER_AREA).abs() / IMPELLER_AREA;
        assert!(a <= AREA, "{place}: area off by {a:e}");
    }
    Ok(())
}
