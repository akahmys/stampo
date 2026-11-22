//! M4a's acceptance (ROADMAP.md): a curve through points on an arc and a law through a
//! cubic's values, each in a part written as an SDF and an STL, within ADR-0037's bounds.
//!
//! Two blades on discs' maps, ρ from 1.5 to 6, so ρ = 1.5·e^{m′}, joined:
//! - the arc's, from z = 0 to 3: the curve through 33 points on the arc of radius 0.6 about
//!   (m′, θ) = (ln 2, 0), from 0 to 270°, spaced 1 over the first half and 10 over the
//!   second, thickened by 0.5 throughout;
//! - the cubic's, from z = 6 to 9: the line θ = 0.7·m′, thickened by the law through the
//!   values of τ(t) = 0.8 + 4.8t² − 3.2t³ at 9 abscissae from 0 to 1, spaced alike.

use std::error::Error;
use std::f64::consts::PI;
use std::sync::OnceLock;

use brodo::frozen::freeze;
use stampino::law::value;
use stampino::{Sdf, Settings, Unit, evaluate, surface_nets, write_stl};
use stampino_param::{
    Curve, Graph, Law, MeridionalMap, Node, NodeId, OnMap, Ruled, Thickening, Union, canonical,
    graph_hash, read,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;
const LENGTH: f64 = 1.386_294_361_119_890_6; // ln 4
/// The arc's centre in m′, ln 2, and its radius.
const CENTRE: f64 = std::f64::consts::LN_2;
const RADIUS: f64 = 0.6;
/// The cubic blade's discs.
const CUBIC_Z: [f64; 2] = [6.0, 9.0];
/// A3's 1e-3 of the radius (ADR-0037) carried into space: the arc's radius in (m′, θ),
/// times the largest ρ it reaches, 1.5·e^{ln 2 + 0.6}, the map stretching (m′, θ) by ρ.
const ARC: f32 = 3.28e-3;
/// A value's error: f32's rounding at the band's largest value, and the searches'.
const TOLERANCE: f32 = 2e-6;

/// A count as a float.
fn float(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// `n` positions from `a` to `b`, the steps 1 over the first half and 10 over the second,
/// the last `b` exactly: Q18's spike's "cluster".
fn positions(n: usize, a: f64, b: f64) -> Vec<f64> {
    let m = n - 1;
    let steps: Vec<f64> = (0..m).map(|k| if k >= m / 2 { 10.0 } else { 1.0 }).collect();
    let total: f64 = steps.iter().sum();
    let mut x = vec![a];
    let mut sum = 0.0;
    for s in &steps {
        sum += s;
        x.push(a + (b - a) * sum / total);
    }
    if let Some(last) = x.last_mut() {
        *last = b;
    }
    x
}

/// The 33 points on the arc, in (m′, θ).
fn arc() -> Vec<[f64; 2]> {
    positions(33, 0.0, 1.5 * PI)
        .iter()
        .map(|a| [CENTRE + RADIUS * a.cos(), RADIUS * a.sin()])
        .collect()
}

/// The cubic, worked out by hand.
fn tau(t: f64) -> f64 {
    0.8 + 4.8 * t * t - 3.2 * t * t * t
}

/// The cubic's 9 values at their abscissae.
fn values() -> Vec<[f64; 2]> {
    positions(9, 0.0, 1.0).iter().map(|&x| [x, tau(x)]).collect()
}

/// The thickening of the surface between `camber` on the discs at `z`.
fn blade(
    graph: &mut Graph,
    camber: Curve,
    law: Law,
    lipschitz: f64,
    z: [f64; 2],
) -> Result<NodeId, BoxError> {
    let camber = graph.add(Node::Curve(camber))?;
    let mut paths = Vec::new();
    for z in z {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, camber)))?);
    }
    let &[from, to] = paths.as_slice() else { return Err("two paths".into()) };
    let surface = graph.add(Node::Ruled(Ruled::new(from, to)))?;
    let law = graph.add(Node::Law(law))?;
    Ok(graph.add(Node::Thickening(Thickening::new(surface, law, lipschitz)))?)
}

/// The part's graph and its root. The cubic's blade declares 1.7, as the quadratic law of
/// `thickening.rs` does, whose τ′ reaches 3.2 where this one's reaches 2.4.
fn part() -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let arc_blade =
        blade(&mut graph, Curve::through(&arc())?, Law::constant(0.5), 1.0, [0.0, 3.0])?;
    let line = Curve::polyline(vec![[0.0, 0.0], [LENGTH, 0.7 * LENGTH]]);
    let cubic_blade = blade(&mut graph, line, Law::through(&values())?, 1.7, CUBIC_Z)?;
    let root = graph.add(Node::Union(Union::new(vec![arc_blade, cubic_blade])))?;
    Ok((graph, root))
}

/// The part's SDF, evaluated once for every test of the binary that reads it.
fn sdf() -> Result<&'static Sdf, BoxError> {
    static CELL: OnceLock<Result<Sdf, String>> = OnceLock::new();
    CELL.get_or_init(|| {
        let (graph, root) = part().map_err(|e| e.to_string())?;
        let settings = Settings::new(H, Settings::DEFAULT_BAND).map_err(|e| e.to_string())?;
        evaluate(&graph, root, &settings).map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(|e| e.clone().into())
}

fn hex(hash: [u8; 32]) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// The part's graph's hash, written in format 4 (2026-11-22; format 3's 82f2f4ed…). It changes only with the
/// canonical format, `Curve::through`, `Law::through` or `part`, and is changed like a
/// tolerance: by ADR (TESTING.md T2).
const PART_HASH: &str = "b09e348148221e0a14080faa1a93ab0b21a9c31489101691a9b985922c51835a";

/// The chord lengths of `points`, summed and divided by their total, worked out here apart
/// from `Curve::through`.
fn chord_parameters(points: &[[f64; 2]]) -> Vec<f64> {
    let chords: Vec<f64> =
        points.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).collect();
    let total: f64 = chords.iter().sum();
    let mut u = vec![0.0];
    let mut sum = 0.0;
    for c in &chords {
        sum += c;
        u.push(sum / total);
    }
    u
}

/// The graph reads back to its own bytes and keeps its hash; the curve and the law read back
/// pass through their points, A1 and A2 (ADR-0037), and the points are spaced unevenly:
/// chord length and the abscissae both 0.409 from i/(n − 1) at most (2026-11-19).
#[test]
fn the_part_s_graph_reads_back_through_its_points() -> Result<(), BoxError> {
    let (graph, root) = part()?;
    let bytes = canonical(&graph, root)?;
    let (again, again_root) = read(&bytes)?;
    assert!(canonical(&again, again_root)? == bytes, "read back otherwise");
    assert_eq!(hex(graph_hash(&graph, root)?), PART_HASH);
    // Down from the root read back: each blade's camber, by its surface's first path, and
    // its law.
    let Node::Union(union) = again.get(again_root)? else { return Err("no union".into()) };
    let mut read_back = Vec::new();
    for &id in union.operands() {
        let Node::Thickening(blade) = again.get(id)? else { return Err("no blade".into()) };
        let Node::Ruled(surface) = again.get(blade.surface())? else {
            return Err("no ruled".into());
        };
        let Node::OnMap(path) = again.get(surface.from())? else { return Err("no path".into()) };
        let Node::Curve(camber) = again.get(path.curve())? else { return Err("no camber".into()) };
        let Node::Law(law) = again.get(blade.law())? else { return Err("no law".into()) };
        read_back.push((camber, law));
    }
    let through = Curve::through(&arc())?;
    let law = Law::through(&values())?;
    let [(arc_camber, _), (_, cubic_law)] = read_back.as_slice() else {
        return Err("not two blades".into());
    };
    assert!(**arc_camber == through, "the curve read back is not the one built");
    assert!(**cubic_law == law, "the law read back is not the one built");
    // A1: within 1e-9 of the arc's diameter, 1.2, less than the points' extent.
    let points = arc();
    let u = chord_parameters(&points);
    let n = points.len();
    let uneven = u.iter().enumerate().map(|(i, t)| (t - float(i) / float(n - 1)).abs());
    assert!(uneven.fold(0.0, f64::max) > 0.1, "chord length is about i/(n − 1)");
    for (i, (p, &t)) in points.iter().zip(&u).enumerate() {
        let q = stampino::curve::point::<f64>(&through, t)?;
        let off = (q[0] - p[0]).hypot(q[1] - p[1]);
        assert!(off <= 1e-9 * 1.2, "point {i}: {off:e}");
    }
    // A2: the cubic within 1e-9 of its largest value, 2.4, over 10 001 samples.
    let xs = positions(9, 0.0, 1.0);
    let spread = xs.iter().enumerate().map(|(i, x)| (x - float(i) / 8.0).abs());
    assert!(spread.fold(0.0, f64::max) > 0.1, "the abscissae are about i/(n − 1)");
    for s in 0..=10_000_u32 {
        let t = f64::from(s) / 1e4;
        let off = (value::<f64>(&law, t)? - tau(t)).abs();
        assert!(off <= 1e-9 * 2.4, "t = {t}: {off:e}");
    }
    Ok(())
}

/// The smallest of `f` over [`lo`, `hi`], by `n` samples and golden-section search, and
/// where it lies.
fn least(f: &dyn Fn(f64) -> f64, lo: f64, hi: f64, n: u32) -> (f64, f64) {
    let step = (hi - lo) / f64::from(n);
    let mut best = (lo, f64::INFINITY);
    for i in 0..=n {
        let u = lo + step * f64::from(i);
        let e = f(u);
        if e < best.1 {
            best = (u, e);
        }
    }
    let (mut a, mut b) = ((best.0 - step).max(lo), (best.0 + step).min(hi));
    for _ in 0..200 {
        let (c, d) = (b - 0.618_033_988_749_895 * (b - a), a + 0.618_033_988_749_895 * (b - a));
        if f(c) <= f(d) {
            b = d;
        } else {
            a = c;
        }
    }
    let u = 0.5 * (a + b);
    if f(u) < best.1 { (u, f(u)) } else { best }
}

/// The distance in the plane from (x, y) to the arc carried by the map, on its closed form.
fn to_arc(x: f64, y: f64) -> f64 {
    let squared = |phi: f64| {
        let (m, theta) = (CENTRE + RADIUS * phi.cos(), RADIUS * phi.sin());
        let rho = 1.5 * m.exp();
        (x - rho * theta.cos()).powi(2) + (y - rho * theta.sin()).powi(2)
    };
    least(&squared, 0.0, 1.5 * PI, 400).1.sqrt()
}

/// The distance in the plane from (x, y) to the spiral ρ = 1.5·e^{m}, θ = 0.7·m, and the
/// t = m/L of its nearest point.
fn to_spiral(x: f64, y: f64) -> (f64, f64) {
    let squared = |m: f64| {
        let (s, c) = (0.7 * m).sin_cos();
        let rho = 1.5 * m.exp();
        (x - rho * c).powi(2) + (y - rho * s).powi(2)
    };
    let (m, e) = least(&squared, 0.0, LENGTH, 100);
    (e.sqrt(), m / LENGTH)
}

/// The part's field against the blades' closed forms (TESTING.md T8) at every voxel of a
/// box holding it, the arc's blade within `ARC`, measured 2.385e-4, and the cubic's within
/// `TOLERANCE`, measured 1.192e-7, the comparison's own error on the exact rational arc
/// and Bézier cubic being 0 and 1.192e-7 (2026-11-19). Each voxel is the blade's whose field
/// is the less.
#[test]
fn the_part_s_field_is_its_blades_closed_forms() -> Result<(), BoxError> {
    let grid = &sdf()?.grid;
    let (mut arc_near, mut cubic_near, mut arc_most, mut cubic_most) = (0, 0, 0.0_f32, 0.0_f32);
    // Within the band only within 1.5 + 1.2 of ρ ≤ 6 and z in [0, 9]: voxels −18 to 17 in x
    // and y, −6 to 23 in z.
    for z in -6..24 {
        for y in -18..18 {
            for x in -18..18 {
                let v = [x, y, z];
                let [px, py, pz] = v.map(|i| (f64::from(i) + 0.5) * H);
                let arc = to_arc(px, py).hypot(pz - pz.clamp(0.0, 3.0)) - 0.25;
                let (d, t) = to_spiral(px, py);
                let cubic = d.hypot(pz - pz.clamp(CUBIC_Z[0], CUBIC_Z[1])) - 0.5 * tau(t);
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "the reference, rounded to f32"
                )]
                let want = arc.min(cubic).clamp(-BAND, BAND) as f32;
                let off = (grid.value_at(v)? - want).abs();
                let near = f64::from(want).abs() < BAND;
                if arc <= cubic {
                    arc_most = arc_most.max(off);
                    arc_near += usize::from(near);
                } else {
                    cubic_most = cubic_most.max(off);
                    cubic_near += usize::from(near);
                }
            }
        }
    }
    assert!(arc_most <= ARC, "the arc's blade {arc_most:e} off");
    assert!(cubic_most <= TOLERANCE, "the cubic's blade {cubic_most:e} off");
    assert!(arc_near > 1000 && cubic_near > 1000, "{arc_near} and {cubic_near} voxels near");
    Ok(())
}

/// The part's mesh is closed, every edge shared by an even number of triangles, with no edge
/// pinched, measured (2026-11-19) on its 1504 triangles, and is written as an STL.
#[test]
fn the_part_s_mesh_is_closed_and_written_as_stl() -> Result<(), BoxError> {
    let mesh = surface_nets(sdf()?)?;
    let mut edges = std::collections::BTreeMap::new();
    for [a, b, c] in &mesh.triangles {
        for (p, q) in [(a, b), (b, c), (c, a)] {
            *edges.entry((p.min(q), p.max(q))).or_insert(0_u32) += 1;
        }
    }
    let open = edges.values().filter(|n| **n % 2 == 1).count();
    let pinched = edges.values().filter(|n| **n > 2).count();
    assert!(!mesh.triangles.is_empty(), "no triangles");
    assert_eq!(open, 0, "{open} edges of {} triangles on a hole", mesh.triangles.len());
    assert_eq!(pinched, 0, "{pinched} pinched edges");
    let stl = write_stl(&mesh)?;
    // A binary STL: an 80-byte header, a count, and 50 bytes a triangle.
    assert_eq!(stl.len(), 84 + 50 * mesh.triangles.len());
    Ok(())
}

/// Writes the part's SDF, its frozen bytes, and its STL to `out/m4a/`, for a look
/// (TESTING.md T7). Ignored: it writes files.
#[test]
#[ignore = "needs a person or agent to look at out/m4a/"]
fn write_the_part_for_a_look() -> Result<(), BoxError> {
    let dir = format!("{}/../../out/m4a", env!("CARGO_MANIFEST_DIR"));
    std::fs::create_dir_all(&dir)?;
    let sdf = sdf()?;
    let frozen = freeze(sdf.grid.topology(), sdf.grid.field())?;
    std::fs::write(format!("{dir}/blades.sdf.bin"), frozen.as_bytes())?;
    std::fs::write(format!("{dir}/blades.stl"), write_stl(&surface_nets(sdf)?)?)?;
    Ok(())
}
