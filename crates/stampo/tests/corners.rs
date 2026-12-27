//! A curve's sensitivity past a corner (ADR-0055, ADR-0012, amended 2026-12-27): for each
//! shape a profile makes, of straight spans, of bent ones and of both, ∂φ/∂p against the
//! central difference of the field, at points about it, most of them nearest a corner.

use std::error::Error;

use stampo::{Settings, sensitivity};
use stampo_param::{
    Curve, Curve3d, Extrusion, Graph, Law, Loft, Node, NodeId, Parameter, Profile, Revolution,
    Scroll, Section, Sweep, Transform, Unit, Value,
};

type BoxError = Box<dyn Error + Send + Sync>;

/// The differences' step, in the parameter.
const STEP: f64 = 1e-4;

/// The most the differences either side of a point may differ: where they differ more the
/// field has a crease between them, or bends too much for a difference to tell.
const CREASE: f64 = 1e-3;

/// The most a sensitivity may differ from the central difference: above the most it did,
/// 2.607e-4 (2026-12-27), a sweep's, whose path's nearest point is found within the search's
/// tolerance alone, so that its field's differences are no better.
const TOLERANCE: f64 = 1e-3;

/// The points set against differences for each shape and profile.
const POINTS: u32 = 300;

/// A closed curve's degree, knots, control points and weights.
type Form = (u32, Vec<f64>, Vec<[f64; 2]>, Vec<f64>);

/// The profiles: a five-pointed star's polyline; a lens of two bent spans meeting at two
/// corners; and a half disc, a rational arc and a straight side of the same degree.
fn forms() -> Vec<(&'static str, Form)> {
    let mut star: Vec<[f64; 2]> = (0..10)
        .map(|k| {
            let r = if k % 2 == 0 { 1.61 } else { 0.83 };
            let t = 0.13 + std::f64::consts::PI * f64::from(k) / 5.0;
            [0.03 + r * t.cos(), 0.07 + r * t.sin()]
        })
        .collect();
    star.extend(star.first().copied());
    let knots = std::iter::once(0).chain(0..=10).chain(std::iter::once(10)).map(f64::from);
    let three = vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0];
    let lens = vec![[-1.53, 0.07], [0.11, -1.47], [1.61, 0.13], [0.23, 1.09], [-1.53, 0.07]];
    let half =
        vec![[1.5, 0.0], [1.5, 1.5], [0.0, 1.5], [-1.5, 1.5], [-1.5, 0.0], [0.0, 0.0], [1.5, 0.0]];
    let w = std::f64::consts::FRAC_1_SQRT_2;
    vec![
        ("star", (1, knots.collect(), star, vec![1.0; 11])),
        ("lens", (2, three, lens, vec![1.0, 0.83, 1.0, 1.27, 1.0])),
        (
            "half disc",
            (
                2,
                vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 3.0],
                half,
                vec![1.0, w, 1.0, w, 1.0, 1.0, 1.0],
            ),
        ),
    ]
}

/// `form` scaled by `s` and moved along its first axis by `x`, as a profile.
fn profile(g: &mut Graph, form: &Form, s: f64, x: f64) -> Result<Profile, BoxError> {
    let (degree, knots, points, weights) = form.clone();
    let points = points.iter().map(|[a, b]| [x + s * a, s * b]).collect();
    Ok(Profile::Curve(g.add(Node::Curve(Curve::new(degree, knots, points, weights)))?))
}

/// The shape `how` made of `form`, and the parameter, at `p`, it is moved along x by, or its
/// middle section's fraction is for `loft's section`.
fn shape(g: &mut Graph, form: &Form, how: &str, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let by = g.add(Node::Parameter(Parameter::new("p", p)))?;
    let number = Value::Number;
    let path = g.add(Node::Curve3d(Curve3d::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        vec![[4.03, -5.07, -2.03], [5.97, 1.03, -0.97], [-1.03, 5.03, 2.03]],
        vec![1.0, 0.83, 1.0],
    )))?;
    let mut laws = |a: Law, b: Law| -> Result<[NodeId; 2], BoxError> {
        Ok([g.add(Node::Law(a))?, g.add(Node::Law(b))?])
    };
    let [centre, scale] = laws(Law::linear(6.03, 7.07), Law::linear(1.0, 1.3))?;
    let [thin, twist] = laws(Law::linear(1.0, 0.61), Law::linear(0.0, 1.57))?;
    let body = match how {
        "extruded" => Node::Extrusion(Extrusion::of(profile(g, form, 1.0, 0.0)?, -2.03, 3.11)),
        "turned" => Node::Revolution(Revolution::of(profile(g, form, 1.0, 5.0)?)),
        "scroll" => {
            let p = profile(g, form, 1.0, 0.0)?;
            Node::Scroll(Scroll::new(p, [centre, scale], 0.03, [number(0.1), number(4.0)], 1.6))
        }
        "swept" => {
            let sweep = Sweep::new(profile(g, form, 1.0, 0.0)?, path, 2.03);
            Node::Sweep(sweep.scaled(thin).twisted(twist))
        }
        _ => {
            let middle = if how == "loft" { number(0.43) } else { Value::from(by) };
            let mut sections = Vec::new();
            for (at, s, x) in [(number(0.0), 0.7, 0.0), (middle, 1.1, 0.2), (number(1.0), 0.6, 0.1)]
            {
                sections.push(Section::new(at, profile(g, form, s, x)?));
            }
            Node::Loft(Loft::new(path, sections, 2.03))
        }
    };
    let body = g.add(body)?;
    if how == "loft's section" {
        return Ok((body, by));
    }
    let moved = Transform::new(body).moved([Value::from(by), number(0.0), number(0.0)]);
    Ok((g.add(Node::Transform(moved))?, by))
}

/// Points about the origin within `r`, a low-discrepancy sequence, z from −2.9 to 2.9.
fn points(r: f64) -> Vec<[f64; 3]> {
    let part = |k: f64, step: f64| 2.0 * (k * step).fract() - 1.0;
    (0..POINTS)
        .map(|k| {
            let k = f64::from(k) + 0.5;
            let [x, y, z] =
                [0.819_172_513_396_164_5, 0.671_043_606_703_789_2, 0.549_700_477_901_970_4]
                    .map(|step| part(k, step));
            [r * x, r * y, 2.9 * z]
        })
        .collect()
}

/// The field and its sensitivity at `at` of the shape `how` made of `form` at `p`.
fn field(how: &str, form: &Form, p: f64, at: &[[f64; 3]]) -> Result<Vec<[f64; 2]>, BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let (root, by) = shape(&mut g, form, how, p)?;
    let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?;
    let found = sensitivity(&g, root, &settings, by, at)?;
    Ok(found.iter().map(|f| [f.value, f.derivative]).collect())
}

/// On a circle's surface at its knots, where two of its spans meet smoothly, an ulp off
/// along the surface or across it: the sensitivity to a move along x is the normal's, less
/// its x, not the way from the knot, which rounding alone decides there.
#[test]
fn a_smooth_knot_on_the_surface_takes_the_normal() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let by = g.add(Node::Parameter(Parameter::new("p", 0.0)))?;
    let c = g.add(Node::Curve(Curve::circle([0.0, 0.0], 0.7)))?;
    let body = g.add(Node::Extrusion(Extrusion::of(Profile::Curve(c), -5.0, 5.0)))?;
    let zero = Value::Number(0.0);
    let moved = Transform::new(body).moved([Value::from(by), zero, zero]);
    let root = g.add(Node::Transform(moved))?;
    let settings = Settings::new(0.1, Settings::DEFAULT_BAND)?;
    let ulp = f64::from_bits(0.7_f64.to_bits() + 1) - 0.7;
    for [nx, ny] in [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]] {
        for (across, along) in [(0.0, 0.0), (ulp, 0.0), (-ulp, 0.0), (0.0, ulp), (0.0, -ulp)] {
            let r = 0.7 + across;
            let at = [r * nx - along * ny, r * ny + along * nx, 0.0];
            let found = sensitivity(&g, root, &settings, by, &[at])?;
            let d = found.first().map_or(f64::NAN, |f| f.derivative);
            assert!((d + nx).abs() < 1e-9, "at {at:?}: {d}, the normal's x {nx}");
        }
    }
    Ok(())
}

#[test]
fn a_curve_s_sensitivity_past_a_corner_is_its_distance_s() -> Result<(), BoxError> {
    let mut failed = Vec::new();
    for how in ["extruded", "turned", "scroll", "swept", "loft", "loft's section"] {
        let at = points(if how == "extruded" { 4.0 } else { 8.0 });
        for (name, form) in forms() {
            let here = field(how, &form, 0.37, &at)?;
            let [on, back] = [STEP, -STEP].map(|s| field(how, &form, 0.37 + s, &at));
            let (mut count, mut over, mut worst) = (0, 0, 0.0_f64);
            for ((h, a), b) in here.iter().zip(&on?).zip(&back?) {
                let (after, before) = ((a[0] - h[0]) / STEP, (h[0] - b[0]) / STEP);
                if (after - before).abs() > CREASE {
                    continue;
                }
                let off = (h[1] - 0.5 * (after + before)).abs();
                count += 1;
                over += u32::from(off > TOLERANCE);
                worst = worst.max(off);
            }
            assert!(count > POINTS / 2, "{how}, {name}: {count} points compared");
            if over > 0 {
                failed.push(format!("{how}, {name}: {over} of {count} off, the worst {worst:.3e}"));
            }
        }
    }
    assert!(failed.is_empty(), "sensitivities off: {}", failed.join("; "));
    Ok(())
}
