//! The cylinder's narrow-band SDF against a reference distance worked out another way, and
//! the length of its gradient (ARCHITECTURE.md §8).

use brodo::grid::Grid;
use stampo::{EvalError, Settings, evaluate};
use stampo_param::{Cylinder, Graph, GraphError, Node};

/// A voxel size other than 1, so that world and voxel units differ.
const H: f64 = 0.5;
/// 20 voxels, from z = −12 to 28 voxels: the ends lie off the leaves' boundaries, and the
/// inside is deep enough for regions to be tiles, φ ≤ −(3 + 3.5√3) voxels at their centres.
const RADIUS: f64 = 10.0;
const Z_MIN: f64 = -6.0;
const Z_MAX: f64 = 14.0;

/// Between a value and the reference, both clamped and rounded to f32: a few f32 ulps at
/// the band's largest value, 1.5.
const VALUE_TOLERANCE: f32 = 1e-6;
/// Central differences of the radial distance err by the order of (h/ρ)², ρ at least 9
/// (18 voxels) where the gradient is checked: (0.5/9)².
const GRADIENT_TOLERANCE: f64 = 1.0 / 324.0;

fn settings() -> Result<Settings, EvalError> {
    Settings::new(H, Settings::DEFAULT_BAND)
}

fn grid() -> Result<Grid<f32>, EvalError> {
    let mut graph = Graph::new();
    let root = graph.add(Node::Cylinder(Cylinder::new(RADIUS, Z_MIN, Z_MAX)))?;
    evaluate(&graph, root, &settings()?)
}

/// The signed distance by the nearest point of the rectangle [0, R] × [z_min, z_max] in
/// the (ρ, z) half-plane, and inside by the nearest of its three faces: not the max / min
/// form the evaluator uses.
fn reference(p: [f64; 3]) -> f64 {
    let rho = p[0].hypot(p[1]);
    let z = p[2];
    if rho <= RADIUS && (Z_MIN..=Z_MAX).contains(&z) {
        -(RADIUS - rho).min(z - Z_MIN).min(Z_MAX - z)
    } else {
        let nearest = (rho.min(RADIUS), z.clamp(Z_MIN, Z_MAX));
        (rho - nearest.0).hypot(z - nearest.1)
    }
}

fn centre(v: [i32; 3]) -> [f64; 3] {
    v.map(|i| (f64::from(i) + 0.5) * H)
}

/// Every voxel of a box at least 8 voxels larger than the band's, each side.
fn voxels() -> impl Iterator<Item = [i32; 3]> {
    (-40..40).flat_map(|z| (-40..40).flat_map(move |y| (-40..40).map(move |x| [x, y, z])))
}

#[test]
fn every_voxel_is_the_clamped_reference_distance() -> Result<(), EvalError> {
    let grid = grid()?;
    let band = f64::from(Settings::DEFAULT_BAND) * H;
    for v in voxels() {
        #[expect(clippy::cast_possible_truncation, reason = "the reference, rounded to f32")]
        let want = reference(centre(v)).clamp(-band, band) as f32;
        let got = grid.value_at(v)?;
        assert!((got - want).abs() <= VALUE_TOLERANCE, "{v:?}: {got} instead of {want}");
    }
    let t = grid.topology();
    assert!(t.tile_count() > 0, "the inside holds tiles");
    assert!(t.leaf_count() > 0, "the band holds leaves");
    Ok(())
}

#[test]
fn the_gradient_has_length_one_near_the_side() -> Result<(), EvalError> {
    let grid = grid()?;
    let value = |v: [i32; 3]| grid.value_at(v).map(f64::from);
    let mut checked = 0;
    for v in voxels() {
        let [x, y, z] = centre(v);
        // Within 2 voxels of the side, at least 3 below the band's edge and the ends'.
        let near_side = (x.hypot(y) - RADIUS).abs() < 2.0 * H;
        let away_from_ends = (z - 0.5 * (Z_MIN + Z_MAX)).abs() < 6.0;
        if !(near_side && away_from_ends) {
            continue;
        }
        let mut squared = 0.0;
        for axis in 0..3 {
            let (mut up, mut down) = (v, v);
            up[axis] += 1;
            down[axis] -= 1;
            let d = (value(up)? - value(down)?) / (2.0 * H);
            squared += d * d;
        }
        let length = f64::sqrt(squared);
        assert!((length - 1.0).abs() <= GRADIENT_TOLERANCE, "{v:?}: |∇φ| = {length}");
        checked += 1;
    }
    assert!(checked > 0, "some voxels were checked");
    Ok(())
}

#[test]
fn an_unknown_root_is_the_graphs_error() -> Result<(), EvalError> {
    let mut other = Graph::new();
    let root = other.add(Node::Cylinder(Cylinder::new(RADIUS, Z_MIN, Z_MAX)))?;
    let refused = evaluate(&Graph::new(), root, &settings()?);
    assert!(
        matches!(refused, Err(EvalError::Graph(GraphError::UnknownNode(id))) if id == root),
        "{refused:?}"
    );
    Ok(())
}
