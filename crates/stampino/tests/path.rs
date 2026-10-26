//! Curves on a meridional map (ARCHITECTURE.md §4.1) against closed forms worked out by
//! hand (TESTING.md T8), each the line θ = k·m′ on a map whose m′ has one:
//!
//! - on a disc's map, z fixed and ρ = ρ₀·e^{m′}: a logarithmic spiral, whose derivative by
//!   m′ is ρ·e_ρ + k·ρ·e_θ;
//! - on a cylinder's, ρ = R and z = z₀ + R·m′: a helix, whose derivative by m′ is
//!   (−kR sin km′, kR cos km′, R).
//!
//! The line is a polyline from (0, 0) to (L, kL), its parameter t from 0 to 1, so m′ = L·t
//! and every derivative by t is L times that by m′.

use std::error::Error;

use stampino::EvalError;
use stampino::curve::Side;
use stampino::path::Path;
use stampino_param::{Curve, Graph, GraphError, Kind, MeridionalMap, Node, OnMap};

type BoxError = Box<dyn Error + Send + Sync>;

fn close(got: [f64; 3], want: [f64; 3], what: &str) {
    let off = (0..3).map(|i| (got[i] - want[i]).powi(2)).sum::<f64>().sqrt();
    let size = want.iter().map(|c| c * c).sum::<f64>().sqrt().max(1.0);
    assert!(off <= 1e-9 * size, "{what}: {got:?} against {want:?}");
}

fn check(
    meridian: &Curve,
    k: f64,
    want: impl Fn(f64) -> ([f64; 3], [f64; 3]),
) -> Result<(), BoxError> {
    let length = stampino::map::Meridional::new(meridian)?.length();
    let line = Curve::polyline(vec![[0.0, 0.0], [length, k * length]]);
    let path = Path::new(meridian, &line)?;
    for step in 0..=20_u32 {
        let t = f64::from(step) / 20.0;
        let (point, by_m) = want(length * t);
        close(path.point(t)?, point, "point");
        for side in [Side::Before, Side::After] {
            close(path.tangent(t, side)?, by_m.map(|c| length * c), "derivative");
        }
    }
    Ok(())
}

#[test]
fn a_line_on_a_disc_s_map_is_a_logarithmic_spiral() -> Result<(), BoxError> {
    let (rho0, z, k) = (1.5, 2.0, 0.7);
    let disc = Curve::polyline(vec![[rho0, z], [6.0, z]]);
    check(&disc, k, |m: f64| {
        let (rho, theta) = (rho0 * m.exp(), k * m);
        let (s, c) = theta.sin_cos();
        ([rho * c, rho * s, z], [rho * c - k * rho * s, rho * s + k * rho * c, 0.0])
    })
}

#[test]
fn a_line_on_a_cylinder_s_map_is_a_helix() -> Result<(), BoxError> {
    let (r, z0, k) = (2.5, -1.0, -1.3);
    let cylinder = Curve::polyline(vec![[r, z0], [r, 4.0]]);
    check(&cylinder, k, |m: f64| {
        let (s, c) = (k * m).sin_cos();
        ([r * c, r * s, z0 + r * m], [-k * r * s, k * r * c, r])
    })
}

#[test]
fn a_path_takes_a_map_then_a_curve() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let meridian = graph.add(Node::Curve(Curve::polyline(vec![[1.0, 0.0], [3.0, 0.0]])))?;
    let map = graph.add(Node::MeridionalMap(MeridionalMap::new(meridian)))?;
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [1.0, 0.5]])))?;
    let swapped = graph.add(Node::OnMap(OnMap::new(line, map)));
    assert!(
        matches!(
            swapped,
            Err(GraphError::WrongKind { expected: Kind::Map, found: Kind::Curve, .. })
        ),
        "{swapped:?}"
    );
    let path = graph.add(Node::OnMap(OnMap::new(map, line)))?;
    let [x, y, z] = Path::of(&graph, path)?.point(0.0)?;
    assert!((x - 1.0).abs() < 1e-12 && y.abs() < 1e-12 && z.abs() < 1e-12, "{x} {y} {z}");
    let not = Path::of(&graph, map);
    assert!(matches!(not, Err(EvalError::WrongKind { expected: Kind::Path, .. })), "{not:?}");
    Ok(())
}
