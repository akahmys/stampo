//! Q23's outliers: where do a varying law's worst normals lie? For the law linear 0.2 to
//! 2.0 at a voxel of 0.25, each crossing's normal error against the reference, where it is
//! smooth, beside its t* offset (stampino's `surface::Ruled::nearest` against the
//! reference), the reference's s and t, and whether stampino's search ends at the same
//! point; the ten worst normals are printed, and the ten largest t* offsets.

#[path = "../main.rs"]
#[allow(dead_code)]
mod q23;

use q23::{BoxError, Reference, angle, blade};
use stampino::brodo::hermite::Hermite;
use stampino::brodo::tree::Axis;
use stampino::curve::Search;
use stampino::surface::Ruled as Surface;
use stampino::{Settings, evaluate};
use stampino_param::Law;

struct Row {
    /// (p − S)·S_tt / |S_t|²: how near p lies to the surface's centre of curvature along t,
    /// where t* turns fastest; 1 there.
    focal: f64,
    normal: f64,
    dt: f64,
    s: f64,
    t: f64,
    s_found: f64,
    p: [f64; 3],
}

fn main() -> Result<(), BoxError> {
    let law = Law::linear(0.2, 2.0);
    for k in [0.3, 1.0] {
        let h = 0.25;
        let (graph, root, surface_id) = blade(k, law.clone(), 1.5)?;
        let sdf = evaluate(&graph, root, &Settings::new(h, 3)?.with_hermite(160)?)?;
        let surface = Surface::of(&graph, surface_id)?;
        let reference = Reference::new(Surface::of(&graph, surface_id)?, &law)?;
        let set: Hermite = sdf.hermite.ok_or("no Hermite data")?;
        let t = set.topology();
        let mut rows = Vec::new();
        for n in t.leaf_numbers() {
            for (axis, a) in Axis::ALL.into_iter().enumerate() {
                for (i, v) in t.leaf_voxels(n)?.enumerate() {
                    let Some(c) = set.crossings().get(n, a, i) else { continue };
                    let mut p = v.map(|k| f64::from(k) * h);
                    p[axis] += f64::from(c.fraction) * h;
                    let (fine, coarse) = (reference.gradient(p, 1e-5)?, reference.gradient(p, 1e-3)?);
                    let normal = if angle(fine, coarse) < 1e-5 {
                        angle(c.normal.map(f64::from), fine)
                    } else {
                        -1.0
                    };
                    let found = surface.nearest(p, &Search::DEFAULT)?;
                    let (s, t_ref, _) = reference.nearest(p)?;
                    let d = 1e-4;
                    let (t0, t1) = ((t_ref - d).max(0.0), (t_ref + d).min(1.0));
                    let tm = 0.5 * (t0 + t1);
                    let (a, m, b) = (surface.point(s, t0)?, surface.point(s, tm)?, surface.point(s, t1)?);
                    let q = surface.point(s, t_ref)?;
                    let half = 0.5 * (t1 - t0);
                    let st: Vec<f64> = (0..3).map(|i| (b[i] - a[i]) / (t1 - t0)).collect();
                    let stt: Vec<f64> = (0..3).map(|i| (b[i] - 2.0 * m[i] + a[i]) / (half * half)).collect();
                    let focal = (0..3).map(|i| (p[i] - q[i]) * stt[i]).sum::<f64>()
                        / st.iter().map(|c| c * c).sum::<f64>();
                    rows.push(Row { focal, normal, dt: (found.t - t_ref).abs(), s, t: t_ref, s_found: found.s, p });
                }
            }
        }
        let print = |r: &Row| {
            println!(
                "    normal {:e} rad, |δt| {:e}, focal {:.4}, s {:.6} (found {:.6}), t {:.9}, at [{:.4}, {:.4}, {:.4}]",
                r.normal, r.dt, r.focal, r.s, r.s_found, r.t, r.p[0], r.p[1], r.p[2]
            );
        };
        println!("k {k}, h {h}: {} crossings; the ten worst normals where smooth", rows.len());
        rows.sort_by(|a, b| b.normal.total_cmp(&a.normal));
        rows.iter().take(10).for_each(print);
        println!("  the ten largest t* offsets");
        rows.sort_by(|a, b| b.dt.total_cmp(&a.dt));
        rows.iter().take(10).for_each(print);
        let at_edge = rows.iter().filter(|r| r.s <= 0.0 || r.s >= 1.0).count();
        let big = rows.iter().filter(|r| r.dt > 1e-9).count();
        let big_at_edge = rows.iter().filter(|r| r.dt > 1e-9 && (r.s <= 0.0 || r.s >= 1.0)).count();
        println!("  s at an edge {at_edge}; |δt| past 1e-9 {big}, of them at an edge {big_at_edge}");
        let smooth: Vec<&Row> = rows.iter().filter(|r| r.normal >= 0.0).collect();
        let mut by_focal = smooth.clone();
        by_focal.sort_by(|a, b| b.focal.total_cmp(&a.focal));
        let worst = |rs: &[&Row]| rs.iter().map(|r| r.normal).fold(0.0, f64::max);
        let tenth = (by_focal.len() / 10).max(1);
        println!(
            "  where smooth, {}: the tenth nearest a centre of curvature (focal from {:.4}) worst {:e} rad, the rest worst {:e} rad",
            smooth.len(),
            by_focal.get(tenth - 1).map_or(0.0, |r| r.focal),
            worst(by_focal.get(..tenth).unwrap_or(&[])),
            worst(by_focal.get(tenth..).unwrap_or(&[]))
        );
    }
    Ok(())
}
