//! The Lipschitz spike (ROADMAP.md §1, Next): is scaling a region's reach by a thickening's
//! or a scroll's declared Lipschitz constant L (ADR-0028) needed, or does L = 1 classify
//! every region as the field has it?
//!
//! `lipschitz thickenings` evaluates thickenings of the surface between the line θ = k·m′ on
//! the maps of the discs ρ 1.5 to 6 at z = 0 and z = 3, as `crates/stampino/tests/
//! thickening.rs` builds them, for each k, law, voxel and band, at L = 1 and L = 10. It
//! compares the two grids at every voxel of a box holding the shape, and the L = 10 grid with
//! the field worked out here in closed form: the spiral ρ = 1.5·e^m, θ = k·m, m in [0, ln 4],
//! its nearest point by samples and golden-section search, z clamped to [0, 3], and
//! φ = d − τ(m/ln 4)/2. From the same field it gives, over the leaf-sized regions of 8
//! voxels the grid is cut into, the L each case needs: a region whose centre c is past the
//! band, |φ(c)| ≥ band, but holding a voxel whose value is not the tile's or background's
//! would be misclassified by any L up to (|φ(c)| − band)/R, R = 3.5·√3·h, its reach.
//!
//! `lipschitz scrolls` compares, the same way, a circle growing fast along a scroll, at
//! L = 1 and L = 10, without a closed form.
//!
//! `lipschitz impeller <L>` counts M1's impeller's leaves with its blades declaring `L`.

use std::error::Error;
use std::f64::consts::PI;

use stampino::{Settings, Unit, evaluate};
use stampino_param::{
    CircularPattern, Curve, Graph, Law, MeridionalMap, Node, NodeId, OnMap, Profile, Revolution,
    Ruled, Scroll, Thickening, Union, Value,
};

type BoxError = Box<dyn Error + Send + Sync>;

const LENGTH: f64 = 1.386_294_361_119_890_6; // ln 4
const LEAF: i32 = 8;

/// A law: its name, degree and controls (quadratic or linear, clamped on [0, 1]).
#[derive(Clone, Copy)]
struct Shape {
    name: &'static str,
    controls: &'static [f64],
}

impl Shape {
    fn law(self) -> Law {
        match self.controls.len() {
            2 => Law::linear(self.controls[0], self.controls[1]),
            _ => Law::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], self.controls.to_vec(), vec![1.0; 3]),
        }
    }

    fn tau(self, t: f64) -> f64 {
        let c = self.controls;
        if c.len() == 2 {
            c[0] + (c[1] - c[0]) * t
        } else {
            c[0] * (1.0 - t).powi(2) + 2.0 * c[1] * t * (1.0 - t) + c[2] * t * t
        }
    }

    fn most(self) -> f64 {
        self.controls.iter().copied().fold(0.0, f64::max)
    }
}

const LAWS: [Shape; 3] = [
    Shape { name: "M1's, 0.6 3.2 1.0", controls: &[0.6, 3.2, 1.0] },
    Shape { name: "linear 0.05 to 4", controls: &[0.05, 4.0] },
    Shape { name: "quadratic 0.05 6 0.05", controls: &[0.05, 6.0, 0.05] },
];

fn blade(k: f64, law: Law, lipschitz: f64) -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new();
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, k * LENGTH]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(law))?;
    let root = graph.add(Node::Thickening(Thickening::new(surface, law, lipschitz)))?;
    Ok((graph, root))
}

/// The closed form: φ at p of the thickening of the spiral θ = k·m.
fn field(p: [f64; 3], k: f64, shape: Shape) -> f64 {
    let squared = |m: f64| {
        let (s, c) = (k * m).sin_cos();
        let rho = 1.5 * m.exp();
        (p[0] - rho * c).powi(2) + (p[1] - rho * s).powi(2)
    };
    let n = 400_u32;
    let step = LENGTH / f64::from(n);
    let mut best = (0.0, f64::INFINITY);
    for i in 0..=n {
        let m = step * f64::from(i);
        let e = squared(m);
        if e < best.1 {
            best = (m, e);
        }
    }
    let (mut a, mut b) = ((best.0 - step).max(0.0), (best.0 + step).min(LENGTH));
    for _ in 0..100 {
        let (c, d) = (b - 0.618_033_988_749_895 * (b - a), a + 0.618_033_988_749_895 * (b - a));
        if squared(c) <= squared(d) { b = d } else { a = c }
    }
    let m = 0.5 * (a + b);
    let (m, e) = if squared(m) < best.1 { (m, squared(m)) } else { best };
    let dz = (-p[2]).max(p[2] - 3.0).max(0.0);
    (e + dz * dz).sqrt() - 0.5 * shape.tau(m / LENGTH)
}

/// The voxels' range along each axis, whole regions, holding `lo` to `hi` in world units.
fn range(lo: f64, hi: f64, h: f64) -> (i32, i32) {
    #[expect(clippy::cast_possible_truncation, reason = "small boxes")]
    let (a, b) = ((lo / h).floor() as i32, (hi / h).ceil() as i32);
    (a.div_euclid(LEAF) * LEAF, (b.div_euclid(LEAF) + 1) * LEAF)
}

fn settings(h: f64, band: u32) -> Result<Settings, BoxError> {
    Ok(Settings::new(h, band, Unit::Millimetre)?.with_max_regions(1 << 30)?)
}

/// The two grids compared at every voxel of the box: how many voxels, how many differ by
/// more than 2·10⁻⁶, and the most they differ by.
fn compare(
    a: &stampino::brodo::grid::Grid<f32>,
    b: &stampino::brodo::grid::Grid<f32>,
    boxed: [(i32, i32); 3],
) -> Result<(u64, u64, f32), BoxError> {
    let (mut n, mut differ, mut most) = (0, 0, 0.0_f32);
    for z in boxed[2].0..boxed[2].1 {
        for y in boxed[1].0..boxed[1].1 {
            for x in boxed[0].0..boxed[0].1 {
                let v = [x, y, z];
                let d = (a.value_at(v)? - b.value_at(v)?).abs();
                n += 1;
                if d > 2e-6 {
                    differ += 1;
                }
                most = most.max(d);
            }
        }
    }
    Ok((n, differ, most))
}

fn thickenings() -> Result<(), BoxError> {
    println!("k | law | h | band | voxels | L=1 vs L=10 differ (most) | L=10 vs closed form (most) | L needed | regions past the band holding a near voxel");
    for k in [0.7, 2.5, 6.0] {
        for shape in LAWS {
            for h in [0.5, 0.25, 0.125] {
                for band in [1_u32, 3] {
                    let bw = f64::from(band) * h;
                    let reach = 6.0 + 0.5 * shape.most() + bw + 8.0 * h;
                    let boxed = [
                        range(-reach, reach, h),
                        range(-reach, reach, h),
                        range(-0.5 * shape.most() - bw - 8.0 * h, 3.0 + 0.5 * shape.most() + bw + 8.0 * h, h),
                    ];
                    let (g1, r1) = blade(k, shape.law(), 1.0)?;
                    let one = evaluate(&g1, r1, &settings(h, band)?)?;
                    let (g10, r10) = blade(k, shape.law(), 10.0)?;
                    let ten = evaluate(&g10, r10, &settings(h, band)?)?;
                    let (n, differ, most) = compare(&one.grid, &ten.grid, boxed)?;
                    // The closed form at every voxel, by threads over z.
                    let zs: Vec<i32> = (boxed[2].0..boxed[2].1).collect();
                    let nx = usize::try_from(boxed[0].1 - boxed[0].0)?;
                    let ny = usize::try_from(boxed[1].1 - boxed[1].0)?;
                    let threads = 10;
                    let chunk = zs.len().div_ceil(threads);
                    let values: Vec<Vec<f64>> = std::thread::scope(|s| {
                        let handles: Vec<_> = zs
                            .chunks(chunk)
                            .map(|part| {
                                s.spawn(move || {
                                    let mut out = Vec::with_capacity(part.len() * nx * ny);
                                    for &z in part {
                                        for y in boxed[1].0..boxed[1].1 {
                                            for x in boxed[0].0..boxed[0].1 {
                                                let p = [x, y, z].map(|i| (f64::from(i) + 0.5) * h);
                                                out.push(field(p, k, shape));
                                            }
                                        }
                                    }
                                    out
                                })
                            })
                            .collect();
                        handles.into_iter().map(|h| h.join().unwrap_or_default()).collect()
                    });
                    let phi: Vec<f64> = values.concat();
                    let at = |x: i32, y: i32, z: i32| {
                        let i = usize::try_from(z - boxed[2].0).unwrap_or(0) * nx * ny
                            + usize::try_from(y - boxed[1].0).unwrap_or(0) * nx
                            + usize::try_from(x - boxed[0].0).unwrap_or(0);
                        phi[i]
                    };
                    // L = 10 against the closed form.
                    let mut worst = 0.0_f64;
                    for z in boxed[2].0..boxed[2].1 {
                        for y in boxed[1].0..boxed[1].1 {
                            for x in boxed[0].0..boxed[0].1 {
                                let want = at(x, y, z).clamp(-bw, bw);
                                let got = f64::from(ten.grid.value_at([x, y, z])?);
                                worst = worst.max((got - want).abs());
                            }
                        }
                    }
                    // The L each region past the band needs.
                    let r = 3.5 * 3.0_f64.sqrt() * h;
                    let (mut needed, mut bad) = (f64::NEG_INFINITY, 0_u64);
                    let mut rz = boxed[2].0;
                    while rz < boxed[2].1 {
                        let mut ry = boxed[1].0;
                        while ry < boxed[1].1 {
                            let mut rx = boxed[0].0;
                            while rx < boxed[0].1 {
                                let c = [rx, ry, rz].map(|o| (f64::from(o) + 4.0) * h);
                                let pc = field(c, k, shape);
                                if pc.abs() >= bw {
                                    let mut near = false;
                                    for z in rz..rz + LEAF {
                                        for y in ry..ry + LEAF {
                                            for x in rx..rx + LEAF {
                                                let v = at(x, y, z);
                                                near |= if pc < 0.0 { v > -bw } else { v < bw };
                                            }
                                        }
                                    }
                                    if near {
                                        bad += 1;
                                        needed = needed.max((pc.abs() - bw) / r);
                                    }
                                }
                                rx += LEAF;
                            }
                            ry += LEAF;
                        }
                        rz += LEAF;
                    }
                    let needed = if bad == 0 { "none".to_string() } else { format!("{needed:.3}") };
                    println!(
                        "{k} | {} | {h} | {band} | {n} | {differ} ({most:.2e}) | {worst:.2e} | {needed} | {bad}",
                        shape.name
                    );
                }
            }
        }
    }
    Ok(())
}

/// One thickening at `lipschitz` against L = 10, at every voxel of its box.
fn one(k: f64, shape: Shape, h: f64, band: u32, lipschitz: f64) -> Result<(), BoxError> {
    let bw = f64::from(band) * h;
    let reach = 6.0 + 0.5 * shape.most() + bw + 8.0 * h;
    let boxed = [
        range(-reach, reach, h),
        range(-reach, reach, h),
        range(-0.5 * shape.most() - bw - 8.0 * h, 3.0 + 0.5 * shape.most() + bw + 8.0 * h, h),
    ];
    let (g, r) = blade(k, shape.law(), lipschitz)?;
    let (g10, r10) = blade(k, shape.law(), 10.0)?;
    let got = evaluate(&g, r, &settings(h, band)?)?;
    let ten = evaluate(&g10, r10, &settings(h, band)?)?;
    let (n, differ, most) = compare(&got.grid, &ten.grid, boxed)?;
    println!("k {k} | {} | h {h} | band {band} | L {lipschitz}: {n} voxels, {differ} differ from L = 10 ({most:.2e})", shape.name);
    Ok(())
}

fn scrolls() -> Result<(), BoxError> {
    println!("h | band | voxels | L=1 vs L=10 differ (most)");
    for h in [0.5, 0.25] {
        for band in [1_u32, 3] {
            let make = |lipschitz: f64| -> Result<(Graph, NodeId), BoxError> {
                let mut graph = Graph::new();
                let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)))?;
                let centre = graph.add(Node::Law(Law::linear(10.0, 20.0)))?;
                let scale = graph.add(Node::Law(Law::linear(1.0, 10.0)))?;
                let span = [Value::Number(0.0), Value::Number(1.9 * PI)];
                let root = graph.add(Node::Scroll(Scroll::new(
                    Profile::Curve(circle),
                    [centre, scale],
                    0.0,
                    span,
                    lipschitz,
                )))?;
                Ok((graph, root))
            };
            let bw = f64::from(band) * h;
            let reach = 30.0 + bw + 8.0 * h;
            let boxed = [range(-reach, reach, h), range(-reach, reach, h), range(-10.0 - bw - 8.0 * h, 10.0 + bw + 8.0 * h, h)];
            let (g1, r1) = make(1.0)?;
            let (g10, r10) = make(10.0)?;
            let one = evaluate(&g1, r1, &settings(h, band)?)?;
            let ten = evaluate(&g10, r10, &settings(h, band)?)?;
            let (n, differ, most) = compare(&one.grid, &ten.grid, boxed)?;
            println!("{h} | {band} | {n} | {differ} ({most:.2e})");
        }
    }
    Ok(())
}

fn impeller(lipschitz: f64) -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let hub = vec![[0.0, -3.0], [40.0, -3.0], [40.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
    let hub = graph.add(Node::Revolution(Revolution::new(hub)))?;
    let length = (38.0_f64 / 12.0).ln();
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [length, -60.0_f64.to_radians()]])))?;
    let mut paths = Vec::new();
    for z in [-1.0, 8.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[12.0, z], [38.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(LAWS[0].law()))?;
    let blade = graph.add(Node::Thickening(Thickening::new(surface, law, lipschitz)))?;
    let blades = graph.add(Node::CircularPattern(CircularPattern::of(blade, 7.0)))?;
    let root = graph.add(Node::Union(Union::new(vec![hub, blades])))?;
    let sdf = evaluate(&graph, root, &settings(1.0, Settings::DEFAULT_BAND)?)?;
    let leaves = sdf.grid.topology().leaf_numbers().count();
    println!("impeller, L = {lipschitz}: {leaves} leaves");
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("thickenings") => thickenings(),
        Some("scrolls") => scrolls(),
        Some("impeller") => impeller(args.get(2).ok_or("L")?.parse()?),
        Some("one") => {
            let number = |i: usize| -> Result<f64, BoxError> { Ok(args.get(i).ok_or("k law h band L")?.parse()?) };
            let (k, law, h, band, lipschitz) = (number(2)?, number(3)?, number(4)?, number(5)?, number(6)?);
            #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "small numbers")]
            let (shape, band) = (LAWS[law as usize], band as u32);
            one(k, shape, h, band, lipschitz)
        }
        _ => Err("thickenings, scrolls, impeller <L> or one <k> <law> <h> <band> <L>".into()),
    }
}
