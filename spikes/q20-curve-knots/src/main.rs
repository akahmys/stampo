//! Q20: does the search along a curve converge, and give the right field, for knots shifted
//! far from zero? The same shapes as `crates/stampino/tests/sphere.rs`'s, their knots
//! shifted by each of `SHIFTS`, evaluated by stampino's own `evaluate` with and without
//! Hermite data, each voxel set against the closed form's distance, each crossing against
//! the closed form's surface and normal. A square's extrusion from a closed curve is set
//! against the same square's extrusion from a polygon, a curve meeting no axis.
//!
//! Each case prints a hash of its grid's frozen bytes, so that two builds of stampino are
//! compared bit for bit by their output alone.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::Instant;

use stampino::brodo::frozen::freeze;
use stampino::brodo::grid::Grid;
use stampino::brodo::tree::Axis;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{Curve, Extrusion, Graph, Node, NodeId, Profile, Revolution};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;
const THIN: f64 = 1.5;
const SHIFTS: [f64; 7] = [0.0, 2.5e5, 3e5, 4.5e5, 6e5, 1e6, 1e7];

fn shifted(polyline: &Curve, shift: f64) -> Curve {
    let knots = polyline.knots().iter().map(|k| k + shift).collect();
    Curve::new(1, knots, polyline.points().to_vec(), polyline.weights().to_vec())
}

/// sphere.rs's cylinder: radius 1.5, z from −5 to 5, a polyline meeting the axis along two
/// spans, its seam on the axis or not.
fn cylinder(seam_on_the_axis: bool, shift: f64) -> Result<(Graph, NodeId), BoxError> {
    let mut points = vec![[0.0, -5.0], [THIN, -5.0], [THIN, 5.0], [0.0, 5.0], [0.0, 0.0]];
    if seam_on_the_axis {
        points.rotate_left(4);
    }
    points.push(points[0]);
    let mut graph = Graph::new();
    let curve = graph.add(Node::Curve(shifted(&Curve::polyline(points), shift)))?;
    let root = graph.add(Node::Revolution(Revolution::of(Profile::Curve(curve))))?;
    Ok((graph, root))
}

fn cylinder_distance(p: [f64; 3]) -> f64 {
    let (dr, dz) = (p[0].hypot(p[1]) - THIN, p[2].abs() - 5.0);
    dr.max(0.0).hypot(dz.max(0.0)) + dr.max(dz).min(0.0)
}

/// A square of side 4 about the origin, from z = −2 to 2, its outline a closed curve.
fn square(shift: f64, as_curve: bool) -> Result<(Graph, NodeId), BoxError> {
    let corners = vec![[-2.0, -2.0], [2.0, -2.0], [2.0, 2.0], [-2.0, 2.0]];
    let mut graph = Graph::new();
    let root = if as_curve {
        let mut closed = corners.clone();
        closed.push(corners[0]);
        let curve = graph.add(Node::Curve(shifted(&Curve::polyline(closed), shift)))?;
        graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(curve), -2.0, 2.0)))?
    } else {
        graph.add(Node::Extrusion(Extrusion::new(corners, -2.0, 2.0)))?
    };
    Ok((graph, root))
}

fn hash(grid: &Grid<f32>) -> Result<u64, BoxError> {
    let mut h = DefaultHasher::new();
    freeze(grid.topology(), grid.field())?.as_bytes().hash(&mut h);
    Ok(h.finish())
}

fn settings(hermite: bool) -> Result<Settings, BoxError> {
    let s = Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?;
    Ok(if hermite { s.with_hermite(Settings::DEFAULT_HERMITE_STEPS)? } else { s })
}

#[expect(clippy::cast_possible_truncation, reason = "the SDF stores f32")]
fn clamped(d: f64) -> f32 {
    d.clamp(-BAND, BAND) as f32
}

/// The cylinder's voxels from −14 to 14 against its distance: (voxels off by more than
/// 2 × 10⁻⁶, the largest difference); and its crossings against its surface and normals:
/// (crossings, off the surface by 10⁻⁵ or more, normals off by more than 10⁻⁶).
fn run_cylinder(seam: bool, shift: f64) -> Result<String, BoxError> {
    let (graph, root) = cylinder(seam, shift)?;
    let sdf = match evaluate(&graph, root, &settings(false)?) {
        Ok(sdf) => sdf,
        Err(e) => return Ok(format!("SDF refused: {e}")),
    };
    let (mut off, mut worst) = (0, 0.0_f32);
    for z in -14..14 {
        for y in -14..14 {
            for x in -14..14 {
                let v = [x, y, z];
                let p = v.map(|i| (f64::from(i) + 0.5) * H);
                let d = (sdf.grid.value_at(v)? - clamped(cylinder_distance(p))).abs();
                off += usize::from(d > 2e-6);
                worst = worst.max(d);
            }
        }
    }
    let grid_hash = hash(&sdf.grid)?;
    let hermite = match evaluate(&graph, root, &settings(true)?) {
        Ok(sdf) => {
            let set = sdf.hermite.ok_or("no Hermite data")?;
            let t = set.topology();
            let (mut count, mut away, mut turned) = (0, 0, 0);
            for n in t.leaf_numbers() {
                for (axis, a) in Axis::ALL.into_iter().enumerate() {
                    for (i, v) in t.leaf_voxels(n)?.enumerate() {
                        let Some(c) = set.crossings().get(n, a, i) else { continue };
                        let mut p = v.map(|k| f64::from(k) * H);
                        p[axis] += f64::from(c.fraction) * H;
                        count += 1;
                        away += usize::from(cylinder_distance(p).abs() >= 1e-5);
                        let rho = p[0].hypot(p[1]);
                        let side = (rho - THIN).abs() < 1e-3;
                        let cap = (p[2].abs() - 5.0).abs() < 1e-3;
                        let want = match (side, cap) {
                            (true, false) => [p[0] / rho, p[1] / rho, 0.0],
                            (false, true) => [0.0, 0.0, p[2].signum()],
                            _ => continue,
                        };
                        let n = c.normal.map(f64::from);
                        let o = n.iter().zip(want).map(|(n, w)| (n - w).abs()).fold(0.0, f64::max);
                        turned += usize::from(o > 1e-6);
                    }
                }
            }
            format!("{count} crossings, {away} off the surface, {turned} normals off")
        }
        Err(e) => format!("Hermite refused: {e}"),
    };
    Ok(format!(
        "{off} voxels off, largest {worst:e}; grid {grid_hash:016x}; {hermite}"
    ))
}

/// The square from a curve against the square from a polygon, every voxel of its grid.
fn run_square(shift: f64) -> Result<String, BoxError> {
    let (graph, root) = square(shift, false)?;
    let polygon = evaluate(&graph, root, &settings(false)?)?.grid;
    let (graph, root) = square(shift, true)?;
    let curve = match evaluate(&graph, root, &settings(false)?) {
        Ok(sdf) => sdf.grid,
        Err(e) => return Ok(format!("SDF refused: {e}")),
    };
    let (mut off, mut worst) = (0, 0.0_f32);
    for z in -10..10 {
        for y in -10..10 {
            for x in -10..10 {
                let d = (curve.value_at([x, y, z])? - polygon.value_at([x, y, z])?).abs();
                off += usize::from(d > 2e-6);
                worst = worst.max(d);
            }
        }
    }
    Ok(format!("{off} voxels off the polygon's, largest {worst:e}; grid {:016x}", hash(&curve)?))
}

fn main() -> Result<(), BoxError> {
    for shift in SHIFTS {
        let ulp = f64::from_bits(shift.to_bits() + 1) - shift;
        println!("shift {shift:e}, its ulp {ulp:e}");
        for seam in [false, true] {
            let start = Instant::now();
            let found = run_cylinder(seam, shift)?;
            let ms = start.elapsed().as_millis();
            println!("  cylinder, seam on the axis {seam}: {found} ({ms} ms)");
        }
        let start = Instant::now();
        let found = run_square(shift)?;
        println!("  square from a curve: {found} ({} ms)", start.elapsed().as_millis());
    }
    Ok(())
}
