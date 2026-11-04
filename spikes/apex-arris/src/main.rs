//! The cone's apex spike (ROADMAP.md §1, Next): does arris write a revolution leaving the
//! z axis at a cone's apex, which stampino-brep refuses (`ProfileProblem::Apex`), as one
//! valid solid?
//!
//! `apex-arris <case> [n]`: the case's polygon in (ρ, z), wound clockwise as stampino-brep
//! winds it, turned a full turn about z by `arris::ops::revolve` as `revolution.rs` turns
//! it, its check at `Level::Fast` and `Level::Full`, its volume by arris against the exact,
//! and `target/step/<case>.stp` written by arris for `check.tcl`. Cases: `a`, a cone, its
//! apex up; `b`, a double cone; `c`, a cone under a cylinder, its apex down; `d`, a quarter
//! circle's `n` edges from (1, 0) to the apex (0, 1), each a cone; `e`, `d`'s control, its
//! last edge flat to the axis in place of the apex, as stampino-brep builds today.

use std::error::Error;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::time::Instant;

use arris::check::{Level, check};
use arris::geom::{Profile as Sketch, ProfileLoop, ProfileSegment};
use arris::math::{Axis, Control, Frame, Point2, Point3, Vec3};
use arris::ops::measure::mass_properties;
use arris::topo::Model;

type BoxError = Box<dyn Error>;

/// The case's polygon and its exact volume.
fn case(name: &str, n: usize) -> Result<(Vec<[f64; 2]>, f64), BoxError> {
    Ok(match name {
        "a" => (vec![[0.0, 0.0], [1.0, 0.0], [0.0, 2.0]], TAU / 3.0),
        "b" => (vec![[0.0, -1.0], [1.0, 0.0], [0.0, 1.0]], TAU / 3.0),
        "c" => (vec![[0.0, 0.0], [1.0, 1.0], [1.0, 2.0], [0.0, 2.0]], 4.0 * PI / 3.0),
        "d" | "e" => {
            // The polygon's turn: the sum of its edges' cones' frusta, each by Pappus.
            let mut points = vec![[0.0, 0.0]];
            points.extend((0..n).map(|k| {
                let t = FRAC_PI_2 * k as f64 / n as f64;
                [t.cos(), t.sin()]
            }));
            // `e`, the control: the last point's height, flat, in place of the apex.
            let top = if name == "e" { points[n][1] } else { 1.0 };
            points.push([0.0, top]);
            let volume = points
                .windows(2)
                .map(|w| {
                    let ([r0, z0], [r1, z1]) = (w[0], w[1]);
                    PI / 3.0 * (z1 - z0) * (r0 * r0 + r0 * r1 + r1 * r1)
                })
                .sum();
            (points, volume)
        }
        _ => return Err(format!("no case {name}").into()),
    })
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    let name = args.get(1).ok_or("a case: a, b, c or d")?;
    let n = args.get(2).map(|s| s.parse()).transpose()?.unwrap_or(4);
    let (mut polygon, exact) = case(name, n)?;
    // Clockwise in (ρ, z), so that the faces point out (revolution.rs).
    let area: f64 = (0..polygon.len())
        .map(|k| {
            let (p, q) = (polygon[k], polygon[(k + 1) % polygon.len()]);
            p[0] * q[1] - q[0] * p[1]
        })
        .sum();
    if area > 0.0 {
        polygon.reverse();
    }
    let point = |p: &[f64; 2]| Point2::new(p[0], p[1]);
    let first = point(&polygon[0]);
    let segments = polygon.iter().skip(1).chain(polygon.first()).map(|p| ProfileSegment::LineTo(point(p)));
    let plane = Frame::new(Point3::origin(), -Vec3::y(), Vec3::x())?;
    let outer = ProfileLoop::Path { start: first, segments: segments.collect() };
    let sketch = Sketch { plane, outer, holes: Vec::new() };
    let mut m = Model::default();
    let start = Instant::now();
    let built = arris::ops::revolve(&mut m, &sketch, Axis::z_at(Point3::origin()), TAU, &Control::NONE);
    let (body, _) = match built {
        Ok(b) => b,
        Err(e) => {
            println!("{name} n={n}: revolve refused: {e}");
            return Ok(());
        }
    };
    let revolved = start.elapsed().as_secs_f64();
    let faces = m.faces(body)?.len();
    let fast = check(&m, body, Level::Fast);
    let started = Instant::now();
    let full = check(&m, body, Level::Full);
    let checked = started.elapsed().as_secs_f64();
    let volume = mass_properties(&m, body, &Control::NONE).map(|p| p.volume);
    println!(
        "{name} n={n}: {faces} faces, revolved in {revolved:.3} s; fast {}; full {} in {checked:.3} s",
        if fast.is_ok() { "ok".to_string() } else { format!("{fast:?}") },
        if full.is_ok() { "ok".to_string() } else { format!("{full:?}") },
    );
    match volume {
        Ok(v) => println!("  volume {v:.9} against {exact:.9}, off {:.2e}", (v - exact).abs()),
        Err(e) => println!("  volume refused: {e}"),
    }
    match arris::io::step::write(&m, &[body]) {
        Ok(text) => {
            std::fs::create_dir_all("target/step")?;
            let path = format!("target/step/{name}.stp");
            std::fs::write(&path, text)?;
            println!("  written to {path}");
        }
        Err(e) => println!("  write refused: {e}"),
    }
    Ok(())
}
