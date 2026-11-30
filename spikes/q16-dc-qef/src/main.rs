use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::time::Instant;

use stampino::{
    Mesh, Settings, Unit, dc_mesh_clamped, dc_mesh_relaxed, evaluate, surface_nets, write_stl,
};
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

fn seg_tri_intersect(p0: [f64; 3], p1: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3], strict: bool) -> bool {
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
    if (da[0] > eps && da[1] > eps && da[2] > eps) || (da[0] < -eps && da[1] < -eps && da[2] < -eps) {
        return false;
    }
    let db = [
        dot(nb, sub(a[0], b[0])) / lnb,
        dot(nb, sub(a[1], b[0])) / lnb,
        dot(nb, sub(a[2], b[0])) / lnb,
    ];
    if (db[0] > eps && db[1] > eps && db[2] > eps) || (db[0] < -eps && db[1] < -eps && db[2] < -eps) {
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

struct MeshStats {
    verts: usize,
    tris: usize,
    degen_tris: usize,
    boundary_edges: usize,
    nonmanifold_edges: usize,
    flipped_edges: usize,
    nonmanifold_verts: usize,
    si_disjoint: usize,
    si_shared_v: usize,
    si_folded_e: usize,
    signed_vol: f64,
    stl_bytes: usize,
}

fn analyze_mesh(mesh: &Mesh, cell_size: f64) -> Result<MeshStats, BoxError> {
    let stl = write_stl(mesh)?;
    let verts = mesh.vertices.len();
    let tris = mesh.triangles.len();
    let mut degen_tris = 0_usize;
    let mut signed_vol = 0.0_f64;

    let mut undir: HashMap<(u32, u32), (usize, usize)> = HashMap::new();
    let mut link: Vec<Vec<(u32, u32)>> = vec![Vec::new(); verts];

    for &[i0, i1, i2] in &mesh.triangles {
        let a = mesh.vertices[i0 as usize];
        let b = mesh.vertices[i1 as usize];
        let c = mesh.vertices[i2 as usize];
        let cr = cross(sub(b, a), sub(c, a));
        if 0.5 * len(cr) < 1e-18 {
            degen_tris += 1;
        }
        signed_vol += dot(a, cross(b, c)) / 6.0;
        for (u, v) in [(i0, i1), (i1, i2), (i2, i0)] {
            if u < v {
                undir.entry((u, v)).or_insert((0, 0)).0 += 1;
            } else {
                undir.entry((v, u)).or_insert((0, 0)).1 += 1;
            }
        }
        link[i0 as usize].push((i1, i2));
        link[i1 as usize].push((i2, i0));
        link[i2 as usize].push((i0, i1));
    }

    let mut boundary_edges = 0_usize;
    let mut nonmanifold_edges = 0_usize;
    let mut flipped_edges = 0_usize;
    for &(fwd, rev) in undir.values() {
        let tot = fwd + rev;
        if tot == 1 {
            boundary_edges += 1;
        } else if tot > 2 {
            nonmanifold_edges += 1;
        } else if fwd != 1 || rev != 1 {
            flipped_edges += 1;
        }
    }

    let mut nonmanifold_verts = 0_usize;
    for edges in &link {
        if edges.is_empty() {
            continue;
        }
        let mut adj: HashMap<u32, Vec<u32>> = HashMap::new();
        for &(u, v) in edges {
            adj.entry(u).or_default().push(v);
            adj.entry(v).or_default().push(u);
        }
        if adj.values().any(|ns| ns.len() != 2) {
            nonmanifold_verts += 1;
            continue;
        }
        let start = *adj.keys().next().unwrap();
        let mut visited: HashSet<u32> = HashSet::new();
        let mut stack = vec![start];
        while let Some(u) = stack.pop() {
            if visited.insert(u) {
                for &w in &adj[&u] {
                    if !visited.contains(&w) {
                        stack.push(w);
                    }
                }
            }
        }
        if visited.len() != adj.len() {
            nonmanifold_verts += 1;
        }
    }

    // Spatial hash for triangle-triangle self-intersection.
    let inv = 1.0 / cell_size.max(1e-6);
    let mut grid: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    let mut aabbs: Vec<([f64; 3], [f64; 3])> = Vec::with_capacity(tris);
    let pad = 1e-11;
    for (ti, &[i0, i1, i2]) in mesh.triangles.iter().enumerate() {
        let a = mesh.vertices[i0 as usize];
        let b = mesh.vertices[i1 as usize];
        let c = mesh.vertices[i2 as usize];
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
    let mut si_disjoint = 0_usize;
    let mut si_shared_v = 0_usize;
    let mut si_folded_e = 0_usize;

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
                match n_shared {
                    0 => {
                        if tris_disjoint_intersect(pa, pb) {
                            si_disjoint += 1;
                        }
                    }
                    1 => {
                        let s = shared[0];
                        let oa: Vec<[f64; 3]> = ta.iter().filter(|&&u| u != s).map(|&u| mesh.vertices[u as usize]).collect();
                        let ob: Vec<[f64; 3]> = tb.iter().filter(|&&u| u != s).map(|&u| mesh.vertices[u as usize]).collect();
                        if oa.len() == 2 && ob.len() == 2 {
                            let hit = seg_tri_intersect(oa[0], oa[1], pb[0], pb[1], pb[2], true)
                                || seg_tri_intersect(ob[0], ob[1], pa[0], pa[1], pa[2], true);
                            if hit {
                                si_shared_v += 1;
                            }
                        }
                    }
                    2 => {
                        let na = cross(sub(pa[1], pa[0]), sub(pa[2], pa[0]));
                        let nb = cross(sub(pb[1], pb[0]), sub(pb[2], pb[0]));
                        let la = len(na);
                        let lb = len(nb);
                        if la > 1e-18 && lb > 1e-18 {
                            let cos_a = dot(na, nb) / (la * lb);
                            if cos_a < -1.0 + 1e-12 {
                                si_folded_e += 1;
                            }
                        }
                    }
                    _ => {
                        si_folded_e += 1;
                    }
                }
            }
        }
    }

    Ok(MeshStats {
        verts,
        tris,
        degen_tris,
        boundary_edges,
        nonmanifold_edges,
        flipped_edges,
        nonmanifold_verts,
        si_disjoint,
        si_shared_v,
        si_folded_e,
        signed_vol,
        stl_bytes: stl.len(),
    })
}

fn verify_checker() -> Result<(), BoxError> {
    println!("## Checker self-verification");
    let cube_verts = vec![
        [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0],
    ];
    let cube_tris = vec![
        [0, 2, 1], [0, 3, 2],
        [4, 5, 6], [4, 6, 7],
        [0, 1, 5], [0, 5, 4],
        [2, 3, 7], [2, 7, 6],
        [0, 4, 7], [0, 7, 3],
        [1, 2, 6], [1, 6, 5],
    ];
    let s1 = analyze_mesh(&Mesh { vertices: cube_verts.clone(), triangles: cube_tris.clone() }, 0.5)?;
    assert_eq!((s1.boundary_edges, s1.nonmanifold_edges, s1.flipped_edges, s1.nonmanifold_verts, s1.si_disjoint, s1.si_shared_v, s1.si_folded_e), (0, 0, 0, 0, 0, 0, 0));
    assert!((s1.signed_vol - 1.0).abs() < 1e-12);

    let mut open_tris = cube_tris.clone();
    open_tris.pop();
    let s2 = analyze_mesh(&Mesh { vertices: cube_verts.clone(), triangles: open_tris }, 0.5)?;
    assert_eq!(s2.boundary_edges, 3);

    let mut flip_tris = cube_tris.clone();
    flip_tris[0] = [0, 1, 2];
    let s3 = analyze_mesh(&Mesh { vertices: cube_verts, triangles: flip_tris }, 0.5)?;
    assert_eq!(s3.flipped_edges, 3);

    // Pinch vertex: two tetrahedra sharing vertex 0
    let pinch = Mesh {
        vertices: vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 1.0], [0.0, 1.0, 1.0], [-1.0, -1.0, 1.0],
            [1.0, 0.0, -1.0], [0.0, 1.0, -1.0], [-1.0, -1.0, -1.0],
        ],
        triangles: vec![
            [0, 1, 2], [0, 2, 3], [0, 3, 1], [1, 3, 2],
            [0, 5, 4], [0, 6, 5], [0, 4, 6], [4, 5, 6],
        ],
    };
    let s4 = analyze_mesh(&pinch, 1.0)?;
    assert_eq!(s4.nonmanifold_verts, 1);

    // Crossing disjoint triangles
    let cross_m = Mesh {
        vertices: vec![
            [0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0],
            [0.5, 0.5, -1.0], [0.5, 0.5, 1.0], [2.0, 0.5, 0.0],
        ],
        triangles: vec![[0, 1, 2], [3, 4, 5]],
    };
    let s5 = analyze_mesh(&cross_m, 1.0)?;
    assert_eq!(s5.si_disjoint, 1);

    // 1-shared-vertex piercing
    let pierce_m = Mesh {
        vertices: vec![
            [0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0],
            [0.5, 0.5, -1.0], [0.5, 0.5, 1.0],
        ],
        triangles: vec![[0, 1, 2], [0, 3, 4]],
    };
    let s6 = analyze_mesh(&pierce_m, 1.0)?;
    assert_eq!(s6.si_shared_v, 1);

    // Folded edge (coplanar opposite normals)
    let fold_m = Mesh {
        vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.5, 0.0]],
        triangles: vec![[0, 1, 2], [1, 0, 3]],
    };
    let s7 = analyze_mesh(&fold_m, 1.0)?;
    assert_eq!(s7.si_folded_e, 1);

    println!(
        "verify_checker ok=true cube_vol={:.6} open_b={} flip_f={} pinch_nmv={} cross_sid={} pierce_siv={} fold_sie={}",
        s1.signed_vol, s2.boundary_edges, s3.flipped_edges, s4.nonmanifold_verts, s5.si_disjoint, s6.si_shared_v, s7.si_folded_e
    );
    Ok(())
}

fn load_golden(repo_root: &Path, file: &str) -> Result<(Graph, NodeId), BoxError> {
    let path = repo_root.join("crates/stampino/tests/golden").join(file);
    let data = fs::read(&path)?;
    let (graph, root) = read(&data)?;
    Ok((graph, root))
}

fn print_stats(group: &str, name: &str, mode: &str, h: f64, s: &MeshStats) {
    let si_total = s.si_disjoint + s.si_shared_v + s.si_folded_e;
    println!(
        "{} {} {} h={:.2} verts={} tris={} degen={} boundary={} nm_e={} flipped={} nm_v={} si_total={} si_d={} si_v={} si_e={} vol={:.6e} stl_bytes={}",
        group,
        name,
        mode,
        h,
        s.verts,
        s.tris,
        s.degen_tris,
        s.boundary_edges,
        s.nonmanifold_edges,
        s.flipped_edges,
        s.nonmanifold_verts,
        si_total,
        s.si_disjoint,
        s.si_shared_v,
        s.si_folded_e,
        s.signed_vol,
        s.stl_bytes
    );
}

fn eval_and_report(group: &str, name: &str, graph: &Graph, root: NodeId, h: f64) -> Result<(Mesh, Mesh, Mesh), BoxError> {
    let s_herm = Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(graph, root, &s_herm)?;
    let m_sn = surface_nets(&sdf)?;
    let m_cl = dc_mesh_clamped(&sdf)?;
    let m_rl = dc_mesh_relaxed(&sdf)?;
    for (mode, m) in [("surface_nets", &m_sn), ("qef_clamped", &m_cl), ("qef_relaxed", &m_rl)] {
        let st = analyze_mesh(m, 2.0 * h)?;
        print_stats(group, name, mode, h, &st);
    }
    Ok((m_sn, m_cl, m_rl))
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
    verify_checker()?;

    println!("## Group 1: M1, M3 and M4 parts");
    let g1: [(&str, &str, f64); 4] = [
        ("m1_impeller", "m1_radial_impeller.json", 1.0),
        ("m1_volute", "m1_volute.json", 1.0),
        ("m3_bracket", "m3_bracket.json", 0.5),
        ("m4_housing", "m4_housing.json", 0.5),
    ];
    for (name, file, h) in g1 {
        let (graph, root) = load_golden(repo_root, file)?;
        eval_and_report("g1", name, &graph, root, h)?;
    }

    println!("## Group 2: Sharp-edge and corner accuracy (h=0.50)");
    let h2 = 0.5;
    // 2a. Off-lattice axis-aligned box
    {
        let lo = [0.13, 0.29, 0.41];
        let hi = [10.13, 10.29, 10.41];
        let mut g = Graph::new(Unit::Millimetre);
        let sq = vec![[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]];
        let root = g.add(Node::Extrusion(Extrusion::new(sq, lo[2], hi[2])))?;
        let (m_sn, m_cl, m_rl) = eval_and_report("g2", "box_off", &g, root, h2)?;
        let (edges, corners) = box_edge_and_corner_samples(lo, hi, |p| p);
        for (mode, m) in [("surface_nets", &m_sn), ("qef_clamped", &m_cl), ("qef_relaxed", &m_rl)] {
            let max_surf = m.vertices.iter().map(|&p| box_sdf(lo, hi, p).abs()).fold(0.0_f64, f64::max);
            let max_edge = edges.iter().map(|&p| point_to_mesh_dist(p, m)).fold(0.0_f64, f64::max);
            let max_corner = corners.iter().map(|&p| point_to_mesh_dist(p, m)).fold(0.0_f64, f64::max);
            println!("g2_err box_off {} max_surf={:.6e} max_edge={:.6e} max_corner={:.6e}", mode, max_surf, max_edge, max_corner);
        }
    }
    // 2b. Rotated box
    {
        let lo = [0.13, 0.29, 0.41];
        let hi = [10.13, 10.29, 10.41];
        let axis = [1.0, 2.0, 3.0];
        let angle = 0.37;
        let mut g = Graph::new(Unit::Millimetre);
        let sq = vec![[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]];
        let bx = g.add(Node::Extrusion(Extrusion::new(sq, lo[2], hi[2])))?;
        let root = g.add(Node::Transform(Transform::new(bx).turned(axis, angle)))?;
        let (m_sn, m_cl, m_rl) = eval_and_report("g2", "box_rot", &g, root, h2)?;
        let (edges, corners) = box_edge_and_corner_samples(lo, hi, |p| rodrigues(p, axis, angle));
        for (mode, m) in [("surface_nets", &m_sn), ("qef_clamped", &m_cl), ("qef_relaxed", &m_rl)] {
            let max_surf = m
                .vertices
                .iter()
                .map(|&p| box_sdf(lo, hi, rodrigues(p, axis, -angle)).abs())
                .fold(0.0_f64, f64::max);
            let max_edge = edges.iter().map(|&p| point_to_mesh_dist(p, m)).fold(0.0_f64, f64::max);
            let max_corner = corners.iter().map(|&p| point_to_mesh_dist(p, m)).fold(0.0_f64, f64::max);
            println!("g2_err box_rot {} max_surf={:.6e} max_edge={:.6e} max_corner={:.6e}", mode, max_surf, max_edge, max_corner);
        }
    }
    // 2c. Cylinder
    {
        let r = 5.13;
        let z0 = 0.41;
        let z1 = 10.41;
        let mut g = Graph::new(Unit::Millimetre);
        let root = g.add(Node::Cylinder(Cylinder::new(r, z0, z1)))?;
        let (m_sn, m_cl, m_rl) = eval_and_report("g2", "cyl_off", &g, root, h2)?;
        let cyl_sdf = |p: [f64; 3]| -> f64 {
            let dr = (p[0] * p[0] + p[1] * p[1]).sqrt() - r;
            let dz = (z0 - p[2]).max(p[2] - z1);
            if dr > 0.0 && dz > 0.0 {
                (dr * dr + dz * dz).sqrt()
            } else {
                dr.max(dz)
            }
        };
        let mut rim_pts = Vec::new();
        for z in [z0, z1] {
            for k in 0..100 {
                let th = std::f64::consts::TAU * (k as f64) / 100.0;
                rim_pts.push([r * th.cos(), r * th.sin(), z]);
            }
        }
        for (mode, m) in [("surface_nets", &m_sn), ("qef_clamped", &m_cl), ("qef_relaxed", &m_rl)] {
            let max_surf = m.vertices.iter().map(|&p| cyl_sdf(p).abs()).fold(0.0_f64, f64::max);
            let max_edge = rim_pts.iter().map(|&p| point_to_mesh_dist(p, m)).fold(0.0_f64, f64::max);
            println!("g2_err cyl_off {} max_surf={:.6e} max_edge={:.6e}", mode, max_surf, max_edge);
        }
    }

    println!("## Group 3: Thin-wall and saddle stress cases (h=0.50)");
    // 3a. TPMS Gyroid
    {
        let mut g = Graph::new(Unit::Millimetre);
        let sq = vec![[0.13, 0.29], [10.13, 0.29], [10.13, 10.29], [0.13, 10.29]];
        let cube = g.add(Node::Extrusion(Extrusion::new(sq, 0.41, 10.41)))?;
        let root = g.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, cube, 10.0, 1.0)))?;
        eval_and_report("g3", "tpms_gyroid", &g, root, 0.5)?;
    }
    // 3b. Thin shell (0.6 mm wall at h=0.5)
    {
        let mut g = Graph::new(Unit::Millimetre);
        let sq = vec![[0.13, 0.29], [10.13, 0.29], [10.13, 10.29], [0.13, 10.29]];
        let cube = g.add(Node::Extrusion(Extrusion::new(sq, 0.41, 10.41)))?;
        let root = g.add(Node::Shell(Shell::new(cube, 0.6)))?;
        eval_and_report("g3", "shell_thin06", &g, root, 0.5)?;
    }

    // Mesh-only timing summary (in-process wall ms, secondary to timed.py full runs)
    println!("## Group 4a: Mesher-only time (ms, single run after evaluate)");
    let mut dummy = BTreeMap::new();
    for (name, file, h) in g1 {
        let (graph, root) = load_golden(repo_root, file)?;
        let s_herm = Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let sdf = evaluate(&graph, root, &s_herm)?;
        let t0 = Instant::now();
        let m_sn = surface_nets(&sdf)?;
        let sn_ms = t0.elapsed().as_secs_f64() * 1e3;
        let t1 = Instant::now();
        let m_cl = dc_mesh_clamped(&sdf)?;
        let cl_ms = t1.elapsed().as_secs_f64() * 1e3;
        let t2 = Instant::now();
        let m_rl = dc_mesh_relaxed(&sdf)?;
        let rl_ms = t2.elapsed().as_secs_f64() * 1e3;
        dummy.insert(name, m_sn.triangles.len() + m_cl.triangles.len() + m_rl.triangles.len());
        println!("mesh_only {} h={:.2} sn_ms={:.3} qef_clamped_ms={:.3} qef_relaxed_ms={:.3}", name, h, sn_ms, cl_ms, rl_ms);
    }
    let _ = dummy;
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
    let (mesh, stl_len) = match mode {
        "surface_nets" => {
            let s = Settings::new(h, Settings::DEFAULT_BAND)?;
            let sdf = evaluate(&graph, root, &s)?;
            let m = surface_nets(&sdf)?;
            let stl = write_stl(&m)?;
            (m, stl.len())
        }
        "qef_clamped" => {
            let s = Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
            let sdf = evaluate(&graph, root, &s)?;
            let m = dc_mesh_clamped(&sdf)?;
            let stl = write_stl(&m)?;
            (m, stl.len())
        }
        "qef_relaxed" => {
            let s = Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
            let sdf = evaluate(&graph, root, &s)?;
            let m = dc_mesh_relaxed(&sdf)?;
            let stl = write_stl(&m)?;
            (m, stl.len())
        }
        _ => return Err(format!("unknown mode: {mode}").into()),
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
        _ => Err("usage: q16-dc-qef <repo_root> <run | time <case> <mode>>".into()),
    }
}
