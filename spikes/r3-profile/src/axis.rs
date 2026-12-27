//! Profiles meeting the axis, by R3_AXIS let past the graph's and the B-rep's checks.

use std::f64::consts::{FRAC_1_SQRT_2, PI};
use std::process::Command;

use stampo::section;
use stampo::{Unit, evaluate};
use stampo_brep::arris::check::{Level, check};
use stampo_param::*;

use crate::shapes::{Fails, Form, P2, closed};
use crate::{MODES, settings};

type Distance = fn(P2) -> f64;
/// A profile: its name, its polygon if it has one, its curve, its distance and its volume.
type Case = (&'static str, Option<Vec<P2>>, Curve, Distance, f64);

fn segment([x, y]: P2, [ax, ay]: P2, [bx, by]: P2) -> f64 {
    let (ex, ey) = (bx - ax, by - ay);
    let t = (((x - ax) * ex + (y - ay) * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
    (x - ax - ex * t).hypot(y - ay - ey * t)
}

/// A can of radius 3, z from −3.1 to 3.3, less a room of radius 1.4, z from −1.2 to 1.1,
/// closed inside it.
fn room([r, z]: P2) -> f64 {
    let can = (r - 3.0).max((z - 0.1).abs() - 3.2);
    let inner = (r - 1.4).max((z + 0.05).abs() - 1.15);
    let d = segment([r, z], [0.0, -3.1], [3.0, -3.1])
        .min(segment([r, z], [3.0, -3.1], [3.0, 3.3]))
        .min(segment([r, z], [3.0, 3.3], [0.0, 3.3]))
        .min(segment([r, z], [0.0, 1.1], [1.4, 1.1]))
        .min(segment([r, z], [1.4, 1.1], [1.4, -1.2]))
        .min(segment([r, z], [1.4, -1.2], [0.0, -1.2]));
    if can < 0.0 && inner > 0.0 { -d } else { d }
}

/// The ball of 3.1 less the ball of 1.3, about the origin.
fn bubble([r, z]: P2) -> f64 {
    let p = r.hypot(z);
    (p - 3.1).max(1.3 - p)
}

/// The triangle (0, 0), (2.9, −2.9), (2.9, 2.9) turned: a cylinder less two cones meeting at the
/// origin, one point of the solid.
fn pinch([r, z]: P2) -> f64 {
    let d = segment([r, z], [0.0, 0.0], [2.9, -2.9])
        .min(segment([r, z], [2.9, -2.9], [2.9, 2.9]))
        .min(segment([r, z], [2.9, 2.9], [0.0, 0.0]));
    if r < 2.9 && z.abs() < r { -d } else { d }
}

/// Two cones apex to apex and closed along the axis above: a run and a lone point.
fn waist([r, z]: P2) -> f64 {
    let at = [r, z];
    let points = [[0.0, -3.0], [2.5, -3.0], [0.0, 0.0], [2.5, 3.0], [0.0, 3.0]];
    let d = points.windows(2).map(|w| segment(at, w[0], w[1])).fold(f64::INFINITY, f64::min);
    let inside = z.abs() < 3.0 && r < 2.5 * z.abs() / 3.0;
    if inside { -d } else { d }
}

/// The half circles of 3.1 and, back, of 1.3, joined down the axis: two runs on it.
fn bubble_curve() -> Curve {
    let (a, b, w) = (3.1, 1.3, FRAC_1_SQRT_2);
    let mid = 0.5 * (a + b);
    let points = vec![
        [0.0, -a], [a, -a], [a, 0.0], [a, a], [0.0, a], [0.0, mid], [0.0, b], [b, b], [b, 0.0],
        [b, -b], [0.0, -b], [0.0, -mid], [0.0, -a],
    ];
    let weights = vec![1.0, w, 1.0, w, 1.0, 1.0, 1.0, w, 1.0, w, 1.0, 1.0, 1.0];
    let mut knots = vec![0.0; 3];
    for k in 1..6 {
        knots.extend([f64::from(k); 2]);
    }
    knots.extend([6.0; 3]);
    Curve::new(2, knots, points, weights)
}

fn cases() -> Vec<Case> {
    let polyline = |p: &[P2]| Curve::polyline(closed(p));
    let can = vec![
        [0.0, -3.1], [3.0, -3.1], [3.0, 3.3], [0.0, 3.3], [0.0, 1.1], [1.4, 1.1], [1.4, -1.2],
        [0.0, -1.2],
    ];
    let pinched = vec![[0.0, 0.0], [2.9, -2.9], [2.9, 2.9]];
    let waisted = vec![[0.0, -3.0], [2.5, -3.0], [0.0, 0.0], [2.5, 3.0], [0.0, 3.0]];
    let ball = |r: f64| 4.0 / 3.0 * PI * r * r * r;
    vec![
        ("two runs, a room", Some(can.clone()), polyline(&can), room, PI * (9.0 * 6.4 - 1.96 * 2.3)),
        ("two runs, a bubble", None, bubble_curve(), bubble, ball(3.1) - ball(1.3)),
        ("a lone point", Some(pinched.clone()), polyline(&pinched), pinch, PI * 2.9_f64.powi(3) * 4.0 / 3.0),
        // A run of the axis through the lone point: two edges on it meeting at the origin.
        ("a run and a lone point", Some(waisted.clone()), polyline(&waisted), waist, PI * 6.25 * 2.0),
    ]
}

pub fn run() -> Result<(), Fails> {
    let voxel = 0.25;
    for (name, polygon, curve, distance, volume) in cases() {
        let forms = [polygon.map(Form::Polygon), Some(Form::Curve(curve))];
        for form in forms.into_iter().flatten() {
            let kind = if form.is_polygon() { "polygon" } else { "curve" };
            let mut g = Graph::new(Unit::Millimetre);
            let p = form.profile(&mut g)?;
            let root = match g.add(Node::Revolution(Revolution::of(p))) {
                Ok(root) => root,
                Err(e) => {
                    println!("AXIS {name}, {kind}: not added: {e}");
                    continue;
                }
            };
            for (label, mode) in MODES {
                section::set(mode);
                let sdf = match evaluate(&g, root, &settings(voxel)?) {
                    Ok(sdf) => sdf,
                    Err(e) => {
                        println!("AXIS {name}, {kind}, {label}: SDF refused: {e}");
                        continue;
                    }
                };
                let band = 3.0 * voxel;
                let (mut worst, mut wrong, mut count) = (0.0_f64, 0, 0);
                for x in -20..=20 {
                    for y in -20..=20 {
                        for z in -20..=20 {
                            let [px, py, pz] = [x, y, z].map(|c| (f64::from(c) + 0.5) * voxel);
                            let want = distance([px.hypot(py), pz]).clamp(-band, band);
                            let got = f64::from(sdf.grid.value_at([x, y, z])?);
                            count += 1;
                            worst = worst.max((got - want).abs());
                            wrong += usize::from(want.abs() > 1e-6 && (got < 0.0) != (want < 0.0));
                        }
                    }
                }
                let crossings = sdf.hermite.as_ref().map_or(0, |h| h.crossings().len());
                println!("AXIS {name}, {kind}, {label}: SDF of {count} voxels within {worst:.3e}, {wrong} signs wrong, {crossings} crossings");
            }
            section::set(section::HEAD);
            brep(name, kind, &g, root, volume)?;
        }
    }
    Ok(())
}

const SCRIPT: &str = r#"
pload ALL
proc count {text kind} {
    if {[regexp "$kind *: *(\[0-9\]+)" $text -> n]} { return $n }
    return 0
}
stepread $file s *
set valid [expr {[string match "*seems to be valid*" [checkshape s_1]] ? 1 : 0}]
set shapes [nbshapes s_1]
regexp {Mass\s*:\s*(\S+)} [vprops s_1 1.e-9] -> volume
puts "RESULT valid $valid, [count $shapes FACE] faces, [count $shapes SHELL] shells, [count $shapes SOLID] solids, volume $volume"
"#;

fn brep(name: &str, kind: &str, g: &Graph, root: NodeId, volume: f64) -> Result<(), Fails> {
    let Representation::Brep(shape) = g.representation(root)? else { return Err("SDF only".into()) };
    let built = match stampo_brep::brep(&shape) {
        Ok(built) => built,
        Err(e) => {
            println!("AXIS {name}, {kind}: B-rep refused: {e}");
            return Ok(());
        }
    };
    for body in built.bodies() {
        let report = check(built.model(), *body, Level::Full);
        let mass = built.mass_properties().map(|m| format!("{:.6}", m.volume));
        println!(
            "AXIS {name}, {kind}: B-rep of {} faces, full check {}, volume {mass:?} for {volume:.6}",
            built.face_names().len(),
            if report.is_ok() { "passed".to_owned() } else { format!("failed: {report}") }
        );
    }
    let dir = std::env::temp_dir().join(format!("r3-axis-{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let (file, script) = (dir.join("a.stp"), dir.join("a.tcl"));
    std::fs::write(&file, built.step()?)?;
    std::fs::write(&script, format!("set file {{{}}}\n{SCRIPT}", file.display()))?;
    let out = Command::new("DRAWEXE").args(["-b", "-f"]).arg(&script).output()?;
    std::fs::remove_dir_all(&dir)?;
    let text = String::from_utf8_lossy(&out.stdout);
    let result = text.lines().find_map(|l| l.strip_prefix("RESULT ")).unwrap_or("no result");
    println!("AXIS {name}, {kind}: OpenCASCADE reads {result}");
    Ok(())
}

/// Curves meeting the axis whose knots begin far from zero (ADR-0012's amendments of
/// 2026-11-12 and 2026-11-22), turned, against their closed forms: a ball of 1.5, and a
/// cylinder of 1.5 as a polyline, two spans on the axis.
pub fn knots() -> Result<(), Fails> {
    let w = FRAC_1_SQRT_2;
    let r = 1.5;
    let ball = Curve::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 3.0],
        vec![[0.0, -r], [r, -r], [r, 0.0], [r, r], [0.0, r], [0.0, 0.0], [0.0, -r]],
        vec![1.0, w, 1.0, w, 1.0, 1.0, 1.0],
    );
    let can = Curve::polyline(vec![[0.0, 0.0], [0.0, -r], [r, -r], [r, r], [0.0, r], [0.0, 0.0]]);
    let distances: [(&str, Curve, Distance); 2] = [
        ("a ball", ball, |[r, z]| r.hypot(z) - 1.5),
        ("a cylinder", can, |[r, z]| {
            let (a, b) = (r - 1.5, z.abs() - 1.5);
            a.max(b).min(0.0) + a.max(0.0).hypot(b.max(0.0))
        }),
    ];
    for (name, curve, distance) in distances {
        for from in [0.0, 2.5e5, 3e5, 4.5e5, 6e5, 1e9] {
            let far = Curve::new(
                curve.degree(),
                curve.knots().iter().map(|k| k + from).collect(),
                curve.points().to_vec(),
                curve.weights().to_vec(),
            );
            let mut g = Graph::new(Unit::Millimetre);
            let p = Form::Curve(far).profile(&mut g)?;
            let body = g.add(Node::Revolution(Revolution::of(p)))?;
            // The axis on a line of voxel centres, a voxel's centre on the origin.
            let root = g.add(Node::Transform(Transform::new(body).moved([0.125; 3])))?;
            let mut line = format!("KNOTS {name}, from {from:e}:");
            for (label, mode) in MODES {
                section::set(mode);
                match evaluate(&g, root, &settings(0.25)?) {
                    Err(e) => line += &format!(" {label} refused, {e};"),
                    Ok(sdf) => {
                        let (mut worst, mut wrong) = (0.0_f64, 0);
                        for x in -8..=8 {
                            for y in -8..=8 {
                                for z in -8..=8 {
                                    let [px, py, pz] = [x, y, z].map(|c| f64::from(c) * 0.25);
                                    let want = distance([px.hypot(py), pz]).clamp(-0.75, 0.75);
                                    let got = f64::from(sdf.grid.value_at([x, y, z])?);
                                    worst = worst.max((got - want).abs());
                                    wrong += usize::from(
                                        want.abs() > 1e-6 && (got < 0.0) != (want < 0.0),
                                    );
                                }
                            }
                        }
                        line += &format!(" {label} {worst:.3e}, {wrong} signs wrong;");
                    }
                }
            }
            println!("{line}");
        }
    }
    section::set(section::HEAD);
    Ok(())
}

/// The normal at a crossing on the axis itself, at the middle of a can's ends.
pub fn pole() -> Result<(), Fails> {
    let p: Vec<P2> = vec![[0.0, -2.1], [3.1, -2.1], [3.1, 2.3], [0.0, 2.3]];
    let cone: Vec<P2> = vec![[0.0, -2.1], [3.1, -2.1], [0.0, 2.3]];
    for (shape, p) in [("a can", p), ("a cone", cone)] {
        for form in [Form::Polygon(p.clone()), Form::Curve(Curve::polyline(closed(&p)))] {
            let kind = if form.is_polygon() { "polygon" } else { "curve" };
            let mut g = Graph::new(Unit::Millimetre);
            let profile = form.profile(&mut g)?;
            let body = g.add(Node::Revolution(Revolution::of(profile)))?;
            // The axis on a line of voxel centres.
            let root = g.add(Node::Transform(Transform::new(body).moved([0.25, 0.25, 0.0])))?;
            for (label, mode) in MODES {
                section::set(mode);
                let sdf = evaluate(&g, root, &settings(0.5)?)?;
                let set = sdf.hermite.as_ref().ok_or("no Hermite data")?;
                let t = set.topology();
                let mut found = Vec::new();
                for n in t.leaf_numbers() {
                    let o = t.leaf_origin(n)?;
                    for place in 0..512_i32 {
                        let at = [o[0] + place % 8, o[1] + place / 8 % 8];
                        let c = set.crossings().get(n, stampo::brodo::tree::Axis::Z, place as usize);
                        if at == [0, 0]
                            && let Some(c) = c
                        {
                            found.push(format!("{:.4?}", c.normal));
                        }
                    }
                }
                println!("POLE {shape}, {kind}, {label}: normals on the axis {}", found.join(" "));
            }
            section::set(section::HEAD);
        }
    }
    Ok(())
}
