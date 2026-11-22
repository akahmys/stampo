//! The source-node field (ARCHITECTURE.md §5.2): each voxel names the shape whose clamped
//! distance, worked out another way (TESTING.md T8), is the smallest; on a tie, the
//! earlier operand; where every distance is clamped to the band's, nothing.
//!
//! Worked out first (2026-10-24) for the union of `union.rs`'s two cylinders over the same
//! box of voxels, comparing f32 clamped distances: 135 556 voxels decided (85 976 the
//! first, 49 580 the second), 355 964 exactly equal, none within 10⁻⁶ but unequal.

use std::error::Error;
use std::f64::consts::TAU;

use brodo::frozen::freeze;
use brodo::topology::Location;
use stampino::{EvalError, Settings, Source, Sourced, Unit, evaluate, evaluate_with_sources};
use stampino_param::{CircularPattern, Cylinder, Extrusion, Graph, Node, NodeId, Union};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;
/// Two clamped distances closer than this, but unequal, may round either way: not checked.
const TIE: f32 = 1e-6;

fn settings() -> Result<Settings, BoxError> {
    Ok(Settings::new(H, Settings::DEFAULT_BAND)?)
}

fn cylinder_distance([x, y, z]: [f64; 3], (r, z0, z1): (f64, f64, f64)) -> f64 {
    let rho = x.hypot(y);
    if rho <= r && (z0..=z1).contains(&z) {
        -(r - rho).min(z - z0).min(z1 - z)
    } else {
        (rho - rho.min(r)).hypot(z - z.clamp(z0, z1))
    }
}

#[expect(clippy::cast_possible_truncation, reason = "the SDF stores f32")]
fn clamped(d: f64) -> f32 {
    d.clamp(-BAND, BAND) as f32
}

fn centre(v: [i32; 3]) -> [f64; 3] {
    v.map(|i| (f64::from(i) + 0.5) * H)
}

/// The shape a voxel's clamped distances choose: the first of the smallest, or none if two
/// unequal ones are too close to tell.
fn chosen(distances: &[f32]) -> Option<usize> {
    let (mut best, mut at) = (f32::INFINITY, 0);
    for (k, d) in distances.iter().enumerate() {
        if *d < best {
            (best, at) = (*d, k);
        }
    }
    let close = distances.iter().any(|d| d.to_bits() != best.to_bits() && (d - best).abs() < TIE);
    (!close).then_some(at)
}

fn check(
    sourced: &Sourced,
    shapes: &[Source],
    distances: impl Fn([f64; 3]) -> Vec<f32>,
    box_: [std::ops::Range<i32>; 3],
) -> Result<usize, BoxError> {
    let [xs, ys, zs] = box_;
    let mut decided = 0;
    for z in zs {
        for y in ys.clone() {
            for x in xs.clone() {
                let v = [x, y, z];
                let got = sourced.source_at(v)?;
                let distances = distances(centre(v));
                let beyond = distances.iter().all(|d| f64::from(*d) >= BAND);
                if beyond || matches!(sourced.sdf.grid.topology().locate(v), Location::Background) {
                    assert_eq!(got, Source::Beyond, "{v:?}");
                    continue;
                }
                if let Some(k) = chosen(&distances) {
                    assert_eq!(Some(&got), shapes.get(k), "{v:?}");
                    decided += 1;
                }
            }
        }
    }
    Ok(decided)
}

#[test]
fn a_union_names_its_nearer_operand_and_the_first_on_a_tie() -> Result<(), BoxError> {
    let (a, b) = ((10.0, -14.0, 14.0), (8.0, 0.0, 34.0));
    let mut graph = Graph::new(Unit::Millimetre);
    let na = graph.add(Node::Cylinder(Cylinder::new(a.0, a.1, a.2)))?;
    let nb = graph.add(Node::Cylinder(Cylinder::new(b.0, b.1, b.2)))?;
    let root = graph.add(Node::Union(Union::new(vec![na, nb])))?;
    let sourced = evaluate_with_sources(&graph, root, &settings()?)?;
    let shapes = [Source::Shape { node: na, angle: 0.0 }, Source::Shape { node: nb, angle: 0.0 }];
    let distances = |p| vec![clamped(cylinder_distance(p, a)), clamped(cylinder_distance(p, b))];
    let decided = check(&sourced, &shapes, distances, [-32..32, -32..32, -40..80])?;
    assert!(decided > 100_000, "{decided} voxels decided");
    Ok(())
}

#[test]
fn a_pattern_names_each_copy_by_its_angle() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let profile = vec![[4.0, 1.0], [12.0, 1.0], [12.0, 3.0], [4.0, 3.0]];
    let blade = graph.add(Node::Extrusion(Extrusion::new(profile, 0.0, 10.0)))?;
    let root = graph.add(Node::CircularPattern(CircularPattern::new(blade, 5)))?;
    let sourced = evaluate_with_sources(&graph, root, &settings()?)?;
    let angles: Vec<f64> = (0..5_u32).map(|k| 0.0 + TAU * f64::from(k) / 5.0).collect();
    let shapes: Vec<Source> =
        angles.iter().map(|a| Source::Shape { node: blade, angle: *a }).collect();
    let distances = |[x, y, z]: [f64; 3]| -> Vec<f32> {
        angles
            .iter()
            .map(|a| {
                let (s, c) = a.sin_cos();
                let [u, w] = [c * x + s * y, c * y - s * x];
                let q = [(u - 8.0).abs() - 4.0, (w - 2.0).abs() - 1.0, (z - 5.0).abs() - 5.0];
                let out = q.iter().map(|e| e.max(0.0).powi(2)).sum::<f64>().sqrt();
                clamped(out + q[0].max(q[1]).max(q[2]).min(0.0))
            })
            .collect()
    };
    let decided = check(&sourced, &shapes, distances, [-34..34, -34..34, -8..28])?;
    assert!(decided > 1000, "{decided} voxels decided");
    Ok(())
}

#[test]
fn keeping_sources_leaves_the_sdf_as_it_is() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let a = graph.add(Node::Cylinder(Cylinder::new(10.0, -14.0, 14.0)))?;
    let b = graph.add(Node::Cylinder(Cylinder::new(8.0, 0.0, 34.0)))?;
    let u = graph.add(Node::Union(Union::new(vec![a, b])))?;
    let root = graph.add(Node::CircularPattern(CircularPattern::new(u, 3)))?;
    let plain = evaluate(&graph, root, &settings()?)?;
    let sourced = evaluate_with_sources(&graph, root, &settings()?)?;
    let bytes = |g: &brodo::grid::Grid<f32>| -> Result<Vec<u8>, BoxError> {
        Ok(freeze(g.topology(), g.field())?.as_bytes().to_vec())
    };
    assert!(bytes(&plain.grid)? == bytes(&sourced.sdf.grid)?);
    assert_eq!(plain.meta, sourced.sdf.meta);
    Ok(())
}

#[test]
fn sources_are_the_same_at_any_thread_count() -> Result<(), BoxError> {
    let sources = |threads: usize| -> Result<Vec<Source>, BoxError> {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build()?;
        pool.install(|| -> Result<Vec<Source>, BoxError> {
            let mut graph = Graph::new(Unit::Millimetre);
            let a = graph.add(Node::Cylinder(Cylinder::new(10.0, -14.0, 14.0)))?;
            let b = graph.add(Node::Cylinder(Cylinder::new(8.0, 0.0, 34.0)))?;
            let root: NodeId = graph.add(Node::Union(Union::new(vec![a, b])))?;
            let sourced = evaluate_with_sources(&graph, root, &settings()?)?;
            let mut out = Vec::new();
            for z in (-40..80).step_by(3) {
                for y in (-32..32).step_by(3) {
                    for x in (-32..32).step_by(3) {
                        out.push(sourced.source_at([x, y, z])?);
                    }
                }
            }
            Ok(out)
        })
    };
    assert_eq!(sources(1)?, sources(8)?);
    Ok(())
}

/// An SDF put in a `Sourced` in place of the one its sources were made with leaves a voxel
/// within its band whose sources name nothing: `SourcesApart`, not a source. The voxel
/// (8, 0, 0) lies 3 mm from the cylinder of radius 1, past its band of 1.5 mm, and is
/// within the band of the cylinder of radius 4.
#[test]
fn an_sdf_not_its_sources_is_refused() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let small = graph.add(Node::Cylinder(Cylinder::new(1.0, -1.0, 1.0)))?;
    let large = graph.add(Node::Cylinder(Cylinder::new(4.0, -1.0, 1.0)))?;
    let mut sourced = evaluate_with_sources(&graph, small, &settings()?)?;
    let v = [8, 0, 0];
    assert_eq!(sourced.source_at(v)?, Source::Beyond);
    sourced.sdf = evaluate(&graph, large, &settings()?)?;
    let value = sourced.sdf.grid.value_at(v)?;
    assert!(value.abs() < 1.0, "the voxel lies {value} from the large cylinder");
    let refused = sourced.source_at(v);
    assert!(matches!(refused, Err(EvalError::SourcesApart)), "{refused:?}");
    let placed = sourced.placement_at(v);
    assert!(matches!(placed, Err(EvalError::SourcesApart)), "{placed:?}");
    Ok(())
}
