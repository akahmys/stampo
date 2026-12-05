//! M5 second half — a hollowed sphere's (`Node::Shell`) mass properties and void against
//! closed forms (ADR-0025, ADR-0036, ADR-0045, ADR-0047, ADR-0048), a binary of its own
//! for its CPU (ADR-0040); its wall thickness is `m5_shell`'s.

/// What the tests share.
pub mod common;

use std::f64::consts::PI;

use common::{Want, assert_mass, diag};
use stampino::{Settings, Unit, closed_voids, evaluate, mass_properties, surface_area};
use stampino_param::primitives::sphere;
use stampino_param::{Graph, Node, Shell, Transform};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

const OFF: [f64; 3] = [0.0371, 0.0529, 0.0613];

/// Hollowed sphere (`Node::Shell`) matches closed-form volume, centroid, inertia, surface
/// area and single closed void volume.
#[test]
fn shell_sphere_measurements_match_closed_forms() -> Result<(), BoxError> {
    let h = 0.1;
    let m = OFF.map(|o| o * h);
    let mut g = Graph::new(Unit::Millimetre);
    let s = sphere(&mut g, 2.0)?;
    let sh = g.add(Node::Shell(Shell::new(s, 0.5)))?;
    let root = g.add(Node::Transform(Transform::new(sh).moved(m)))?;
    let settings = common::settings(h)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(&g, root, &settings)?;
    let (sv_out, sv_in) = ((4.0 / 3.0) * PI * 8.0, (4.0 / 3.0) * PI * 1.5_f64.powi(3));
    let want = Want {
        volume: sv_out - sv_in,
        centroid: m,
        inertia: diag([0.4 * (sv_out * 4.0 - sv_in * 2.25); 3]),
        area: 4.0 * PI * (4.0 + 2.25),
        size: 4.0,
    };
    assert_mass("shell sphere", &mass_properties(&sdf)?, surface_area(&sdf)?, &want);
    let voids = closed_voids(&sdf)?;
    assert_eq!(voids.len(), 1, "shell sphere voids: {}", voids.len());
    assert!(
        (voids[0].volume - sv_in).abs() / sv_in <= 0.05,
        "shell sphere void vol {}",
        voids[0].volume
    );
    Ok(())
}
