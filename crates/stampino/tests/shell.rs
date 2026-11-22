//! Shells (ARCHITECTURE.md §5.1, ADR-0036) against the exact wall worked out by its closed
//! form (TESTING.md T8), at every voxel of a box holding the solid and the band past it,
//! background and tiles included: max(e, −e − t), e the solid's exact signed distance and t
//! the wall's thickness, clamped to the band.
//!
//! - **An L made as the union of two boxes**, 10 by 3 each, 8 high, hollowed to a wall of 1
//!   at a voxel of 0.25: its exact distance is the L's as one polygon, since inside the
//!   union φ = min(a, b) is shallower than the depth. Every value lies within 0.09 of the
//!   exact one: the surface's mesh cuts its sharp edges, 0.0884 off at most as this test was
//!   planned (2026-11-09, a probe meshing the same union), and the shell taken from φ
//!   instead, max(φ, −φ − t), is 0.4660 off there, the fixture holding voxels where it is
//!   past the tolerance.
//! - **A cylinder** of radius 8, 16 high, hollowed to 1, and the same as a cylinder of half
//!   its size hollowed to a half, scaled by 2: the thickness is scaled with its placement.
//! - **The topology.** A voxel in a tile is inside past the band, one in the background
//!   outside past it. Each solid has a cavity, voxels inside it above zero.

use std::error::Error;

use brodo::grid::Grid;
use brodo::topology::Location;
use stampino::{EvalError, Settings, Source, Unit, evaluate, evaluate_with_sources};
use stampino_param::{Cylinder, Extrusion, Graph, Node, NodeId, Shell, Transform, Union};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.25;
const BAND: f64 = 3.0 * H;
/// The most the mesh's cut edges put a value off, 0.0884 when planned, and a little more.
const TOLERANCE: f64 = 0.09;

fn settings() -> Result<Settings, BoxError> {
    Ok(Settings::new(H, Settings::DEFAULT_BAND)?)
}

fn centre(v: [i32; 3]) -> [f64; 3] {
    v.map(|i| (f64::from(i) + 0.5) * H)
}

/// The signed distance in the plane to the closed polygon `vertices`, negative inside.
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

/// A plane distance `d` extruded from z0 to z1.
fn extruded(d: f64, z: f64, (z0, z1): (f64, f64)) -> f64 {
    let q = [d, (z - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0)];
    q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0)
}

const ELL: [[f64; 2]; 6] =
    [[0.0, 0.0], [10.0, 0.0], [10.0, 3.0], [3.0, 3.0], [3.0, 10.0], [0.0, 10.0]];
const ARM_X: [[f64; 2]; 4] = [[0.0, 0.0], [10.0, 0.0], [10.0, 3.0], [0.0, 3.0]];
const ARM_Y: [[f64; 2]; 4] = [[0.0, 0.0], [3.0, 0.0], [3.0, 10.0], [0.0, 10.0]];
const HEIGHT: (f64, f64) = (0.0, 8.0);

fn wall(e: f64, t: f64) -> f64 {
    e.max(-e - t)
}

/// Every voxel from `lo` to `hi` (cells of H) against `exact`: its value within the
/// tolerance, its place in the topology by the exact value. How many voxels lie in the
/// cavity, inside the solid with a value above zero, is returned, and how many of them in
/// the background.
fn check(
    grid: &Grid<f32>,
    (lo, hi): ([i32; 3], [i32; 3]),
    exact: impl Fn([f64; 3]) -> (f64, f64),
    name: &str,
) -> Result<(u32, u32), BoxError> {
    let (mut cavity, mut deep) = (0, 0);
    for z in lo[2]..hi[2] {
        for y in lo[1]..hi[1] {
            for x in lo[0]..hi[0] {
                let v = [x, y, z];
                let (solid, shell) = exact(centre(v));
                let wanted = shell.clamp(-BAND, BAND);
                let got = f64::from(grid.value_at(v)?);
                assert!(
                    (got - wanted).abs() <= TOLERANCE,
                    "{name} {v:?}: {got} instead of {wanted}"
                );
                match grid.topology().locate(v) {
                    Location::Leaf(_) => {}
                    Location::Tile(..) => {
                        assert!(wanted <= -BAND + TOLERANCE, "{name} {v:?}: a tile");
                    }
                    Location::Background => {
                        assert!(wanted >= BAND - TOLERANCE, "{name} {v:?}: the background");
                    }
                }
                if solid < 0.0 && got > 0.0 {
                    cavity += 1;
                    if let Location::Background = grid.topology().locate(v) {
                        deep += 1;
                    }
                }
            }
        }
    }
    Ok((cavity, deep))
}

fn extrusion(graph: &mut Graph, polygon: &[[f64; 2]]) -> Result<NodeId, BoxError> {
    Ok(graph.add(Node::Extrusion(Extrusion::new(polygon.to_vec(), HEIGHT.0, HEIGHT.1)))?)
}

#[test]
fn a_shell_of_a_union_is_as_thick_as_asked_at_its_seam() -> Result<(), BoxError> {
    let t = 1.0;
    let mut graph = Graph::new(Unit::Millimetre);
    let (x, y) = (extrusion(&mut graph, &ARM_X)?, extrusion(&mut graph, &ARM_Y)?);
    let union = graph.add(Node::Union(Union::new(vec![x, y])))?;
    let root = graph.add(Node::Shell(Shell::new(union, t)))?;
    let grid = evaluate(&graph, root, &settings()?)?.grid;
    let exact = |p: [f64; 3]| {
        let e = extruded(polygon([p[0], p[1]], &ELL), p[2], HEIGHT);
        (e, wall(e, t))
    };
    let (cavity, _) = check(&grid, ([-8, -8, -8], [48, 48, 40]), exact, "union")?;
    assert!(cavity > 0, "no cavity");
    // The shell from φ is past the tolerance at the seam: the fixture tells the two apart.
    let mut seam = 0;
    for z in -8..40 {
        for y in -8..48 {
            for x in -8..48 {
                let p = centre([x, y, z]);
                let a = extruded(polygon([p[0], p[1]], &ARM_X), p[2], HEIGHT);
                let b = extruded(polygon([p[0], p[1]], &ARM_Y), p[2], HEIGHT);
                let (from_phi, e) = (wall(a.min(b), t), exact(p).0);
                let gap = (from_phi.clamp(-BAND, BAND) - wall(e, t).clamp(-BAND, BAND)).abs();
                if gap > TOLERANCE {
                    seam += 1;
                }
            }
        }
    }
    assert!(seam > 0, "no voxel where the shell from φ is past the tolerance");
    Ok(())
}

fn cylinder_distance(p: [f64; 3], r: f64, height: f64) -> f64 {
    extruded(p[0].hypot(p[1]) - r, p[2], (0.0, height))
}

#[test]
fn a_shell_of_a_cylinder_and_of_one_scaled() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(8.0, 0.0, 16.0)))?;
    let shell = graph.add(Node::Shell(Shell::new(cylinder, 1.0)))?;
    let half = graph.add(Node::Cylinder(Cylinder::new(4.0, 0.0, 8.0)))?;
    let thin = graph.add(Node::Shell(Shell::new(half, 0.5)))?;
    let scaled = graph.add(Node::Transform(Transform::new(thin).scaled(2.0)))?;
    let exact = |p: [f64; 3]| {
        let e = cylinder_distance(p, 8.0, 16.0);
        (e, wall(e, 1.0))
    };
    for (root, name) in [(shell, "cylinder"), (scaled, "scaled")] {
        let grid = evaluate(&graph, root, &settings()?)?.grid;
        let (cavity, deep) = check(&grid, ([-40, -40, -8], [40, 40, 72]), exact, name)?;
        // The cylinder is deep enough that tiles of it lie farther in than the inner
        // surface reaches: the cavity has voxels in the background.
        assert!(cavity > 0 && deep > 0, "{name}: {cavity} voxels in the cavity, {deep} deep");
    }
    Ok(())
}

/// The outer surface's voxels are the cylinder's, the inner surface's the shell's own.
#[test]
fn a_shell_s_inner_surface_is_its_own_source() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
    let root = graph.add(Node::Shell(Shell::new(cylinder, 1.0)))?;
    let sourced = evaluate_with_sources(&graph, root, &settings()?)?;
    let (mut outer, mut inner) = (0, 0);
    for z in -8..48 {
        for y in -28..28 {
            for x in -28..28 {
                let v = [x, y, z];
                let Source::Shape { node, .. } = sourced.source_at(v)? else { continue };
                let e = cylinder_distance(centre(v), 5.0, 10.0);
                if (e + 0.5).abs() < 2.0 * TOLERANCE {
                    continue;
                }
                let want = if e > -0.5 { cylinder } else { root };
                assert_eq!(node, want, "{v:?}: the source, at {e}");
                if want == root {
                    inner += 1;
                } else {
                    outer += 1;
                }
            }
        }
    }
    assert!(outer > 0 && inner > 0, "{outer} voxels of the outer surface, {inner} of the inner");
    Ok(())
}

/// A shell's Hermite data is made (`tests/hermite_shell.rs` checks it), and asking for it
/// leaves the SDF as it is, bit for bit at every voxel (ADR-0036).
#[test]
fn asking_for_a_shell_s_hermite_data_leaves_its_sdf() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
    let root = graph.add(Node::Shell(Shell::new(cylinder, 1.0)))?;
    let plain = evaluate(&graph, root, &settings()?)?;
    let asked = evaluate(&graph, root, &settings()?.with_hermite(160)?)?;
    assert!(asked.hermite.is_some(), "no Hermite data");
    for z in -8..48 {
        for y in -28..28 {
            for x in -28..28 {
                let (a, b) = (plain.grid.value_at([x, y, z])?, asked.grid.value_at([x, y, z])?);
                assert_eq!(a.to_bits(), b.to_bits(), "{:?}: {b} instead of {a}", [x, y, z]);
            }
        }
    }
    Ok(())
}

/// The inner surface's regions are counted against the budget before anything is
/// allocated: a budget the cylinder alone fits is refused for its shell.
#[test]
fn a_shell_counts_against_the_budget() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
    let root = graph.add(Node::Shell(Shell::new(cylinder, 1.0)))?;
    let refused = evaluate(&graph, cylinder, &settings()?.with_max_regions(1)?);
    let Err(EvalError::OverBudget { regions, .. }) = refused else {
        return Err(format!("the cylinder within one region: {refused:?}").into());
    };
    let fits = settings()?.with_max_regions(regions)?;
    evaluate(&graph, cylinder, &fits)?;
    let refused = evaluate(&graph, root, &fits);
    assert!(
        matches!(refused, Err(EvalError::OverBudget { .. })),
        "the shell within the cylinder's budget: {refused:?}"
    );
    Ok(())
}
