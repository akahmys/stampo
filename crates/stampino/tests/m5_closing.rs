//! M5 second half — `Node::Closing` measurements against closed forms (ADR-0025, ADR-0032,
//! ADR-0045, ADR-0047, ADR-0048): a sphere closed; two plates bridged in
//! `m5_closing_plates`, apart for their CPU (ADR-0040).

/// What the tests share.
pub mod common;

use std::f64::consts::PI;

use stampino::mass::Matrix3;
use stampino::{
    MassProperties, Settings, Unit, closed_voids, evaluate, mass_properties, surface_area,
    thickness_field,
};
use stampino_param::primitives::sphere;
use stampino_param::{Closing, Graph, Node, Transform};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

const OFF: [f64; 3] = [0.0371, 0.0529, 0.0613];

fn diag(d: [f64; 3]) -> Matrix3 {
    [[d[0], 0.0, 0.0], [0.0, d[1], 0.0], [0.0, 0.0, d[2]]]
}

fn assert_sphere(got: &MassProperties, got_area: f64, r: f64, cen: [f64; 3]) {
    let want_v = (4.0 / 3.0) * PI * r.powi(3);
    let want_i = diag([0.4 * want_v * r * r; 3]);
    let want_a = 4.0 * PI * r * r;
    let dv = (got.volume - want_v).abs() / want_v;
    let dc = (0..3).map(|i| (got.centroid[i] - cen[i]).powi(2)).sum::<f64>().sqrt() / (2.0 * r);
    let di = (0..3)
        .flat_map(|i| (0..3).map(move |j| (got.inertia[i][j] - want_i[i][j]).powi(2)))
        .sum::<f64>()
        .sqrt()
        / want_i.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
    let da = (got_area - want_a).abs() / want_a;
    assert!(dv <= 0.005, "closing sphere: volume rel err {dv:e}");
    assert!(dc <= 0.005, "closing sphere: centroid rel err {dc:e}");
    assert!(di <= 0.01, "closing sphere: inertia rel err {di:e}");
    assert!(da <= 0.01, "closing sphere: area rel err {da:e}");
}

/// Closing of a sphere leaves it unchanged.
#[test]
fn closing_measurements_match_closed_forms() -> Result<(), BoxError> {
    let h = 0.1;
    let m = OFF.map(|o| o * h);
    let mut g = Graph::new(Unit::Millimetre);
    let s = sphere(&mut g, 2.0)?;
    let cl = g.add(Node::Closing(Closing::new(s, 0.4)))?;
    let root = g.add(Node::Transform(Transform::new(cl).moved(m)))?;
    let settings = common::settings(h)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(&g, root, &settings)?;
    assert_sphere(&mass_properties(&sdf)?, surface_area(&sdf)?, 2.0, m);
    assert!(closed_voids(&sdf)?.is_empty(), "closing sphere has a void");
    let tf = thickness_field(&g, root, &common::settings(0.25)?)?;
    let mid_t = f64::from(tf.grid.value_at([0, 0, 0])?);
    assert!((mid_t - 4.0).abs() <= 0.5, "closing sphere thickness got {mid_t}, want 4.0");
    Ok(())
}
