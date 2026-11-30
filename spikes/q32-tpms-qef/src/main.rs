use std::env;
use std::error::Error;
use std::f64::consts::TAU;

use brodo::accessor::ValueAccessor;
use brodo::tree::Axis;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{
    Blend, BlendOperation, CircularPattern, Extrusion, Graph, Node, NodeId, Offset, Shell, Tpms,
    TpmsKind, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    kind: TpmsKind,
    period: f64,
    thickness: f64,
    lo: [f64; 3],
    hi: [f64; 3],
    angle_z: f64,
}

fn kind_name(kind: TpmsKind) -> &'static str {
    match kind {
        TpmsKind::Gyroid => "gyroid",
        TpmsKind::SchwarzP => "schwarzp",
        TpmsKind::Diamond => "diamond",
    }
}

fn rot_z(p: [f64; 3], angle: f64) -> [f64; 3] {
    let (s, c) = angle.sin_cos();
    [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]]
}

fn field(kind: TpmsKind, period: f64, angle_z: f64, world: [f64; 3]) -> (f64, [f64; 3]) {
    let p = if angle_z == 0.0 { world } else { rot_z(world, -angle_z) };
    let k = TAU / period;
    let [x, y, z] = p.map(|c| c * k);
    let ((sx, cx), (sy, cy), (sz, cz)) = (x.sin_cos(), y.sin_cos(), z.sin_cos());
    let (v, g) = match kind {
        TpmsKind::Gyroid => (
            sx * cy + sy * cz + sz * cx,
            [cx * cy - sz * sx, -sx * sy + cy * cz, -sy * sz + cz * cx],
        ),
        TpmsKind::SchwarzP => (cx + cy + cz, [-sx, -sy, -sz]),
        TpmsKind::Diamond => (
            sx * sy * sz + sx * cy * cz + cx * sy * cz + cx * cy * sz,
            [
                cx * sy * sz + cx * cy * cz - sx * sy * cz - sx * cy * sz,
                sx * cy * sz - sx * sy * cz + cx * cy * cz - cx * sy * sz,
                sx * sy * cz - sx * cy * sz - cx * sy * sz + cx * cy * cz,
            ],
        ),
    };
    let gw = g.map(|c| c * k);
    let gw = if angle_z == 0.0 { gw } else { rot_z(gw, angle_z) };
    (v, gw)
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn foot(kind: TpmsKind, period: f64, angle_z: f64, q: [f64; 3], start: [f64; 3]) -> [f64; 3] {
    let mut x = start;
    for _ in 0..200 {
        for _ in 0..4 {
            let (v, g) = field(kind, period, angle_z, x);
            let gg = g[0] * g[0] + g[1] * g[1] + g[2] * g[2];
            if gg == 0.0 {
                break;
            }
            x = [x[0] - v * g[0] / gg, x[1] - v * g[1] / gg, x[2] - v * g[2] / gg];
        }
        let (_, g) = field(kind, period, angle_z, x);
        let norm = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
        if norm == 0.0 {
            break;
        }
        let n = [g[0] / norm, g[1] / norm, g[2] / norm];
        let d = [q[0] - x[0], q[1] - x[1], q[2] - x[2]];
        let along = d[0] * n[0] + d[1] * n[1] + d[2] * n[2];
        let step = [0.5 * (d[0] - along * n[0]), 0.5 * (d[1] - along * n[1]), 0.5 * (d[2] - along * n[2])];
        x = [x[0] + step[0], x[1] + step[1], x[2] + step[2]];
        if step[0].abs() < 1e-12 && step[1].abs() < 1e-12 && step[2].abs() < 1e-12 {
            break;
        }
    }
    x
}

fn surface_foot_step(kind: TpmsKind, period: f64, angle_z: f64, q: [f64; 3], step: f64) -> [f64; 3] {
    let mut best = None::<([f64; 3], f64)>;
    for dz in [-step, 0.0, step] {
        for dy in [-step, 0.0, step] {
            for dx in [-step, 0.0, step] {
                let s = [q[0] + dx, q[1] + dy, q[2] + dz];
                let x = foot(kind, period, angle_z, q, s);
                let (fv, _) = field(kind, period, angle_z, x);
                if fv.abs() > 1e-8 {
                    continue;
                }
                let d = dist(q, x);
                if best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((x, d));
                }
            }
        }
    }
    best.map_or(q, |(x, _)| x)
}

fn surface_foot(c: Case, q: [f64; 3], h: f64) -> [f64; 3] {
    surface_foot_step(c.kind, c.period, c.angle_z, q, 0.5 * h)
}

fn box_sdf(lo: [f64; 3], hi: [f64; 3], p: [f64; 3]) -> f64 {
    let mut outside_sq = 0.0;
    let mut inside = f64::NEG_INFINITY;
    for a in 0..3 {
        let d = (lo[a] - p[a]).max(p[a] - hi[a]);
        if d > 0.0 {
            outside_sq += d * d;
        }
        inside = inside.max(d);
    }
    if outside_sq > 0.0 { outside_sq.sqrt() } else { inside }
}

fn build_case(c: Case) -> Result<(Graph, NodeId), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let sq = vec![[c.lo[0], c.lo[1]], [c.hi[0], c.lo[1]], [c.hi[0], c.hi[1]], [c.lo[0], c.hi[1]]];
    let cube = g.add(Node::Extrusion(Extrusion::new(sq, c.lo[2], c.hi[2])))?;
    let tpms = g.add(Node::Tpms(Tpms::new(c.kind, cube, c.period, c.thickness)))?;
    let root = if c.angle_z == 0.0 {
        tpms
    } else {
        // 3-way circular pattern places copies at 0, 2pi/3, 4pi/3; we measure the 2pi/3 copy.
        g.add(Node::CircularPattern(CircularPattern::new(tpms, 3)))?
    };
    Ok((g, root))
}

fn verify_reference() {
    println!("## Reference verification (h=0.5, band voxels in [0,10]^3)");
    let h = 0.5_f64;
    for kind in [TpmsKind::Gyroid, TpmsKind::SchwarzP, TpmsKind::Diamond] {
        let mut max_f = 0.0_f64;
        let mut max_align = 0.0_f64;
        let mut max_step_diff = 0.0_f64;
        let mut count = 0_usize;
        for iz in 2..18 {
            for iy in 2..18 {
                for ix in 2..18 {
                    let q = [(ix as f64 + 0.5) * h, (iy as f64 + 0.5) * h, (iz as f64 + 0.5) * h];
                    let f1 = surface_foot_step(kind, 10.0, 0.0, q, 0.5 * h);
                    let d1 = dist(q, f1);
                    if (d1 - 0.5).abs() > 1.5 {
                        continue;
                    }
                    let f2 = surface_foot_step(kind, 10.0, 0.0, q, 0.75 * h);
                    let d2 = dist(q, f2);
                    max_step_diff = max_step_diff.max((d1 - d2).abs());
                    let (fv, gv) = field(kind, 10.0, 0.0, f1);
                    max_f = max_f.max(fv.abs());
                    let gnorm = (gv[0] * gv[0] + gv[1] * gv[1] + gv[2] * gv[2]).sqrt();
                    if d1 > 1e-6 && gnorm > 0.0 {
                        let u = [(q[0] - f1[0]) / d1, (q[1] - f1[1]) / d1, (q[2] - f1[2]) / d1];
                        let n = [gv[0] / gnorm, gv[1] / gnorm, gv[2] / gnorm];
                        let cx = u[1] * n[2] - u[2] * n[1];
                        let cy = u[2] * n[0] - u[0] * n[2];
                        let cz = u[0] * n[1] - u[1] * n[0];
                        max_align = max_align.max((cx * cx + cy * cy + cz * cz).sqrt());
                    }
                    count += 1;
                }
            }
        }
        println!(
            "ref {} n={} max_abs_f={:.6e} max_align={:.6e} max_step_diff={:.6e}",
            kind_name(kind),
            count,
            max_f,
            max_align,
            max_step_diff
        );
    }
}

struct Metrics {
    wall_n: usize,
    wall_max: f64,
    wall_rms: f64,
    band_n: usize,
    band_max: f64,
    band_rms: f64,
}

fn measure_case(c: Case, h: f64) -> Result<Metrics, BoxError> {
    let (graph, root) = build_case(c)?;
    let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
    let sdf = evaluate(&graph, root, &settings)?;
    let band = settings.band_width();
    let half_t = 0.5 * c.thickness;
    let t = sdf.grid.topology();
    let mut acc = ValueAccessor::new(t, sdf.grid.field())?;

    let mut wall_n = 0_usize;
    let mut wall_max = 0.0_f64;
    let mut wall_sq = 0.0_f64;
    let mut band_n = 0_usize;
    let mut band_max = 0.0_f64;
    let mut band_sq = 0.0_f64;

    let sheet_decides = |p: [f64; 3], val: f64| -> bool {
        let local = if c.angle_z == 0.0 { p } else { rot_z(p, -c.angle_z) };
        let b = box_sdf(c.lo, c.hi, local);
        b < -h && b < val - 1e-3
    };

    for n in t.leaf_numbers() {
        for v in t.leaf_voxels(n)? {
            let p = [(v[0] as f64 + 0.5) * h, (v[1] as f64 + 0.5) * h, (v[2] as f64 + 0.5) * h];
            let val = f64::from(acc.get(v));
            if !sheet_decides(p, val) {
                continue;
            }
            if val.abs() < band - 1e-4 {
                let d_ref = dist(p, surface_foot(c, p, h)) - half_t;
                let err = (val - d_ref).abs();
                band_n += 1;
                band_max = band_max.max(err);
                band_sq += err * err;
            }
            for axis in 0..3 {
                let mut v2 = v;
                v2[axis] += 1;
                let p2 = [
                    (v2[0] as f64 + 0.5) * h,
                    (v2[1] as f64 + 0.5) * h,
                    (v2[2] as f64 + 0.5) * h,
                ];
                let val2 = f64::from(acc.get(v2));
                if !sheet_decides(p2, val2) {
                    continue;
                }
                if (val < 0.0) != (val2 < 0.0) {
                    let frac = val / (val - val2);
                    let mut pc = p;
                    pc[axis] += frac * h;
                    let d_ref = dist(pc, surface_foot(c, pc, h));
                    let err = (d_ref - half_t).abs();
                    wall_n += 1;
                    wall_max = wall_max.max(err);
                    wall_sq += err * err;
                }
            }
        }
    }
    Ok(Metrics {
        wall_n,
        wall_max,
        wall_rms: if wall_n > 0 { (wall_sq / wall_n as f64).sqrt() } else { 0.0 },
        band_n,
        band_max,
        band_rms: if band_n > 0 { (band_sq / band_n as f64).sqrt() } else { 0.0 },
    })
}

fn grids_bit_equal(a: &brodo::grid::Grid<f32>, b: &brodo::grid::Grid<f32>) -> Result<bool, BoxError> {
    let (ta, tb) = (a.topology(), b.topology());
    if ta.leaf_count() != tb.leaf_count() {
        return Ok(false);
    }
    let mut acc_a = ValueAccessor::new(ta, a.field())?;
    let mut acc_b = ValueAccessor::new(tb, b.field())?;
    for n in ta.leaf_numbers() {
        for v in ta.leaf_voxels(n)? {
            if acc_a.get(v).to_bits() != acc_b.get(v).to_bits() {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn measure_hermite(label: &str, c: Case, h: f64) -> Result<(), BoxError> {
    let (graph, root) = build_case(c)?;
    let s_plain = Settings::new(h, Settings::DEFAULT_BAND)?;
    let s_herm = s_plain.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf_plain = evaluate(&graph, root, &s_plain)?;
    let res = evaluate(&graph, root, &s_herm);
    let sdf_herm = match res {
        Ok(s) => s,
        Err(e) => {
            println!("hermite {} {} h={:.2} ERR={}", label, c.name, h, e);
            return Ok(());
        }
    };
    let sdf_same = grids_bit_equal(&sdf_plain.grid, &sdf_herm.grid)?;
    let herm = sdf_herm.hermite.as_ref().ok_or("missing hermite")?;
    let t = herm.topology();
    let half_t = 0.5 * c.thickness;
    let mut sheet_n = 0_usize;
    let mut max_dist_err = 0.0_f64;
    let mut max_ang_err = 0.0_f64;
    let mut wrong_dir = 0_usize;
    let mut total_n = 0_usize;

    for n in t.leaf_numbers() {
        let signs = herm.signs().leaf(t, n)?;
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                let Some(cr) = herm.crossings().get(n, a, i) else {
                    continue;
                };
                total_n += 1;
                let normal = cr.normal.map(f64::from);
                let expected_sign = if signs[i] == 1 { 1.0 } else { -1.0 };
                if normal[axis] * expected_sign <= 0.0 {
                    wrong_dir += 1;
                }
                let gname = herm.group_names().get(cr.group as usize).map(String::as_str).unwrap_or("");
                if !gname.contains("tpms") {
                    continue;
                }
                let mut pc = [f64::from(v[0]) * h, f64::from(v[1]) * h, f64::from(v[2]) * h];
                pc[axis] += f64::from(cr.fraction) * h;
                if c.angle_z != 0.0 {
                    let local = rot_z(pc, -c.angle_z);
                    if box_sdf(c.lo, c.hi, local) > 0.5 * h {
                        continue;
                    }
                }
                let ft = surface_foot(c, pc, h);
                let d_ref = dist(pc, ft);
                let d_err = (d_ref - half_t).abs();
                max_dist_err = max_dist_err.max(d_err);
                if d_ref > 1e-9 {
                    let ref_n = [(pc[0] - ft[0]) / d_ref, (pc[1] - ft[1]) / d_ref, (pc[2] - ft[2]) / d_ref];
                    let dot = (normal[0] * ref_n[0] + normal[1] * ref_n[1] + normal[2] * ref_n[2]).clamp(-1.0, 1.0);
                    let ang = dot.acos();
                    max_ang_err = max_ang_err.max(ang);
                }
                sheet_n += 1;
            }
        }
    }
    println!(
        "hermite {} {} h={:.2} ok total={} sheet={} sdf_same={} wrong_dir={} max_dist_err={:.6e} max_ang_err={:.6e}",
        label, c.name, h, total_n, sheet_n, sdf_same, wrong_dir, max_dist_err, max_ang_err
    );
    Ok(())
}

fn measure_compositions(label: &str) -> Result<(), BoxError> {
    let h = 0.5_f64;
    let s_plain = Settings::new(h, Settings::DEFAULT_BAND)?;
    let s_herm = s_plain.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;

    // 1. Tpms with Union body
    let mut g1 = Graph::new(Unit::Millimetre);
    let b1 = g1.add(Node::Extrusion(Extrusion::new(
        vec![[0.13, 0.29], [7.13, 0.29], [7.13, 7.29], [0.13, 7.29]],
        0.41,
        7.41,
    )))?;
    let b2 = g1.add(Node::Extrusion(Extrusion::new(
        vec![[3.13, 3.29], [10.13, 3.29], [10.13, 10.29], [3.13, 10.29]],
        3.41,
        10.41,
    )))?;
    let u = g1.add(Node::Union(Union::new(vec![b1, b2])))?;
    let r1 = g1.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, u, 10.0, 1.0)))?;

    // 2. Shell(Tpms)
    let mut g2 = Graph::new(Unit::Millimetre);
    let c2 = g2.add(Node::Extrusion(Extrusion::new(
        vec![[0.13, 0.29], [10.13, 0.29], [10.13, 10.29], [0.13, 10.29]],
        0.41,
        10.41,
    )))?;
    let t2 = g2.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, c2, 10.0, 2.0)))?;
    let r2 = g2.add(Node::Shell(Shell::new(t2, 0.5)))?;

    // 3. Offset(Tpms)
    let mut g3 = Graph::new(Unit::Millimetre);
    let c3 = g3.add(Node::Extrusion(Extrusion::new(
        vec![[0.13, 0.29], [10.13, 0.29], [10.13, 10.29], [0.13, 10.29]],
        0.41,
        10.41,
    )))?;
    let t3 = g3.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, c3, 10.0, 1.0)))?;
    let r3 = g3.add(Node::Offset(Offset::new(t3, 0.25)))?;

    // 4. Blend(Union, Tpms, Box)
    let mut g4 = Graph::new(Unit::Millimetre);
    let c4 = g4.add(Node::Extrusion(Extrusion::new(
        vec![[0.13, 0.29], [10.13, 0.29], [10.13, 10.29], [0.13, 10.29]],
        0.41,
        10.41,
    )))?;
    let t4 = g4.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, c4, 10.0, 1.0)))?;
    let bx = g4.add(Node::Extrusion(Extrusion::new(
        vec![[3.13, 3.29], [7.13, 3.29], [7.13, 7.29], [3.13, 7.29]],
        0.41,
        10.41,
    )))?;
    let r4 = g4.add(Node::Blend(Blend::new(BlendOperation::Union, t4, bx, 0.75)))?;

    let cases: [(&str, &Graph, NodeId); 4] = [
        ("tpms_of_union", &g1, r1),
        ("shell_of_tpms", &g2, r2),
        ("offset_of_tpms", &g3, r3),
        ("blend_with_tpms", &g4, r4),
    ];
    for (name, g, r) in cases {
        let sdf = evaluate(g, r, &s_plain)?;
        let leaves = sdf.grid.topology().leaf_count();
        let mut inside_voxels = 0_usize;
        let t = sdf.grid.topology();
        let mut acc = ValueAccessor::new(t, sdf.grid.field())?;
        for n in t.leaf_numbers() {
            for v in t.leaf_voxels(n)? {
                if acc.get(v) < 0.0 {
                    inside_voxels += 1;
                }
            }
        }
        let herm_status = match evaluate(g, r, &s_herm) {
            Ok(sh) => {
                let herm = sh.hermite.as_ref().ok_or("missing hermite")?;
                let ht = herm.topology();
                let mut cnt = 0_usize;
                for n in ht.leaf_numbers() {
                    for a in Axis::ALL {
                        for (i, _) in ht.leaf_voxels(n)?.enumerate() {
                            if herm.crossings().get(n, a, i).is_some() {
                                cnt += 1;
                            }
                        }
                    }
                }
                format!("ok crossings={cnt}")
            }
            Err(e) => format!("ERR={e}"),
        };
        println!(
            "comp {} {} leaves={} inside_voxels={} hermite={}",
            label, name, leaves, inside_voxels, herm_status
        );
    }
    Ok(())
}

fn run_all(label: &str) -> Result<(), BoxError> {
    if label == "current" {
        verify_reference();
    }
    println!("## Group 1: Core 3 surfaces convergence ({})", label);
    let placements: [(&str, [f64; 3], [f64; 3]); 2] = [
        ("on-lattice", [0.0, 0.0, 0.0], [10.0, 10.0, 10.0]),
        ("off-lattice", [0.13, 0.29, 0.41], [10.13, 10.29, 10.41]),
    ];
    for kind in [TpmsKind::Gyroid, TpmsKind::SchwarzP, TpmsKind::Diamond] {
        for (pname, lo, hi) in placements {
            let c = Case {
                name: kind_name(kind),
                kind,
                period: 10.0,
                thickness: 1.0,
                lo,
                hi,
                angle_z: 0.0,
            };
            let m10 = measure_case(c, 1.0)?;
            let m05 = measure_case(c, 0.5)?;
            let m025 = measure_case(c, 0.25)?;
            for (h, m) in [(1.0, &m10), (0.5, &m05), (0.25, &m025)] {
                println!(
                    "g1 {} {} {} h={:.2} wall_n={} wall_max={:.6e} wall_rms={:.6e} band_n={} band_max={:.6e} band_rms={:.6e}",
                    label,
                    c.name,
                    pname,
                    h,
                    m.wall_n,
                    m.wall_max,
                    m.wall_rms,
                    m.band_n,
                    m.band_max,
                    m.band_rms
                );
            }
            println!(
                "g1_ratio {} {} {} wall_10_05={:.3} wall_05_025={:.3} band_10_05={:.3} band_05_025={:.3}",
                label,
                c.name,
                pname,
                m10.wall_max / m05.wall_max,
                m05.wall_max / m025.wall_max,
                m10.band_max / m05.band_max,
                m05.band_max / m025.band_max
            );
        }
    }

    println!("## Group 2: ADR-0033 cases and rotation (h=0.5, {})", label);
    let g2_cases = [
        Case {
            name: "schwarzp_p20_t4",
            kind: TpmsKind::SchwarzP,
            period: 20.0,
            thickness: 4.0,
            lo: [0.0, 0.0, 0.0],
            hi: [10.0, 10.0, 10.0],
            angle_z: 0.0,
        },
        Case {
            name: "schwarzp_p10_t2",
            kind: TpmsKind::SchwarzP,
            period: 10.0,
            thickness: 2.0,
            lo: [0.0, 0.0, 0.0],
            hi: [10.0, 10.0, 10.0],
            angle_z: 0.0,
        },
        Case {
            name: "gyroid_rot120",
            kind: TpmsKind::Gyroid,
            period: 10.0,
            thickness: 1.0,
            lo: [8.13, -4.71, 0.41],
            hi: [18.13, 5.29, 10.41],
            angle_z: TAU / 3.0,
        },
    ];
    for c in g2_cases {
        let m = measure_case(c, 0.5)?;
        println!(
            "g2 {} {} h=0.50 wall_n={} wall_max={:.6e} wall_rms={:.6e} band_n={} band_max={:.6e} band_rms={:.6e}",
            label, c.name, m.wall_n, m.wall_max, m.wall_rms, m.band_n, m.band_max, m.band_rms
        );
    }

    println!("## Group 3: Hermite data (h=0.5, {})", label);
    let g3_cases = [
        Case {
            name: "gyroid_off",
            kind: TpmsKind::Gyroid,
            period: 10.0,
            thickness: 1.0,
            lo: [0.13, 0.29, 0.41],
            hi: [10.13, 10.29, 10.41],
            angle_z: 0.0,
        },
        Case {
            name: "schwarzp_off",
            kind: TpmsKind::SchwarzP,
            period: 10.0,
            thickness: 1.0,
            lo: [0.13, 0.29, 0.41],
            hi: [10.13, 10.29, 10.41],
            angle_z: 0.0,
        },
        Case {
            name: "diamond_off",
            kind: TpmsKind::Diamond,
            period: 10.0,
            thickness: 1.0,
            lo: [0.13, 0.29, 0.41],
            hi: [10.13, 10.29, 10.41],
            angle_z: 0.0,
        },
        g2_cases[0],
        g2_cases[2],
    ];
    for c in g3_cases {
        measure_hermite(label, c, 0.5)?;
    }

    println!("## Group 4: Surrounding nodes (h=0.5, {})", label);
    measure_compositions(label)?;
    Ok(())
}

fn run_time(case_name: &str) -> Result<(), BoxError> {
    let (kind, h, with_h) = match case_name {
        "gyroid_05" => (TpmsKind::Gyroid, 0.5, false),
        "schwarzp_05" => (TpmsKind::SchwarzP, 0.5, false),
        "diamond_05" => (TpmsKind::Diamond, 0.5, false),
        "gyroid_05_h" => (TpmsKind::Gyroid, 0.5, true),
        "schwarzp_05_h" => (TpmsKind::SchwarzP, 0.5, true),
        "diamond_05_h" => (TpmsKind::Diamond, 0.5, true),
        "gyroid_025" => (TpmsKind::Gyroid, 0.25, false),
        "schwarzp_025" => (TpmsKind::SchwarzP, 0.25, false),
        "diamond_025" => (TpmsKind::Diamond, 0.25, false),
        "gyroid_025_h" => (TpmsKind::Gyroid, 0.25, true),
        _ => return Err(format!("unknown time case: {case_name}").into()),
    };
    let c = Case {
        name: "time",
        kind,
        period: 10.0,
        thickness: 1.0,
        lo: [0.13, 0.29, 0.41],
        hi: [10.13, 10.29, 10.41],
        angle_z: 0.0,
    };
    let (graph, root) = build_case(c)?;
    let mut settings = Settings::new(h, Settings::DEFAULT_BAND)?;
    if with_h {
        settings = settings.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    }
    let sdf = evaluate(&graph, root, &settings)?;
    println!("time_done {} leaves={} hermite={}", case_name, sdf.grid.topology().leaf_count(), sdf.hermite.is_some());
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("run") => {
            let label = args.get(2).map(String::as_str).unwrap_or("current");
            run_all(label)
        }
        Some("time") => {
            let case = args.get(2).map(String::as_str).ok_or("missing time case")?;
            run_time(case)
        }
        _ => Err("usage: q32-tpms-qef <run <label> | time <case>>".into()),
    }
}
