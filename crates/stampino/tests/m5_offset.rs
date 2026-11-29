//! M5 second half — `Node::Offset` measurements against closed forms (ADR-0025, ADR-0032,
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
use stampino_param::{Graph, Node, Offset, Transform};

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

fn check_inward_box_offset() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut g, [4.0, 3.0, 2.0])?;
    let b_in = g.add(Node::Offset(Offset::new(b, -0.3)))?;
    let h = 0.1;
    let m = OFF.map(|o| o * h);
    let root = g.add(Node::Transform(Transform::new(b_in).moved(m)))?;
    let sdf = evaluate(&g, root, &hermite_settings(h)?)?;
    let [ax, ay, az] = [3.4_f64, 2.4, 1.4];
    let bv = ax * ay * az;
    let want = Want {
        volume: bv,
        centroid: m,
        inertia: diag(
            [ay * ay + az * az, ax * ax + az * az, ax * ax + ay * ay].map(|q| bv * q / 12.0),
        ),
        area: 2.0 * (ax * ay + ay * az + az * ax),
        size: 3.4,
    };
    assert_mass("inward box", &mass_properties(&sdf)?, surface_area(&sdf)?, &want);
    assert!(closed_voids(&sdf)?.is_empty(), "inward box has a void");
    let tf = thickness_field(&g, root, &common::settings(0.2)?)?;
    let bt = f64::from(tf.grid.value_at([0, 0, 0])?);
    assert!((bt - 1.4).abs() <= 0.3, "inward box thickness got {bt}, want 1.4");
    Ok(())
}

/// Outward offset of a sphere and a cube (Steiner formula), and inward offset of a box:
/// volume, centroid, inertia, surface area, closed voids and wall thickness match closed forms.
#[test]
fn offset_measurements_match_closed_forms() -> Result<(), BoxError> {
    let h = 0.125;
    let m = OFF.map(|o| o * h);
    let mut g = Graph::new(Unit::Millimetre);
    let s = sphere(&mut g, 2.0)?;
    let off = g.add(Node::Offset(Offset::new(s, 0.5)))?;
    let root = g.add(Node::Transform(Transform::new(off).moved(m)))?;
    let sdf = evaluate(&g, root, &hermite_settings(h)?)?;
    let r = 2.5_f64;
    let v = (4.0 / 3.0) * PI * r.powi(3);
    let want = Want {
        volume: v,
        centroid: m,
        inertia: diag([0.4 * v * r * r; 3]),
        area: 4.0 * PI * r * r,
        size: 5.0,
    };
    assert_mass("offset sphere", &mass_properties(&sdf)?, surface_area(&sdf)?, &want);
    assert!(closed_voids(&sdf)?.is_empty(), "offset sphere has a void");
    let tf = thickness_field(&g, root, &common::settings(0.25)?)?;
    let mid_t = f64::from(tf.grid.value_at([0, 0, 0])?);
    assert!((mid_t - 5.0).abs() <= 0.5, "offset sphere thickness got {mid_t}, want 5.0");

    let mut g2 = Graph::new(Unit::Millimetre);
    let c = cuboid(&mut g2, [2.0, 2.0, 2.0])?;
    let c_off = g2.add(Node::Offset(Offset::new(c, 0.5)))?;
    let h2 = 0.08;
    let c_off = g2.add(Node::Transform(Transform::new(c_off).moved(OFF.map(|o| o * h2))))?;
    let sdf2 = evaluate(&g2, c_off, &hermite_settings(h2)?)?;
    let want_v = 8.0 + 12.0 + 1.5 * PI + (4.0 / 3.0) * PI * 0.125;
    let want_a = 24.0 + 6.0 * PI + PI;
    let dv = (mass_properties(&sdf2)?.volume - want_v).abs() / want_v;
    let da = (surface_area(&sdf2)? - want_a).abs() / want_a;
    assert!(dv <= 0.005, "offset cube volume rel err {dv:e}");
    assert!(da <= 0.01, "offset cube area rel err {da:e}");

    check_inward_box_offset()
}
