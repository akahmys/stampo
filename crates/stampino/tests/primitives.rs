//! The primitives (`stampino_param::primitives`, ARCHITECTURE.md §4.1) against their
//! distances worked out apart from the code (TESTING.md T8): a box's and a torus's by their
//! closed forms, a cone's by the distance in its meridian plane to its section, a polygon
//! mirrored about the axis, found edge by edge.

use std::error::Error;

use stampino::{Settings, Unit, evaluate};
use stampino_param::primitives::{cone, cuboid, torus};
use stampino_param::{Graph, NodeId};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;

fn settings() -> Result<Settings, BoxError> {
    Ok(Settings::new(H, Settings::DEFAULT_BAND)?)
}

fn centre(v: [i32; 3]) -> [f64; 3] {
    v.map(|i| (f64::from(i) + 0.5) * H)
}

#[expect(clippy::cast_possible_truncation, reason = "the SDF stores f32")]
fn clamped(d: f64) -> f32 {
    d.clamp(-BAND, BAND) as f32
}

/// The grid of `root` against `want` at every voxel from `lo` to `hi`, within 2 × 10⁻⁶
/// (tests/difference.rs's): the voxels inside. A shape a voxel off its place, or of a size
/// off by a voxel, differs from `want` by a voxel's 0.5 at its surface, far past the bound.
fn compare(
    graph: &Graph,
    root: NodeId,
    want: impl Fn([f64; 3]) -> f64,
    [lo, hi]: [[i32; 3]; 2],
) -> Result<usize, BoxError> {
    let grid = evaluate(graph, root, &settings()?)?.grid;
    let mut inside = 0;
    for z in lo[2]..hi[2] {
        for y in lo[1]..hi[1] {
            for x in lo[0]..hi[0] {
                let v = [x, y, z];
                let (got, want) = (grid.value_at(v)?, clamped(want(centre(v))));
                assert!((got - want).abs() <= 2e-6, "{v:?}: {got} instead of {want}");
                inside += usize::from(want < 0.0);
            }
        }
    }
    Ok(inside)
}

/// The signed distance in the plane to the closed polygon `vertices`, negative inside: the
/// nearest of its edges, the sign by the crossings of a ray along +x.
fn polygon(p: [f64; 2], vertices: &[[f64; 2]]) -> f64 {
    let (mut nearest, mut inside) = (f64::INFINITY, false);
    for (k, a) in vertices.iter().enumerate() {
        let b = vertices[(k + 1) % vertices.len()];
        let (e, w) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0.0, 1.0);
        nearest = nearest.min((w[0] - t * e[0]).hypot(w[1] - t * e[1]));
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * e[0] {
            inside = !inside;
        }
    }
    if inside { -nearest } else { nearest }
}

/// A box of 8 × 6 × 4 about the origin.
#[test]
fn a_cuboid_is_its_box() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = cuboid(&mut graph, [8.0, 6.0, 4.0])?;
    let want = |[x, y, z]: [f64; 3]| {
        let q = [x.abs() - 4.0, y.abs() - 3.0, z.abs() - 2.0];
        let outside = q.iter().map(|e| e.max(0.0).powi(2)).sum::<f64>().sqrt();
        outside + q[0].max(q[1]).max(q[2]).min(0.0)
    };
    let inside = compare(&graph, root, want, [[-14, -12, -10], [14, 12, 10]])?;
    assert!(inside > 1000, "{inside} voxels inside");
    Ok(())
}

/// A torus about z, its tube of radius 2 about the circle of radius 6: the distance from
/// that circle, less 2.
#[test]
fn a_torus_is_its_tube() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = torus(&mut graph, 6.0, 2.0)?;
    let want = |[x, y, z]: [f64; 3]| (x.hypot(y) - 6.0).hypot(z) - 2.0;
    let inside = compare(&graph, root, want, [[-22, -22, -8], [22, 22, 8]])?;
    assert!(inside > 1000, "{inside} voxels inside");
    Ok(())
}

/// A frustum of radius 4 at z = 0 and 2 at 6, and a cone of radius 4 to its apex at 6: the
/// distance in the plane through the axis to their sections, the trapezoid and the
/// triangle mirrored about it.
#[test]
fn a_cone_is_its_section_turned() -> Result<(), BoxError> {
    let sections: [(f64, &[[f64; 2]]); 2] = [
        (2.0, &[[-4.0, 0.0], [4.0, 0.0], [2.0, 6.0], [-2.0, 6.0]]),
        (0.0, &[[-4.0, 0.0], [4.0, 0.0], [0.0, 6.0]]),
    ];
    for (top, section) in sections {
        let mut graph = Graph::new(Unit::Millimetre);
        let root = cone(&mut graph, 4.0, top, 6.0)?;
        let want = |[x, y, z]: [f64; 3]| polygon([x.hypot(y), z], section);
        let inside = compare(&graph, root, want, [[-14, -14, -6], [14, 14, 18]])?;
        assert!(inside > 500, "top {top}: {inside} voxels inside");
    }
    Ok(())
}

/// A torus whose tube meets the axis, and a cone of no radius, are refused by the graph, as
/// their nodes would be.
#[test]
fn primitives_out_of_shape_are_refused() {
    let mut graph = Graph::new(Unit::Millimetre);
    assert!(torus(&mut graph, 2.0, 2.0).is_err(), "a tube meeting the axis");
    assert!(cone(&mut graph, 0.0, 0.0, 6.0).is_err(), "a cone of no radius");
    assert!(cuboid(&mut graph, [8.0, 0.0, 4.0]).is_err(), "a box of no width");
}
