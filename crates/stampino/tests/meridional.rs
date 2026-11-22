//! The meridional map (ARCHITECTURE.md §4.1) against closed forms worked out by hand
//! (TESTING.md T8), each from dm′ = dm/ρ:
//!
//! - a cylinder's meridian, ρ = R: m′ = Δz/R;
//! - a disc's, z fixed: m′ = ln(ρ/ρ₀), so ρ = ρ₀·e^{m′};
//! - a cone's, at α from the axis, dm = dρ/sin α: m′ = ln(ρ/ρ₀)/sin α;
//! - a circle's, ρ = c + r·cos φ, z = r·sin φ, dm = r·dφ:
//!   m′ = 2r/√(c² − r²)·atan(√((c − r)/(c + r))·tan(φ/2)) for φ < π, 2πr/√(c² − r²) round.
//!
//! And the map keeps angles: the line θ = k·m′ meets each meridian at atan k.

use stampino_param::Unit;
use std::error::Error;
use std::f64::consts::PI;

use stampino::map::Meridional;
use stampino_param::{Curve, Graph, GraphError, MeridionalMap, Node, Requirement};

type BoxError = Box<dyn Error + Send + Sync>;

const CLOSE: f64 = 1e-10;

fn close(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() <= CLOSE * want.abs().max(1.0), "{what}: {got} against {want}");
}

#[test]
fn a_cylinder_s_coordinate_is_its_height_over_its_radius() -> Result<(), BoxError> {
    let meridian = Curve::polyline(vec![[2.5, -1.0], [2.5, 4.0]]);
    let map = Meridional::new(&meridian)?;
    close(map.length(), 5.0 / 2.5, "length");
    for k in 0..=10_u32 {
        let m = map.length() * f64::from(k) / 10.0;
        let [x, y, z] = map.point(m, 0.3)?;
        close(z, -1.0 + 2.5 * m, "z");
        close(x.hypot(y), 2.5, "ρ");
        close(y.atan2(x), 0.3, "θ");
    }
    Ok(())
}

#[test]
fn a_disc_s_radius_grows_as_the_exponential() -> Result<(), BoxError> {
    let meridian = Curve::polyline(vec![[1.5, 2.0], [6.0, 2.0]]);
    let map = Meridional::new(&meridian)?;
    close(map.length(), (6.0_f64 / 1.5).ln(), "length");
    for k in 0..=10_u32 {
        let m = map.length() * f64::from(k) / 10.0;
        let [x, y, z] = map.point(m, -1.2)?;
        close(x.hypot(y), 1.5 * m.exp(), "ρ");
        close(z, 2.0, "z");
    }
    Ok(())
}

#[test]
fn a_cone_s_coordinate_is_the_logarithm_over_its_sine() -> Result<(), BoxError> {
    let (alpha, rho0, length) = (0.4_f64, 1.0, 7.0);
    let end = [rho0 + length * alpha.sin(), length * alpha.cos()];
    let meridian = Curve::polyline(vec![[rho0, 0.0], end]);
    let map = Meridional::new(&meridian)?;
    close(map.length(), (end[0] / rho0).ln() / alpha.sin(), "length");
    for k in 0..=10_u32 {
        let m = map.length() * f64::from(k) / 10.0;
        let [x, y, _] = map.point(m, 0.0)?;
        close(x.hypot(y), rho0 * (m * alpha.sin()).exp(), "ρ");
    }
    Ok(())
}

/// Far from the axis, and near it, where 1/ρ peaks sharply about φ = π: ρ falls to 0.2.
#[test]
fn a_circle_s_coordinate_is_its_closed_form() -> Result<(), BoxError> {
    for (c, r) in [(5.0_f64, 2.0_f64), (2.2, 2.0)] {
        let meridian = Curve::circle([c, 0.0], r);
        let map = Meridional::new(&meridian)?;
        let root = (c * c - r * r).sqrt();
        let closed =
            |phi: f64| 2.0 * r / root * (((c - r) / (c + r)).sqrt() * (phi / 2.0).tan()).atan();
        close(map.length(), 2.0 * PI * r / root, "round");
        for k in 0..50_u32 {
            let u = 0.5 * f64::from(k) / 50.0;
            let [rho, z]: [f64; 2] = stampino::curve::point(&meridian, u)?;
            let phi = z.atan2(rho - c);
            let m = map.coordinate(u)?;
            close(m, closed(phi), "m′");
            close(map.parameter(m)?, u, "u back");
        }
    }
    Ok(())
}

/// The parameter is interpolated between exact inversions: carried back by the integral,
/// it gives the m′ it was asked for, about a circle near the axis and a weighted quadratic.
#[test]
fn the_interpolated_parameter_gives_back_its_coordinate() -> Result<(), BoxError> {
    let quadratic = Curve::new(
        2,
        vec![0.0, 0.0, 0.0, 0.4, 1.0, 1.0, 1.0],
        vec![[1.0, 0.0], [4.0, 1.0], [0.3, 4.0], [5.0, 5.0]],
        vec![1.0, 2.0, 0.5, 1.0],
    );
    let mut worst = 0.0_f64;
    for meridian in [Curve::circle([2.2, 0.0], 2.0), quadratic] {
        let map = Meridional::new(&meridian)?;
        for k in 0..=2000_u32 {
            let m = map.length() * f64::from(k) / 2000.0;
            worst = worst.max((map.coordinate(map.parameter(m)?)? - m).abs());
        }
    }
    assert!(worst <= 1e-12, "the worst error in m′ is {worst:e}");
    Ok(())
}

#[test]
fn the_map_keeps_angles() -> Result<(), BoxError> {
    let meridian = Curve::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        vec![[1.0, 0.0], [4.0, 1.0], [5.0, 5.0]],
        vec![1.0, 2.0, 1.0],
    );
    let map = Meridional::new(&meridian)?;
    let h = 1e-5;
    for k in [0.0_f64, 0.5, 1.0, 3.0] {
        for step in 1..10_u32 {
            let m = map.length() * f64::from(step) / 10.0;
            let difference = |a: [f64; 3], b: [f64; 3]| [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let along = difference(map.point(m - h, k * (m - h))?, map.point(m + h, k * (m + h))?);
            let meridional = difference(map.point(m - h, k * m)?, map.point(m + h, k * m)?);
            let dot: f64 = along.iter().zip(meridional).map(|(a, b)| a * b).sum();
            let norm = |v: [f64; 3]| v.iter().map(|c| c * c).sum::<f64>().sqrt();
            let angle = (dot / (norm(along) * norm(meridional))).clamp(-1.0, 1.0).acos();
            assert!((angle - k.atan()).abs() < 1e-6, "k {k}, m′ {m}: {angle}");
        }
    }
    Ok(())
}

#[test]
fn a_meridian_on_the_axis_is_refused() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let touching = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [3.0, 1.0]])))?;
    let refused = graph.add(Node::MeridionalMap(MeridionalMap::new(touching)));
    assert!(
        matches!(
            refused,
            Err(GraphError::InvalidParameter {
                parameter: "meridian",
                requirement: Requirement::Positive,
                ..
            })
        ),
        "{refused:?}"
    );
    let off = graph.add(Node::Curve(Curve::polyline(vec![[0.5, 0.0], [3.0, 1.0]])))?;
    graph.add(Node::MeridionalMap(MeridionalMap::new(off)))?;
    Ok(())
}
