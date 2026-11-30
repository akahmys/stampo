use std::collections::{HashMap, HashSet};
use std::env;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::time::Instant;

use stampino::{DcParts, Mesh, Settings, Unit, dc_parts, evaluate, surface_nets, write_stl};
use stampino_param::{
    Cylinder, Extrusion, Graph, Node, NodeId, Shell, Tpms, TpmsKind, Transform, read,
};

type BoxError = Box<dyn Error + Send + Sync>;

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn len(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    len(sub(a, b))
}

fn point_to_tri_dist(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return dist(p, a);
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return dist(p, b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return dist(p, add(a, scale(ab, v)));
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return dist(p, c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return dist(p, add(a, scale(ac, w)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return dist(p, add(b, scale(sub(c, b), w)));
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    dist(p, add(a, add(scale(ab, v), scale(ac, w))))
}

fn point_to_mesh_dist(p: [f64; 3], mesh: &Mesh) -> f64 {
    let mut best = f64::INFINITY;
    for &[i0, i1, i2] in &mesh.triangles {
        let d = point_to_tri_dist(
            p,
            mesh.vertices[i0 as usize],
            mesh.vertices[i1 as usize],
            mesh.vertices[i2 as usize],
        );
        if d < best {
            best = d;
        }
    }
    best
}

fn seg_tri_intersect(
    p0: [f64; 3],
    p1: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
    strict: bool,
) -> bool {
    let eps = 1e-11;
    let d = sub(p1, p0);
    let e1 = sub(b, a);
    let e2 = sub(c, a);
    let h = cross(d, e2);
    let det = dot(e1, h);
    if det.abs() < 1e-15 {
        return false;
    }
    let inv_det = 1.0 / det;
    let s = sub(p0, a);
    let u = inv_det * dot(s, h);
    let lo_b = if strict { eps } else { -eps };
    let hi_b = if strict { 1.0 - eps } else { 1.0 + eps };
    if u < lo_b || u > hi_b {
        return false;
    }
    let q = cross(s, e1);
    let v = inv_det * dot(d, q);
    if v < lo_b || u + v > hi_b {
        return false;
    }
    let t = inv_det * dot(e2, q);
    if strict { t > eps && t < 1.0 - eps } else { t >= -eps && t <= 1.0 + eps }
}

fn orient2d(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn seg2d_proper_intersect(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let eps = 1e-12;
    let o1 = orient2d(a, b, c);
    let o2 = orient2d(a, b, d);
    let o3 = orient2d(c, d, a);
    let o4 = orient2d(c, d, b);
    ((o1 > eps && o2 < -eps) || (o1 < -eps && o2 > eps))
        && ((o3 > eps && o4 < -eps) || (o3 < -eps && o4 > eps))
}

fn point_in_tri2d(p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> bool {
    let eps = 1e-12;
    let o1 = orient2d(a, b, p);
    let o2 = orient2d(b, c, p);
    let o3 = orient2d(c, a, p);
    (o1 > eps && o2 > eps && o3 > eps) || (o1 < -eps && o2 < -eps && o3 < -eps)
}

fn coplanar_tris_overlap(a: [[f64; 3]; 3], b: [[f64; 3]; 3], n: [f64; 3]) -> bool {
    let ax = n[0].abs();
    let ay = n[1].abs();
    let az = n[2].abs();
    let proj = |p: [f64; 3]| -> [f64; 2] {
        if ax >= ay && ax >= az {
            [p[1], p[2]]
        } else if ay >= az {
            [p[0], p[2]]
        } else {
            [p[0], p[1]]
        }
    };
    let a2 = [proj(a[0]), proj(a[1]), proj(a[2])];
    let b2 = [proj(b[0]), proj(b[1]), proj(b[2])];
    for i in 0..3 {
        let j = (i + 1) % 3;
        for k in 0..3 {
            let l = (k + 1) % 3;
            if seg2d_proper_intersect(a2[i], a2[j], b2[k], b2[l]) {
                return true;
            }
        }
    }
    for p in b2 {
        if point_in_tri2d(p, a2[0], a2[1], a2[2]) {
            return true;
        }
    }
    for p in a2 {
        if point_in_tri2d(p, b2[0], b2[1], b2[2]) {
            return true;
        }
    }
    false
}

fn tris_disjoint_intersect(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> bool {
    let na = cross(sub(a[1], a[0]), sub(a[2], a[0]));
    let nb = cross(sub(b[1], b[0]), sub(b[2], b[0]));
    let lna = len(na);
    let lnb = len(nb);
    if lna < 1e-18 || lnb < 1e-18 {
        return false;
    }
    let eps = 1e-11;
    let da = [
        dot(na, sub(b[0], a[0])) / lna,
        dot(na, sub(b[1], a[0])) / lna,
        dot(na, sub(b[2], a[0])) / lna,
    ];
    if (da[0] > eps && da[1] > eps && da[2] > eps)
        || (da[0] < -eps && da[1] < -eps && da[2] < -eps)
    {
        return false;
    }
    let db = [
        dot(nb, sub(a[0], b[0])) / lnb,
        dot(nb, sub(a[1], b[0])) / lnb,
        dot(nb, sub(a[2], b[0])) / lnb,
    ];
    if (db[0] > eps && db[1] > eps && db[2] > eps)
        || (db[0] < -eps && db[1] < -eps && db[2] < -eps)
    {
        return false;
    }
    if da[0].abs() <= eps && da[1].abs() <= eps && da[2].abs() <= eps {
        return coplanar_tris_overlap(a, b, na);
    }
    for i in 0..3 {
        let j = (i + 1) % 3;
        if seg_tri_intersect(a[i], a[j], b[0], b[1], b[2], false) {
            return true;
        }
        if seg_tri_intersect(b[i], b[j], a[0], a[1], a[2], false) {
            return true;
        }
    }
    false
}

fn split_score(v: &[[f64; 3]], t1: [u32; 3], t2: [u32; 3]) -> f64 {
    let n1 = cross(sub(v[t1[1] as usize], v[t1[0] as usize]), sub(v[t1[2] as usize], v[t1[0] as usize]));
    let n2 = cross(sub(v[t2[1] as usize], v[t2[0] as usize]), sub(v[t2[2] as usize], v[t2[0] as usize]));
    let l1 = len(n1);
    let l2 = len(n2);
    if l1 < 1e-18 || l2 < 1e-18 {
        return -2.0;
    }
    dot(n1, n2) / (l1 * l2)
}

fn quads_to_tris(verts: &[[f64; 3]], quads: &[[u32; 4]], best_diag: bool) -> Vec<[u32; 3]> {
    let mut tris = Vec::with_capacity(quads.len() * 2);
    for &[q0, q1, q2, q3] in quads {
        if best_diag {
            let sa = split_score(verts, [q0, q1, q2], [q0, q2, q3]);
            let sb = split_score(verts, [q0, q1, q3], [q1, q2, q3]);
            if sb > sa {
                tris.push([q0, q1, q3]);
                tris.push([q1, q2, q3]);
            } else {
                tris.push([q0, q1, q2]);
                tris.push([q0, q2, q3]);
            }
        } else {
            tris.push([q0, q1, q2]);
            tris.push([q0, q2, q3]);
        }
    }
    tris
}

struct SiResult {
    degen: usize,
    si_d: usize,
    si_v: usize,
    si_e: usize,
    bad_verts: Vec<u32>,
}

fn detect_defects(mesh: &Mesh, cell_size: f64) -> SiResult {
    let tris = mesh.triangles.len();
    let mut degen = 0_usize;
    let mut bad_set: HashSet<u32> = HashSet::new();

    let inv = 1.0 / cell_size.max(1e-6);
    let mut grid: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    let mut aabbs: Vec<([f64; 3], [f64; 3])> = Vec::with_capacity(tris);
    let pad = 1e-11;

    for (ti, &[i0, i1, i2]) in mesh.triangles.iter().enumerate() {
        let a = mesh.vertices[i0 as usize];
        let b = mesh.vertices[i1 as usize];
        let c = mesh.vertices[i2 as usize];
        if 0.5 * len(cross(sub(b, a), sub(c, a))) < 1e-18 {
            degen += 1;
            bad_set.insert(i0);
            bad_set.insert(i1);
            bad_set.insert(i2);
        }
        let lo = [a[0].min(b[0]).min(c[0]) - pad, a[1].min(b[1]).min(c[1]) - pad, a[2].min(b[2]).min(c[2]) - pad];
        let hi = [a[0].max(b[0]).max(c[0]) + pad, a[1].max(b[1]).max(c[1]) + pad, a[2].max(b[2]).max(c[2]) + pad];
        aabbs.push((lo, hi));
        let c_lo = lo.map(|v| (v * inv).floor() as i32);
        let c_hi = hi.map(|v| (v * inv).floor() as i32);
        for cz in c_lo[2]..=c_hi[2] {
            for cy in c_lo[1]..=c_hi[1] {
                for cx in c_lo[0]..=c_hi[0] {
                    grid.entry([cx, cy, cz]).or_default().push(ti);
                }
            }
        }
    }

    let mut tested: HashSet<(usize, usize)> = HashSet::new();
    let (mut si_d, mut si_v, mut si_e) = (0_usize, 0_usize, 0_usize);

    for bucket in grid.values() {
        for a_idx in 0..bucket.len() {
            let ti = bucket[a_idx];
            for b_idx in (a_idx + 1)..bucket.len() {
                let tj = bucket[b_idx];
                let pair = if ti < tj { (ti, tj) } else { (tj, ti) };
                let (lo_i, hi_i) = aabbs[pair.0];
                let (lo_j, hi_j) = aabbs[pair.1];
                if hi_i[0] < lo_j[0]
                    || hi_j[0] < lo_i[0]
                    || hi_i[1] < lo_j[1]
                    || hi_j[1] < lo_i[1]
                    || hi_i[2] < lo_j[2]
                    || hi_j[2] < lo_i[2]
                {
                    continue;
                }
                if !tested.insert(pair) {
                    continue;
                }
                let ta = mesh.triangles[pair.0];
                let tb = mesh.triangles[pair.1];
                let mut shared = [0_u32; 3];
                let mut n_shared = 0_usize;
                for &u in &ta {
                    if tb.contains(&u) {
                        shared[n_shared] = u;
                        n_shared += 1;
                    }
                }
                let pa = ta.map(|i| mesh.vertices[i as usize]);
                let pb = tb.map(|i| mesh.vertices[i as usize]);
                let mut hit = false;
                match n_shared {
                    0 => {
                        if tris_disjoint_intersect(pa, pb) {
                            si_d += 1;
                            hit = true;
                        }
                    }
                    1 => {
                        let s = shared[0];
                        let oa: Vec<[f64; 3]> = ta.iter().filter(|&&u| u != s).map(|&u| mesh.vertices[u as usize]).collect();
                        let ob: Vec<[f64; 3]> = tb.iter().filter(|&&u| u != s).map(|&u| mesh.vertices[u as usize]).collect();
                        if oa.len() == 2 && ob.len() == 2 {
                            if seg_tri_intersect(oa[0], oa[1], pb[0], pb[1], pb[2], true)
                                || seg_tri_intersect(ob[0], ob[1], pa[0], pa[1], pa[2], true)
                            {
                                si_v += 1;
                                hit = true;
                            }
                        }
                    }
                    2 => {
                        let na = cross(sub(pa[1], pa[0]), sub(pa[2], pa[0]));
                        let nb = cross(sub(pb[1], pb[0]), sub(pb[2], pb[0]));
                        let la = len(na);
                        let lb = len(nb);
                        if la > 1e-18 && lb > 1e-18 && dot(na, nb) / (la * lb) < -1.0 + 1e-12 {
                            si_e += 1;
                            hit = true;
                        }
                    }
                    _ => {
                        si_e += 1;
                        hit = true;
                    }
                }
                if hit {
                    for u in ta {
                        bad_set.insert(u);
                    }
                    for u in tb {
                        bad_set.insert(u);
                    }
                }
            }
        }
    }

    let mut bad_verts: Vec<u32> = bad_set.into_iter().collect();
    bad_verts.sort_unstable();
    SiResult { degen, si_d, si_v, si_e, bad_verts }
}

fn local_relax(
    init: &[[f64; 3]],
    mass: &[[f64; 3]],
    quads: &[[u32; 4]],
    h: f64,
    best_diag: bool,
) -> (Mesh, usize, usize) {
    let mut verts = init.to_vec();
    let mut moved = vec![false; verts.len()];
    let mut iters = 0_usize;
    let max_iters = 8_usize;
    for iter in 0..max_iters {
        let tris = quads_to_tris(&verts, quads, best_diag);
        let mesh = Mesh { vertices: verts, triangles: tris };
        let res = detect_defects(&mesh, 2.0 * h);
        let si_tot = res.si_d + res.si_v + res.si_e;
        if si_tot == 0 && res.degen == 0 {
            let moved_cnt = moved.iter().filter(|&&m| m).count();
            return (mesh, iters, moved_cnt);
        }
        verts = mesh.vertices;
        iters = iter + 1;
        for vi in res.bad_verts {
            let i = vi as usize;
            moved[i] = true;
            if iter + 1 < max_iters {
                verts[i] = scale(add(verts[i], mass[i]), 0.5);
            } else {
                verts[i] = mass[i];
            }
        }
    }
    let tris = quads_to_tris(&verts, quads, best_diag);
    let moved_cnt = moved.iter().filter(|&&m| m).count();
    (Mesh { vertices: verts, triangles: tris }, iters, moved_cnt)
}

fn build_mode(parts: &DcParts, mode: &str, h: f64) -> (Mesh, usize, usize) {
    match mode {
        "mass_point" => (
            Mesh { vertices: parts.mass.clone(), triangles: quads_to_tris(&parts.mass, &parts.quads, false) },
            0,
            0,
        ),
        "qef_clamped" => (
            Mesh { vertices: parts.clamped.clone(), triangles: quads_to_tris(&parts.clamped, &parts.quads, false) },
            0,
            0,
        ),
        "qef_relaxed" => (
            Mesh { vertices: parts.relaxed.clone(), triangles: quads_to_tris(&parts.relaxed, &parts.quads, false) },
            0,
            0,
        ),
        "diag" => (
            Mesh { vertices: parts.relaxed.clone(), triangles: quads_to_tris(&parts.relaxed, &parts.quads, true) },
            0,
            0,
        ),
        "inset" => (
            Mesh { vertices: parts.inset.clone(), triangles: quads_to_tris(&parts.inset, &parts.quads, false) },
            0,
            0,
        ),
        "local_relax_clamped" => local_relax(&parts.clamped, &parts.mass, &parts.quads, h, false),
        "local_relax_relaxed" => local_relax(&parts.relaxed, &parts.mass, &parts.quads, h, false),
        "diag_local_relax" => local_relax(&parts.relaxed, &parts.mass, &parts.quads, h, true),
        _ => panic!("unknown mode: {mode}"),
    }
}

fn check_topology(mesh: &Mesh) -> (usize, usize, usize, f64) {
    let mut undir: HashMap<(u32, u32), (usize, usize)> = HashMap::new();
    let mut vol = 0.0_f64;
    for &[i0, i1, i2] in &mesh.triangles {
        let a = mesh.vertices[i0 as usize];
        let b = mesh.vertices[i1 as usize];
        let c = mesh.vertices[i2 as usize];
        vol += dot(a, cross(b, c)) / 6.0;
        for (u, v) in [(i0, i1), (i1, i2), (i2, i0)] {
            if u < v {
                undir.entry((u, v)).or_insert((0, 0)).0 += 1;
            } else {
                undir.entry((v, u)).or_insert((0, 0)).1 += 1;
            }
        }
    }
    let (mut boundary, mut nm_e, mut flipped) = (0, 0, 0);
    for &(fwd, rev) in undir.values() {
        let tot = fwd + rev;
        if tot == 1 {
            boundary += 1;
        } else if tot > 2 {
            nm_e += 1;
        } else if fwd != 1 || rev != 1 {
            flipped += 1;
        }
    }
    (boundary, nm_e, flipped, vol)
}

const MODES: [&str; 8] = [
    "mass_point",
    "qef_clamped",
    "qef_relaxed",
    "diag",
    "inset",
    "local_relax_clamped",
    "local_relax_relaxed",
    "diag_local_relax",
];

fn report_fixture(group: &str, name: &str, parts: &DcParts, h: f64) -> Result<Vec<(&'static str, Mesh)>, BoxError> {
    let mut meshes = Vec::with_capacity(MODES.len());
    for mode in MODES {
        let t0 = Instant::now();
        let (mesh, iters, moved) = build_mode(parts, mode, h);
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        let _stl = write_stl(&mesh)?;
        let (boundary, nm_e, flipped, vol) = check_topology(&mesh);
        let d = detect_defects(&mesh, 2.0 * h);
        let si_tot = d.si_d + d.si_v + d.si_e;
        let pct = if mesh.vertices.is_empty() { 0.0 } else { 100.0 * moved as f64 / mesh.vertices.len() as f64 };
        println!(
            "{} {} {} h={:.2} degen={} boundary={} nm_e={} flipped={} si_total={} si_d={} si_v={} si_e={} iters={} moved={} moved_pct={:.2} vol={:.6e} ms={:.3}",
            group, name, mode, h, d.degen, boundary, nm_e, flipped, si_tot, d.si_d, d.si_v, d.si_e, iters, moved, pct, vol, ms
        );
        meshes.push((mode, mesh));
    }
    Ok(meshes)
}

fn load_golden(repo_root: &Path, file: &str) -> Result<(Graph, NodeId), BoxError> {
    let path = repo_root.join("crates/stampino/tests/golden").join(file);
    let data = fs::read(&path)?;
    Ok(read(&data)?)
}

fn box_sdf(lo: [f64; 3], hi: [f64; 3], p: [f64; 3]) -> f64 {
    let mut out_sq = 0.0;
    let mut ins = f64::NEG_INFINITY;
    for a in 0..3 {
        let d = (lo[a] - p[a]).max(p[a] - hi[a]);
        if d > 0.0 {
            out_sq += d * d;
        }
        ins = ins.max(d);
    }
    if out_sq > 0.0 { out_sq.sqrt() } else { ins }
}

fn rodrigues(p: [f64; 3], axis: [f64; 3], angle: f64) -> [f64; 3] {
    let k = scale(axis, 1.0 / len(axis));
    let (s, c) = angle.sin_cos();
    let kxp = cross(k, p);
    let kdp = dot(k, p);
    add(add(scale(p, c), scale(kxp, s)), scale(k, kdp * (1.0 - c)))
}

fn box_edge_and_corner_samples(lo: [f64; 3], hi: [f64; 3], xform: impl Fn([f64; 3]) -> [f64; 3]) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
    let mut corners = Vec::new();
    for iz in 0..2 {
        for iy in 0..2 {
            for ix in 0..2 {
                corners.push(xform([
                    if ix == 0 { lo[0] } else { hi[0] },
                    if iy == 0 { lo[1] } else { hi[1] },
                    if iz == 0 { lo[2] } else { hi[2] },
                ]));
            }
        }
    }
    let edges = [
        (0, 1), (2, 3), (4, 5), (6, 7),
        (0, 2), (1, 3), (4, 6), (5, 7),
        (0, 4), (1, 5), (2, 6), (3, 7),
    ];
    let mut edge_pts = Vec::new();
    for (i, j) in edges {
        let a = corners[i];
        let b = corners[j];
        for s in 1..20 {
            let t = s as f64 / 20.0;
            edge_pts.push(add(scale(a, 1.0 - t), scale(b, t)));
        }
    }
    (edge_pts, corners)
}

fn run_all(repo_root: &Path) -> Result<(), BoxError> {
    println!("## Group 1: M1, M3 and M4 parts");
    let g1: [(&str, &str, f64); 4] = [
        ("m1_impeller", "m1_radial_impeller.json", 1.0),
        ("m1_volute", "m1_volute.json", 1.0),
        ("m3_bracket", "m3_bracket.json", 0.5),
        ("m4_housing", "m4_housing.json", 0.5),
    ];
    for (name, file, h) in g1 {
        let (graph, root) = load_golden(repo_root, file)?;
        let s = Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let sdf = evaluate(&graph, root, &s)?;
        let parts = dc_parts(&sdf)?;
        report_fixture("g1", name, &parts, h)?;
    }

    println!("## Group 2: Sharp-edge and corner accuracy (h=0.50)");
    let h2 = 0.5;
    {
        let lo = [0.13, 0.29, 0.41];
        let hi = [10.13, 10.29, 10.41];
        let mut g = Graph::new(Unit::Millimetre);
        let sq = vec![[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]];
        let root = g.add(Node::Extrusion(Extrusion::new(sq, lo[2], hi[2])))?;
        let s = Settings::new(h2, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let sdf = evaluate(&g, root, &s)?;
        let parts = dc_parts(&sdf)?;
        let meshes = report_fixture("g2", "box_off", &parts, h2)?;
        let (edges, corners) = box_edge_and_corner_samples(lo, hi, |p| p);
        for (mode, m) in &meshes {
            let max_surf = m.vertices.iter().map(|&p| box_sdf(lo, hi, p).abs()).fold(0.0_f64, f64::max);
            let max_edge = edges.iter().map(|&p| point_to_mesh_dist(p, m)).fold(0.0_f64, f64::max);
            let max_corner = corners.iter().map(|&p| point_to_mesh_dist(p, m)).fold(0.0_f64, f64::max);
            println!("g2_err box_off {} max_surf={:.6e} max_edge={:.6e} max_corner={:.6e}", mode, max_surf, max_edge, max_corner);
        }
    }
    {
        let lo = [0.13, 0.29, 0.41];
        let hi = [10.13, 10.29, 10.41];
        let axis = [1.0, 2.0, 3.0];
        let angle = 0.37;
        let mut g = Graph::new(Unit::Millimetre);
        let sq = vec![[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]];
        let bx = g.add(Node::Extrusion(Extrusion::new(sq, lo[2], hi[2])))?;
        let root = g.add(Node::Transform(Transform::new(bx).turned(axis, angle)))?;
        let s = Settings::new(h2, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let sdf = evaluate(&g, root, &s)?;
        let parts = dc_parts(&sdf)?;
        let meshes = report_fixture("g2", "box_rot", &parts, h2)?;
        let (edges, corners) = box_edge_and_corner_samples(lo, hi, |p| rodrigues(p, axis, angle));
        for (mode, m) in &meshes {
            let max_surf = m.vertices.iter().map(|&p| box_sdf(lo, hi, rodrigues(p, axis, -angle)).abs()).fold(0.0_f64, f64::max);
            let max_edge = edges.iter().map(|&p| point_to_mesh_dist(p, m)).fold(0.0_f64, f64::max);
            let max_corner = corners.iter().map(|&p| point_to_mesh_dist(p, m)).fold(0.0_f64, f64::max);
            println!("g2_err box_rot {} max_surf={:.6e} max_edge={:.6e} max_corner={:.6e}", mode, max_surf, max_edge, max_corner);
        }
    }
    {
        let r = 5.13;
        let z0 = 0.41;
        let z1 = 10.41;
        let mut g = Graph::new(Unit::Millimetre);
        let root = g.add(Node::Cylinder(Cylinder::new(r, z0, z1)))?;
        let s = Settings::new(h2, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let sdf = evaluate(&g, root, &s)?;
        let parts = dc_parts(&sdf)?;
        let meshes = report_fixture("g2", "cyl_off", &parts, h2)?;
        let cyl_sdf = |p: [f64; 3]| -> f64 {
            let dr = (p[0] * p[0] + p[1] * p[1]).sqrt() - r;
            let dz = (z0 - p[2]).max(p[2] - z1);
            if dr > 0.0 && dz > 0.0 { (dr * dr + dz * dz).sqrt() } else { dr.max(dz) }
        };
        let mut rim_pts = Vec::new();
        for z in [z0, z1] {
            for k in 0..100 {
                let th = std::f64::consts::TAU * (k as f64) / 100.0;
                rim_pts.push([r * th.cos(), r * th.sin(), z]);
            }
        }
        for (mode, m) in &meshes {
            let max_surf = m.vertices.iter().map(|&p| cyl_sdf(p).abs()).fold(0.0_f64, f64::max);
            let max_edge = rim_pts.iter().map(|&p| point_to_mesh_dist(p, m)).fold(0.0_f64, f64::max);
            println!("g2_err cyl_off {} max_surf={:.6e} max_edge={:.6e}", mode, max_surf, max_edge);
        }
    }

    println!("## Group 3: Thin-wall and saddle stress cases (h=0.50)");
    {
        let mut g = Graph::new(Unit::Millimetre);
        let sq = vec![[0.13, 0.29], [10.13, 0.29], [10.13, 10.29], [0.13, 10.29]];
        let cube = g.add(Node::Extrusion(Extrusion::new(sq, 0.41, 10.41)))?;
        let root = g.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, cube, 10.0, 1.0)))?;
        let s = Settings::new(0.5, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let sdf = evaluate(&g, root, &s)?;
        let parts = dc_parts(&sdf)?;
        report_fixture("g3", "tpms_gyroid", &parts, 0.5)?;
    }
    {
        let mut g = Graph::new(Unit::Millimetre);
        let sq = vec![[0.13, 0.29], [10.13, 0.29], [10.13, 10.29], [0.13, 10.29]];
        let cube = g.add(Node::Extrusion(Extrusion::new(sq, 0.41, 10.41)))?;
        let root = g.add(Node::Shell(Shell::new(cube, 0.6)))?;
        let s = Settings::new(0.5, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let sdf = evaluate(&g, root, &s)?;
        let parts = dc_parts(&sdf)?;
        report_fixture("g3", "shell_thin06", &parts, 0.5)?;
    }
    Ok(())
}

fn run_time(repo_root: &Path, case_name: &str, mode: &str) -> Result<(), BoxError> {
    let (file, h) = match case_name {
        "m1_impeller" => ("m1_radial_impeller.json", 1.0),
        "m1_volute" => ("m1_volute.json", 1.0),
        "m3_bracket" => ("m3_bracket.json", 0.5),
        "m4_housing" => ("m4_housing.json", 0.5),
        _ => return Err(format!("unknown case: {case_name}").into()),
    };
    let (graph, root) = load_golden(repo_root, file)?;
    let (mesh, stl_len) = if mode == "surface_nets" {
        let s = Settings::new(h, Settings::DEFAULT_BAND)?;
        let sdf = evaluate(&graph, root, &s)?;
        let m = surface_nets(&sdf)?;
        let stl = write_stl(&m)?;
        (m, stl.len())
    } else {
        let s = Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let sdf = evaluate(&graph, root, &s)?;
        let parts = dc_parts(&sdf)?;
        let (m, _, _) = build_mode(&parts, mode, h);
        let stl = write_stl(&m)?;
        (m, stl.len())
    };
    println!("time_done {} {} tris={} stl_bytes={}", case_name, mode, mesh.triangles.len(), stl_len);
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = env::args().collect();
    let repo_root = Path::new(args.get(1).ok_or("missing repo root")?);
    match args.get(2).map(String::as_str) {
        Some("run") => run_all(repo_root),
        Some("time") => {
            let case = args.get(3).ok_or("missing case")?;
            let mode = args.get(4).ok_or("missing mode")?;
            run_time(repo_root, case, mode)
        }
        _ => Err("usage: q16b-dc-repair <repo_root> <run | time <case> <mode>>".into()),
    }
}
