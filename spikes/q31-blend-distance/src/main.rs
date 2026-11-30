//! Q31: how `Node::Blend` takes its operands' distances (ROADMAP.md §3, ADR-0035, ADR-0045).
//!
//! Compares three modes through the product's own `evaluate` and `Node::Offset(..., 0.0)`
//! (Hermite-QEF redistancing, ADR-0045):
//! - `current` (option c): operands' raw φ passed directly to the rolling-ball formula.
//! - `always_qef` (option a): every `Blend` operand wrapped in `Offset(op, 0.0)`.
//! - `structural` (option d): only operands whose subgraph is not a single exact-distance
//!   primitive (`Cylinder` / `Extrusion` / `Revolution` under `Transform` / `Composite`)
//!   are wrapped in `Offset(op, 0.0)`.
//!
//! Also measures quiet timings and peak RSS via `scripts/audit/timed.py` on `seam`, `housing`
//! (`m4_housing.json`), and ADR-0045's previously unmeasured QEF paths on `m3` and `m1`.

use std::error::Error;

use brodo::grid::Grid;
use stampino::{Settings, Unit, evaluate, redistance};
use stampino_param::primitives::cuboid;
use stampino_param::{
    Blend, BlendOperation, Curve, Cylinder, Extrusion, Graph, Law, MeridionalMap, Node, NodeId,
    Offset, OnMap, Profile, Ruled, Shell, Thickening, Transform, Union, graph_hash, read,
};

type BoxError = Box<dyn Error + Send + Sync>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Current,
    AlwaysQef,
    Structural,
}

impl Mode {
    const ALL: [Self; 3] = [Self::Current, Self::AlwaysQef, Self::Structural];

    fn name(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::AlwaysQef => "always_qef",
            Self::Structural => "structural",
        }
    }

    fn parse(s: &str) -> Result<Self, BoxError> {
        match s {
            "current" => Ok(Self::Current),
            "always_qef" => Ok(Self::AlwaysQef),
            "structural" => Ok(Self::Structural),
            other => Err(format!("unknown mode: {other}").into()),
        }
    }
}

/// Whether `id`'s subgraph is structurally a single exact-distance primitive (option d).
fn is_exact_distance(graph: &Graph, id: NodeId) -> Result<bool, BoxError> {
    match graph.get(id)? {
        Node::Cylinder(_) | Node::Extrusion(_) | Node::Revolution(_) => Ok(true),
        Node::Transform(t) => is_exact_distance(graph, t.operand()),
        Node::Composite(c) => match c.root() {
            Some(r) => is_exact_distance(graph, r),
            None => Ok(false),
        },
        _ => Ok(false),
    }
}

fn add_blend(
    graph: &mut Graph,
    mode: Mode,
    op: BlendOperation,
    a: NodeId,
    b: NodeId,
    r: f64,
) -> Result<NodeId, BoxError> {
    let wrap = |g: &mut Graph, id: NodeId| -> Result<NodeId, BoxError> {
        let need = match mode {
            Mode::Current => false,
            Mode::AlwaysQef => true,
            Mode::Structural => !is_exact_distance(g, id)?,
        };
        if need {
            Ok(g.add(Node::Offset(Offset::new(id, 0.0)))?)
        } else {
            Ok(id)
        }
    };
    let a = wrap(graph, a)?;
    let b = wrap(graph, b)?;
    Ok(graph.add(Node::Blend(Blend::new(op, a, b, r)))?)
}

fn round(a: f64, b: f64, r: f64) -> f64 {
    let (u, v) = ((r - a).max(0.0), (r - b).max(0.0));
    a.min(b).max(r) - u.hypot(v)
}

fn blended(op: BlendOperation, a: f64, b: f64, r: f64) -> f64 {
    match op {
        BlendOperation::Union => round(a, b, r),
        BlendOperation::Difference => -round(-a, b, r),
        BlendOperation::Intersection => -round(-a, -b, r),
    }
}

fn op_name(op: BlendOperation) -> &'static str {
    match op {
        BlendOperation::Union => "union",
        BlendOperation::Difference => "diff",
        BlendOperation::Intersection => "inter",
    }
}

fn box_dist(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> f64 {
    let q = [0, 1, 2].map(|k| (p[k] - 0.5 * (lo[k] + hi[k])).abs() - 0.5 * (hi[k] - lo[k]));
    let out = q.iter().map(|v| v.max(0.0).powi(2)).sum::<f64>().sqrt();
    out + q[0].max(q[1]).max(q[2]).min(0.0)
}

fn cyl_dist(p: [f64; 3], cx: f64, cy: f64, r: f64, z0: f64, z1: f64) -> f64 {
    let q = [(p[0] - cx).hypot(p[1] - cy) - r, (p[2] - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0)];
    q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0)
}

fn add_box(g: &mut Graph, lo: [f64; 3], hi: [f64; 3]) -> Result<NodeId, BoxError> {
    let rect = vec![[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]];
    Ok(g.add(Node::Extrusion(Extrusion::new(rect, lo[2], hi[2])))?)
}

fn add_disc(
    g: &mut Graph,
    cx: f64,
    cy: f64,
    r: f64,
    z0: f64,
    z1: f64,
) -> Result<NodeId, BoxError> {
    let circle = g.add(Node::Curve(Curve::circle([cx, cy], r)))?;
    Ok(g.add(Node::Extrusion(Extrusion::of(Profile::Curve(circle), z0, z1)))?)
}

fn centre(v: [i32; 3], h: f64) -> [f64; 3] {
    v.map(|i| (f64::from(i) + 0.5) * h)
}

fn voxels_in(lo: [f64; 3], hi: [f64; 3], h: f64) -> Vec<[i32; 3]> {
    let range = |k: usize| ((lo[k] / h).floor() as i32)..((hi[k] / h).ceil() as i32);
    let mut out = Vec::new();
    for z in range(2) {
        for y in range(1) {
            for x in range(0) {
                out.push([x, y, z]);
            }
        }
    }
    out
}

struct Stats {
    sign_diffs: usize,
    max_abs: f64,
    rms_band: f64,
    bit_diffs: usize,
}

fn compare_grid_to_fn(
    grid: &Grid<f32>,
    box_: &[[i32; 3]],
    h: f64,
    band: f64,
    want: impl Fn([f64; 3]) -> f64,
) -> Result<Stats, BoxError> {
    let mut sign_diffs = 0_usize;
    let mut max_abs = 0.0_f64;
    let mut sq_sum = 0.0_f64;
    let mut band_n = 0_usize;
    for &v in box_ {
        let got = f64::from(grid.value_at(v)?);
        let w = want(centre(v, h)).clamp(-band, band);
        if (got < 0.0) != (w < 0.0) {
            sign_diffs += 1;
        }
        let d = (got - w).abs();
        if d > max_abs {
            max_abs = d;
        }
        if got.abs() < band || w.abs() < band {
            sq_sum += d * d;
            band_n += 1;
        }
    }
    let rms_band = if band_n > 0 { (sq_sum / band_n as f64).sqrt() } else { 0.0 };
    Ok(Stats { sign_diffs, max_abs, rms_band, bit_diffs: 0 })
}

fn compare_grids(
    a: &Grid<f32>,
    b: &Grid<f32>,
    box_: &[[i32; 3]],
    band: f64,
) -> Result<Stats, BoxError> {
    let mut sign_diffs = 0_usize;
    let mut max_abs = 0.0_f64;
    let mut sq_sum = 0.0_f64;
    let mut band_n = 0_usize;
    let mut bit_diffs = 0_usize;
    for &v in box_ {
        let va = a.value_at(v)?;
        let vb = b.value_at(v)?;
        if va.to_bits() != vb.to_bits() {
            bit_diffs += 1;
        }
        let fa = f64::from(va);
        let fb = f64::from(vb);
        if (fa < 0.0) != (fb < 0.0) {
            sign_diffs += 1;
        }
        let d = (fa - fb).abs();
        if d > max_abs {
            max_abs = d;
        }
        if fa.abs() < band || fb.abs() < band {
            sq_sum += d * d;
            band_n += 1;
        }
    }
    let rms_band = if band_n > 0 { (sq_sum / band_n as f64).sqrt() } else { 0.0 };
    Ok(Stats { sign_diffs, max_abs, rms_band, bit_diffs })
}

/// Samples a fine grid at world point `p` by trilinear interpolation of voxel centres.
fn sample_trilinear(grid: &Grid<f32>, p: [f64; 3], h_fine: f64) -> Result<f64, BoxError> {
    let f = p.map(|c| c / h_fine - 0.5);
    let i0 = f.map(|c| c.floor() as i32);
    let t = [0, 1, 2].map(|k| f[k] - f64::from(i0[k]));
    let mut sum = 0.0;
    for dz in 0..=1 {
        let wz = if dz == 0 { 1.0 - t[2] } else { t[2] };
        for dy in 0..=1 {
            let wy = if dy == 0 { 1.0 - t[1] } else { t[1] };
            for dx in 0..=1 {
                let wx = if dx == 0 { 1.0 - t[0] } else { t[0] };
                let val = f64::from(grid.value_at([i0[0] + dx, i0[1] + dy, i0[2] + dz])?);
                sum += wx * wy * wz * val;
            }
        }
    }
    Ok(sum)
}

fn compare_grid_to_fine(
    coarse: &Grid<f32>,
    fine: &Grid<f32>,
    box_: &[[i32; 3]],
    h_coarse: f64,
    h_fine: f64,
    band: f64,
) -> Result<Stats, BoxError> {
    let mut sign_diffs = 0_usize;
    let mut max_abs = 0.0_f64;
    let mut sq_sum = 0.0_f64;
    let mut band_n = 0_usize;
    for &v in box_ {
        let got = f64::from(coarse.value_at(v)?);
        let w = sample_trilinear(fine, centre(v, h_coarse), h_fine)?.clamp(-band, band);
        if (got < 0.0) != (w < 0.0) {
            sign_diffs += 1;
        }
        let d = (got - w).abs();
        if d > max_abs {
            max_abs = d;
        }
        if got.abs() < band || w.abs() < band {
            sq_sum += d * d;
            band_n += 1;
        }
    }
    let rms_band = if band_n > 0 { (sq_sum / band_n as f64).sqrt() } else { 0.0 };
    Ok(Stats { sign_diffs, max_abs, rms_band, bit_diffs: 0 })
}

// --- Group 1: Seam probe (ADR-0045) ---

fn build_seam(
    mode: Mode,
    op: BlendOperation,
    r: f64,
    offset: [f64; 3],
) -> Result<(Graph, NodeId), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let a1 = add_box(&mut g, [-3.0, -1.1, -1.1], [0.9, 1.1, 1.1])?;
    let a2 = add_box(&mut g, [0.6, -1.1, -1.1], [3.0, 1.1, 1.1])?;
    let mut a = g.add(Node::Union(Union::new(vec![a1, a2])))?;
    let mut b = add_box(&mut g, [-0.5, -3.0, -0.4], [0.5, 3.0, 1.6])?;
    if offset != [0.0; 3] {
        a = g.add(Node::Transform(Transform::new(a).moved(offset)))?;
        b = g.add(Node::Transform(Transform::new(b).moved(offset)))?;
    }
    let root = add_blend(&mut g, mode, op, a, b, r)?;
    Ok((g, root))
}

fn run_group1() -> Result<(), BoxError> {
    println!("## Group 1: Seam probe (union vs single box, h=0.25, band=3)");
    let h = 0.25;
    let band_voxels = 3;
    let band = f64::from(band_voxels) * h;
    let settings = Settings::new(h, band_voxels)?;
    let box_ = voxels_in([-4.5, -4.5, -2.5], [4.5, 4.5, 3.5], h);
    let placements: [(&str, [f64; 3]); 2] = [
        ("on-lattice", [0.0, 0.0, 0.0]),
        ("off-lattice", [0.0371 * h, 0.0529 * h, 0.0613 * h]),
    ];

    for (pname, off) in placements {
        for r in [0.75, 1.5] {
            for op in [BlendOperation::Union, BlendOperation::Difference, BlendOperation::Intersection]
            {
                let want = |p: [f64; 3]| {
                    let q = [p[0] - off[0], p[1] - off[1], p[2] - off[2]];
                    let da = box_dist(q, [-3.0, -1.1, -1.1], [3.0, 1.1, 1.1]);
                    let db = box_dist(q, [-0.5, -3.0, -0.4], [0.5, 3.0, 1.6]);
                    blended(op, da, db, r)
                };
                for mode in Mode::ALL {
                    let (g, root) = build_seam(mode, op, r, off)?;
                    let sdf = evaluate(&g, root, &settings)?;
                    let st = compare_grid_to_fn(&sdf.grid, &box_, h, band, want)?;
                    if pname == "on-lattice"
                        && r == 0.75
                        && op == BlendOperation::Difference
                        && mode == Mode::Current
                    {
                        assert_eq!(
                            st.sign_diffs, 30,
                            "self-check failed: expected 30 sign diffs from ADR-0045 probe"
                        );
                    }
                    println!(
                        "seam {pname} r={r:.2} op={} mode={}: sign_diffs={} max_err={:.6e} ({:.6}h) rms_band={:.6e} ({:.6}h)",
                        op_name(op),
                        mode.name(),
                        st.sign_diffs,
                        st.max_abs,
                        st.max_abs / h,
                        st.rms_band,
                        st.rms_band / h,
                    );
                }
            }
        }
    }
    Ok(())
}

// --- Group 2: Q13 pairs (tests/blend.rs) ---

#[derive(Clone, Copy)]
enum Solid {
    Block([f64; 6]),
    Disc([f64; 5]),
}

impl Solid {
    fn dist(self, p: [f64; 3]) -> f64 {
        match self {
            Self::Block([x0, x1, y0, y1, z0, z1]) => box_dist(p, [x0, y0, z0], [x1, y1, z1]),
            Self::Disc([cx, cy, r, z0, z1]) => cyl_dist(p, cx, cy, r, z0, z1),
        }
    }

    fn bounds(self) -> [[f64; 3]; 2] {
        match self {
            Self::Block([x0, x1, y0, y1, z0, z1]) => [[x0, y0, z0], [x1, y1, z1]],
            Self::Disc([cx, cy, r, z0, z1]) => [[cx - r, cy - r, z0], [cx + r, cy + r, z1]],
        }
    }

    fn add(self, g: &mut Graph) -> Result<NodeId, BoxError> {
        match self {
            Self::Block([x0, x1, y0, y1, z0, z1]) => add_box(g, [x0, y0, z0], [x1, y1, z1]),
            Self::Disc([cx, cy, r, z0, z1]) => add_disc(g, cx, cy, r, z0, z1),
        }
    }
}

fn run_group2() -> Result<(), BoxError> {
    println!("\n## Group 2: Existing Q13 pairs (tests/blend.rs, h=0.25, band=3)");
    let h = 0.25;
    let band_voxels = 3;
    let band = f64::from(band_voxels) * h;
    let settings = Settings::new(h, band_voxels)?;

    let beam_x = Solid::Block([-3.0, 3.0, -1.0, 1.0, -1.0, 1.0]);
    let beam_y = Solid::Block([-1.0, 1.0, -3.0, 3.0, -0.5, 1.5]);
    let disc_a = Solid::Disc([0.0, 0.0, 2.0, -1.0, 3.0]);
    let disc_b = Solid::Disc([2.5, 0.0, 2.0, 0.0, 4.0]);
    let disc_c = Solid::Disc([2.0, 0.0, 1.5, -2.0, 2.0]);
    let pairs = [("beams", beam_x, beam_y), ("discs", disc_a, disc_b), ("beam-disc", beam_x, disc_c)];

    let mut worst_qef_err = 0.0_f64;
    let mut worst_qef_sign = 0_usize;
    let mut total_struct_bit_diffs = 0_usize;

    for (name, sa, sb) in pairs {
        let [la, ua] = sa.bounds();
        let [lb, ub] = sb.bounds();
        let lo = [0, 1, 2].map(|k| la[k].min(lb[k]) - band - 2.0 * h);
        let hi = [0, 1, 2].map(|k| ua[k].max(ub[k]) + band + 2.0 * h);
        let box_ = voxels_in(lo, hi, h);

        for r in [0.75, 3.0] {
            for op in [BlendOperation::Union, BlendOperation::Difference, BlendOperation::Intersection]
            {
                let want = |p: [f64; 3]| blended(op, sa.dist(p), sb.dist(p), r);
                let mut grids = Vec::new();
                for mode in Mode::ALL {
                    let mut g = Graph::new(Unit::Millimetre);
                    let a = sa.add(&mut g)?;
                    let b = sb.add(&mut g)?;
                    let root = add_blend(&mut g, mode, op, a, b, r)?;
                    let sdf = evaluate(&g, root, &settings)?;
                    grids.push(sdf.grid);
                }
                let st_cur = compare_grid_to_fn(&grids[0], &box_, h, band, want)?;
                let st_qef = compare_grid_to_fn(&grids[1], &box_, h, band, want)?;
                let st_str = compare_grids(&grids[0], &grids[2], &box_, band)?;
                worst_qef_err = worst_qef_err.max(st_qef.max_abs);
                worst_qef_sign = worst_qef_sign.max(st_qef.sign_diffs);
                total_struct_bit_diffs += st_str.bit_diffs;
                println!(
                    "q13 {name} r={r:.2} op={}: cur_max={:.6e} qef_sign={} qef_max={:.6e} ({:.6}h) struct_bit_diffs={}",
                    op_name(op),
                    st_cur.max_abs,
                    st_qef.sign_diffs,
                    st_qef.max_abs,
                    st_qef.max_abs / h,
                    st_str.bit_diffs,
                );
            }
        }
    }
    println!(
        "q13 summary: worst_qef_sign={worst_qef_sign} worst_qef_max={worst_qef_err:.6e} ({:.6}h) total_struct_bit_diffs={total_struct_bit_diffs}",
        worst_qef_err / h
    );
    Ok(())
}

// --- Group 3: Non-distance operand (Thickening + Cylinder) ---

fn build_thickening_blend(
    mode: Mode,
    op: BlendOperation,
    r: f64,
) -> Result<(Graph, NodeId), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let length = 4.0_f64.ln();
    let line = g.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [length, 0.3 * length]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = g.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = g.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(g.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = g.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    // Variable thickness law -> Lipschitz > 1, clearly non-distance field.
    let law = g.add(Node::Law(Law::linear(1.6, 0.4)))?;
    let blade = g.add(Node::Thickening(Thickening::new(surface, law, 2.0)))?;
    let cyl = g.add(Node::Cylinder(Cylinder::new(2.2, -1.0, 4.0)))?;
    let root = add_blend(&mut g, mode, op, blade, cyl, r)?;
    Ok((g, root))
}

fn run_group3() -> Result<(), BoxError> {
    println!("\n## Group 3: Non-distance operand (Thickening + Cylinder, h=0.5, r=1.0)");
    let h = 0.5;
    let h_mid = 0.25;
    let h_ref = 0.125;
    let band_voxels = 3;
    let band = f64::from(band_voxels) * h;
    let r = 1.0;
    let box_ = voxels_in([-3.0, -3.0, -2.0], [7.0, 4.0, 5.0], h);

    for op in [BlendOperation::Union, BlendOperation::Difference] {
        let (g_ref, root_ref) = build_thickening_blend(Mode::AlwaysQef, op, r)?;
        // Reference needs band wide enough to cover coarse band = 1.5 world units.
        let ref_band_voxels = (band / h_ref).ceil() as u32;
        let mid_band_voxels = (band / h_mid).ceil() as u32;
        let ref_sdf = evaluate(&g_ref, root_ref, &Settings::new(h_ref, ref_band_voxels)?)?;
        let mid_sdf = evaluate(&g_ref, root_ref, &Settings::new(h_mid, mid_band_voxels)?)?;
        let box_mid = voxels_in([-3.0, -3.0, -2.0], [7.0, 4.0, 5.0], h_mid);
        let ref_check = compare_grid_to_fine(&mid_sdf.grid, &ref_sdf.grid, &box_mid, h_mid, h_ref, band)?;
        println!(
            "thickening op={} ref_check(h=0.25 vs h=0.125): sign_diffs={} max_err={:.6e} ({:.6}h_coarse) rms_band={:.6e}",
            op_name(op),
            ref_check.sign_diffs,
            ref_check.max_abs,
            ref_check.max_abs / h,
            ref_check.rms_band,
        );

        let settings = Settings::new(h, band_voxels)?;
        for mode in Mode::ALL {
            let (g, root) = build_thickening_blend(mode, op, r)?;
            let sdf = evaluate(&g, root, &settings)?;
            let st = compare_grid_to_fine(&sdf.grid, &ref_sdf.grid, &box_, h, h_ref, band)?;
            println!(
                "thickening op={} mode={}: sign_diffs={} max_err={:.6e} ({:.6}h) rms_band={:.6e} ({:.6}h)",
                op_name(op),
                mode.name(),
                st.sign_diffs,
                st.max_abs,
                st.max_abs / h,
                st.rms_band,
                st.rms_band / h,
            );
        }
    }
    Ok(())
}

// --- Group 4: Nested blends (3-box nested + m4_housing) ---

fn build_nested_3box(mode: Mode, union_a: bool) -> Result<(Graph, NodeId), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let a = if union_a {
        let a1 = add_box(&mut g, [-3.0, -1.1, -1.1], [0.9, 1.1, 1.1])?;
        let a2 = add_box(&mut g, [0.6, -1.1, -1.1], [3.0, 1.1, 1.1])?;
        g.add(Node::Union(Union::new(vec![a1, a2])))?
    } else {
        add_box(&mut g, [-3.0, -1.1, -1.1], [3.0, 1.1, 1.1])?
    };
    let b = add_box(&mut g, [-0.5, -3.0, -0.4], [0.5, 3.0, 1.6])?;
    let inner = add_blend(&mut g, mode, BlendOperation::Union, a, b, 0.75)?;
    let c = add_box(&mut g, [-0.6, -0.6, -2.5], [0.6, 0.6, 2.5])?;
    let root = add_blend(&mut g, mode, BlendOperation::Difference, inner, c, 0.75)?;
    Ok((g, root))
}

fn build_housing(mode: Mode) -> Result<(Graph, NodeId), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let body = cuboid(&mut g, [40.0, 30.0, 20.0])?;
    let hollow = g.add(Node::Shell(Shell::new(body, 2.0)))?;
    let boss = g.add(Node::Cylinder(Cylinder::new(6.0, 0.0, 16.0)))?;
    let joined = add_blend(&mut g, mode, BlendOperation::Union, hollow, boss, 2.0)?;
    let hole = g.add(Node::Cylinder(Cylinder::new(3.0, -20.0, 30.0)))?;
    let root = add_blend(&mut g, mode, BlendOperation::Difference, joined, hole, 1.0)?;
    Ok((g, root))
}

fn run_group4() -> Result<(), BoxError> {
    println!("\n## Group 4a: Nested 3-box blend (h=0.25, r1=0.75, r2=0.75)");
    let h = 0.25;
    let h_mid = 0.125;
    let h_ref = 0.0625;
    let band_voxels = 3;
    let band = f64::from(band_voxels) * h;
    let box_ = voxels_in([-4.0, -4.0, -3.5], [4.0, 4.0, 3.5], h);

    // Reference: single-box A with always_qef at h=0.0625.
    let (g_ref, root_ref) = build_nested_3box(Mode::AlwaysQef, false)?;
    let ref_band = (band / h_ref).ceil() as u32;
    let mid_band = (band / h_mid).ceil() as u32;
    let ref_sdf = evaluate(&g_ref, root_ref, &Settings::new(h_ref, ref_band)?)?;
    let mid_sdf = evaluate(&g_ref, root_ref, &Settings::new(h_mid, mid_band)?)?;
    let box_mid = voxels_in([-4.0, -4.0, -3.5], [4.0, 4.0, 3.5], h_mid);
    let ref_check = compare_grid_to_fine(&mid_sdf.grid, &ref_sdf.grid, &box_mid, h_mid, h_ref, band)?;
    println!(
        "nested3 ref_check(h=0.125 vs h=0.0625): sign_diffs={} max_err={:.6e} ({:.6}h_coarse) rms_band={:.6e}",
        ref_check.sign_diffs,
        ref_check.max_abs,
        ref_check.max_abs / h,
        ref_check.rms_band,
    );

    let settings = Settings::new(h, band_voxels)?;
    for (label, union_a) in [("single-A", false), ("union-A", true)] {
        for mode in Mode::ALL {
            let (g, root) = build_nested_3box(mode, union_a)?;
            let sdf = evaluate(&g, root, &settings)?;
            let st = compare_grid_to_fine(&sdf.grid, &ref_sdf.grid, &box_, h, h_ref, band)?;
            println!(
                "nested3 {label} mode={}: sign_diffs={} max_err={:.6e} ({:.6}h) rms_band={:.6e} ({:.6}h)",
                mode.name(),
                st.sign_diffs,
                st.max_abs,
                st.max_abs / h,
                st.rms_band,
                st.rms_band / h,
            );
        }
    }

    println!("\n## Group 4b: m4_housing.json (h=0.5, band=3)");
    let path = format!(
        "{}/../../crates/stampino/tests/golden/m4_housing.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let (g_file, root_file) = read(&std::fs::read(&path)?)?;
    let (g_cur, root_cur) = build_housing(Mode::Current)?;
    assert_eq!(
        graph_hash(&g_file, root_file)?,
        graph_hash(&g_cur, root_cur)?,
        "build_housing(Current) must match m4_housing.json"
    );

    let hh = 0.5;
    let hband = 3.0 * hh;
    let hsettings = Settings::new(hh, 3)?;
    let hbox = voxels_in([-24.0, -19.0, -14.0], [24.0, 19.0, 22.0], hh);

    let mut grids = Vec::new();
    for mode in Mode::ALL {
        let (g, root) = build_housing(mode)?;
        grids.push(evaluate(&g, root, &hsettings)?.grid);
    }
    for (i, j) in [(0, 1), (0, 2), (1, 2)] {
        let st = compare_grids(&grids[i], &grids[j], &hbox, hband)?;
        println!(
            "housing {} vs {}: sign_diffs={} max_diff={:.6e} ({:.6}h) rms_band={:.6e}",
            Mode::ALL[i].name(),
            Mode::ALL[j].name(),
            st.sign_diffs,
            st.max_abs,
            st.max_abs / hh,
            st.rms_band,
        );
    }
    Ok(())
}

// --- Group 5: Timings (called via scripts/audit/timed.py --wait) ---

fn time_cmd(case: &str, mode_str: &str) -> Result<(), BoxError> {
    match case {
        "seam" => {
            let mode = Mode::parse(mode_str)?;
            let (g, root) = build_seam(mode, BlendOperation::Difference, 0.75, [0.0; 3])?;
            let sdf = evaluate(&g, root, &Settings::new(0.25, 3)?)?;
            println!(
                "time seam {}: leaves={}",
                mode.name(),
                sdf.grid.topology().leaf_count()
            );
        }
        "housing" => {
            let mode = Mode::parse(mode_str)?;
            let (g, root) = build_housing(mode)?;
            let sdf = evaluate(&g, root, &Settings::new(0.5, 3)?)?;
            println!(
                "time housing {}: leaves={}",
                mode.name(),
                sdf.grid.topology().leaf_count()
            );
        }
        "m1" | "m3" => {
            let (file, h) = if case == "m1" {
                ("m1_radial_impeller.json", 1.0)
            } else {
                ("m3_bracket.json", 0.5)
            };
            let path = format!("{}/../../crates/stampino/tests/golden/{file}", env!("CARGO_MANIFEST_DIR"));
            let (g, root) = read(&std::fs::read(&path)?)?;
            let base = Settings::new(h, Settings::DEFAULT_BAND)?;
            match mode_str {
                "eval" => {
                    let sdf = evaluate(&g, root, &base)?;
                    println!("time {case} eval h={h}: leaves={}", sdf.grid.topology().leaf_count());
                }
                "eval_hermite" => {
                    let s = base.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
                    let sdf = evaluate(&g, root, &s)?;
                    println!(
                        "time {case} eval_hermite h={h}: leaves={}",
                        sdf.grid.topology().leaf_count()
                    );
                }
                "redistance" => {
                    let sdf = redistance(&g, root, &base)?;
                    println!(
                        "time {case} redistance h={h}: leaves={}",
                        sdf.grid.topology().leaf_count()
                    );
                }
                other => return Err(format!("unknown timing mode for {case}: {other}").into()),
            }
        }
        other => return Err(format!("unknown timing case: {other}").into()),
    }
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("time") {
        let case = args.get(2).ok_or("usage: time <seam|housing|m1|m3> <mode>")?;
        let mode = args.get(3).ok_or("usage: time <seam|housing|m1|m3> <mode>")?;
        return time_cmd(case, mode);
    }
    run_group1()?;
    run_group2()?;
    run_group3()?;
    run_group4()?;
    Ok(())
}
