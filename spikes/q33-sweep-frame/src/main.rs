//! Q33 spike: moving frame, SDF/Lipschitz/Hermite evaluation, and bicubic NURBS B-rep
//! assembly for 3D curve sweeps (`Sweep`).

use std::env;
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI, TAU};

use arris::check::{Level, check};
use arris::geom::{Curve, Curve2, NurbsCurve, NurbsSurface, Surface};
use arris::math::{Control, Frame, Interval, Point2, Point3, Precision, UnitVec2, Vec2, Vec3};
use arris::ops::measure::mass_properties;
use arris::topo::builder::{
    Assembly, Builder, EdgeKey, EdgeSpec, FaceSpec, UseSpec, VertexKey, VertexSpec,
};
use arris::topo::entity::{BodyKind, EdgeGeometry};
use arris::topo::{Model, Orientation};
use stampino::curve::{Search, Side, nearest_3d, point_3d, tangent_3d};
use stampino_param::{Curve3d, Interpolation};

type Vec3f = [f64; 3];

#[derive(Clone, Copy, Debug)]
struct OrthoFrame {
    p: Vec3f,
    t: Vec3f,
    u: Vec3f,
    v: Vec3f,
}

fn sub(a: Vec3f, b: Vec3f) -> Vec3f {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: Vec3f, b: Vec3f) -> Vec3f {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: Vec3f, s: f64) -> Vec3f {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot(a: Vec3f, b: Vec3f) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3f, b: Vec3f) -> Vec3f {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: Vec3f) -> f64 {
    dot(a, a).sqrt()
}

fn try_unit(a: Vec3f) -> Option<Vec3f> {
    let n = norm(a);
    if !n.is_finite() || n < 1e-12 {
        None
    } else {
        Some([a[0] / n, a[1] / n, a[2] / n])
    }
}

fn initial_normal(t0: Vec3f) -> Vec3f {
    // Pick the coordinate axis least aligned with t0, then orthogonalize.
    let cand = if t0[0].abs() <= t0[1].abs() && t0[0].abs() <= t0[2].abs() {
        [1.0, 0.0, 0.0]
    } else if t0[1].abs() <= t0[2].abs() {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let proj = sub(cand, scale(t0, dot(cand, t0)));
    try_unit(proj).unwrap()
}

/// Wang et al. (2008) double-reflection RMF table at M+1 uniform parameter stations.
fn build_rmf(curve: &Curve3d, m: usize, close_holonomy: bool) -> (Vec<(f64, OrthoFrame)>, f64) {
    let knots = curve.knots();
    let (u0, u1) = (knots[0], knots[knots.len() - 1]);
    let mut frames = Vec::with_capacity(m + 1);
    let mut ts = Vec::with_capacity(m + 1);
    for i in 0..=m {
        let s = i as f64 / m as f64;
        let u = u0 + s * (u1 - u0);
        let p: Vec3f = point_3d(curve, u).unwrap();
        let side = if i == m { Side::Before } else { Side::After };
        let t = try_unit(tangent_3d(curve, u, side).unwrap()).unwrap();
        ts.push((u, p, t));
    }
    let (u_start, p0, t0) = ts[0];
    let n0 = initial_normal(t0);
    let b0 = cross(t0, n0);
    frames.push((u_start, OrthoFrame { p: p0, t: t0, u: n0, v: b0 }));
    for i in 0..m {
        let (_, xi, ti) = ts[i];
        let (u_next, xj, tj) = ts[i + 1];
        let prev = frames[i].1;
        let v1 = sub(xj, xi);
        let c1 = dot(v1, v1);
        let (rl, tl) = if c1 > 1e-24 {
            let rl = sub(prev.u, scale(v1, 2.0 * dot(v1, prev.u) / c1));
            let tl = sub(ti, scale(v1, 2.0 * dot(v1, ti) / c1));
            (rl, tl)
        } else {
            (prev.u, ti)
        };
        let v2 = sub(tj, tl);
        let c2 = dot(v2, v2);
        let r_next = if c2 > 1e-24 {
            sub(rl, scale(v2, 2.0 * dot(v2, rl) / c2))
        } else {
            rl
        };
        // Re-orthogonalize against tj for numerical hygiene.
        let r_next = try_unit(sub(r_next, scale(tj, dot(r_next, tj)))).unwrap();
        let s_next = cross(tj, r_next);
        frames.push((u_next, OrthoFrame { p: xj, t: tj, u: r_next, v: s_next }));
    }
    // Compute holonomy angle if closed (angle from last u to first u about t0).
    let last = frames[m].1;
    let first = frames[0].1;
    let holonomy = dot(last.u, first.v).atan2(dot(last.u, first.u));
    if close_holonomy && curve.is_closed() {
        for (i, (_, f)) in frames.iter_mut().enumerate() {
            let frac = i as f64 / m as f64;
            let ang = -holonomy * frac;
            let (sa, ca) = ang.sin_cos();
            let u_rot = add(scale(f.u, ca), scale(f.v, sa));
            let v_rot = add(scale(f.u, -sa), scale(f.v, ca));
            f.u = u_rot;
            f.v = v_rot;
        }
    }
    (frames, holonomy)
}

/// Evaluate RMF continuously at parameter `u` by double-reflecting from the nearest station.
fn eval_rmf(curve: &Curve3d, table: &[(f64, OrthoFrame)], u: f64) -> OrthoFrame {
    let m = table.len() - 1;
    let (u0, u1) = (table[0].0, table[m].0);
    let u = u.clamp(u0, u1);
    let frac = ((u - u0) / (u1 - u0)).clamp(0.0, 1.0);
    let idx = ((frac * m as f64).floor() as usize).min(m - 1);
    let (ua, fa) = table[idx];
    let (ub, fb) = table[idx + 1];
    let alpha = ((u - ua) / (ub - ua)).clamp(0.0, 1.0);
    let p: Vec3f = point_3d(curve, u).unwrap();
    let side = if u >= u1 { Side::Before } else { Side::After };
    let t = try_unit(tangent_3d(curve, u, side).unwrap()).unwrap();
    // Transport fa.u from fa.t to t via reflection, and fb.u from fb.t to t, then slerp-like blend.
    let transport = |f: OrthoFrame| -> Vec3f {
        let v1 = sub(p, f.p);
        let c1 = dot(v1, v1);
        let (rl, tl) = if c1 > 1e-24 {
            (
                sub(f.u, scale(v1, 2.0 * dot(v1, f.u) / c1)),
                sub(f.t, scale(v1, 2.0 * dot(v1, f.t) / c1)),
            )
        } else {
            (f.u, f.t)
        };
        let v2 = sub(t, tl);
        let c2 = dot(v2, v2);
        let r = if c2 > 1e-24 { sub(rl, scale(v2, 2.0 * dot(v2, rl) / c2)) } else { rl };
        try_unit(sub(r, scale(t, dot(r, t)))).unwrap()
    };
    let ua_t = transport(fa);
    let ub_t = transport(fb);
    let u_blend = try_unit(add(scale(ua_t, 1.0 - alpha), scale(ub_t, alpha))).unwrap_or(ua_t);
    let u_orth = try_unit(sub(u_blend, scale(t, dot(u_blend, t)))).unwrap();
    OrthoFrame { p, t, u: u_orth, v: cross(t, u_orth) }
}

fn eval_frenet(curve: &Curve3d, u: f64) -> Option<OrthoFrame> {
    let knots = curve.knots();
    let (u0, u1) = (knots[0], knots[knots.len() - 1]);
    let p: Vec3f = point_3d(curve, u).unwrap();
    let side = if u >= u1 { Side::Before } else { Side::After };
    let t = try_unit(tangent_3d(curve, u, side).ok()?)?;
    let eps = 1e-5 * (u1 - u0);
    let ua = (u - eps).max(u0);
    let ub = (u + eps).min(u1);
    let ta = try_unit(tangent_3d(curve, ua, Side::After).ok()?)?;
    let tb = try_unit(tangent_3d(curve, ub, Side::Before).ok()?)?;
    let dt = scale(sub(tb, ta), 1.0 / (ub - ua));
    let n_raw = sub(dt, scale(t, dot(dt, t)));
    let n = try_unit(n_raw)?;
    Some(OrthoFrame { p, t, u: n, v: cross(t, n) })
}

fn eval_fixed_up(curve: &Curve3d, u: f64) -> Option<OrthoFrame> {
    let knots = curve.knots();
    let u1 = knots[knots.len() - 1];
    let p: Vec3f = point_3d(curve, u).unwrap();
    let side = if u >= u1 { Side::Before } else { Side::After };
    let t = try_unit(tangent_3d(curve, u, side).ok()?)?;
    let up = [0.0, 0.0, 1.0];
    let n = try_unit(cross(up, t))?;
    Some(OrthoFrame { p, t, u: n, v: cross(t, n) })
}

fn fixtures() -> Vec<(&'static str, Curve3d)> {
    // F1: Straight line along +z
    let f1 = Curve3d::polyline(vec![[0.0, 0.0, 0.0], [0.0, 0.0, 10.0]]);
    // F2: Planar S-curve with inflection point
    let f2 = Curve3d::new(
        3,
        vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        vec![[0.0, 0.0, 0.0], [4.0, 4.0, 0.0], [8.0, -4.0, 0.0], [12.0, 0.0, 0.0]],
        vec![1.0; 4],
    );
    // F3: 3D helix (1 turn, R=5, pitch=6)
    let f3_pts: Vec<Vec3f> = (0..=32)
        .map(|k| {
            let t = k as f64 / 32.0;
            let th = TAU * t;
            [5.0 * th.cos(), 5.0 * th.sin(), 6.0 * t]
        })
        .collect();
    let f3 = Curve3d::through(&f3_pts).unwrap();
    // F4: Vertical loop (tangent passes through +z and -z)
    let f4_pts: Vec<Vec3f> = (0..=32)
        .map(|k| {
            let t = k as f64 / 32.0;
            let th = TAU * t;
            [4.0 * th.cos(), 1.5 * (2.0 * th).sin(), 4.0 * th.sin()]
        })
        .collect();
    let f4 = Curve3d::through(&f4_pts).unwrap();
    // F5: Non-planar closed 3D curve (tilted Lissajous-like closed spline)
    let mut f5_pts: Vec<Vec3f> = (0..32)
        .map(|k| {
            let th = TAU * k as f64 / 32.0;
            [6.0 * th.cos(), 6.0 * th.sin(), 2.0 * (2.0 * th).sin()]
        })
        .collect();
    f5_pts.push(f5_pts[0]);
    let f5 = Curve3d::through(&f5_pts).unwrap();
    // F5b: C1-closed tilted 3D circle (exact rational quadratic, 4 quarters in plane y = z)
    let r = 5.0;
    let s = r * FRAC_1_SQRT_2;
    let w = FRAC_1_SQRT_2;
    let f5b = Curve3d::new(
        2,
        vec![0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0],
        vec![
            [r, 0.0, 0.0],
            [r, s, s],
            [0.0, s, s],
            [-r, s, s],
            [-r, 0.0, 0.0],
            [-r, -s, -s],
            [0.0, -s, -s],
            [r, -s, -s],
            [r, 0.0, 0.0],
        ],
        vec![1.0, w, 1.0, w, 1.0, w, 1.0, w, 1.0],
    );
    vec![
        ("F1_straight", f1),
        ("F2_inflection_S", f2),
        ("F3_helix", f3),
        ("F4_vertical_loop", f4),
        ("F5_closed_3d", f5),
        ("F5b_closed_c1_circle", f5b),
    ]
}

fn quarter_arc(r: f64) -> Curve3d {
    Curve3d::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        vec![[r, 0.0, 0.0], [r, r, 0.0], [0.0, r, 0.0]],
        vec![1.0, FRAC_1_SQRT_2, 1.0],
    )
}

fn run_frames() {
    println!("## Part 1: Frame comparison on F1-F5");
    let n_eval = 200;
    for (name, curve) in fixtures() {
        let knots = curve.knots();
        let (u0, u1) = (knots[0], knots[knots.len() - 1]);
        let (rmf_table, holonomy) = build_rmf(&curve, 128, true);
        for method in ["frenet", "fixed_up", "rmf"] {
            let mut failures = 0usize;
            let mut flips = 0usize;
            let mut total_twist = 0.0_f64;
            let mut prev: Option<OrthoFrame> = None;
            for i in 0..=n_eval {
                let u = u0 + (i as f64 / n_eval as f64) * (u1 - u0);
                let frame = match method {
                    "frenet" => eval_frenet(&curve, u),
                    "fixed_up" => eval_fixed_up(&curve, u),
                    "rmf" => Some(eval_rmf(&curve, &rmf_table, u)),
                    _ => unreachable!(),
                };
                match frame {
                    None => {
                        failures += 1;
                        prev = None;
                    }
                    Some(f) => {
                        if let Some(pf) = prev {
                            // Measure twist about tangent between pf and f.
                            let du = dot(f.u, pf.u).clamp(-1.0, 1.0).acos();
                            if du > 30.0_f64.to_radians() {
                                flips += 1;
                            }
                            let twist = dot(sub(f.u, pf.u), pf.v).abs();
                            total_twist += twist;
                        }
                        prev = Some(f);
                    }
                }
            }
            println!(
                "frame {name} {method}: failures={failures} flips={flips} total_twist={total_twist:.6}"
            );
        }
        if curve.is_closed() {
            let first = rmf_table[0].1;
            let last = rmf_table[rmf_table.len() - 1].1;
            let residual = dot(first.u, last.u).clamp(-1.0, 1.0).acos();
            println!(
                "closed {name}: holonomy_rad={holonomy:.6} closed_residual_rad={residual:.3e}"
            );
        }
    }

    println!("## Part 1b: RMF station convergence vs M=2048");
    for (name, curve) in fixtures() {
        let (ref_table, _) = build_rmf(&curve, 2048, true);
        let knots = curve.knots();
        let (u0, u1) = (knots[0], knots[knots.len() - 1]);
        for m in [32usize, 64, 128, 256, 512] {
            let (table, _) = build_rmf(&curve, m, true);
            let mut max_ang = 0.0_f64;
            for i in 0..=200 {
                let u = u0 + (i as f64 / 200.0) * (u1 - u0);
                let f = eval_rmf(&curve, &table, u);
                let r = eval_rmf(&curve, &ref_table, u);
                let ang = dot(f.u, r.u).clamp(-1.0, 1.0).acos();
                max_ang = max_ang.max(ang);
            }
            println!("rmf_conv {name} M={m}: max_angle_rad={max_ang:.3e}");
        }
    }
}

/// 2D signed distance to a square [-a, a]^2.
fn square_sdf([x, y]: [f64; 2], a: f64) -> f64 {
    let dx = x.abs() - a;
    let dy = y.abs() - a;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0)
}

/// 2D signed distance to a circle of radius r.
fn circle_sdf([x, y]: [f64; 2], r: f64) -> f64 {
    x.hypot(y) - r
}

fn extrude_join(plane_d: f64, excess: f64) -> f64 {
    if plane_d < 0.0 && excess < 0.0 {
        plane_d.max(excess)
    } else {
        plane_d.max(0.0).hypot(excess.max(0.0))
    }
}

/// Sweep SDF at `p` along `curve` using RMF `table`, with scale(t) and twist(t) over t in [0, 1].
fn sweep_sdf(
    curve: &Curve3d,
    table: &[(f64, OrthoFrame)],
    p: Vec3f,
    profile: impl Fn([f64; 2]) -> f64,
    scale_fn: impl Fn(f64) -> f64,
    twist_fn: impl Fn(f64) -> f64,
) -> f64 {
    let hit = nearest_3d(curve, p, &Search::DEFAULT).unwrap();
    let knots = curve.knots();
    let (u0, u1) = (knots[0], knots[knots.len() - 1]);
    let t = ((hit.u - u0) / (u1 - u0)).clamp(0.0, 1.0);
    let f = eval_rmf(curve, table, hit.u);
    let d_vec = sub(p, f.p);
    let axial = dot(d_vec, f.t);
    let excess = if curve.is_closed() {
        f64::NEG_INFINITY
    } else if t <= 1e-9 && axial < 0.0 {
        -axial
    } else if t >= 1.0 - 1e-9 && axial > 0.0 {
        axial
    } else {
        // Interior: negative distance to nearest end plane along arc length approximation.
        let (_, f0) = table[0];
        let (_, f1) = table[table.len() - 1];
        let d0 = -dot(sub(p, f0.p), f0.t);
        let d1 = dot(sub(p, f1.p), f1.t);
        // Only negative when strictly between end planes; clamp to <= 0 inside domain.
        d0.max(d1).min(0.0)
    };
    let s = scale_fn(t);
    let ang = twist_fn(t);
    let (sa, ca) = ang.sin_cos();
    let u_tw = add(scale(f.u, ca), scale(f.v, sa));
    let v_tw = add(scale(f.u, -sa), scale(f.v, ca));
    let local = [dot(d_vec, u_tw) / s, dot(d_vec, v_tw) / s];
    let plane_d = s * profile(local);
    extrude_join(plane_d, excess)
}

fn run_sdf() {
    println!("## Part 2: SDF accuracy, Lipschitz |grad phi|, and Hermite check");
    // 1. Straight cylinder sweep: line (0,0,0)->(0,0,10), circle r=2
    let line = Curve3d::polyline(vec![[0.0, 0.0, 0.0], [0.0, 0.0, 10.0]]);
    let (line_rmf, _) = build_rmf(&line, 64, false);
    let mut max_err_cyl = 0.0_f64;
    let h = 0.5_f64;
    for ix in -6..=6 {
        for iy in -6..=6 {
            for iz in -3..=23 {
                let p = [(ix as f64 + 0.5) * h, (iy as f64 + 0.5) * h, (iz as f64 + 0.5) * h];
                let got = sweep_sdf(&line, &line_rmf, p, |q| circle_sdf(q, 2.0), |_| 1.0, |_| 0.0);
                let exact = extrude_join(p[0].hypot(p[1]) - 2.0, (-p[2]).max(p[2] - 10.0));
                if exact.abs() <= 1.5 {
                    max_err_cyl = max_err_cyl.max((got - exact).abs());
                }
            }
        }
    }
    println!("sdf F1_straight_cyl: max_band_err={max_err_cyl:.3e}");

    // 2. Quarter-torus sweep: 90 deg arc R=10 in xy plane, circle r=2
    let arc = quarter_arc(10.0);
    let (arc_rmf, _) = build_rmf(&arc, 128, false);
    let mut max_err_torus = 0.0_f64;
    let mut max_grad_torus = 0.0_f64;
    for ix in -4..=26 {
        for iy in -4..=26 {
            for iz in -6..=6 {
                let p = [(ix as f64 + 0.5) * h, (iy as f64 + 0.5) * h, (iz as f64 + 0.5) * h];
                let got = sweep_sdf(&arc, &arc_rmf, p, |q| circle_sdf(q, 2.0), |_| 1.0, |_| 0.0);
                // Exact flat-capped 90-deg torus in first quadrant (x > 0, y > 0):
                // radial distance to circle (R=10, z=0) minus r=2, joined with flat end planes y=0 and x=0.
                let rho = p[0].hypot(p[1]);
                let plane_d = (rho - 10.0).hypot(p[2]) - 2.0;
                let exact = extrude_join(plane_d, (-p[1]).max(-p[0]));
                if p[0] > 0.5 && p[1] > 0.5 && exact.abs() <= 1.5 {
                    max_err_torus = max_err_torus.max((got - exact).abs());
                }
                if got.abs() <= 1.0 && p[0] > 0.5 && p[1] > 0.5 {
                    let eps = 1e-4;
                    let gx = (sweep_sdf(&arc, &arc_rmf, add(p, [eps, 0.0, 0.0]), |q| circle_sdf(q, 2.0), |_| 1.0, |_| 0.0)
                        - sweep_sdf(&arc, &arc_rmf, sub(p, [eps, 0.0, 0.0]), |q| circle_sdf(q, 2.0), |_| 1.0, |_| 0.0))
                        / (2.0 * eps);
                    let gy = (sweep_sdf(&arc, &arc_rmf, add(p, [0.0, eps, 0.0]), |q| circle_sdf(q, 2.0), |_| 1.0, |_| 0.0)
                        - sweep_sdf(&arc, &arc_rmf, sub(p, [0.0, eps, 0.0]), |q| circle_sdf(q, 2.0), |_| 1.0, |_| 0.0))
                        / (2.0 * eps);
                    let gz = (sweep_sdf(&arc, &arc_rmf, add(p, [0.0, 0.0, eps]), |q| circle_sdf(q, 2.0), |_| 1.0, |_| 0.0)
                        - sweep_sdf(&arc, &arc_rmf, sub(p, [0.0, 0.0, eps]), |q| circle_sdf(q, 2.0), |_| 1.0, |_| 0.0))
                        / (2.0 * eps);
                    max_grad_torus = max_grad_torus.max(norm([gx, gy, gz]));
                }
            }
        }
    }
    println!(
        "sdf F3_quarter_torus: max_band_err={max_err_torus:.3e} max_grad={max_grad_torus:.4}"
    );

    // 3. Helix with constant, tapered scale (1.0 -> 0.5), and twisted square (0 -> pi/2)
    let helix = fixtures().into_iter().find(|(n, _)| *n == "F3_helix").unwrap().1;
    let (helix_rmf, _) = build_rmf(&helix, 128, false);
    for (label, use_scale, use_twist) in [
        ("helix_const_sq", false, false),
        ("helix_scale_sq", true, false),
        ("helix_twist_sq", false, true),
        ("helix_scale_twist_sq", true, true),
    ] {
        let s_fn = |t: f64| if use_scale { 1.0 - 0.5 * t } else { 1.0 };
        let tw_fn = |t: f64| if use_twist { FRAC_PI_2 * t } else { 0.0 };
        let mut max_grad = 0.0_f64;
        let mut crossings = 0usize;
        let mut no_normal = 0usize;
        let step = 0.75;
        let mut vals = vec![0.0_f64; 20 * 20 * 12];
        for ix in 0..20 {
            for iy in 0..20 {
                for iz in 0..12 {
                    let p = [-7.0 + ix as f64 * step, -7.0 + iy as f64 * step, -1.0 + iz as f64 * step];
                    let v = sweep_sdf(&helix, &helix_rmf, p, |q| square_sdf(q, 1.0), s_fn, tw_fn);
                    vals[(ix * 20 + iy) * 12 + iz] = v;
                    if v.abs() <= 1.0 {
                        let eps = 1e-4;
                        let g = [
                            (sweep_sdf(&helix, &helix_rmf, add(p, [eps, 0.0, 0.0]), |q| square_sdf(q, 1.0), s_fn, tw_fn)
                                - sweep_sdf(&helix, &helix_rmf, sub(p, [eps, 0.0, 0.0]), |q| square_sdf(q, 1.0), s_fn, tw_fn))
                                / (2.0 * eps),
                            (sweep_sdf(&helix, &helix_rmf, add(p, [0.0, eps, 0.0]), |q| square_sdf(q, 1.0), s_fn, tw_fn)
                                - sweep_sdf(&helix, &helix_rmf, sub(p, [0.0, eps, 0.0]), |q| square_sdf(q, 1.0), s_fn, tw_fn))
                                / (2.0 * eps),
                            (sweep_sdf(&helix, &helix_rmf, add(p, [0.0, 0.0, eps]), |q| square_sdf(q, 1.0), s_fn, tw_fn)
                                - sweep_sdf(&helix, &helix_rmf, sub(p, [0.0, 0.0, eps]), |q| square_sdf(q, 1.0), s_fn, tw_fn))
                                / (2.0 * eps),
                        ];
                        max_grad = max_grad.max(norm(g));
                    }
                }
            }
        }
        // Check sign-changing x-edges via bisection + central-difference normal (Hermite check).
        for ix in 0..19 {
            for iy in 0..20 {
                for iz in 0..12 {
                    let va = vals[(ix * 20 + iy) * 12 + iz];
                    let vb = vals[((ix + 1) * 20 + iy) * 12 + iz];
                    if (va < 0.0) != (vb < 0.0) {
                        crossings += 1;
                        let pa = [-7.0 + ix as f64 * step, -7.0 + iy as f64 * step, -1.0 + iz as f64 * step];
                        let pb = [-7.0 + (ix + 1) as f64 * step, -7.0 + iy as f64 * step, -1.0 + iz as f64 * step];
                        let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
                        for _ in 0..40 {
                            let mid = 0.5 * (lo + hi);
                            let pm = add(scale(pa, 1.0 - mid), scale(pb, mid));
                            let vm = sweep_sdf(&helix, &helix_rmf, pm, |q| square_sdf(q, 1.0), s_fn, tw_fn);
                            if (vm < 0.0) == (va < 0.0) {
                                lo = mid;
                            } else {
                                hi = mid;
                            }
                        }
                        let m = 0.5 * (lo + hi);
                        let pm = add(scale(pa, 1.0 - m), scale(pb, m));
                        let eps = step * 1e-3;
                        let gx = (sweep_sdf(&helix, &helix_rmf, add(pm, [eps, 0.0, 0.0]), |q| square_sdf(q, 1.0), s_fn, tw_fn)
                            - sweep_sdf(&helix, &helix_rmf, sub(pm, [eps, 0.0, 0.0]), |q| square_sdf(q, 1.0), s_fn, tw_fn))
                            / (2.0 * eps);
                        let expected_sign = if vb > va { 1.0 } else { -1.0 };
                        if !gx.is_finite() || gx * expected_sign <= 0.0 {
                            no_normal += 1;
                        }
                    }
                }
            }
        }
        println!(
            "sdf {label}: max_grad={max_grad:.4} crossings={crossings} no_normal={no_normal}"
        );
    }

    // 4. Steep scale (1.0 -> 3.0) and steep twist (0 -> 2*pi) on short line L=4 to measure |grad phi| > 1.
    let short = Curve3d::polyline(vec![[0.0, 0.0, 0.0], [0.0, 0.0, 4.0]]);
    let (short_rmf, _) = build_rmf(&short, 64, false);
    for (label, s_fn, tw_fn) in [
        ("steep_scale", (|t: f64| 1.0 + 2.0 * t) as fn(f64) -> f64, (|_: f64| 0.0) as fn(f64) -> f64),
        ("steep_twist", (|_: f64| 1.0) as fn(f64) -> f64, (|t: f64| TAU * t) as fn(f64) -> f64),
    ] {
        let mut max_grad = 0.0_f64;
        for ix in -8..=8 {
            for iy in -8..=8 {
                for iz in 1..7 {
                    let p = [ix as f64 * 0.5 + 0.25, iy as f64 * 0.5 + 0.25, iz as f64 * 0.5 + 0.25];
                    let v = sweep_sdf(&short, &short_rmf, p, |q| square_sdf(q, 1.0), s_fn, tw_fn);
                    if v.abs() <= 1.0 {
                        let eps = 1e-4;
                        let g = [
                            (sweep_sdf(&short, &short_rmf, add(p, [eps, 0.0, 0.0]), |q| square_sdf(q, 1.0), s_fn, tw_fn)
                                - sweep_sdf(&short, &short_rmf, sub(p, [eps, 0.0, 0.0]), |q| square_sdf(q, 1.0), s_fn, tw_fn))
                                / (2.0 * eps),
                            (sweep_sdf(&short, &short_rmf, add(p, [0.0, eps, 0.0]), |q| square_sdf(q, 1.0), s_fn, tw_fn)
                                - sweep_sdf(&short, &short_rmf, sub(p, [0.0, eps, 0.0]), |q| square_sdf(q, 1.0), s_fn, tw_fn))
                                / (2.0 * eps),
                            (sweep_sdf(&short, &short_rmf, add(p, [0.0, 0.0, eps]), |q| square_sdf(q, 1.0), s_fn, tw_fn)
                                - sweep_sdf(&short, &short_rmf, sub(p, [0.0, 0.0, eps]), |q| square_sdf(q, 1.0), s_fn, tw_fn))
                                / (2.0 * eps),
                        ];
                        max_grad = max_grad.max(norm(g));
                    }
                }
            }
        }
        println!("sdf {label}: max_grad={max_grad:.4}");
    }
}

/// Fit a bicubic B-spline surface through a regular grid `pts[i][j]` (nu x nv) at uniform parameters.
fn fit_surface(pts: &[Vec<Vec3f>]) -> NurbsSurface {
    let nu = pts.len();
    let nv = pts[0].len();
    let uu: Vec<f64> = (0..nu).map(|i| i as f64 / (nu - 1) as f64).collect();
    let vv: Vec<f64> = (0..nv).map(|j| j as f64 / (nv - 1) as f64).collect();
    let iu = Interpolation::new(&uu).unwrap();
    let iv = Interpolation::new(&vv).unwrap();
    let mut mid = vec![vec![[0.0; 3]; nv]; nu];
    for (i, row) in pts.iter().enumerate() {
        mid[i] = iv.solve(row).unwrap();
    }
    let mut ctrl = vec![vec![[0.0; 3]; nv]; nu];
    for j in 0..nv {
        let col: Vec<Vec3f> = (0..nu).map(|i| mid[i][j]).collect();
        let solved = iu.solve(&col).unwrap();
        for i in 0..nu {
            ctrl[i][j] = solved[i];
        }
    }
    let flat: Vec<Point3> = ctrl.iter().flatten().map(|&[x, y, z]| Point3::new(x, y, z)).collect();
    let weights = vec![1.0; nu * nv];
    NurbsSurface::new(
        [iu.degree(), iv.degree()],
        [iu.knots().to_vec(), iv.knots().to_vec()],
        flat,
        weights,
    )
    .unwrap()
}

/// Build a closed B-rep solid in arris for an open sweep of a 4-vertex square [-a, a]^2
/// along `curve` with `scale_fn` and `twist_fn`, using `n_stations` along the spine.
fn build_sweep_brep(
    curve: &Curve3d,
    a: f64,
    n_stations: usize,
    scale_fn: impl Fn(f64) -> f64,
    twist_fn: impl Fn(f64) -> f64,
) -> (Model, arris::topo::Body, f64) {
    // Clockwise square in local (u, v) so that S_u (along profile) x S_v (along spine) points OUTWARD.
    let poly: [[f64; 2]; 4] = [[-a, -a], [-a, a], [a, a], [a, -a]];
    let (rmf_table, _) = build_rmf(curve, n_stations.max(128), false);
    let knots = curve.knots();
    let (u0, u1) = (knots[0], knots[knots.len() - 1]);

    let eval_pt = |t: f64, q: [f64; 2]| -> Vec3f {
        let u = u0 + t * (u1 - u0);
        let f = eval_rmf(curve, &rmf_table, u);
        let s = scale_fn(t);
        let ang = twist_fn(t);
        let (sa, ca) = ang.sin_cos();
        let u_tw = add(scale(f.u, ca), scale(f.v, sa));
        let v_tw = add(scale(f.u, -sa), scale(f.v, ca));
        add(f.p, add(scale(u_tw, s * q[0]), scale(v_tw, s * q[1])))
    };

    // Fit 4 side NURBS surfaces (u along edge [0,1] degree 1, v along spine [0,1] degree 3).
    let mut side_surfs = Vec::with_capacity(4);
    let mut max_dev = 0.0_f64;
    for e in 0..4 {
        let p0 = poly[e];
        let p1 = poly[(e + 1) % 4];
        let mut grid = vec![vec![[0.0; 3]; n_stations]; 2];
        for j in 0..n_stations {
            let t = j as f64 / (n_stations - 1) as f64;
            grid[0][j] = eval_pt(t, p0);
            grid[1][j] = eval_pt(t, p1);
        }
        let surf = fit_surface(&grid);
        // Measure max deviation at midpoints between stations (u=0.5 is midpoint of the two degree-1 rows).
        let nv = surf.counts()[1];
        let row0: Vec<Vec3f> = (0..nv).map(|j| { let p = surf.control_points()[j]; [p.x, p.y, p.z] }).collect();
        let row1: Vec<Vec3f> = (0..nv).map(|j| { let p = surf.control_points()[nv + j]; [p.x, p.y, p.z] }).collect();
        let c0 = Curve3d::new(surf.degree()[1] as u32, surf.knots()[1].to_vec(), row0, vec![1.0; nv]);
        let c1 = Curve3d::new(surf.degree()[1] as u32, surf.knots()[1].to_vec(), row1, vec![1.0; nv]);
        for j in 0..(n_stations - 1) {
            let t = (j as f64 + 0.5) / (n_stations - 1) as f64;
            let exact = eval_pt(t, [0.5 * (p0[0] + p1[0]), 0.5 * (p0[1] + p1[1])]);
            let a0: Vec3f = point_3d(&c0, t).unwrap();
            let a1: Vec3f = point_3d(&c1, t).unwrap();
            let got = scale(add(a0, a1), 0.5);
            let err = norm(sub(got, exact));
            max_dev = max_dev.max(err);
        }
        side_surfs.push(surf);
    }

    // Assemble in arris: 8 vertices (4 at start t=0, 4 at end t=1), 12 edges (4 longitudinal + 4 start + 4 end), 6 faces.
    let mut m = Model::new(Precision::default()).unwrap();
    let tol = m.precision().default_tolerance;
    let mut v_keys = Vec::with_capacity(8);
    for t in [0.0, 1.0] {
        for q in poly {
            let p = eval_pt(t, q);
            v_keys.push(VertexSpec::New { point: Point3::new(p[0], p[1], p[2]), tolerance: tol });
        }
    }

    let mut edges = Vec::with_capacity(12);
    // 0..4: longitudinal edges (from start vertex i to end vertex 4+i) extracted from side_surfs[i] at u=0.
    for i in 0..4 {
        let s = &side_surfs[i];
        let nv = s.counts()[1];
        let ctrl: Vec<Point3> = (0..nv).map(|j| s.control_points()[j]).collect();
        let w = vec![1.0; nv];
        let nc = NurbsCurve::new(s.degree()[1], s.knots()[1].to_vec(), ctrl, w).unwrap();
        let cid = m.add_curve(Curve::Nurbs(nc));
        edges.push(EdgeSpec::New {
            geometry: EdgeGeometry::Curve {
                curve: cid,
                range: Interval::new(0.0, 1.0).unwrap(),
            },
            start: VertexKey::New(i),
            end: VertexKey::New(4 + i),
            tolerance: tol,
        });
    }
    // 4..8: start cap edges (vertex i -> (i+1)%4)
    for i in 0..4 {
        let s = &side_surfs[i];
        let nv = s.counts()[1];
        let p0 = s.control_points()[0];
        let p1 = s.control_points()[nv];
        let nc = NurbsCurve::new(1, vec![0.0, 0.0, 1.0, 1.0], vec![p0, p1], vec![1.0, 1.0]).unwrap();
        let cid = m.add_curve(Curve::Nurbs(nc));
        edges.push(EdgeSpec::New {
            geometry: EdgeGeometry::Curve {
                curve: cid,
                range: Interval::new(0.0, 1.0).unwrap(),
            },
            start: VertexKey::New(i),
            end: VertexKey::New((i + 1) % 4),
            tolerance: tol,
        });
    }
    // 8..12: end cap edges (vertex 4+i -> 4+(i+1)%4)
    for i in 0..4 {
        let s = &side_surfs[i];
        let nv = s.counts()[1];
        let p0 = s.control_points()[nv - 1];
        let p1 = s.control_points()[2 * nv - 1];
        let nc = NurbsCurve::new(1, vec![0.0, 0.0, 1.0, 1.0], vec![p0, p1], vec![1.0, 1.0]).unwrap();
        let cid = m.add_curve(Curve::Nurbs(nc));
        edges.push(EdgeSpec::New {
            geometry: EdgeGeometry::Curve {
                curve: cid,
                range: Interval::new(0.0, 1.0).unwrap(),
            },
            start: VertexKey::New(4 + i),
            end: VertexKey::New(4 + (i + 1) % 4),
            tolerance: tol,
        });
    }

    let line2 = |o: [f64; 2], d: [f64; 2]| -> Curve2 {
        Curve2::Line { origin: Point2::new(o[0], o[1]), direction: UnitVec2::new_normalize(Vec2::new(d[0], d[1])) }
    };

    let mut faces = Vec::with_capacity(6);
    // 4 side faces: poly is CW in (u, v) so S_u x S_v points INWARD -> Orientation::Reversed makes them OUTWARD.
    // Effective loop (seen from outside) is reversed from (u,v) CCW:
    // long edge i Fwd, end edge 8+i Fwd, long edge (i+1)%4 Rev, start edge 4+i Rev.
    for i in 0..4 {
        let sid = m.add_surface(Surface::Nurbs(side_surfs[i].clone()));
        let p0 = m.add_curve2(line2([0.0, 0.0], [1.0, 0.0]));
        let p1 = m.add_curve2(line2([1.0, 0.0], [0.0, 1.0]));
        let p2 = m.add_curve2(line2([0.0, 1.0], [1.0, 0.0]));
        let p3 = m.add_curve2(line2([0.0, 0.0], [0.0, 1.0]));
        faces.push(FaceSpec::New {
            surface: sid,
            orientation: Orientation::Reversed,
            loops: vec![vec![
                UseSpec { edge: EdgeKey::New(i), orientation: Orientation::Forward, pcurve: p3 },
                UseSpec { edge: EdgeKey::New(8 + i), orientation: Orientation::Forward, pcurve: p2 },
                UseSpec { edge: EdgeKey::New((i + 1) % 4), orientation: Orientation::Reversed, pcurve: p1 },
                UseSpec { edge: EdgeKey::New(4 + i), orientation: Orientation::Reversed, pcurve: p0 },
            ]],
            tolerance: tol,
        });
    }

    let add_cap = |m: &mut Model,
                   t: f64,
                   outward_sign: f64,
                   edge_offset: usize,
                   rev_loop: bool|
     -> FaceSpec {
        let u_param = u0 + t * (u1 - u0);
        let f = eval_rmf(curve, &rmf_table, u_param);
        let z_dir = Vec3::new(outward_sign * f.t[0], outward_sign * f.t[1], outward_sign * f.t[2]);
        let x_dir = Vec3::new(f.u[0], f.u[1], f.u[2]);
        let frame = Frame::new(Point3::new(f.p[0], f.p[1], f.p[2]), z_dir, x_dir).unwrap();
        let proj = |q: [f64; 2]| -> [f64; 2] {
            let p = eval_pt(t, q);
            let d = sub(p, f.p);
            let y_vec = cross([z_dir.x, z_dir.y, z_dir.z], [x_dir.x, x_dir.y, x_dir.z]);
            [dot(d, [x_dir.x, x_dir.y, x_dir.z]), dot(d, y_vec)]
        };
        let sid = m.add_surface(Surface::Plane { frame });
        let mut loop_uses = Vec::with_capacity(4);
        let order: Vec<usize> = if rev_loop { (0..4).rev().collect() } else { (0..4).collect() };
        for i in order {
            let a2 = proj(poly[i]);
            let b2 = proj(poly[(i + 1) % 4]);
            let c2 = arris::geom::NurbsCurve2::new(
                1,
                vec![0.0, 0.0, 1.0, 1.0],
                vec![Point2::new(a2[0], a2[1]), Point2::new(b2[0], b2[1])],
                vec![1.0, 1.0],
            )
            .unwrap();
            let pid = m.add_curve2(Curve2::Nurbs(c2));
            loop_uses.push(UseSpec {
                edge: EdgeKey::New(edge_offset + i),
                orientation: if rev_loop { Orientation::Reversed } else { Orientation::Forward },
                pcurve: pid,
            });
        }
        FaceSpec::New {
            surface: sid,
            orientation: Orientation::Forward,
            loops: vec![loop_uses],
            tolerance: tol,
        }
    };

    faces.push(add_cap(&mut m, 0.0, -1.0, 4, false));
    faces.push(add_cap(&mut m, 1.0, 1.0, 8, true));

    let assembly = Assembly { vertices: v_keys, edges, shells: vec![faces], ..Assembly::default() };
    let (builder, _) = Builder::assemble(&mut m, tol, assembly).unwrap();
    let built = builder.finish(&mut m, BodyKind::Solid).unwrap();
    (m, built.body, max_dev)
}

fn run_brep() {
    println!("## Part 3: B-rep fitting, arris Level::Full check, and mass_properties");
    let cases: Vec<(&str, Curve3d, f64, usize, bool, bool, Option<f64>)> = vec![
        ("F1_straight_sq", Curve3d::polyline(vec![[0.0, 0.0, 0.0], [0.0, 0.0, 10.0]]), 1.0, 5, false, false, Some(40.0)),
        ("F3_quarter_torus_sq", quarter_arc(10.0), 1.0, 17, false, false, Some(20.0 * PI)),
        ("F3_helix_const_sq", fixtures().into_iter().find(|(n, _)| *n == "F3_helix").unwrap().1, 0.75, 65, false, false, None),
        ("F3_helix_scale_twist_sq", fixtures().into_iter().find(|(n, _)| *n == "F3_helix").unwrap().1, 0.75, 65, true, true, None),
    ];
    for (name, curve, a, stations, use_scale, use_twist, exact_vol) in cases {
        let s_fn = |t: f64| if use_scale { 1.0 - 0.5 * t } else { 1.0 };
        let tw_fn = |t: f64| if use_twist { FRAC_PI_2 * t } else { 0.0 };
        let (m, body, max_dev) = build_sweep_brep(&curve, a, stations, s_fn, tw_fn);
        let fast_ok = check(&m, body, Level::Fast).is_ok();
        let full_ok = check(&m, body, Level::Full).is_ok();
        let props = mass_properties(&m, body, &Control::NONE).unwrap();
        if let Some(ev) = exact_vol {
            let rel = (props.volume - ev).abs() / ev;
            println!(
                "brep {name}: stations={stations} max_dev={max_dev:.3e} fast_ok={fast_ok} full_ok={full_ok} vol={:.6} exact={ev:.6} rel_err={rel:.3e}",
                props.volume
            );
        } else {
            println!(
                "brep {name}: stations={stations} max_dev={max_dev:.3e} fast_ok={fast_ok} full_ok={full_ok} vol={:.6}",
                props.volume
            );
        }
    }
}

fn main() {
    let mode = env::args().nth(1).unwrap_or_else(|| "all".to_string());
    match mode.as_str() {
        "frames" => run_frames(),
        "sdf" => run_sdf(),
        "brep" => run_brep(),
        "time_sdf" => run_sdf(),
        "time_brep" => run_brep(),
        _ => {
            run_frames();
            run_sdf();
            run_brep();
        }
    }
}
