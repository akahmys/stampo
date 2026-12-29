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

use stampo_param::Unit;
use std::error::Error;
use std::f64::consts::PI;

use stampo::EvalError;
use stampo::map::Meridional;
use stampo_param::{Curve, Graph, GraphError, MeridionalMap, Node, Requirement};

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
            let [rho, z]: [f64; 2] = stampo::curve::point(&meridian, u)?;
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

/// A disc's meridian whose parameter all but stands still at its start, its second point `gap`
/// from its first: ρ = 1.5 + 2·gap·u·(1 − u) + 4.5·u², so that u rises there as the root of m′.
/// A polynomial of a set degree does not follow a root: one a piece was off by 3.2e-6.
#[test]
fn a_meridian_that_all_but_stands_still_keeps_its_closed_form() -> Result<(), BoxError> {
    for gap in [0.0, 1e-12, 1e-7, 1e-3, 2e-2] {
        let points = vec![[1.5, 2.0], [1.5 + gap, 2.0], [6.0, 2.0]];
        let meridian = Curve::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], points, vec![1.0; 3]);
        let map = Meridional::new(&meridian)?;
        close(map.length(), (6.0_f64 / 1.5).ln(), "length");
        for k in 0..=2000_u32 {
            // As many asked near the start as past it.
            let m = map.length() * (f64::from(k) / 2000.0).powi(4);
            let rho = 1.5 * m.exp();
            let [x, y, _] = map.point(m, 0.7)?;
            let off = (x.hypot(y) - rho).abs();
            assert!(off <= 1e-13 * rho, "gap {gap:e}, m′ {m:e}: ρ off by {off:e}");
        }
    }
    Ok(())
}

/// Discs' meridians at the ends of what a graph lets through, ρ rising along each: degree 25
/// with weights a hundredfold apart, and a cubic with a span a millionth as wide as the rest,
/// where a rounding of u moves ρ by its slope there, up to 1e-10 of it.
#[test]
fn a_disc_s_radius_keeps_its_closed_form_at_a_curve_s_limits() -> Result<(), BoxError> {
    let clamped =
        |p: usize, inside: &[f64]| [vec![0.0; p + 1], inside.to_vec(), vec![1.0; p + 1]].concat();
    for (degree, inside, spread, most) in
        [(25_u32, vec![0.4], 100.0, 1e-12), (3, vec![0.5, 0.500_001], 1.0, 1e-9)]
    {
        let count = usize::try_from(degree)? + 1 + inside.len();
        let points = (0..count).map(|k| [1.5 + 4.5 * k as f64 / (count - 1) as f64, 2.0]).collect();
        let weights = (0..count).map(|k| if k % 2 == 0 { 1.0 } else { spread }).collect();
        let knots = clamped(usize::try_from(degree)?, &inside);
        let meridian = Curve::new(degree, knots, points, weights);
        let map = Meridional::new(&meridian)?;
        close(map.length(), 4.0_f64.ln(), "length");
        for k in 0..=2000_u32 {
            let m = map.length() * f64::from(k) / 2000.0;
            let rho = 1.5 * m.exp();
            let [x, y, _] = map.point(m, 0.7)?;
            let off = (x.hypot(y) - rho).abs();
            assert!(off <= most * rho, "degree {degree}, m′ {m:e}: ρ off by {off:e}");
        }
    }
    Ok(())
}

/// Discs' meridians short beside their distance from the axis, ρ = ρ₀ + s·(2u + u²) for u in
/// [0, 1], of one span and of four, their first knot far from zero too, and one small:
/// m′ = ln(1 + (ρ − ρ₀)/ρ₀). Rounding beside ρ₀ kept its integral halving, 13.9 s at 10⁵, and
/// its inverse, stopped by a set width, never fitted past 10⁶.
#[test]
fn a_short_meridian_far_from_the_axis_keeps_its_closed_form() -> Result<(), BoxError> {
    let small = 2.0_f64.powi(-400);
    for (far, size) in [(1.0, 1.0), (1e5, 1.0), (1e6, 1.0), (1e10, 1.0), (1e5, small)] {
        for (spans, first) in [(1_u32, 0.0), (4, 0.0), (4, 1024.0)] {
            let at = |k: u32| f64::from(k.clamp(2, spans + 2) - 2) / f64::from(spans);
            // A quadratic's control points by its polar form, a + b + ab here.
            let points = (0..spans + 2)
                .map(|k| [size * (far + at(k + 1) + at(k + 2) + at(k + 1) * at(k + 2)), 2.0 * size])
                .collect();
            let knots = (0..spans + 5).map(|k| first + at(k)).collect();
            let meridian = Curve::new(2, knots, points, vec![1.0; usize::try_from(spans + 2)?]);
            let map = Meridional::new(&meridian)?;
            let length = (3.0 / far).ln_1p();
            for k in 0..=1024_u32 {
                let u = f64::from(k) / 1024.0;
                let off = (map.coordinate(first + u)? - ((2.0 * u + u * u) / far).ln_1p()).abs();
                assert!(off <= 1e-14 * length, "ρ₀ {far:e}, {spans} spans, u {u}: m′ off {off:e}");
                let m = length * u;
                let want = first + (0.5 * (far * m.exp_m1()).ln_1p()).exp_m1();
                let off = (map.parameter(m)? - want).abs();
                assert!(off <= 1e-14 * (first + 1.0), "ρ₀ {far:e}, {spans} spans: u off {off:e}");
            }
        }
    }
    Ok(())
}

/// Quadratics in along a disc and back out, the turn in a span as narrow as `gap` between two
/// knots: across it the curve stays within a part `gap` of its middle control point P, which
/// blends of the control points afar round by a part of them. The span's own Bézier points are
/// P + a, P and P + b, and its least ρ is P + ab/(a + b).
#[test]
fn a_meridian_turning_in_a_narrow_span_keeps_its_closed_form() -> Result<(), BoxError> {
    let radii = [8.0, 4.25, 2.0, 2.5, 4.0];
    for gap in [1e-2, 1e-6, 1e-9] {
        let points = radii.iter().map(|&rho| [rho, 1.0]).collect();
        let knots = vec![0.0, 0.0, 0.0, 0.5, 0.5 + gap, 1.0, 1.0, 1.0];
        let gap = knots[4] - knots[3];
        let (a, b) = (2.25 * gap / (0.5 + gap), 0.5 * gap / 0.5);
        let least = 2.0 + a * b / (a + b);
        let length = Meridional::new(&Curve::new(2, knots, points, vec![1.0; 5]))?.length();
        let off = (length - (8.0 / least).ln() - (4.0 / least).ln()).abs();
        assert!(off <= 1e-14, "gap {gap:e}: the length off by {off:e}");
    }
    Ok(())
}

/// Polylines out along a disc whose parameter runs unevenly: an edge a millionth of the
/// parameter wide, where de Boor's algorithm rounds its slope, and ones whose weights are 10⁸
/// and 10⁵⁰ apart, run beside either end in a part narrower than the rule's points lie apart.
/// An edge from ρ₀ to ρ₁ of weights a and b is at t = b·x/((1 − x)·a + b·x) of its way at x of
/// its span.
#[test]
fn a_meridian_run_unevenly_keeps_its_closed_form() -> Result<(), BoxError> {
    let even = vec![1.0; 4];
    let cases = [
        ([0.5, 0.500_001], even.clone()),
        ([0.5, 0.5 + 1e-9], even),
        ([0.25, 0.5], vec![1.0, 1e8, 1.0, 1e-8]),
        ([0.25, 0.5], vec![1e-8, 1.0, 1.0, 1e8]),
        ([0.25, 0.5], vec![1e25, 1e-25, 1e-25, 1e25]),
    ];
    for ([a, b], weights) in cases {
        let radii = [2.0, 2.5, 4.0, 4.25];
        let knots = [0.0, a, b, 1.0];
        let meridian = Curve::new(
            1,
            vec![0.0, 0.0, a, b, 1.0, 1.0],
            radii.iter().map(|&rho| [rho, 1.0]).collect(),
            weights.clone(),
        );
        let map = Meridional::new(&meridian)?;
        for (k, (r, w)) in radii.windows(2).zip(weights.windows(2)).enumerate() {
            for step in 0..=64_u32 {
                let u = knots[k] + (knots[k + 1] - knots[k]) * f64::from(step) / 64.0;
                let x = (u - knots[k]) / (knots[k + 1] - knots[k]);
                let t = w[1] * x / ((1.0 - x) * w[0] + w[1] * x);
                let want = ((r[0] + (r[1] - r[0]) * t) / 2.0).ln();
                let off = (map.coordinate(u)? - want).abs();
                assert!(off <= 1e-14, "{weights:?}, edge {k}, u {u}: m′ off by {off:e}");
            }
        }
    }
    Ok(())
}

/// A cubic out along a disc whose weights run it from point to point in three steps, at 10⁻⁵⁰,
/// 10⁻³⁰ and 10⁻¹⁰ of its parameter from an end: past one step nothing the rule sees tells of
/// the next, but that the points beside it lie apart, by a twentieth, less than the step seen.
#[test]
fn a_meridian_run_in_steps_far_apart_keeps_its_closed_form() -> Result<(), BoxError> {
    let (mut radii, mut weights) = ([2.0, 2.05, 2.1, 8.0], vec![1e-45, 1e5, 1e35, 1e45]);
    for way in ["forwards", "backwards"] {
        let points = radii.iter().map(|&rho| [rho, 1.0]).collect();
        let knots = [[0.0; 4], [1.0; 4]].concat();
        let meridian = Curve::new(3, knots, points, weights.clone());
        let off = (Meridional::new(&meridian)?.length() - 4.0_f64.ln()).abs();
        assert!(off <= 1e-14, "{way}: the length off by {off:e}");
        radii.reverse();
        weights.reverse();
    }
    Ok(())
}

/// A quadratic in along a disc from ρ = 10¹² to near 1 and back out, the weight of its middle
/// point 10¹⁴: m′ is 2·ln(10¹²/ρ) with ρ its least, half way. Read as what it is less than
/// 10¹², that ρ has but four digits.
#[test]
fn a_meridian_dipping_towards_the_axis_keeps_its_closed_form() -> Result<(), BoxError> {
    let (far, heavy) = (1e12, 1e14);
    let points = vec![[far, 1.0], [1.0, 1.0], [far, 1.0]];
    let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    let map = Curve::new(2, knots, points, vec![1.0, heavy, 1.0]);
    let least = (far + heavy) / (1.0 + heavy);
    let off = (Meridional::new(&map)?.length() / (2.0 * (far / least).ln()) - 1.0).abs();
    assert!(off <= 1e-14, "the length off by {off:e} of it");
    Ok(())
}

/// An edge whose weights are 10³⁰⁰ apart is run in 10⁻³⁰⁰ of its parameter beside its end, past
/// the halvings the integral may look at: the map is refused, not answered by the rest.
#[test]
fn a_meridian_run_past_the_integral_s_limit_is_refused() {
    for weights in [vec![1e150, 1e-150], vec![1e-150, 1e150]] {
        let points = vec![[2.0, 1.0], [3.0, 1.0]];
        let meridian = Curve::new(1, vec![0.0, 0.0, 1.0, 1.0], points, weights);
        let refused = Meridional::new(&meridian).err();
        assert!(matches!(refused, Some(EvalError::NotConverged { steps: 1025 })), "{refused:?}");
    }
}
