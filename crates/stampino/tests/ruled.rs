//! The ruled surface's nearest point (ARCHITECTURE.md §4.1) against references worked out
//! another way (TESTING.md T8). Both surfaces span two paths on discs' maps at z = 0 and
//! z = 3, each disc's ρ running from 1.5 to 6, so ρ = 1.5·e^{m′}:
//!
//! - the line θ = 0 on each: a rectangle, x from 1.5 to 6 and z from 0 to 3 at y = 0, whose
//!   nearest point is p's coordinates clamped to it;
//! - the line θ = k·m′ on each: a logarithmic spiral swept along z, whose nearest point is
//!   the spiral's nearest in the plane, found on its closed form ρ = 1.5·e^{m′}, θ = k·m′
//!   by dense samples and golden-section search, with z clamped to [0, 3].

use std::error::Error;

use stampino::curve::Search;
use stampino::path::Path;
use stampino::surface::Ruled;
use stampino_param::{Curve, Graph, GraphError, Kind, Node, Ruled as RuledNode, Unit};

type BoxError = Box<dyn Error + Send + Sync>;

const RHO0: f64 = 1.5;
const HEIGHT: f64 = 3.0;
/// A distance's error: the search's bracket, squared, far below this.
const DISTANCE: f64 = 1e-9;

fn discs() -> [Curve; 2] {
    [0.0, HEIGHT].map(|z| Curve::polyline(vec![[RHO0, z], [6.0, z]]))
}

fn line(k: f64) -> Curve {
    let length = (6.0_f64 / RHO0).ln();
    Curve::polyline(vec![[0.0, 0.0], [length, k * length]])
}

fn grid(lo: [f64; 3], hi: [f64; 3], n: u32) -> Vec<[f64; 3]> {
    let at = |i: usize, k: u32| lo[i] + (hi[i] - lo[i]) * f64::from(k) / f64::from(n - 1);
    let mut out = Vec::new();
    for a in 0..n {
        for b in 0..n {
            for c in 0..n {
                out.push([at(0, a), at(1, b), at(2, c)]);
            }
        }
    }
    out
}

#[test]
fn a_rectangle_s_nearest_point_is_the_point_clamped_to_it() -> Result<(), BoxError> {
    let [low, high] = discs();
    let flat = line(0.0);
    let surface = Ruled::new(Path::new(&low, &flat)?, Path::new(&high, &flat)?);
    for p in grid([-1.0, -2.0, -2.0], [9.0, 2.0, 5.0], 5) {
        let q = [p[0].clamp(RHO0, 6.0), 0.0, p[2].clamp(0.0, HEIGHT)];
        let want = (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f64>().sqrt();
        let near = surface.nearest(p, &Search::DEFAULT)?;
        assert!((near.distance - want).abs() < DISTANCE, "{p:?}: {} against {want}", near.distance);
        let off = (0..3).map(|i| (near.point[i] - q[i]).powi(2)).sum::<f64>().sqrt();
        assert!(off < 1e-6, "{p:?}: {:?} against {q:?}", near.point);
    }
    Ok(())
}

/// The distance in the plane from (x, y) to the spiral ρ = 1.5·e^{m}, θ = k·m, m in [0, L].
fn spiral_distance(x: f64, y: f64, k: f64) -> f64 {
    let length = (6.0_f64 / RHO0).ln();
    let squared = |m: f64| {
        let (s, c) = (k * m).sin_cos();
        let rho = RHO0 * m.exp();
        (x - rho * c).powi(2) + (y - rho * s).powi(2)
    };
    let n = 4000_u32;
    let best =
        (0..=n).map(|i| length * f64::from(i) / f64::from(n)).fold((0.0, f64::INFINITY), |b, m| {
            let e = squared(m);
            if e < b.1 { (m, e) } else { b }
        });
    let step = length / f64::from(n);
    let (mut a, mut b) = ((best.0 - step).max(0.0), (best.0 + step).min(length));
    for _ in 0..200 {
        let (c, d) = (b - 0.618_033_988_749_895 * (b - a), a + 0.618_033_988_749_895 * (b - a));
        if squared(c) <= squared(d) { b = d } else { a = c }
    }
    squared(0.5 * (a + b)).min(best.1).sqrt()
}

#[test]
fn a_spiral_sheet_s_nearest_point_is_its_spiral_s_and_its_height() -> Result<(), BoxError> {
    let k = 0.7;
    let [low, high] = discs();
    let spiral = line(k);
    let surface = Ruled::new(Path::new(&low, &spiral)?, Path::new(&high, &spiral)?);
    for p in grid([-7.0, -7.0, -1.0], [7.0, 7.0, 4.0], 6) {
        let dz = p[2] - p[2].clamp(0.0, HEIGHT);
        let want = spiral_distance(p[0], p[1], k).hypot(dz);
        let near = surface.nearest(p, &Search::DEFAULT)?;
        assert!((near.distance - want).abs() < DISTANCE, "{p:?}: {} against {want}", near.distance);
    }
    Ok(())
}

#[test]
fn a_ruled_surface_takes_paths() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let curve = graph.add(Node::Curve(Curve::polyline(vec![[1.0, 0.0], [2.0, 0.0]])))?;
    let refused = graph.add(Node::Ruled(RuledNode::new(curve, curve)));
    assert!(
        matches!(
            refused,
            Err(GraphError::WrongKind { expected: Kind::Path, found: Kind::Curve, .. })
        ),
        "{refused:?}"
    );
    Ok(())
}
