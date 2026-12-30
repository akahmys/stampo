//! Scrolls (ARCHITECTURE.md §4.1) against fields worked out another way (TESTING.md T8), at
//! every voxel of a box holding the band, background and tiles included:
//!
//! - a square of side 4 turned a full turn at ρ = 10, unscaled: the revolution of the square
//!   from ρ = 8 to 12, z = −2 to 2;
//! - a unit circle turned three quarters, its centre from ρ = 10 to 12.5 and its radius
//!   from 1 to 2.5 along the turn: within the turn the distance to the circle at the angle's
//!   fraction t, |(ρ, z) − (ρc(t), 0)| − s(t), its closed form, and past it the end's
//!   circle at the point turned into its half-plane, joined with the excess over the ends;
//! - a unit circle turned 1.9π, its centre from ρ = 10 to 20 and its radius from 1 to 10,
//!   needing a Lipschitz constant of 3.5 at a voxel of 0.5 (ADR-0028), declaring 4: with no
//!   closed form, against the same scroll at L = 1 with a band of 24 voxels, which does not
//!   rest on the scaling, its values clamped to the band.

/// What the tests share.
pub mod common;

use common::clamped;

use std::error::Error;
use std::f64::consts::{FRAC_PI_2, TAU};

use brodo::grid::Grid;
use stampo::{Settings, Unit, evaluate, sensitivity};
use stampo_param::{
    Curve, Graph, GraphError, Law, Node, NodeId, Parameter, Profile, Requirement, Revolution,
    Scroll, Transform, Value,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 1.0;
const BAND: f64 = 3.0 * H;

fn scroll(
    graph: &mut Graph,
    profile: Profile,
    laws: [Law; 2],
    to: f64,
    lipschitz: f64,
) -> Result<NodeId, GraphError> {
    let [rho, scale] = laws.map(|law| graph.add(Node::Law(law)));
    let laws = [rho?, scale?];
    graph.add(Node::Scroll(Scroll::new(
        profile,
        laws,
        0.0,
        [Value::Number(0.0), Value::Number(to)],
        lipschitz,
    )))
}

fn grid(graph: &Graph, root: NodeId) -> Result<Grid<f32>, BoxError> {
    Ok(evaluate(graph, root, &Settings::new(H, Settings::DEFAULT_BAND)?)?.grid)
}

fn check(
    got: &Grid<f32>,
    half: i32,
    depth: i32,
    want: impl Fn([i32; 3]) -> f32,
) -> Result<usize, BoxError> {
    let mut near = 0;
    for z in -depth..depth {
        for y in -half..half {
            for x in -half..half {
                let v = [x, y, z];
                let (g, w) = (got.value_at(v)?, want(v));
                assert!((g - w).abs() <= 2e-6, "{v:?}: {g} instead of {w}");
                if f64::from(w).abs() < BAND {
                    near += 1;
                }
            }
        }
    }
    Ok(near)
}

#[test]
fn a_full_turn_unscaled_is_a_revolution() -> Result<(), BoxError> {
    let square = vec![[-2.0, -2.0], [2.0, -2.0], [2.0, 2.0], [-2.0, 2.0]];
    let mut graph = Graph::new(Unit::Millimetre);
    let laws = [Law::constant(10.0), Law::constant(1.0)];
    let root = scroll(&mut graph, Profile::Polygon(square), laws, TAU, 1.0)?;
    let mut turned = Graph::new(Unit::Millimetre);
    let ring = vec![[8.0, -2.0], [12.0, -2.0], [12.0, 2.0], [8.0, 2.0]];
    let revolution = turned.add(Node::Revolution(Revolution::new(ring)))?;
    let reference = grid(&turned, revolution)?;
    let near = check(&grid(&graph, root)?, 16, 5, |v| reference.value_at(v).unwrap_or(f32::NAN))?;
    assert!(near > 1000, "{near} voxels within the band");
    Ok(())
}

/// A square turned a full turn is the revolution from whatever angle it starts, 2π added to
/// the angle being rounded: from 100 angles, some of whose ends come out short of the full
/// turn and some past it, no wall being left inside where they meet.
#[test]
fn a_full_turn_from_any_angle_is_a_revolution() -> Result<(), BoxError> {
    let square = vec![[-2.0, -2.0], [2.0, -2.0], [2.0, 2.0], [-2.0, 2.0]];
    let turned: Vec<_> = square.iter().map(|[x, y]| [x + 10.0, *y]).collect();
    let mut graph = Graph::new(Unit::Millimetre);
    let of = graph.add(Node::Revolution(Revolution::new(turned)))?;
    let want = grid(&graph, of)?;
    let laws = [Law::constant(10.0), Law::constant(1.0)].map(|law| graph.add(Node::Law(law)));
    let [rho, scale] = laws;
    let laws = [rho?, scale?];
    let (mut short, mut past) = (0, 0);
    for k in 1..=100 {
        let from = f64::from(k) * 0.1;
        let to = from + TAU;
        short += usize::from(to - from < TAU);
        past += usize::from(to - from > TAU);
        let angles = [Value::Number(from), Value::Number(to)];
        let profile = Profile::Polygon(square.clone());
        let root = graph.add(Node::Scroll(Scroll::new(profile, laws, 0.0, angles, 1.0)))?;
        check(&grid(&graph, root)?, 16, 6, |v| want.value_at(v).unwrap_or(f32::NAN))
            .map_err(|e| format!("from {from}: {e}"))?;
    }
    assert!(short > 5 && past > 5, "{short} ends short of a full turn, {past} past it");
    Ok(())
}

#[test]
fn a_growing_circle_turned_three_quarters_is_its_field() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)))?;
    let laws = [Law::linear(10.0, 12.5), Law::linear(1.0, 2.5)];
    let range = 1.5 * std::f64::consts::PI;
    let root = scroll(&mut graph, Profile::Curve(circle), laws, range, 1.5)?;
    let field = |[x, y, z]: [f64; 3]| {
        let rho = x.hypot(y);
        let alpha = y.atan2(x).rem_euclid(TAU);
        let (t, plane, excess) = if alpha <= range {
            (alpha / range, rho, -rho * alpha.min(range - alpha).min(FRAC_PI_2).sin())
        } else {
            let (end, start) = (alpha - range, TAU - alpha);
            let (t, beta) = if end <= start { (1.0, end) } else { (0.0, start) };
            let beta = beta.min(FRAC_PI_2);
            (t, rho * beta.cos(), rho * beta.sin())
        };
        let d = (plane - (10.0 + 2.5 * t)).hypot(z) - (1.0 + 1.5 * t);
        if d > 0.0 && excess > 0.0 { d.hypot(excess) } else { d.max(excess) }
    };
    let near = check(&grid(&graph, root)?, 18, 5, |v| {
        clamped(BAND, field(v.map(|i| (f64::from(i) + 0.5) * H)))
    })?;
    assert!(near > 1000, "{near} voxels within the band");
    Ok(())
}

/// The scroll needing L = 3.5 at a voxel of 0.5 and the default band, measured by
/// `spikes/lipschitz scroll-need` (2026-11-05): at L = 1, 390 voxels of this box are wrong.
#[test]
fn a_scroll_needing_a_lipschitz_constant_above_one_is_its_wide_band() -> Result<(), BoxError> {
    let h = 0.5;
    let band = f64::from(Settings::DEFAULT_BAND) * h;
    let make = |lipschitz: f64| -> Result<(Graph, NodeId), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)))?;
        let laws = [Law::linear(10.0, 20.0), Law::linear(1.0, 10.0)];
        let root = scroll(
            &mut graph,
            Profile::Curve(circle),
            laws,
            1.9 * std::f64::consts::PI,
            lipschitz,
        )?;
        Ok((graph, root))
    };
    let (graph, root) = make(4.0)?;
    let got = evaluate(&graph, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?.grid;
    let (wide, wide_root) = make(1.0)?;
    let reference = evaluate(&wide, wide_root, &Settings::new(h, 24)?)?.grid;
    let (mut wrong, mut near) = (Vec::new(), 0);
    for z in -32..32 {
        for y in -72..72 {
            for x in -72..72 {
                let v = [x, y, z];
                let want = f64::from(reference.value_at(v)?).clamp(-band, band);
                if (f64::from(got.value_at(v)?) - want).abs() > 2e-6 {
                    wrong.push(v);
                }
                if want.abs() < band {
                    near += 1;
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} voxels wrong, the first {:?}", wrong.len(), wrong.first());
    assert!(near > 1000, "{near} voxels within the band");
    Ok(())
}

#[test]
fn a_scroll_turns_less_than_a_full_turn_onwards_and_declares_one_or_more() {
    let laws = || [Law::constant(10.0), Law::constant(1.0)];
    let square = || Profile::Polygon(vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]);
    let refused = |to, lipschitz| {
        scroll(&mut Graph::new(Unit::Millimetre), square(), laws(), to, lipschitz).err()
    };
    assert!(matches!(
        refused(0.0, 1.0),
        Some(GraphError::EmptyRange { lower: "from", upper: "to", .. })
    ));
    assert!(matches!(
        refused(TAU + 1e-9, 1.0),
        Some(GraphError::InvalidParameter {
            parameter: "to",
            requirement: Requirement::AtMostATurn,
            ..
        })
    ));
    assert!(matches!(
        refused(1.0, 0.5),
        Some(GraphError::InvalidParameter {
            parameter: "lipschitz",
            requirement: Requirement::AtLeastOne,
            ..
        })
    ));
}

/// The angle to an end counts for a right angle at most (ARCHITECTURE.md §4.1): past the end of a
/// scroll turned little, on the axis' far side, and within one turned much whose circle comes near
/// the axis, where the angle to the nearer end is more; each by the field's closed form and its
/// slope across the axis, no other value there being the same.
#[test]
fn the_angle_to_a_scroll_s_end_counts_for_a_right_angle_at_most() -> Result<(), BoxError> {
    for (centre, range, past) in [(5.0, 0.5, true), (1.2, 5.6, false)] {
        let mut graph = Graph::new(Unit::Millimetre);
        let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)))?;
        let laws = [Law::constant(centre), Law::constant(1.0)];
        let root = scroll(&mut graph, Profile::Curve(circle), laws, range, 1.0)?;
        let p = graph.add(Node::Parameter(Parameter::new("p", 0.0)))?;
        let by = [Value::Scalar(p), Value::Number(0.0), Value::Number(0.0)];
        let root = graph.add(Node::Transform(Transform::new(root).moved(by)))?;
        let mut told = 0;
        for k in 0..60 {
            let alpha = TAU * f64::from(k) / 60.0;
            let end = if alpha <= range {
                alpha.min(range - alpha)
            } else {
                (alpha - range).min(TAU - alpha)
            };
            if (alpha > range) != past || end <= FRAC_PI_2 {
                continue;
            }
            let rho = 0.9 * centre;
            let z = 0.1;
            // At a right angle: on the axis past an end, the axis' distance within.
            let of = |plane: f64| (plane - centre).hypot(z) - 1.0;
            let field = |rho: f64, end: f64| {
                if past {
                    of(rho * end.cos()).hypot(rho * end.sin())
                } else {
                    of(rho).max(-rho * end.sin())
                }
            };
            let want = field(rho, FRAC_PI_2);
            if (field(rho, end) - want).abs() < 0.1 {
                continue;
            }
            let at = [rho * alpha.cos(), rho * alpha.sin(), z];
            let found = sensitivity(&graph, root, &Settings::new(H, 3)?, p, &[at])?;
            let found = found.first().ok_or("no point")?;
            assert!((found.value - want).abs() < 1e-12, "{found:?} instead of {want} at {at:?}");
            // Moved along x, the shape meets the point at a ρ less by the angle's cosine.
            let e = 1e-6;
            let rise = (field(rho + e, FRAC_PI_2) - field(rho - e, FRAC_PI_2)) / (2.0 * e);
            let slope = -alpha.cos() * rise;
            assert!((found.derivative - slope).abs() < 1e-8, "{found:?}, not {slope} at {at:?}");
            told += 1;
        }
        assert!(told > 5, "{told} points told a right angle from more");
    }
    Ok(())
}
