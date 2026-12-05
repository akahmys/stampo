//! M5 second half — `Node::Shell` measurements against closed forms (ADR-0025, ADR-0036,
//! ADR-0045, ADR-0047, ADR-0048). A hollowed sphere's mass properties and void are
//! `m5_shell_sphere`'s, a binary of their own for its CPU (ADR-0040).

/// What the tests share.
pub mod common;

use common::{Want, assert_mass, diag};
use stampino::{
    Settings, Unit, closed_voids, evaluate, mass_properties, surface_area, thickness_field,
};
use stampino_param::primitives::{cuboid, sphere};
use stampino_param::{Graph, Node, Shell, Transform};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

const OFF: [f64; 3] = [0.0371, 0.0529, 0.0613];

/// Hollowed box (`Node::Shell`) matches closed-form volume, centroid, inertia, surface
/// area, single closed void volume, and wall thickness.
#[test]
fn shell_measurements_match_closed_forms() -> Result<(), BoxError> {
    let h = 0.1;
    let m = OFF.map(|o| o * h);
    let mut g = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut g, [4.0, 4.0, 4.0])?;
    let sh = g.add(Node::Shell(Shell::new(b, 0.6)))?;
    let root = g.add(Node::Transform(Transform::new(sh).moved(m)))?;
    let settings = common::settings(h)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(&g, root, &settings)?;
    let (v_out, v_in) = (4.0_f64.powi(3), 2.8_f64.powi(3));
    let i_out = v_out * (4.0 * 4.0 + 4.0 * 4.0) / 12.0;
    let i_in = v_in * (2.8 * 2.8 + 2.8 * 2.8) / 12.0;
    let want = Want {
        volume: v_out - v_in,
        centroid: m,
        inertia: diag([i_out - i_in; 3]),
        area: 6.0 * (4.0 * 4.0 + 2.8 * 2.8),
        size: 4.0,
    };
    assert_mass("shell box", &mass_properties(&sdf)?, surface_area(&sdf)?, &want);
    let voids = closed_voids(&sdf)?;
    assert_eq!(voids.len(), 1, "shell box voids: {}", voids.len());
    assert!(
        (voids[0].volume - v_in).abs() / v_in <= 0.05,
        "shell box void vol {}",
        voids[0].volume
    );
    let tf = thickness_field(&g, root, &common::settings(0.125)?)?;
    let wall_t = f64::from(tf.grid.value_at([14, 0, 0])?);
    let cav_t = f64::from(tf.grid.value_at([0, 0, 0])?);
    assert!((wall_t - 0.6).abs() <= 0.2, "shell box wall thickness got {wall_t}, want 0.6");
    assert!(cav_t.abs() < 1e-12, "shell box cavity thickness got {cav_t}, want 0.0");
    Ok(())
}

/// A hollowed sphere's wall thickness is its shell's.
#[test]
fn a_hollowed_sphere_s_wall_thickness_is_its_shell_s() -> Result<(), BoxError> {
    let m = OFF.map(|o| o * 0.1);
    let mut g = Graph::new(Unit::Millimetre);
    let s = sphere(&mut g, 2.0)?;
    let sh = g.add(Node::Shell(Shell::new(s, 0.5)))?;
    let root = g.add(Node::Transform(Transform::new(sh).moved(m)))?;
    let tf = thickness_field(&g, root, &common::settings(0.125)?)?;
    let swall_t = f64::from(tf.grid.value_at([14, 0, 0])?);
    assert!((swall_t - 0.5).abs() <= 0.2, "shell sphere wall thickness got {swall_t}, want 0.5");
    Ok(())
}
