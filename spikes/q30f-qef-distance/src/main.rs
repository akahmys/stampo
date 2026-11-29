//! Q30f: Hermite-derived Dual Contouring (QEF) surface distance measured against:
//! 1. Exact box distance on Q29b/Q30's fixtures across 10 translational + 3 rotated placements
//! 2. Sign disagreements vs R (merged solid) and seam splits on offset in/out and shell
//! 3. Exact closed-form distances on cylinder, sphere, torus across h = 1.0, 0.5, 0.25
//! 4. M3 bracket (h = 0.5) against R on offset in/out, shell, opening, closing
//! 5. Universality on Blend, Tpms, M1 impeller, and 2-step opening/closing

mod qef;

use std::collections::BTreeSet;

use qef::{QefMode, dc_mesh};
use stampino::mesh::{Mesh, surface_nets};
use stampino::q30f::{MeshDistance, offset_with_mesh, shell_with_mesh};
use stampino::{Sdf, Settings, Unit, evaluate, offset};
use stampino_param::primitives::{sphere, torus};
use stampino_param::{
    Blend, BlendOperation, CircularPattern, Cylinder, Difference, Extrusion, Graph, Intersection,
    Node, NodeId, Shell, Tpms, TpmsKind, Transform, Union,
};

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type Build = fn(&mut Graph) -> Result<NodeId, BoxError>;

const R_OFFSET: f64 = 0.5;
const WALL: f64 = 1.0;

fn cuboid(g: &mut Graph, lo: [f64; 3], hi: [f64; 3]) -> Result<NodeId, BoxError> {
    let square = vec![[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]];
    Ok(g.add(Node::Extrusion(Extrusion::new(square, lo[2], hi[2])))?)
}

fn stack(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-2.0, -2.0, -2.0], [2.0, 2.0, 0.0])?;
    let b = cuboid(g, [-2.0, -2.0, 0.0], [2.0, 2.0, 2.0])?;
    Ok(g.add(Node::Union(Union::new(vec![a, b])))?)
}
fn stack_merged(g: &mut Graph) -> Result<NodeId, BoxError> {
    cuboid(g, [-2.0, -2.0, -2.0], [2.0, 2.0, 2.0])
}

fn ring(g: &mut Graph) -> Result<NodeId, BoxError> {
    let block = cuboid(g, [0.0, 0.0, -1.0], [2.0, 2.0, 1.0])?;
    Ok(g.add(Node::CircularPattern(CircularPattern::new(block, 4)))?)
}
fn ring_merged(g: &mut Graph) -> Result<NodeId, BoxError> {
    cuboid(g, [-2.0, -2.0, -1.0], [2.0, 2.0, 1.0])
}

fn coplanar(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-2.0, -2.0, -2.0], [2.0, 2.0, 2.0])?;
    let b = cuboid(g, [0.0, -2.0, -2.0], [4.0, 2.0, 2.0])?;
    Ok(g.add(Node::Intersection(Intersection::new(a, b)))?)
}
fn coplanar_merged(g: &mut Graph) -> Result<NodeId, BoxError> {
    cuboid(g, [0.0, -2.0, -2.0], [2.0, 2.0, 2.0])
}

fn flush(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-3.0, -3.0, -2.0], [3.0, 3.0, 2.0])?;
    let b = cuboid(g, [-1.0, -1.0, 0.0], [1.0, 1.0, 2.0])?;
    Ok(g.add(Node::Difference(Difference::new(a, b)))?)
}
fn flush_merged(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-3.0, -3.0, -2.0], [3.0, 3.0, 2.0])?;
    let b = cuboid(g, [-1.0, -1.0, 0.0], [1.0, 1.0, 3.0])?;
    Ok(g.add(Node::Difference(Difference::new(a, b)))?)
}

fn boss(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-3.0, -3.0, -2.0], [3.0, 3.0, 0.0])?;
    let c = g.add(Node::Cylinder(Cylinder::new(1.5, 0.0, 3.0)))?;
    Ok(g.add(Node::Union(Union::new(vec![a, c])))?)
}
fn boss_merged(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-3.0, -3.0, -2.0], [3.0, 3.0, 0.0])?;
    let c = g.add(Node::Cylinder(Cylinder::new(1.5, -1.0, 3.0)))?;
    Ok(g.add(Node::Union(Union::new(vec![a, c])))?)
}

fn edge(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-2.0, -2.0, -2.0], [0.0, 2.0, 0.0])?;
    let b = cuboid(g, [0.0, -2.0, 0.0], [2.0, 2.0, 2.0])?;
    Ok(g.add(Node::Union(Union::new(vec![a, b])))?)
}

fn m3_json() -> Result<serde_json::Value, BoxError> {
    let path = format!(
        "{}/../../crates/stampino/tests/golden/m3_bracket.json",
        env!("CARGO_MANIFEST_DIR")
    );
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

fn read_into(g: &mut Graph, value: &serde_json::Value) -> Result<NodeId, BoxError> {
    let (graph, root) = stampino_param::read(&serde_json::to_vec(value)?)?;
    *g = graph;
    Ok(root)
}

fn m3(g: &mut Graph) -> Result<NodeId, BoxError> {
    read_into(g, &m3_json()?)
}

fn m3_merged(g: &mut Graph) -> Result<NodeId, BoxError> {
    let hex = |x: f64| format!("0x{:016x}", x.to_bits());
    let mut v = m3_json()?;
    let nodes = v["nodes"].as_array_mut().ok_or("no nodes")?;
    let upright = nodes[2]["Extrusion"]["profile"]["Polygon"].as_array_mut().ok_or("node 2")?;
    for point in upright.iter_mut() {
        if point[1] == serde_json::Value::String(hex(-10.0)) {
            point[1] = serde_json::Value::String(hex(-11.0));
        }
    }
    let cone = nodes[5]["Revolution"]["profile"]["Polygon"].as_array_mut().ok_or("node 5")?;
    *cone = vec![
        serde_json::json!([hex(0.0), hex(-1.0)]),
        serde_json::json!([hex(3.125), hex(-1.0)]),
        serde_json::json!([hex(2.0), hex(8.0)]),
        serde_json::json!([hex(0.0), hex(8.0)]),
    ];
    read_into(g, &v)
}

/// Exact signed distance to axis-aligned box `[lo, hi]` in local coordinates.
fn box_sdf(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> f64 {
    let c = [0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1]), 0.5 * (lo[2] + hi[2])];
    let b = [0.5 * (hi[0] - lo[0]), 0.5 * (hi[1] - lo[1]), 0.5 * (hi[2] - lo[2])];
    let q = [(p[0] - c[0]).abs() - b[0], (p[1] - c[1]).abs() - b[1], (p[2] - c[2]).abs() - b[2]];
    let out = (q[0].max(0.0).powi(2) + q[1].max(0.0).powi(2) + q[2].max(0.0).powi(2)).sqrt();
    let inside = q[0].max(q[1]).max(q[2]).min(0.0);
    out + inside
}

/// Exact signed distance to `boss`: box `[-3,3]^2 x [-2,0]` union cylinder `r=1.5, z in [0,3]`.
fn boss_sdf(p: [f64; 3]) -> f64 {
    let [x, y, z] = p;
    let rho = x.hypot(y);
    let inside = (x.abs() <= 3.0 && y.abs() <= 3.0 && (-2.0..=0.0).contains(&z))
        || (rho <= 1.5 && (0.0..=3.0).contains(&z));
    // Boundary parts:
    // 1. Box bottom: [-3,3]^2 at z = -2
    let d_bot = ((x.abs() - 3.0).max(0.0).powi(2)
        + (y.abs() - 3.0).max(0.0).powi(2)
        + (z + 2.0).powi(2))
    .sqrt();
    // 2. Box sides: x=±3 or y=±3, z in [-2,0]
    let dz_box = if z < -2.0 { -2.0 - z } else if z > 0.0 { z } else { 0.0 };
    let d_x = ((x.abs() - 3.0).powi(2) + (y.abs() - 3.0).max(0.0).powi(2) + dz_box * dz_box).sqrt();
    let d_y = ((y.abs() - 3.0).powi(2) + (x.abs() - 3.0).max(0.0).powi(2) + dz_box * dz_box).sqrt();
    // 3. Box top less disc rho < 1.5 at z = 0
    let cx = x.clamp(-3.0, 3.0);
    let cy = y.clamp(-3.0, 3.0);
    let c_rho = cx.hypot(cy);
    let (tx, ty) = if c_rho < 1.5 {
        if rho > 0.0 { (1.5 * x / rho, 1.5 * y / rho) } else { (1.5, 0.0) }
    } else {
        (cx, cy)
    };
    let d_top = ((x - tx).powi(2) + (y - ty).powi(2) + z * z).sqrt();
    // 4. Cylinder side: rho = 1.5, z in [0,3]
    let dz_cyl = if z < 0.0 { -z } else if z > 3.0 { z - 3.0 } else { 0.0 };
    let d_cside = ((rho - 1.5).powi(2) + dz_cyl * dz_cyl).sqrt();
    // 5. Cylinder top: rho <= 1.5, z = 3
    let d_ctop = ((rho - 1.5).max(0.0).powi(2) + (z - 3.0).powi(2)).sqrt();
    let d = d_bot.min(d_x).min(d_y).min(d_top).min(d_cside).min(d_ctop);
    if inside { -d } else { d }
}

/// Rodrigues rotation of `v` by `angle` about unit `axis`.
fn rotate(v: [f64; 3], axis: [f64; 3], angle: f64) -> [f64; 3] {
    let (s, c) = angle.sin_cos();
    let dot = axis[0] * v[0] + axis[1] * v[1] + axis[2] * v[2];
    let cross = [
        axis[1] * v[2] - axis[2] * v[1],
        axis[2] * v[0] - axis[0] * v[2],
        axis[0] * v[1] - axis[1] * v[0],
    ];
    [
        v[0] * c + cross[0] * s + axis[0] * dot * (1.0 - c),
        v[1] * c + cross[1] * s + axis[1] * dot * (1.0 - c),
        v[2] * c + cross[2] * s + axis[2] * dot * (1.0 - c),
    ]
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}

struct Placement {
    shift: [f64; 3],
    axis: [f64; 3],
    angle: f64,
    rotated: bool,
}

impl Placement {
    fn apply(&self, g: &mut Graph, node: NodeId, h: f64) -> Result<NodeId, BoxError> {
        let mut t = Transform::new(node);
        if self.angle != 0.0 {
            t = t.turned(self.axis, self.angle);
        }
        let tr = [self.shift[0] * h, self.shift[1] * h, self.shift[2] * h];
        if tr != [0.0; 3] {
            t = t.moved(tr);
        }
        if self.angle == 0.0 && tr == [0.0; 3] {
            return Ok(node);
        }
        Ok(g.add(Node::Transform(t))?)
    }

    fn to_local(&self, world: [f64; 3], h: f64) -> [f64; 3] {
        let p = [world[0] - self.shift[0] * h, world[1] - self.shift[1] * h, world[2] - self.shift[2] * h];
        if self.angle != 0.0 { rotate(p, self.axis, -self.angle) } else { p }
    }
}

fn all_placements() -> Vec<Placement> {
    let mut out = vec![Placement {
        shift: [0.0; 3],
        axis: [0.0, 0.0, 1.0],
        angle: 0.0,
        rotated: false,
    }];
    for f in [0.5, 0.25, 0.6180339887498949] {
        out.push(Placement {
            shift: [f; 3],
            axis: [0.0, 0.0, 1.0],
            angle: 0.0,
            rotated: false,
        });
    }
    let mut state: u64 = 29;
    let mut next = || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    };
    for _ in 0..6 {
        let m = [next(), next(), next()];
        out.push(Placement {
            shift: m,
            axis: [0.0, 0.0, 1.0],
            angle: 0.0,
            rotated: false,
        });
    }
    // 3 rotated placements (stress-testing sharp edges & corners off-axis)
    out.push(Placement {
        shift: [0.17, 0.29, 0.41],
        axis: [0.0, 0.0, 1.0],
        angle: 30.0_f64.to_radians(),
        rotated: true,
    });
    out.push(Placement {
        shift: [0.13, 0.37, 0.23],
        axis: [0.0, 0.0, 1.0],
        angle: 45.0_f64.to_radians(),
        rotated: true,
    });
    out.push(Placement {
        shift: [0.19, 0.31, 0.43],
        axis: unit([1.0, 2.0, 3.0]),
        angle: 0.7,
        rotated: true,
    });
    out
}

fn voxel_world(sdf: &Sdf, v: [i32; 3]) -> [f64; 3] {
    let m = sdf.meta.transform;
    let [x, y, z] = [f64::from(v[0]) + 0.5, f64::from(v[1]) + 0.5, f64::from(v[2]) + 0.5];
    [
        m[0][0] * x + m[0][1] * y + m[0][2] * z + m[0][3],
        m[1][0] * x + m[1][1] * y + m[1][2] * z + m[1][3],
        m[2][0] * x + m[2][1] * y + m[2][2] * z + m[2][3],
    ]
}

fn sign_mismatches(a: &Sdf, b: &Sdf) -> Result<u64, BoxError> {
    let mut found = BTreeSet::new();
    for (x, y) in [(a, b), (b, a)] {
        let t = x.grid.topology();
        for leaf in t.leaf_numbers() {
            for v in t.leaf_voxels(leaf)? {
                if (x.grid.value_at(v)? < 0.0) != (y.grid.value_at(v)? < 0.0) {
                    found.insert(v);
                }
            }
        }
    }
    Ok(found.len() as u64)
}

fn eval_with_hermite(build: Build, pl: &Placement, h: f64) -> Result<Sdf, BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let root = build(&mut g)?;
    let placed = pl.apply(&mut g, root, h)?;
    let settings = Settings::new(h, Settings::DEFAULT_BAND)?
        .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    Ok(evaluate(&g, placed, &settings)?)
}

fn max_distance_error(
    sdf: &Sdf,
    mesh: Option<&Mesh>,
    pl: &Placement,
    h: f64,
    exact: &dyn Fn([f64; 3]) -> f64,
) -> Result<f64, BoxError> {
    let band = f64::from(sdf.grid.field().background());
    let reach = band + h;
    let nearest = mesh.map(|m| MeshDistance::new(m.clone(), 8.0 * h));
    let mut max_err: f64 = 0.0;
    let t = sdf.grid.topology();
    for leaf in t.leaf_numbers() {
        for v in t.leaf_voxels(leaf)? {
            let phi = f64::from(sdf.grid.value_at(v)?);
            let p = voxel_world(sdf, v);
            let true_d = exact(pl.to_local(p, h));
            if true_d.abs() >= band - h {
                continue;
            }
            let est = match &nearest {
                None => phi,
                Some(n) => {
                    let u = n.distance(p, reach);
                    if phi < 0.0 { -u } else { u }
                }
            };
            max_err = max_err.max((est - true_d).abs() / h);
        }
    }
    Ok(max_err)
}

fn check_mesh_valid(mesh: &Mesh) -> (usize, usize, bool) {
    let finite = mesh.vertices.iter().all(|v| v.iter().all(|c| c.is_finite()));
    (mesh.vertices.len(), mesh.triangles.len(), finite)
}

fn check_sdf_valid(sdf: &Sdf) -> Result<(usize, usize, bool), BoxError> {
    let t = sdf.grid.topology();
    let mut inside = 0usize;
    let mut finite = true;
    for leaf in t.leaf_numbers() {
        for &v in sdf.grid.field().leaf(t, leaf)? {
            if !v.is_finite() {
                finite = false;
            }
            if v < 0.0 {
                inside += 1;
            }
        }
    }
    Ok((t.leaf_count(), inside, finite))
}

fn main() -> Result<(), BoxError> {
    let pls = all_placements();

    println!("=== 1. Polyhedral CSG exact distance error (in voxels, h = 0.25) ===");
    let exact_cases: Vec<(&str, Build, Box<dyn Fn([f64; 3]) -> f64>)> = vec![
        ("stack", stack, Box::new(|p| box_sdf(p, [-2.0, -2.0, -2.0], [2.0, 2.0, 2.0]))),
        ("ring", ring, Box::new(|p| box_sdf(p, [-2.0, -2.0, -1.0], [2.0, 2.0, 1.0]))),
        ("coplanar", coplanar, Box::new(|p| box_sdf(p, [0.0, -2.0, -2.0], [2.0, 2.0, 2.0]))),
        ("boss", boss, Box::new(boss_sdf)),
    ];
    let h = 0.25;
    for (name, build, exact) in &exact_cases {
        let mut max_aa = [0.0_f64; 4]; // phi, sn, qef-clamped, qef-relaxed
        let mut max_rot = [0.0_f64; 4];
        for pl in &pls {
            let sdf = eval_with_hermite(*build, pl, h)?;
            let sn = surface_nets(&sdf)?;
            let herm = sdf.hermite.as_ref().ok_or("no hermite")?;
            let m1 = dc_mesh(herm, h, QefMode::Clamped)?;
            let m2 = dc_mesh(herm, h, QefMode::Relaxed)?;
            let errs = [
                max_distance_error(&sdf, None, pl, h, exact.as_ref())?,
                max_distance_error(&sdf, Some(&sn), pl, h, exact.as_ref())?,
                max_distance_error(&sdf, Some(&m1), pl, h, exact.as_ref())?,
                max_distance_error(&sdf, Some(&m2), pl, h, exact.as_ref())?,
            ];
            let slot = if pl.rotated { &mut max_rot } else { &mut max_aa };
            for i in 0..4 {
                slot[i] = slot[i].max(errs[i]);
            }
        }
        println!(
            "{name} axis-aligned max_err_voxels: phi={:.6e} sn={:.6e} qef_clamped={:.6e} qef_relaxed={:.6e}",
            max_aa[0], max_aa[1], max_aa[2], max_aa[3]
        );
        println!(
            "{name} rotated      max_err_voxels: phi={:.6e} sn={:.6e} qef_clamped={:.6e} qef_relaxed={:.6e}",
            max_rot[0], max_rot[1], max_rot[2], max_rot[3]
        );
    }

    println!("\n=== 2. Sign disagreements vs R (merged) across 13 placements (h = 0.25) ===");
    let r_cases: Vec<(&str, Build, Build)> = vec![
        ("stack", stack, stack_merged),
        ("ring", ring, ring_merged),
        ("coplanar", coplanar, coplanar_merged),
        ("flush", flush, flush_merged),
        ("boss", boss, boss_merged),
    ];
    for (name, build, merged) in &r_cases {
        let mut off_in = [0u64; 4]; // HEAD, sn, qef-clamped, qef-relaxed
        let mut off_out = [0u64; 4];
        let mut sh = [0u64; 4];
        for pl in &pls {
            let s = eval_with_hermite(*build, pl, h)?;
            let r = eval_with_hermite(*merged, pl, h)?;
            let s_sn = surface_nets(&s)?;
            let r_sn = surface_nets(&r)?;
            let s_m1 = dc_mesh(s.hermite.as_ref().ok_or("no hermite")?, h, QefMode::Clamped)?;
            let r_m1 = dc_mesh(r.hermite.as_ref().ok_or("no hermite")?, h, QefMode::Clamped)?;
            let s_m2 = dc_mesh(s.hermite.as_ref().ok_or("no hermite")?, h, QefMode::Relaxed)?;
            let r_m2 = dc_mesh(r.hermite.as_ref().ok_or("no hermite")?, h, QefMode::Relaxed)?;
            let max_reg = Settings::DEFAULT_MAX_REGIONS;

            // Mode 0: HEAD offset
            off_in[0] += sign_mismatches(&offset(&s, -R_OFFSET, max_reg)?, &offset(&r, -R_OFFSET, max_reg)?)?;
            off_out[0] += sign_mismatches(&offset(&s, R_OFFSET, max_reg)?, &offset(&r, R_OFFSET, max_reg)?)?;
            // Mode 0 shell via Node::Shell
            let eval_shell = |b: Build| -> Result<Sdf, BoxError> {
                let mut g = Graph::new(Unit::Millimetre);
                let root = b(&mut g)?;
                let placed = pl.apply(&mut g, root, h)?;
                let sh_node = g.add(Node::Shell(Shell::new(placed, WALL)))?;
                Ok(evaluate(&g, sh_node, &Settings::new(h, Settings::DEFAULT_BAND)?)?)
            };
            sh[0] += sign_mismatches(&eval_shell(*build)?, &eval_shell(*merged)?)?;

            for (idx, (sm, rm)) in [(1, (s_sn, r_sn)), (2, (s_m1, r_m1)), (3, (s_m2, r_m2))] {
                off_in[idx] += sign_mismatches(
                    &offset_with_mesh(&s, sm.clone(), -R_OFFSET, max_reg)?,
                    &offset_with_mesh(&r, rm.clone(), -R_OFFSET, max_reg)?,
                )?;
                off_out[idx] += sign_mismatches(
                    &offset_with_mesh(&s, sm.clone(), R_OFFSET, max_reg)?,
                    &offset_with_mesh(&r, rm.clone(), R_OFFSET, max_reg)?,
                )?;
                sh[idx] += sign_mismatches(
                    &shell_with_mesh(&s, sm, WALL, max_reg)?,
                    &shell_with_mesh(&r, rm, WALL, max_reg)?,
                )?;
            }
        }
        println!("{name} offset_in  sign_diff vs R: head={} sn={} qef_clamped={} qef_relaxed={}", off_in[0], off_in[1], off_in[2], off_in[3]);
        println!("{name} offset_out sign_diff vs R: head={} sn={} qef_clamped={} qef_relaxed={}", off_out[0], off_out[1], off_out[2], off_out[3]);
        println!("{name} shell      sign_diff vs R: head={} sn={} qef_clamped={} qef_relaxed={}", sh[0], sh[1], sh[2], sh[3]);
    }

    // Also check `edge` builds valid QEF meshes on all 13 placements
    let mut edge_ok = true;
    for pl in &pls {
        let s = eval_with_hermite(edge, pl, h)?;
        let m1 = dc_mesh(s.hermite.as_ref().ok_or("no hermite")?, h, QefMode::Clamped)?;
        let m2 = dc_mesh(s.hermite.as_ref().ok_or("no hermite")?, h, QefMode::Relaxed)?;
        edge_ok &= check_mesh_valid(&m1).2 && check_mesh_valid(&m2).2;
    }
    println!("edge all_13_placements_finite={edge_ok}");

    println!("\n=== 3. Curved analytic solids convergence (h = 1.0, 0.5, 0.25) ===");
    let off_pl = Placement {
        shift: [0.17, 0.29, 0.41],
        axis: [0.0, 0.0, 1.0],
        angle: 0.0,
        rotated: false,
    };
    let curved: Vec<(&str, Build, Box<dyn Fn([f64; 3]) -> f64>)> = vec![
        (
            "cylinder",
            |g| Ok(g.add(Node::Cylinder(Cylinder::new(5.0, -5.0, 5.0)))?),
            Box::new(|[x, y, z]| {
                let dr = x.hypot(y) - 5.0;
                let dz = z.abs() - 5.0;
                dr.max(0.0).hypot(dz.max(0.0)) + dr.max(dz).min(0.0)
            }),
        ),
        (
            "sphere",
            |g| Ok(sphere(g, 5.0)?),
            Box::new(|[x, y, z]| (x * x + y * y + z * z).sqrt() - 5.0),
        ),
        (
            "torus",
            |g| Ok(torus(g, 8.0, 2.0)?),
            Box::new(|[x, y, z]| (x.hypot(y) - 8.0).hypot(z) - 2.0),
        ),
    ];
    for (name, build, exact) in &curved {
        let mut errs_m1 = Vec::new();
        let mut errs_m2 = Vec::new();
        for ch in [1.0, 0.5, 0.25] {
            let sdf = eval_with_hermite(*build, &off_pl, ch)?;
            let sn = surface_nets(&sdf)?;
            let herm = sdf.hermite.as_ref().ok_or("no hermite")?;
            let m1 = dc_mesh(herm, ch, QefMode::Clamped)?;
            let m2 = dc_mesh(herm, ch, QefMode::Relaxed)?;
            let e_sn = max_distance_error(&sdf, Some(&sn), &off_pl, ch, exact.as_ref())? * ch;
            let e_m1 = max_distance_error(&sdf, Some(&m1), &off_pl, ch, exact.as_ref())? * ch;
            let e_m2 = max_distance_error(&sdf, Some(&m2), &off_pl, ch, exact.as_ref())? * ch;
            errs_m1.push(e_m1);
            errs_m2.push(e_m2);
            println!(
                "{name} h={ch:.2}: sn={:.6e} ({:.4}h) qef_clamped={:.6e} ({:.4}h) qef_relaxed={:.6e} ({:.4}h)",
                e_sn, e_sn / ch, e_m1, e_m1 / ch, e_m2, e_m2 / ch
            );
        }
        println!(
            "{name} ratio (world err): qef_clamped 1->0.5={:.2}x 0.5->0.25={:.2}x | qef_relaxed 1->0.5={:.2}x 0.5->0.25={:.2}x",
            errs_m1[0] / errs_m1[1],
            errs_m1[1] / errs_m1[2],
            errs_m2[0] / errs_m2[1],
            errs_m2[1] / errs_m2[2]
        );
    }

    println!("\n=== 4. M3 bracket (h = 0.5) against R ===");
    let mh = 0.5;
    let m3_pl = &pls[3]; // alike 0.618...
    let s = eval_with_hermite(m3, m3_pl, mh)?;
    let r = eval_with_hermite(m3_merged, m3_pl, mh)?;
    let s_sn = surface_nets(&s)?;
    let r_sn = surface_nets(&r)?;
    let s_m1 = dc_mesh(s.hermite.as_ref().ok_or("no hermite")?, mh, QefMode::Clamped)?;
    let r_m1 = dc_mesh(r.hermite.as_ref().ok_or("no hermite")?, mh, QefMode::Clamped)?;
    let s_m2 = dc_mesh(s.hermite.as_ref().ok_or("no hermite")?, mh, QefMode::Relaxed)?;
    let r_m2 = dc_mesh(r.hermite.as_ref().ok_or("no hermite")?, mh, QefMode::Relaxed)?;
    let max_reg = Settings::DEFAULT_MAX_REGIONS;
    let m3_head_in = sign_mismatches(&offset(&s, -R_OFFSET, max_reg)?, &offset(&r, -R_OFFSET, max_reg)?)?;
    let m3_head_out = sign_mismatches(&offset(&s, R_OFFSET, max_reg)?, &offset(&r, R_OFFSET, max_reg)?)?;
    println!("m3 h=0.5 HEAD       offset_in={m3_head_in} offset_out={m3_head_out}");
    for (label, sm, rm) in [("sn", s_sn, r_sn), ("qef_clamped", s_m1, r_m1), ("qef_relaxed", s_m2, r_m2)] {
        let s_in = offset_with_mesh(&s, sm.clone(), -R_OFFSET, max_reg)?;
        let r_in = offset_with_mesh(&r, rm.clone(), -R_OFFSET, max_reg)?;
        let s_out = offset_with_mesh(&s, sm.clone(), R_OFFSET, max_reg)?;
        let r_out = offset_with_mesh(&r, rm.clone(), R_OFFSET, max_reg)?;
        let s_sh = shell_with_mesh(&s, sm, WALL, max_reg)?;
        let r_sh = shell_with_mesh(&r, rm, WALL, max_reg)?;
        // 2-step opening and closing (step 2 uses surface_nets of step 1 since offset_with_mesh has no hermite)
        let s_open = offset_with_mesh(&s_in, surface_nets(&s_in)?, R_OFFSET, max_reg)?;
        let r_open = offset_with_mesh(&r_in, surface_nets(&r_in)?, R_OFFSET, max_reg)?;
        let s_close = offset_with_mesh(&s_out, surface_nets(&s_out)?, -R_OFFSET, max_reg)?;
        let r_close = offset_with_mesh(&r_out, surface_nets(&r_out)?, -R_OFFSET, max_reg)?;
        // Check seam midpoint (0.5, 5.0, 3.0) shifted by m3_pl in s_in (must be inside, not parted!)
        let seam_v = [
            ((0.5 + m3_pl.shift[0] * mh) / mh - 0.5).round() as i32,
            ((5.0 + m3_pl.shift[1] * mh) / mh - 0.5).round() as i32,
            ((3.0 + m3_pl.shift[2] * mh) / mh - 0.5).round() as i32,
        ];
        let seam_in = s_in.grid.value_at(seam_v)? < 0.0;
        println!(
            "m3 h=0.5 {label:11} offset_in={} offset_out={} shell={} opening={} closing={} seam_intact={seam_in}",
            sign_mismatches(&s_in, &r_in)?,
            sign_mismatches(&s_out, &r_out)?,
            sign_mismatches(&s_sh, &r_sh)?,
            sign_mismatches(&s_open, &r_open)?,
            sign_mismatches(&s_close, &r_close)?,
        );
    }

    println!("\n=== 5. Universality: Blend, Tpms, M1 impeller, 2-step opening/closing ===");
    // Blend
    {
        let mut g = Graph::new(Unit::Millimetre);
        let a = cuboid(&mut g, [-3.0, -1.5, -1.5], [1.0, 1.5, 1.5])?;
        let b = cuboid(&mut g, [-1.5, -3.0, -1.5], [1.5, 1.0, 1.5])?;
        let bl = g.add(Node::Blend(Blend::new(BlendOperation::Union, a, b, 1.0)))?;
        let sdf = evaluate(&g, bl, &Settings::new(0.25, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?)?;
        let m1 = dc_mesh(sdf.hermite.as_ref().ok_or("no hermite")?, 0.25, QefMode::Clamped)?;
        let (nv, nt, mf) = check_mesh_valid(&m1);
        let off = offset_with_mesh(&sdf, m1.clone(), -0.5, max_reg)?;
        let sh = shell_with_mesh(&sdf, m1, 0.75, max_reg)?;
        let open = offset_with_mesh(&off, surface_nets(&off)?, 0.5, max_reg)?;
        println!(
            "blend: mesh=({nv}v,{nt}t,finite={mf}) off_in={:?} shell={:?} opening={:?}",
            check_sdf_valid(&off)?,
            check_sdf_valid(&sh)?,
            check_sdf_valid(&open)?,
        );
    }
    // Tpms
    {
        let mut g = Graph::new(Unit::Millimetre);
        let bx = cuboid(&mut g, [-4.0, -4.0, -4.0], [4.0, 4.0, 4.0])?;
        let tp = g.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, bx, 4.0, 0.8)))?;
        let sdf = evaluate(&g, tp, &Settings::new(0.25, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?)?;
        let m1 = dc_mesh(sdf.hermite.as_ref().ok_or("no hermite")?, 0.25, QefMode::Clamped)?;
        let (nv, nt, mf) = check_mesh_valid(&m1);
        let off_out = offset_with_mesh(&sdf, m1.clone(), 0.2, max_reg)?;
        let sh = shell_with_mesh(&sdf, m1, 0.3, max_reg)?;
        println!(
            "tpms: mesh=({nv}v,{nt}t,finite={mf}) off_out={:?} shell={:?}",
            check_sdf_valid(&off_out)?,
            check_sdf_valid(&sh)?,
        );
    }
    // M1 impeller
    {
        let path = format!(
            "{}/../../crates/stampino/tests/golden/m1_radial_impeller.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let (graph, root) = stampino_param::read(&std::fs::read(path)?)?;
        let sdf = evaluate(&graph, root, &Settings::new(1.0, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?)?;
        let m1 = dc_mesh(sdf.hermite.as_ref().ok_or("no hermite")?, 1.0, QefMode::Clamped)?;
        let (nv, nt, mf) = check_mesh_valid(&m1);
        let off_in = offset_with_mesh(&sdf, m1.clone(), -0.5, max_reg)?;
        let sh = shell_with_mesh(&sdf, m1, 1.0, max_reg)?;
        println!(
            "m1 h=1.0: mesh=({nv}v,{nt}t,finite={mf}) off_in={:?} shell={:?}",
            check_sdf_valid(&off_in)?,
            check_sdf_valid(&sh)?,
        );
    }

    Ok(())
}
