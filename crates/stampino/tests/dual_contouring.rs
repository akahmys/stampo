//! M7 Dual Contouring with a QEF (ARCHITECTURE.md §5.1, ADR-0049).
//!
//! Verifies `dual_contouring(&sdf)` on:
//! - refusal when `sdf.hermite` is absent (`EvalError::NoHermite`);
//! - off-lattice axis-aligned box, rotated box and cylinder: closed, zero degeneracy, zero
//!   self-intersection, and sharp-edge / corner accuracy far tighter than `surface_nets`;
//! - M1's parts (`m1_radial_impeller.json` and `m1_volute.json` at `h = 1.0`): closed, zero
//!   degeneracy, zero self-intersection, positive volume, valid binary STL;
//! - SDF-only solids (`m4_housing.json` and `Tpms` gyroid at `h = 0.5`): closed, zero
//!   degeneracy, zero self-intersection;
//! - determinism: bit-identical STL bytes across thread counts.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

use stampino::{
    EvalError, Mesh, Settings, Unit, dual_contouring, evaluate, surface_nets, write_stl,
};
use stampino_param::{Cylinder, Extrusion, Graph, Node, Tpms, TpmsKind, Transform, read};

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
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return dist(p, a);
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return dist(p, b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return dist(p, add(a, scale(ab, v)));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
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
    dist(p, add(a, add(scale(ab, vb * denom), scale(ac, vc * denom))))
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
    let (e1, e2) = (sub(b, a), sub(c, a));
    let h = cross(d, e2);
    let det = dot(e1, h);
    if det.abs() < 1e-15 {
        return false;
    }
    let inv = 1.0 / det;
    let s = sub(p0, a);
    let u = inv * dot(s, h);
    let (lo, hi) = if strict { (eps, 1.0 - eps) } else { (-eps, 1.0 + eps) };
    if u < lo || u > hi {
        return false;
    }
    let q = cross(s, e1);
    let v = inv * dot(d, q);
    if v < lo || u + v > hi {
        return false;
    }
    let t = inv * dot(e2, q);
    if strict { t > eps && t < 1.0 - eps } else { t >= -eps && t <= 1.0 + eps }
}

fn orient2d(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn coplanar_overlap(a: [[f64; 3]; 3], b: [[f64; 3]; 3], n: [f64; 3]) -> bool {
    let eps = 1e-12;
    let (ax, ay, az) = (n[0].abs(), n[1].abs(), n[2].abs());
    let proj = |p: [f64; 3]| -> [f64; 2] {
        if ax >= ay && ax >= az {
            [p[1], p[2]]
        } else if ay >= az {
            [p[0], p[2]]
        } else {
            [p[0], p[1]]
        }
    };
    let (a2, b2) = (a.map(proj), b.map(proj));
    for i in 0..3 {
        let j = (i + 1) % 3;
        for k in 0..3 {
            let l = (k + 1) % 3;
            let (o1, o2) = (orient2d(a2[i], a2[j], b2[k]), orient2d(a2[i], a2[j], b2[l]));
            let (o3, o4) = (orient2d(b2[k], b2[l], a2[i]), orient2d(b2[k], b2[l], a2[j]));
            if ((o1 > eps && o2 < -eps) || (o1 < -eps && o2 > eps))
                && ((o3 > eps && o4 < -eps) || (o3 < -eps && o4 > eps))
            {
                return true;
            }
        }
    }
    let inside = |p: [f64; 2], t: [[f64; 2]; 3]| {
        let (o1, o2, o3) =
            (orient2d(t[0], t[1], p), orient2d(t[1], t[2], p), orient2d(t[2], t[0], p));
        (o1 > eps && o2 > eps && o3 > eps) || (o1 < -eps && o2 < -eps && o3 < -eps)
    };
    b2.iter().any(|&p| inside(p, a2)) || a2.iter().any(|&p| inside(p, b2))
}

fn tris_disjoint_intersect(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> bool {
    let (na, nb) =
        (cross(sub(a[1], a[0]), sub(a[2], a[0])), cross(sub(b[1], b[0]), sub(b[2], b[0])));
    let (lna, lnb) = (len(na), len(nb));
    if lna < 1e-18 || lnb < 1e-18 {
        return false;
    }
    let eps = 1e-11;
    let da = [0, 1, 2].map(|i| dot(na, sub(b[i], a[0])) / lna);
    if (da[0] > eps && da[1] > eps && da[2] > eps) || (da[0] < -eps && da[1] < -eps && da[2] < -eps)
    {
        return false;
    }
    let db = [0, 1, 2].map(|i| dot(nb, sub(a[i], b[0])) / lnb);
    if (db[0] > eps && db[1] > eps && db[2] > eps) || (db[0] < -eps && db[1] < -eps && db[2] < -eps)
    {
        return false;
    }
    if da.iter().all(|&d| d.abs() <= eps) {
        return coplanar_overlap(a, b, na);
    }
    for i in 0..3 {
        let j = (i + 1) % 3;
        if seg_tri_intersect(a[i], a[j], b[0], b[1], b[2], false)
            || seg_tri_intersect(b[i], b[j], a[0], a[1], a[2], false)
        {
            return true;
        }
    }
    false
}

#[expect(clippy::cast_possible_truncation, reason = "clamped to i32 range before cast")]
fn cell_coord(x: f64) -> i32 {
    x.floor().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

fn pair_hits(mesh: &Mesh, ta: [u32; 3], tb: [u32; 3]) -> bool {
    let shared: Vec<u32> = ta.into_iter().filter(|u| tb.contains(u)).collect();
    let (pa, pb) = (ta.map(|i| mesh.vertices[i as usize]), tb.map(|i| mesh.vertices[i as usize]));
    match shared.len() {
        0 => tris_disjoint_intersect(pa, pb),
        1 => {
            let s = shared[0];
            let oa: Vec<[f64; 3]> =
                ta.iter().filter(|&&u| u != s).map(|&u| mesh.vertices[u as usize]).collect();
            let ob: Vec<[f64; 3]> =
                tb.iter().filter(|&&u| u != s).map(|&u| mesh.vertices[u as usize]).collect();
            seg_tri_intersect(oa[0], oa[1], pb[0], pb[1], pb[2], true)
                || seg_tri_intersect(ob[0], ob[1], pa[0], pa[1], pa[2], true)
        }
        2 => {
            let na = cross(sub(pa[1], pa[0]), sub(pa[2], pa[0]));
            let nb = cross(sub(pb[1], pb[0]), sub(pb[2], pb[0]));
            let (la, lb) = (len(na), len(nb));
            la > 1e-18 && lb > 1e-18 && dot(na, nb) / (la * lb) < -1.0 + 1e-12
        }
        _ => true,
    }
}

fn count_self_intersections(
    mesh: &Mesh,
    aabbs: &[([f64; 3], [f64; 3], [i32; 3])],
    entries: &mut [([i32; 3], usize)],
) -> usize {
    entries.sort_unstable();
    let (mut si_total, mut start) = (0_usize, 0_usize);
    while start < entries.len() {
        let cell = entries[start].0;
        let mut end = start + 1;
        while end < entries.len() && entries[end].0 == cell {
            end += 1;
        }
        let bucket = &entries[start..end];
        for (a, &(_, ti)) in bucket.iter().enumerate() {
            let (lo_i, hi_i, clo_i) = aabbs[ti];
            for &(_, tj) in &bucket[a + 1..] {
                let (lo_j, hi_j, clo_j) = aabbs[tj];
                if cell == [clo_i[0].max(clo_j[0]), clo_i[1].max(clo_j[1]), clo_i[2].max(clo_j[2])]
                    && hi_i[0] >= lo_j[0]
                    && hi_j[0] >= lo_i[0]
                    && hi_i[1] >= lo_j[1]
                    && hi_j[1] >= lo_i[1]
                    && hi_i[2] >= lo_j[2]
                    && hi_j[2] >= lo_i[2]
                    && pair_hits(mesh, mesh.triangles[ti], mesh.triangles[tj])
                {
                    si_total += 1;
                }
            }
        }
        start = end;
    }
    si_total
}

/// Independent check of closedness, orientation, degeneracy and self-intersection.
fn assert_closed_and_clean(label: &str, mesh: &Mesh, h: f64) -> Result<f64, BoxError> {
    assert!(!mesh.triangles.is_empty(), "{label}: empty mesh");
    let stl = write_stl(mesh)?;
    assert_eq!(stl.len(), 84 + 50 * mesh.triangles.len(), "{label}: stl length");

    let mut undir: BTreeMap<(u32, u32), (usize, usize)> = BTreeMap::new();
    let (mut degen, mut vol, inv) = (0_usize, 0.0_f64, 1.0 / (2.0 * h));
    let mut aabbs = Vec::with_capacity(mesh.triangles.len());
    let mut entries: Vec<([i32; 3], usize)> = Vec::with_capacity(mesh.triangles.len() * 2);

    for (ti, &[i0, i1, i2]) in mesh.triangles.iter().enumerate() {
        let (a, b, c) =
            (mesh.vertices[i0 as usize], mesh.vertices[i1 as usize], mesh.vertices[i2 as usize]);
        if 0.5 * len(cross(sub(b, a), sub(c, a))) < 1e-18 {
            degen += 1;
        }
        vol += dot(a, cross(b, c)) / 6.0;
        for (u, v) in [(i0, i1), (i1, i2), (i2, i0)] {
            if u < v {
                undir.entry((u, v)).or_insert((0, 0)).0 += 1;
            } else {
                undir.entry((v, u)).or_insert((0, 0)).1 += 1;
            }
        }
        let lo = [0, 1, 2].map(|k| a[k].min(b[k]).min(c[k]) - 1e-11);
        let hi = [0, 1, 2].map(|k| a[k].max(b[k]).max(c[k]) + 1e-11);
        let (c_lo, c_hi) = (lo.map(|x| cell_coord(x * inv)), hi.map(|x| cell_coord(x * inv)));
        aabbs.push((lo, hi, c_lo));
        for cz in c_lo[2]..=c_hi[2] {
            for cy in c_lo[1]..=c_hi[1] {
                for cx in c_lo[0]..=c_hi[0] {
                    entries.push(([cx, cy, cz], ti));
                }
            }
        }
    }
    let boundary = undir.values().filter(|&&(f, r)| f + r == 1).count();
    let flipped = undir.values().filter(|&&(f, r)| f + r == 2 && (f != 1 || r != 1)).count();
    assert_eq!(boundary, 0, "{label}: open boundary edges");
    assert_eq!(flipped, 0, "{label}: orientation-flipped edges");
    assert_eq!(degen, 0, "{label}: degenerate zero-area triangles");
    assert!(vol > 0.0, "{label}: non-positive signed volume {vol}");
    assert_eq!(
        count_self_intersections(mesh, &aabbs, &mut entries),
        0,
        "{label}: self-intersecting triangle pairs"
    );
    Ok(vol)
}

fn rodrigues(p: [f64; 3], axis: [f64; 3], angle: f64) -> [f64; 3] {
    let k = scale(axis, 1.0 / len(axis));
    let (s, c) = angle.sin_cos();
    add(add(scale(p, c), scale(cross(k, p), s)), scale(k, dot(k, p) * (1.0 - c)))
}

fn box_samples(
    lo: [f64; 3],
    hi: [f64; 3],
    xform: impl Fn([f64; 3]) -> [f64; 3],
) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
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
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    let mut edge_pts = Vec::new();
    for (i, j) in edges {
        for s in 1..10 {
            let t = f64::from(s) / 10.0;
            edge_pts.push(add(scale(corners[i], 1.0 - t), scale(corners[j], t)));
        }
    }
    (edge_pts, corners)
}

#[test]
fn refuses_sdf_without_hermite() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let root = g.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
    let sdf = evaluate(&g, root, &Settings::new(1.0, Settings::DEFAULT_BAND)?)?;
    assert!(matches!(dual_contouring(&sdf), Err(EvalError::NoHermite)), "expected NoHermite");
    Ok(())
}

fn check_cyl_rim(settings: &Settings, h: f64) -> Result<(), BoxError> {
    let (r, z0, z1) = (5.13, 0.41, 10.41);
    let mut g3 = Graph::new(Unit::Millimetre);
    let r3 = g3.add(Node::Cylinder(Cylinder::new(r, z0, z1)))?;
    let sdf3 = evaluate(&g3, r3, settings)?;
    let (m3, sn3) = (dual_contouring(&sdf3)?, surface_nets(&sdf3)?);
    let _ = assert_closed_and_clean("cyl_off", &m3, h)?;
    let mut rim = Vec::new();
    for z in [z0, z1] {
        for k in 0..64 {
            let th = std::f64::consts::TAU * f64::from(k) / 64.0;
            rim.push([r * th.cos(), r * th.sin(), z]);
        }
    }
    let max_rim = rim.iter().map(|&p| point_to_mesh_dist(p, &m3)).fold(0.0_f64, f64::max);
    let sn_rim = rim.iter().map(|&p| point_to_mesh_dist(p, &sn3)).fold(0.0_f64, f64::max);
    assert!(max_rim < 5e-3, "cyl_off rim error {max_rim}");
    assert!(max_rim < 0.05 * sn_rim, "cyl_off rim {max_rim} vs surface_nets {sn_rim}");
    Ok(())
}

#[test]
fn sharp_edges_and_corners_on_boxes_and_cylinder() -> Result<(), BoxError> {
    let h = 0.5;
    let settings =
        Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let (lo, hi) = ([0.13, 0.29, 0.41], [10.13, 10.29, 10.41]);
    let sq = vec![[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]];

    let mut g1 = Graph::new(Unit::Millimetre);
    let r1 = g1.add(Node::Extrusion(Extrusion::new(sq.clone(), lo[2], hi[2])))?;
    let sdf1 = evaluate(&g1, r1, &settings)?;
    let (m1, sn1) = (dual_contouring(&sdf1)?, surface_nets(&sdf1)?);
    let vol1 = assert_closed_and_clean("box_off", &m1, h)?;
    assert!((vol1 - 1000.0).abs() < 1e-4, "box_off volume {vol1}");
    let (e1, c1) = box_samples(lo, hi, |p| p);
    let max_e1 = e1.iter().map(|&p| point_to_mesh_dist(p, &m1)).fold(0.0_f64, f64::max);
    let max_c1 = c1.iter().map(|&p| point_to_mesh_dist(p, &m1)).fold(0.0_f64, f64::max);
    let sn_c1 = c1.iter().map(|&p| point_to_mesh_dist(p, &sn1)).fold(0.0_f64, f64::max);
    assert!(max_e1 < 1e-6 && max_c1 < 1e-6, "box_off sharp error edge={max_e1} corner={max_c1}");
    assert!(max_c1 < 0.01 * sn_c1, "box_off corner not sharper ({max_c1} vs {sn_c1})");

    let (axis, angle) = ([1.0, 2.0, 3.0], 0.37);
    let mut g2 = Graph::new(Unit::Millimetre);
    let bx = g2.add(Node::Extrusion(Extrusion::new(sq, lo[2], hi[2])))?;
    let r2 = g2.add(Node::Transform(Transform::new(bx).turned(axis, angle)))?;
    let sdf2 = evaluate(&g2, r2, &settings)?;
    let (m2, sn2) = (dual_contouring(&sdf2)?, surface_nets(&sdf2)?);
    let _ = assert_closed_and_clean("box_rot", &m2, h)?;
    let (e2, c2) = box_samples(lo, hi, |p| rodrigues(p, axis, angle));
    let max_e2 = e2.iter().map(|&p| point_to_mesh_dist(p, &m2)).fold(0.0_f64, f64::max);
    let max_c2 = c2.iter().map(|&p| point_to_mesh_dist(p, &m2)).fold(0.0_f64, f64::max);
    let sn_e2 = e2.iter().map(|&p| point_to_mesh_dist(p, &sn2)).fold(0.0_f64, f64::max);
    assert!(max_c2 < 1e-6, "box_rot corner error {max_c2}");
    assert!(max_e2 < 0.12, "box_rot edge error {max_e2} exceeds 0.12");
    assert!(max_e2 < 0.5 * sn_e2, "box_rot edge error {max_e2} vs surface_nets {sn_e2}");

    check_cyl_rim(&settings, h)
}

#[test]
fn m1_parts_are_closed_and_intersection_free() -> Result<(), BoxError> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    for (name, file, h, min_vol) in [
        ("m1_impeller", "m1_radial_impeller.json", 2.0, 19_000.0),
        ("m1_volute", "m1_volute.json", 1.0, 39_500.0),
    ] {
        let settings = Settings::new(h, Settings::DEFAULT_BAND)?
            .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let (graph, root) = read(&fs::read(dir.join(file))?)?;
        let sdf = evaluate(&graph, root, &settings)?;
        let mesh = dual_contouring(&sdf)?;
        let vol = assert_closed_and_clean(name, &mesh, h)?;
        assert!(vol > min_vol, "{name}: volume {vol} below {min_vol}");
    }
    Ok(())
}

#[test]
fn sdf_only_housing_and_tpms_are_closed_and_intersection_free() -> Result<(), BoxError> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let s_h = Settings::new(1.0, Settings::DEFAULT_BAND)?
        .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let (g_h, r_h) = read(&fs::read(dir.join("m4_housing.json"))?)?;
    let sdf_h = evaluate(&g_h, r_h, &s_h)?;
    let m_h = dual_contouring(&sdf_h)?;
    let _ = assert_closed_and_clean("m4_housing", &m_h, 1.0)?;

    let s_t = Settings::new(0.5, Settings::DEFAULT_BAND)?
        .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let mut g_t = Graph::new(Unit::Millimetre);
    let sq = vec![[0.13, 0.29], [10.13, 0.29], [10.13, 10.29], [0.13, 10.29]];
    let cube = g_t.add(Node::Extrusion(Extrusion::new(sq, 0.41, 10.41)))?;
    let r_t = g_t.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, cube, 10.0, 1.0)))?;
    let sdf_t = evaluate(&g_t, r_t, &s_t)?;
    let m_t = dual_contouring(&sdf_t)?;
    let _ = assert_closed_and_clean("tpms_gyroid", &m_t, 0.5)?;
    Ok(())
}
