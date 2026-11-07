//! The TPMS spike (ROADMAP.md §3, Q10): how is a TPMS's field made a distance, and how is
//! its wall thickness given?
//!
//! A TPMS's field f (the gyroid's sin x cos y + sin y cos z + sin z cos x, Schwarz P's and
//! the diamond's) is no distance. Scaled by k, 2π over the period, and by a bound G on |∇f|,
//! g = f(k p)/(k G) changes no faster than the distance. Three ways of making a sheet of wall
//! thickness T from it are compared:
//!
//! - **scaled**: |g| − T/2, rasterized as it is;
//! - **redistanced**: the scaled sheet's values replaced by the distance to its own
//!   surface-nets mesh, signed by it;
//! - **mid-surface**: the distance to the surface-nets mesh of g's zero set, less T/2.
//!
//! stampino has no node for an implicit function, so the spike writes each field into a
//! brodo grid whose every region in the box is a leaf; it meshes with stampino's
//! `surface_nets` and offsets with stampino's `offset`. The distance to a mesh is the spike's
//! own ring search over binned triangles (stampino's is private), the same as Q3's.
//!
//! The reference is the same fields at a quarter of the voxel, meshed: the scaled sheet's
//! true distance is the distance to its fine mesh, signed by the field; the mid-surface
//! sheet's is the distance to g's fine mesh less T/2. Measured at the voxels whose centre
//! lies in one period, [0, 10] mm along each axis, well inside the box:
//!
//! - **the band**: how far the value, at the voxels within the band, lies from the true
//!   distance;
//! - **the wall**: at the sheet's zero crossings between face neighbours, the distance to
//!   g's fine mesh, half the wall's thickness there, against T/2;
//! - **an offset by r** with stampino's `offset`: how far the true distance at the result's
//!   crossings lies from r;
//! - **the cost**: the coarse mesh's triangles and the time of each way.

use std::collections::HashMap;
use std::error::Error;
use std::f64::consts::PI;
use std::time::Instant;

use stampino::brodo::grid::Grid;
use stampino::brodo::meta::GridMeta;
use stampino::mesh::Mesh;
use stampino::{Sdf, Settings, Unit, evaluate, offset, surface_nets};
use stampino_param::{Cylinder, Graph, Node};

type BoxError = Box<dyn Error + Send + Sync>;

const BAND: u32 = Settings::DEFAULT_BAND;
/// The voxel, mm.
const H: f64 = 0.5;
/// The TPMS's period, mm.
const PERIOD: f64 = 10.0;
/// Wall thicknesses, mm.
const THICKNESS: [f64; 2] = [1.0, 2.0];
/// Offsets, in voxels.
const OFFSETS: [f64; 3] = [-0.5, 1.0, 2.0];
/// The coarse grid's box, the fine grid's, and the period measured, along each axis, mm.
const COARSE: (f64, f64) = (-6.0, 16.0);
const FINE: (f64, f64) = (-4.0, 14.0);
const INNER: (f64, f64) = (0.0, PERIOD);
/// Points sampled per axis over one period for the largest |∇f|.
const SAMPLES: u32 = 240;

#[derive(Clone, Copy)]
enum Kind {
    Gyroid,
    SchwarzP,
    Diamond,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Gyroid => "gyroid",
            Self::SchwarzP => "Schwarz P",
            Self::Diamond => "diamond",
        }
    }

    fn f(self, [x, y, z]: [f64; 3]) -> f64 {
        let (sx, cx, sy, cy, sz, cz) = (x.sin(), x.cos(), y.sin(), y.cos(), z.sin(), z.cos());
        match self {
            Self::Gyroid => sx * cy + sy * cz + sz * cx,
            Self::SchwarzP => cx + cy + cz,
            Self::Diamond => sx * sy * sz + sx * cy * cz + cx * sy * cz + cx * cy * sz,
        }
    }

    fn gradient(self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let (sx, cx, sy, cy, sz, cz) = (x.sin(), x.cos(), y.sin(), y.cos(), z.sin(), z.cos());
        match self {
            Self::Gyroid => [cx * cy - sz * sx, -sx * sy + cy * cz, -sy * sz + cz * cx],
            Self::SchwarzP => [-sx, -sy, -sz],
            Self::Diamond => [
                cx * sy * sz + cx * cy * cz - sx * sy * cz - sx * cy * sz,
                sx * cy * sz - sx * sy * cz + cx * cy * cz - cx * sy * sz,
                sx * sy * cz - sx * cy * sz - cx * sy * sz + cx * cy * cz,
            ],
        }
    }

    /// The largest |∇f| at SAMPLES³ points over one period.
    fn sampled_bound(self) -> f64 {
        let mut most: f64 = 0.0;
        let step = 2.0 * PI / f64::from(SAMPLES);
        for i in 0..SAMPLES {
            for j in 0..SAMPLES {
                for l in 0..SAMPLES {
                    let g = self.gradient([i, j, l].map(|n| f64::from(n) * step));
                    most = most.max((g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt());
                }
            }
        }
        most
    }

    /// g at p, mm: f(k p)/(k G), G = √3.
    fn g(self, p: [f64; 3]) -> f64 {
        let k = 2.0 * PI / PERIOD;
        self.f(p.map(|x| k * x)) / (k * 3.0_f64.sqrt())
    }
}

fn settings(h: f64) -> Result<Settings, BoxError> {
    Ok(Settings::new(h, BAND, Unit::Millimetre)?)
}

/// The metadata stampino gives a grid at voxel h, taken from a small cylinder's evaluation,
/// without its graph's hash.
fn meta(h: f64) -> Result<GridMeta, BoxError> {
    let mut graph = Graph::new();
    let root = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    let mut meta = evaluate(&graph, root, &settings(h)?)?.meta;
    meta.extra.remove("stampino.graph_hash");
    Ok(meta)
}

fn centre(v: [i32; 3], h: f64) -> [f64; 3] {
    v.map(|i| (f64::from(i) + 0.5) * h)
}

fn inner(p: [f64; 3]) -> bool {
    p.iter().all(|&x| x >= INNER.0 && x < INNER.1)
}

/// `field` written into a grid at voxel h whose every region meeting the box is a leaf,
/// clamped to the band.
fn raster(h: f64, (lo, hi): (f64, f64), field: &(dyn Fn([f64; 3]) -> f64 + Sync)) -> Result<Sdf, BoxError> {
    let band = settings(h)?.band_width();
    #[expect(clippy::cast_possible_truncation, reason = "small boxes")]
    let (a, b) = (((lo / h).floor() as i32).div_euclid(8) * 8, (hi / h).ceil() as i32);
    #[expect(clippy::cast_possible_truncation, reason = "the band is small")]
    let mut grid = Grid::new(band as f32);
    grid.edit(|e| {
        for z in (a..b).step_by(8) {
            for y in (a..b).step_by(8) {
                for x in (a..b).step_by(8) {
                    e.activate([x, y, z])?;
                }
            }
        }
        Ok(())
    })?;
    grid.par_update_leaves(|t, n, out| -> Result<(), BoxError> {
        for (v, value) in t.leaf_voxels(n)?.zip(out.iter_mut()) {
            #[expect(clippy::cast_possible_truncation, reason = "f32 values")]
            let x = field(centre(v, h)).clamp(-band, band) as f32;
            *value = x;
        }
        Ok(())
    })?;
    Ok(Sdf { grid, meta: meta(h)?, hermite: None })
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The squared distance from p to the triangle abc (Q3's).
fn triangle(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let at = |s: f64, t: f64| {
        let q = [a[0] + s * ab[0] + t * ac[0], a[1] + s * ab[1] + t * ac[1], a[2] + s * ab[2] + t * ac[2]];
        let d = sub(p, q);
        dot(d, d)
    };
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return dot(ap, ap);
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return dot(bp, bp);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return at(d1 / (d1 - d3), 0.0);
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return dot(cp, cp);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return at(0.0, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let q = [b[0] + w * (c[0] - b[0]), b[1] + w * (c[1] - b[1]), b[2] + w * (c[2] - b[2])];
        let d = sub(p, q);
        return dot(d, d);
    }
    let denom = 1.0 / (va + vb + vc);
    at(vb * denom, vc * denom)
}

/// The distance to a mesh's triangles, binned in cubes `cell`.
struct Nearest {
    mesh: Mesh,
    cell: f64,
    bins: HashMap<[i32; 3], Vec<u32>>,
}

impl Nearest {
    fn new(mesh: Mesh, cell: f64) -> Result<Self, BoxError> {
        let mut bins: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for (t, tri) in mesh.triangles.iter().enumerate() {
            let p = tri.map(|i| mesh.vertices[i as usize]);
            #[expect(clippy::cast_possible_truncation, reason = "small boxes")]
            let bin = |a: usize, f: fn(f64, f64) -> f64| (f(f(p[0][a], p[1][a]), p[2][a]) / cell).floor() as i32;
            let (lo, hi) = ([0, 1, 2].map(|a| bin(a, f64::min)), [0, 1, 2].map(|a| bin(a, f64::max)));
            for z in lo[2]..=hi[2] {
                for y in lo[1]..=hi[1] {
                    for x in lo[0]..=hi[0] {
                        bins.entry([x, y, z]).or_default().push(u32::try_from(t)?);
                    }
                }
            }
        }
        Ok(Self { mesh, cell, bins })
    }

    /// The distance from p to the nearest triangle, or `cap` if none is nearer.
    fn distance(&self, p: [f64; 3], cap: f64) -> f64 {
        #[expect(clippy::cast_possible_truncation, reason = "small boxes")]
        let home = p.map(|x| (x / self.cell).floor() as i32);
        let mut best = f64::INFINITY;
        for ring in 0..1024_i32 {
            for z in -ring..=ring {
                for y in -ring..=ring {
                    for x in -ring..=ring {
                        if x.abs().max(y.abs()).max(z.abs()) != ring {
                            continue;
                        }
                        if let Some(ts) = self.bins.get(&[home[0] + x, home[1] + y, home[2] + z]) {
                            for &t in ts {
                                let [a, b, c] = self.mesh.triangles[t as usize].map(|i| self.mesh.vertices[i as usize]);
                                best = best.min(triangle(p, a, b, c));
                            }
                        }
                    }
                }
            }
            // A triangle not yet seen lies in a cube past the ring, at least ring·cell away.
            let reached = f64::from(ring) * self.cell;
            if best.sqrt() <= reached || reached >= cap {
                break;
            }
        }
        best.sqrt().min(cap)
    }
}

/// `sdf` with each value replaced by `value(p, old)`, clamped to the band.
fn replaced(sdf: &Sdf, h: f64, value: &(dyn Fn([f64; 3], f64) -> f64 + Sync)) -> Result<Sdf, BoxError> {
    let band = settings(h)?.band_width();
    let original = &sdf.grid;
    let mut grid = sdf.grid.clone();
    grid.par_update_leaves(|t, n, out| -> Result<(), BoxError> {
        for (v, x) in t.leaf_voxels(n)?.zip(out.iter_mut()) {
            let old = f64::from(original.value_at(v)?);
            #[expect(clippy::cast_possible_truncation, reason = "f32 values")]
            let y = value(centre(v, h), old).clamp(-band, band) as f32;
            *x = y;
        }
        Ok(())
    })?;
    Ok(Sdf { grid, meta: sdf.meta.clone(), hermite: None })
}

/// The points, in the period measured, where the value crosses zero between face
/// neighbours, by linear interpolation.
fn crossings(sdf: &Sdf, h: f64) -> Result<Vec<[f64; 3]>, BoxError> {
    let mut out = Vec::new();
    let t = sdf.grid.topology();
    for n in t.leaf_numbers() {
        for v in t.leaf_voxels(n)? {
            let p = centre(v, h);
            if !inner(p) {
                continue;
            }
            let a = f64::from(sdf.grid.value_at(v)?);
            for axis in 0..3 {
                let mut w = v;
                w[axis] += 1;
                let b = f64::from(sdf.grid.value_at(w)?);
                if (a <= 0.0) != (b <= 0.0) {
                    let s = a / (a - b);
                    let mut q = p;
                    q[axis] += s * h;
                    out.push(q);
                }
            }
        }
    }
    Ok(out)
}

/// The largest, the 99th percentile and the count of `e`.
fn stats(mut e: Vec<f64>) -> String {
    if e.is_empty() {
        return "none".to_owned();
    }
    e.sort_by(f64::total_cmp);
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss, reason = "small counts")]
    let p99 = e[((e.len() - 1) as f64 * 0.99) as usize];
    format!("most {:.3}, p99 {p99:.3}, {} points", e[e.len() - 1], e.len())
}

/// |value − truth|, in voxels, at the voxels in the period measured within the band.
fn band_errors(sdf: &Sdf, h: f64, truth: &dyn Fn([f64; 3]) -> f64) -> Result<String, BoxError> {
    let band = settings(h)?.band_width();
    let mut e = Vec::new();
    let t = sdf.grid.topology();
    for n in t.leaf_numbers() {
        for v in t.leaf_voxels(n)? {
            let p = centre(v, h);
            let x = f64::from(sdf.grid.value_at(v)?);
            if inner(p) && x.abs() < band {
                e.push((x - truth(p)).abs() / h);
            }
        }
    }
    Ok(stats(e))
}

struct Way {
    name: &'static str,
    sdf: Sdf,
    took: std::time::Duration,
    triangles: usize,
}

fn measure(kind: Kind, thickness: f64) -> Result<(), BoxError> {
    let half = thickness / 2.0;
    let sheet = move |p: [f64; 3]| kind.g(p).abs() - half;
    let mid = move |p: [f64; 3]| kind.g(p);
    let band = settings(H)?.band_width();

    // The reference.
    let started = Instant::now();
    let fine_sheet = Nearest::new(surface_nets(&raster(H / 4.0, FINE, &sheet)?)?, H)?;
    let fine_mid = Nearest::new(surface_nets(&raster(H / 4.0, FINE, &mid)?)?, H)?;
    let far = 4.0 * band;
    let truth_sheet = |p: [f64; 3]| {
        let d = fine_sheet.distance(p, far);
        if sheet(p) < 0.0 { -d } else { d }
    };
    let truth_mid = |p: [f64; 3]| fine_mid.distance(p, far) - half;
    println!(
        "{} T {thickness}: reference {} and {} triangles in {:.2?}",
        kind.name(),
        fine_sheet.mesh.triangles.len(),
        fine_mid.mesh.triangles.len(),
        started.elapsed()
    );

    // The three ways.
    let mut ways = Vec::new();
    let started = Instant::now();
    let scaled = raster(H, COARSE, &sheet)?;
    let took = started.elapsed();
    let mesh = surface_nets(&scaled)?;
    ways.push(Way { name: "scaled", triangles: mesh.triangles.len(), sdf: scaled, took });

    let started = Instant::now();
    let own = Nearest::new(mesh, 8.0 * H)?;
    let redistanced = replaced(&ways[0].sdf, H, &|p, old| {
        let d = own.distance(p, band);
        if old < 0.0 { -d } else { d }
    })?;
    let took = ways[0].took + started.elapsed();
    let triangles = surface_nets(&redistanced)?.triangles.len();
    ways.push(Way { name: "redistanced", sdf: redistanced, took, triangles });

    let started = Instant::now();
    let zero = Nearest::new(surface_nets(&raster(H, COARSE, &mid)?)?, 8.0 * H)?;
    let tube = raster(H, COARSE, &|p| zero.distance(p, band + half) - half)?;
    let took = started.elapsed();
    let triangles = surface_nets(&tube)?.triangles.len();
    ways.push(Way { name: "mid-surface", sdf: tube, took, triangles });

    for way in &ways {
        let truth: &dyn Fn([f64; 3]) -> f64 = if way.name == "mid-surface" { &truth_mid } else { &truth_sheet };
        println!("  {}: made in {:.2?}, {} triangles", way.name, way.took, way.triangles);
        println!("    band, |value − distance| in voxels: {}", band_errors(&way.sdf, H, truth)?);
        let walls: Vec<f64> = crossings(&way.sdf, H)?.iter().map(|&q| fine_mid.distance(q, far)).collect();
        let least = walls.iter().copied().fold(f64::INFINITY, f64::min);
        let most = walls.iter().copied().fold(0.0, f64::max);
        let off: Vec<f64> = walls.iter().map(|w| (w - half).abs() / H).collect();
        println!(
            "    wall, half its thickness: least {least:.3} mm, most {most:.3} mm against {half:.3}; |half − T/2| in voxels: {}",
            stats(off)
        );
        for r in OFFSETS {
            let started = Instant::now();
            let o = offset(&way.sdf, r * H, 1 << 30)?;
            let took = started.elapsed();
            let e: Vec<f64> = crossings(&o, H)?.iter().map(|&q| (truth(q) - r * H).abs() / H).collect();
            println!("    offset {r:+} voxels in {took:.2?}: |distance − r| in voxels: {}", stats(e));
        }
    }
    Ok(())
}

/// The reference's own error: the distance to g's mesh at a quarter of the voxel against an
/// eighth, at the voxel centres of the period measured.
fn reference() -> Result<(), BoxError> {
    let far = 4.0 * settings(H)?.band_width();
    for kind in [Kind::Gyroid, Kind::SchwarzP, Kind::Diamond] {
        let mid = move |p: [f64; 3]| kind.g(p);
        let started = Instant::now();
        let quarter = Nearest::new(surface_nets(&raster(H / 4.0, FINE, &mid)?)?, H)?;
        let eighth = Nearest::new(surface_nets(&raster(H / 8.0, FINE, &mid)?)?, H)?;
        let mut e = Vec::new();
        #[expect(clippy::cast_possible_truncation, reason = "small boxes")]
        let n = (PERIOD / H) as i32;
        for z in 0..n {
            for y in 0..n {
                for x in 0..n {
                    let p = centre([x, y, z], H);
                    e.push((quarter.distance(p, far) - eighth.distance(p, far)).abs() / H);
                }
            }
        }
        println!(
            "{}: g's mesh at h/4 against h/8 ({} triangles), in voxels: {}, in {:.2?}",
            kind.name(),
            eighth.mesh.triangles.len(),
            stats(e),
            started.elapsed()
        );
    }
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let kinds = [Kind::Gyroid, Kind::SchwarzP, Kind::Diamond];
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("bounds") => {
            for kind in kinds {
                println!("{}: largest |∇f| at {SAMPLES}³ points over a period {:.6}", kind.name(), kind.sampled_bound());
            }
            Ok(())
        }
        Some("sheets") => {
            for kind in kinds {
                for t in THICKNESS {
                    measure(kind, t)?;
                }
            }
            Ok(())
        }
        Some("reference") => reference(),
        Some("one") => {
            let i: usize = args.get(2).ok_or("index")?.parse()?;
            measure(*kinds.get(i).ok_or("no such kind")?, THICKNESS[0])
        }
        _ => Err("bounds, sheets, reference or one <i>".into()),
    }
}
