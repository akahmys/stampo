//! The primitives (`stampo_param::primitives`, ARCHITECTURE.md §4.1) against their
//! distances worked out apart from the code (TESTING.md T8): a box's and a torus's by their
//! closed forms, a cone's by the distance in its meridian plane to its section, a polygon
//! mirrored about the axis, found edge by edge.

/// What the tests share.
pub mod common;
use common::clamped;

use common::polygon;

use std::error::Error;

use stampo::{Settings, Unit, evaluate};
use stampo_param::primitives::{cone, cuboid, sphere, torus};
use stampo_param::{Graph, GraphError, NodeId, Requirement};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;

fn settings() -> Result<Settings, BoxError> {
    common::settings(H)
}

fn centre(v: [i32; 3]) -> [f64; 3] {
    common::centre(v, H)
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
                let (got, want) = (grid.value_at(v)?, clamped(BAND, want(centre(v))));
                assert!((got - want).abs() <= 2e-6, "{v:?}: {got} instead of {want}");
                inside += usize::from(want < 0.0);
            }
        }
    }
    Ok(inside)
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

/// A primitive's length not finite, zero or below it is refused by its name, the graph left as
/// it was.
#[test]
fn a_primitive_s_length_is_above_zero() {
    let mut graph = Graph::new(Unit::Millimetre);
    let bad = [
        (-1.0, Requirement::Positive),
        (0.0, Requirement::Positive),
        (f64::NAN, Requirement::Finite),
        (f64::INFINITY, Requirement::Finite),
    ];
    for (v, wanted) in bad {
        let refused = [
            ("size", cuboid(&mut graph, [v, 2.0, 3.0])),
            ("size", cuboid(&mut graph, [1.0, v, 3.0])),
            ("size", cuboid(&mut graph, [1.0, 2.0, v])),
            ("radius", sphere(&mut graph, v)),
            ("major", torus(&mut graph, v, 1.0)),
            ("minor", torus(&mut graph, 5.0, v)),
            ("height", cone(&mut graph, 2.0, 1.0, v)),
        ];
        for (name, found) in refused {
            let named = matches!(&found, Err(GraphError::InvalidParameter {
                parameter, requirement, ..
            }) if *parameter == name && *requirement == wanted);
            assert!(named, "{name} of {v}: {found:?}");
        }
    }
    assert!(graph.is_empty(), "{} nodes left", graph.len());
}
