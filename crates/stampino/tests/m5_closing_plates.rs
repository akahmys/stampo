//! M5 second half — `Node::Closing` of two plates across a narrow gap, against closed forms
//! (ADR-0025, ADR-0032, ADR-0045, ADR-0047, ADR-0048), apart from `m5_closing` for its CPU
//! (ADR-0040).

/// What the tests share.
pub mod common;

use stampino::{Settings, Unit, closed_voids, evaluate, mass_properties, thickness_field};
use stampino_param::primitives::cuboid;
use stampino_param::{Closing, Graph, Node, Transform, Union};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// Closing of two plates across a narrow gap bridges the gap into one thick plate with full
/// combined thickness and zero voids.
#[test]
fn closing_bridges_two_plates_into_one() -> Result<(), BoxError> {
    let mut g2 = Graph::new(Unit::Millimetre);
    let p1 = cuboid(&mut g2, [4.0, 4.0, 1.6])?;
    let p1 = g2.add(Node::Transform(Transform::new(p1).moved([0.0, 0.0, -1.0])))?;
    let p2 = cuboid(&mut g2, [4.0, 4.0, 1.6])?;
    let p2 = g2.add(Node::Transform(Transform::new(p2).moved([0.0, 0.0, 1.0])))?;
    let u = g2.add(Node::Union(Union::new(vec![p1, p2])))?;
    let cl2 = g2.add(Node::Closing(Closing::new(u, 0.4)))?;
    // h = 0.08 places the side wall on the lattice plane x = 25·h, exercising the grazing-rim
    // Hermite normal fallback on `Decided::Offset`.
    let settings = common::settings(0.08)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf2 = evaluate(&g2, cl2, &settings)?;
    let want_v = 4.0 * 4.0 * 3.6;
    let dv = (mass_properties(&sdf2)?.volume - want_v).abs() / want_v;
    assert!(dv <= 0.02, "closing bridged plates volume rel err {dv:e}");
    assert!(closed_voids(&sdf2)?.is_empty(), "closing bridged plates has a void");
    let tf2 = thickness_field(&g2, cl2, &common::settings(0.25)?)?;
    let seam_t = f64::from(tf2.grid.value_at([0, 0, 0])?);
    assert!((seam_t - 3.6).abs() <= 0.5, "closing bridged thickness got {seam_t}, want 3.6");
    Ok(())
}
