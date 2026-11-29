//! M5 second half — `Node::Shell` measurements against closed forms (ADR-0025, ADR-0036,
//! ADR-0045, ADR-0047, ADR-0048).

/// What the tests share.
pub mod common;

use std::f64::consts::PI;

use stampino::mass::Matrix3;
use stampino::{
    MassProperties, Settings, Unit, closed_voids, evaluate, mass_properties, surface_area,
    thickness_field,
};
use stampino_param::primitives::{cuboid, sphere};
use stampino_param::{Graph, Node, Shell, Transform};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

const OFF: [f64; 3] = [0.0371, 0.0529, 0.0613];

struct Want {
    volume: f64,
    centroid: [f64; 3],
    inertia: Matrix3,
    area: f64,
    size: f64,
}

fn diag(d: [f64; 3]) -> Matrix3 {
    [[d[0], 0.0, 0.0], [0.0, d[1], 0.0], [0.0, 0.0, d[2]]]
}

fn assert_mass(label: &str, got: &MassProperties, got_area: f64, want: &Want) {
    let dv = (got.volume - want.volume).abs() / want.volume;
    let dc = (0..3).map(|i| (got.centroid[i] - want.centroid[i]).powi(2)).sum::<f64>().sqrt()
        / want.size;
    let di = (0..3)
        .flat_map(|i| (0..3).map(move |j| (got.inertia[i][j] - want.inertia[i][j]).powi(2)))
        .sum::<f64>()
        .sqrt()
        / want.inertia.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
    let da = (got_area - want.area).abs() / want.area;
    assert!(dv <= 0.005, "{label}: volume rel err {dv:e}");
    assert!(dc <= 0.005, "{label}: centroid rel err {dc:e}");
    assert!(di <= 0.01, "{label}: inertia rel err {di:e}");
    assert!(da <= 0.01, "{label}: area rel err {da:e}");
}

fn hermite_settings(h: f64) -> Result<Settings, BoxError> {
    Ok(common::settings(h)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?)
}

fn check_shell_sphere(h: f64, m: [f64; 3]) -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let s = sphere(&mut g, 2.0)?;
    let sh = g.add(Node::Shell(Shell::new(s, 0.5)))?;
    let root = g.add(Node::Transform(Transform::new(sh).moved(m)))?;
    let sdf = evaluate(&g, root, &hermite_settings(h)?)?;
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
    let tf = thickness_field(&g, root, &common::settings(0.125)?)?;
    let swall_t = f64::from(tf.grid.value_at([14, 0, 0])?);
    assert!((swall_t - 0.5).abs() <= 0.2, "shell sphere wall thickness got {swall_t}, want 0.5");
    Ok(())
}

/// Hollowed box and sphere (`Node::Shell`) match closed-form volume, centroid, inertia,
/// surface area, single closed void volume, and wall thickness.
#[test]
fn shell_measurements_match_closed_forms() -> Result<(), BoxError> {
    let h = 0.1;
    let m = OFF.map(|o| o * h);
    let mut g = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut g, [4.0, 4.0, 4.0])?;
    let sh = g.add(Node::Shell(Shell::new(b, 0.6)))?;
    let root = g.add(Node::Transform(Transform::new(sh).moved(m)))?;
    let sdf = evaluate(&g, root, &hermite_settings(h)?)?;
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

    check_shell_sphere(h, m)
}
