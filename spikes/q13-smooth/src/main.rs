//! Q13's spike (ROADMAP.md §3): how fast does a smooth join of radius k change against the
//! distance, so that the narrow band's classification holds (ADR-0016, ADR-0028), and how far
//! past the band must its operands be held; and do arris 0.9.1's `fillet` and `shell` build
//! on stampino's solids?
//!
//! `q13-smooth joins` takes pairs of solids with a closed-form distance each, and two smooth
//! joins of radius k: the quadratic polynomial minimum, min(a, b) − k·s²/4 with
//! s = max(k − |a − b|, 0)/k, and the round one, max(r, min(a, b)) − |(max(r − a, 0),
//! max(r − b, 0))|, whose zero set between two planes is a circle of radius r. A union is the
//! smooth minimum, an intersection −smin(−a, −b), a difference −smin(−a, b). For each pair,
//! join, operation, k, voxel h and band:
//!
//! 1. **The L needed.** Over the leaf-sized regions of 8 voxels, centre c and reach
//!    R = 3.5·√3·h, the joined field in closed form at c and at every voxel: a region whose
//!    |φ(c)| is past the band but which holds a voxel within it is misclassified by any L up
//!    to (|φ(c)| − band·h)/R (ADR-0028's measure). The largest such value is the case's need;
//!    the regions and voxels misclassified at L = 1 are counted. The steepest change between
//!    voxels a step apart along an axis is printed beside it.
//! 2. **The band its operands need.** Each operand evaluated by stampino at a band of B′
//!    voxels, joined voxel by voxel from the grids, clamped to the result's band, and compared
//!    at every voxel of the box with the closed-form join clamped so; the smallest B′ tried
//!    with no voxel off is the need.
//!
//! The plain minimum and maximum run first as the method's control, whose need is known: at
//! most 1, and B′ = band.
//!
//! `q13-smooth corner` prints, for the corner between the planes x = 0 and y = 0, where each
//! join's zero set crosses the diagonal and how far it lies from the rolling ball's circle of
//! radius k.

use std::error::Error;
use std::f64::consts::SQRT_2;
use std::time::Instant;

use stampino::{Settings, Unit, evaluate};
use stampino_param::{Curve, Extrusion, Graph, Node, NodeId, Profile};

type BoxError = Box<dyn Error + Send + Sync>;

const LEAF: i32 = 8;

// ---------------------------------------------------------------------------------------
// The joins.

#[derive(Clone, Copy, PartialEq)]
enum Blend {
    Hard,
    Quadratic,
    Round,
}

impl Blend {
    fn name(self) -> &'static str {
        match self {
            Blend::Hard => "hard",
            Blend::Quadratic => "quadratic",
            Blend::Round => "round",
        }
    }

    fn min(self, a: f64, b: f64, k: f64) -> f64 {
        match self {
            Blend::Hard => a.min(b),
            Blend::Quadratic => {
                let s = (k - (a - b).abs()).max(0.0) / k;
                a.min(b) - 0.25 * k * s * s
            }
            Blend::Round => {
                let (u, v) = ((k - a).max(0.0), (k - b).max(0.0));
                a.min(b).max(k) - u.hypot(v)
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Op {
    Union,
    Difference,
    Intersection,
}

impl Op {
    fn name(self) -> &'static str {
        match self {
            Op::Union => "union",
            Op::Difference => "difference",
            Op::Intersection => "intersection",
        }
    }

    fn join(self, blend: Blend, a: f64, b: f64, k: f64) -> f64 {
        match self {
            Op::Union => blend.min(a, b, k),
            Op::Difference => -blend.min(-a, b, k),
            Op::Intersection => -blend.min(-a, -b, k),
        }
    }
}

// ---------------------------------------------------------------------------------------
// The solids: a box or a finite cylinder along z, each an exact distance and a graph.

#[derive(Clone, Copy)]
enum Solid {
    /// [x0, x1, y0, y1, z0, z1].
    Block([f64; 6]),
    /// Centre (x, y), radius, z0, z1.
    Disc([f64; 5]),
}

impl Solid {
    fn distance(self, p: [f64; 3]) -> f64 {
        match self {
            Solid::Block([x0, x1, y0, y1, z0, z1]) => {
                let q = [
                    (p[0] - 0.5 * (x0 + x1)).abs() - 0.5 * (x1 - x0),
                    (p[1] - 0.5 * (y0 + y1)).abs() - 0.5 * (y1 - y0),
                    (p[2] - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0),
                ];
                let out = q.iter().map(|v| v.max(0.0).powi(2)).sum::<f64>().sqrt();
                out + q[0].max(q[1]).max(q[2]).min(0.0)
            }
            Solid::Disc([cx, cy, r, z0, z1]) => {
                let q = [
                    (p[0] - cx).hypot(p[1] - cy) - r,
                    (p[2] - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0),
                ];
                q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0)
            }
        }
    }

    /// Its bounding box, [lo, hi].
    fn bounds(self) -> [[f64; 3]; 2] {
        match self {
            Solid::Block([x0, x1, y0, y1, z0, z1]) => [[x0, y0, z0], [x1, y1, z1]],
            Solid::Disc([cx, cy, r, z0, z1]) => [[cx - r, cy - r, z0], [cx + r, cy + r, z1]],
        }
    }

    fn graph(self) -> Result<(Graph, NodeId), BoxError> {
        let mut graph = Graph::new();
        let root = match self {
            Solid::Block([x0, x1, y0, y1, z0, z1]) => {
                let rect = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
                graph.add(Node::Extrusion(Extrusion::new(rect, z0, z1)))?
            }
            Solid::Disc([cx, cy, r, z0, z1]) => {
                let circle = graph.add(Node::Curve(Curve::circle([cx, cy], r)))?;
                graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(circle), z0, z1)))?
            }
        };
        Ok((graph, root))
    }
}

/// The pairs: two beams crossing at different heights, two overlapping cylinders, a beam
/// through a cylinder.
const PAIRS: [(&str, Solid, Solid); 3] = [
    (
        "beams",
        Solid::Block([-3.0, 3.0, -1.0, 1.0, -1.0, 1.0]),
        Solid::Block([-1.0, 1.0, -3.0, 3.0, -0.5, 1.5]),
    ),
    ("discs", Solid::Disc([0.0, 0.0, 2.0, -1.0, 3.0]), Solid::Disc([2.5, 0.0, 2.0, 0.0, 4.0])),
    (
        "beam-disc",
        Solid::Block([-3.0, 3.0, -1.0, 1.0, -1.0, 1.0]),
        Solid::Disc([2.0, 0.0, 1.5, -2.0, 2.0]),
    ),
];

// ---------------------------------------------------------------------------------------
// The measurements.

/// The voxels' range along each axis, whole regions, holding `lo` to `hi` in world units.
fn range(lo: f64, hi: f64, h: f64) -> (i32, i32) {
    #[expect(clippy::cast_possible_truncation, reason = "small boxes")]
    let (a, b) = ((lo / h).floor() as i32, (hi / h).ceil() as i32);
    (a.div_euclid(LEAF) * LEAF, (b.div_euclid(LEAF) + 1) * LEAF)
}

fn centre(v: [i32; 3], h: f64) -> [f64; 3] {
    [(f64::from(v[0]) + 0.5) * h, (f64::from(v[1]) + 0.5) * h, (f64::from(v[2]) + 0.5) * h]
}

fn settings(h: f64, band: u32) -> Result<Settings, BoxError> {
    Ok(Settings::new(h, band, Unit::Millimetre)?.with_max_regions(1 << 30)?)
}

struct Need {
    /// The L the case needs, 0 if no region is at risk.
    need: f64,
    /// Regions, and voxels within the band in them, misclassified at L = 1.
    regions: u64,
    voxels: u64,
    /// The steepest change between voxels a step apart, over h.
    slope: f64,
}

fn need(field: &dyn Fn([f64; 3]) -> f64, boxed: [(i32, i32); 3], h: f64, band: f64) -> Need {
    let reach = 3.5 * 3.0_f64.sqrt() * h;
    let mut out = Need { need: 0.0, regions: 0, voxels: 0, slope: 0.0 };
    let mut oz = boxed[2].0;
    while oz < boxed[2].1 {
        let mut oy = boxed[1].0;
        while oy < boxed[1].1 {
            let mut ox = boxed[0].0;
            while ox < boxed[0].1 {
                let c = [
                    f64::from(ox + LEAF / 2) * h,
                    f64::from(oy + LEAF / 2) * h,
                    f64::from(oz + LEAF / 2) * h,
                ];
                let fc = field(c).abs();
                let mut near = 0_u64;
                for z in oz..oz + LEAF {
                    for y in oy..oy + LEAF {
                        for x in ox..ox + LEAF {
                            let p = centre([x, y, z], h);
                            let f = field(p);
                            if f.abs() < band {
                                near += 1;
                            }
                            for axis in 0..3 {
                                let mut q = p;
                                q[axis] += h;
                                out.slope = out.slope.max((field(q) - f).abs() / h);
                            }
                        }
                    }
                }
                if near > 0 && fc >= band {
                    out.need = out.need.max((fc - band) / reach);
                    if fc >= band + reach {
                        out.regions += 1;
                        out.voxels += near;
                    }
                }
                ox += LEAF;
            }
            oy += LEAF;
        }
        oz += LEAF;
    }
    out
}

/// The voxels of the box where the join of the grids, clamped to the band, is off the
/// closed form's by more than `tol`, and the most it is off.
fn off(
    ga: &stampino::brodo::grid::Grid<f32>,
    gb: &stampino::brodo::grid::Grid<f32>,
    exact: &dyn Fn([f64; 3]) -> f64,
    join: &dyn Fn(f64, f64) -> f64,
    boxed: [(i32, i32); 3],
    h: f64,
    band: f64,
    tol: f64,
) -> Result<(u64, f64), BoxError> {
    let (mut n, mut most) = (0, 0.0_f64);
    for z in boxed[2].0..boxed[2].1 {
        for y in boxed[1].0..boxed[1].1 {
            for x in boxed[0].0..boxed[0].1 {
                let v = [x, y, z];
                let a = f64::from(ga.value_at(v)?);
                let b = f64::from(gb.value_at(v)?);
                let made = join(a, b).clamp(-band, band);
                let want = exact(centre(v, h)).clamp(-band, band);
                let d = (made - want).abs();
                if d > tol {
                    n += 1;
                }
                most = most.max(d);
            }
        }
    }
    Ok((n, most))
}

fn joins() -> Result<(), BoxError> {
    let h = 0.25;
    let radii = [0.25, 0.75, 1.5, 3.0];
    let bands = [1_u32, 3];
    println!("voxel h = {h}; leaf-sized regions of {LEAF} voxels, reach R = 3.5·√3·h = {:.4}", 3.5 * 3.0_f64.sqrt() * h);

    // The operands' own error: each grid at the widest band tried, against its closed form,
    // over the values within that band.
    let widest = 3 + 12 + 2;
    println!("\noperand | band B' | voxels | most |grid − closed form| within the band");
    let mut base = 0.0_f64;
    for (name, a, b) in PAIRS {
        for (which, solid) in [("a", a), ("b", b)] {
            let boxed = boxed_of(a, b, h, f64::from(widest) * h);
            let (g, r) = solid.graph()?;
            let grid = evaluate(&g, r, &settings(h, widest)?)?.grid;
            let bw = f64::from(widest) * h;
            let (n, most) = off(&grid, &grid, &|p| solid.distance(p), &|x, _| x, boxed, h, bw, f64::INFINITY)?;
            println!("{name} {which} | {widest} | {} | {most:.3e}", n.max(cells(boxed)));
            base = base.max(most);
        }
    }
    let tol = 10.0 * base.max(1e-7);
    println!("comparison's tolerance: 10 × the most operand error = {tol:.3e}");

    // Per join: the largest L needed, the steepest step, the regions and voxels misclassified
    // at L = 1, and the largest B' needed less band + ⌈k/h⌉ (at most 0: within it).
    let mut summary: Vec<(Blend, f64, f64, u64, u64, i64)> = Vec::new();
    println!(
        "\npair | join | operation | k | band | L needed | regions (voxels) misclassified at L=1 | steepest step | B' tried: voxels off (most) | B' needed"
    );
    for (name, a, b) in PAIRS {
        for blend in [Blend::Hard, Blend::Quadratic, Blend::Round] {
            for op in [Op::Union, Op::Difference, Op::Intersection] {
                let ks: &[f64] = if blend == Blend::Hard { &[0.0] } else { &radii };
                for &k in ks {
                    for band in bands {
                        let start = Instant::now();
                        let bw = f64::from(band) * h;
                        let boxed = boxed_of(a, b, h, bw + k + 2.0 * h);
                        let exact = |p: [f64; 3]| op.join(blend, a.distance(p), b.distance(p), k);
                        let n = need(&exact, boxed, h, bw);
                        // B' from the band up to the band and k/h and two voxels more.
                        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "small")]
                        let most_b = band + (k / h).ceil() as u32 + 2;
                        let mut tried = Vec::new();
                        let mut needed = None;
                        for bp in band..=most_b {
                            let (ga, ra) = a.graph()?;
                            let (gb, rb) = b.graph()?;
                            let s = settings(h, bp)?;
                            let ea = evaluate(&ga, ra, &s)?.grid;
                            let eb = evaluate(&gb, rb, &s)?.grid;
                            let (count, most) = off(&ea, &eb, &exact, &|x, y| op.join(blend, x, y, k), boxed, h, bw, tol)?;
                            tried.push(format!("{bp}: {count} ({most:.3e})"));
                            if count == 0 {
                                needed = Some(bp);
                                break;
                            }
                        }
                        #[expect(clippy::cast_possible_truncation, reason = "small")]
                        let bound = i64::from(band) + (k / h).ceil() as i64;
                        let past = needed.map_or(i64::MAX, |b| i64::from(b) - bound);
                        match summary.iter_mut().find(|s| s.0 == blend) {
                            Some(s) => {
                                s.1 = s.1.max(n.need);
                                s.2 = s.2.max(n.slope);
                                s.3 += n.regions;
                                s.4 += n.voxels;
                                s.5 = s.5.max(past);
                            }
                            None => summary.push((blend, n.need, n.slope, n.regions, n.voxels, past)),
                        }
                        println!(
                            "{name} | {} | {} | {k} | {band} | {:.3} | {} ({}) | {:.3} | {} | {} | {:.2} s",
                            blend.name(),
                            op.name(),
                            n.need,
                            n.regions,
                            n.voxels,
                            n.slope,
                            tried.join(", "),
                            needed.map_or_else(|| format!("past {most_b}"), |b| b.to_string()),
                            start.elapsed().as_secs_f64(),
                        );
                    }
                }
            }
        }
    }
    println!("\njoin | most L needed | steepest step | regions (voxels) misclassified at L=1 | most B' needed less band + ceil(k/h)");
    for (blend, need, slope, regions, voxels, past) in summary {
        println!("{} | {need:.3} | {slope:.3} | {regions} ({voxels}) | {past}", blend.name());
    }
    Ok(())
}

fn cells(boxed: [(i32, i32); 3]) -> u64 {
    boxed.iter().map(|(a, b)| u64::try_from(b - a).unwrap_or(0)).product()
}

/// The box of whole regions holding both solids grown by `grow`.
fn boxed_of(a: Solid, b: Solid, h: f64, grow: f64) -> [(i32, i32); 3] {
    let (ba, bb) = (a.bounds(), b.bounds());
    let mut out = [(0, 0); 3];
    for (axis, slot) in out.iter_mut().enumerate() {
        let lo = ba[0][axis].min(bb[0][axis]) - grow;
        let hi = ba[1][axis].max(bb[1][axis]) + grow;
        *slot = range(lo, hi, h);
    }
    out
}

/// The corner between the half-spaces x < 0 and y < 0 joined: where each join's zero set
/// crosses the diagonal, where it leaves the plane y = 0, and its largest |value| on the
/// rolling ball's arc of radius k, which its zero set would be if it were that fillet.
fn corner() {
    println!("join | k | zero on the diagonal x = y | leaves y = 0 at x | rolling ball's diagonal | most |join| on the ball's arc");
    for blend in [Blend::Quadratic, Blend::Round] {
        for k in [0.25, 1.0, 3.0] {
            let f = |x: f64, y: f64| Op::Union.join(blend, x, y, k);
            // The zero on the diagonal, by halving on [0, k].
            let (mut lo, mut hi) = (0.0, k);
            for _ in 0..200 {
                let m = 0.5 * (lo + hi);
                if f(m, m) < 0.0 { lo = m } else { hi = m }
            }
            let diagonal = 0.5 * (lo + hi);
            // Where the zero set leaves y = 0: the last x on y = 0 where the join is below
            // the plain minimum, sampled.
            let mut leaves = 0.0;
            for i in 0..=100_000 {
                let x = f64::from(i) * 4.0 * k / 100_000.0;
                if f(x, 0.0) < -1e-12 {
                    leaves = x;
                }
            }
            // The rolling ball: centre (k, k), radius k, its arc from (k, 0) to (0, k).
            let mut most = 0.0_f64;
            for i in 0..=1000 {
                let t = f64::from(i) * std::f64::consts::FRAC_PI_2 / 1000.0;
                let (x, y) = (k - k * t.cos(), k - k * t.sin());
                most = most.max(f(x, y).abs());
            }
            println!(
                "{} | {k} | {diagonal:.6} | {leaves:.6} | {:.6} | {most:.3e}",
                blend.name(),
                k * (1.0 - 1.0 / SQRT_2),
            );
        }
    }
}

// ---------------------------------------------------------------------------------------
// arris's fillet and shell on stampino-brep's solids.

mod brep {
    use std::collections::{BTreeMap, BTreeSet};
    use std::f64::consts::PI;
    use std::fmt::Write as _;
    use std::time::Instant;

    use arris::check::classify::{Classification, classify_point};
    use arris::io::step;
    use arris::math::{Control, Point3};
    use arris::ops::measure::mass_properties;
    use arris::ops::{ShellSide, fillet, shell};
    use arris::topo::{Body, Edge, Model};
    use stampino::Unit as Length;
    use stampino_brep::Brep;
    use stampino_param::{
        Curve, Cylinder, Extrusion, Graph, Law, MeridionalMap, Node, NodeId, OnMap, Profile,
        Representation, Ruled, Scroll, Thickening, Value, primitives,
    };

    type BoxError = Box<dyn std::error::Error>;

    /// m′ from ρ = 1.5 to 6 on a disc: ln 4.
    const LENGTH: f64 = 1.386_294_361_119_890_6;

    fn built(graph: &Graph, root: NodeId) -> Result<Brep, BoxError> {
        match graph.representation(root)? {
            Representation::Brep(shape) => Ok(stampino_brep::brep(&shape, Length::Millimetre)?),
            Representation::SdfOnly(_) => Err("SDF only".into()),
        }
    }

    fn add(graph: &mut Graph, node: Node) -> Result<NodeId, BoxError> {
        Ok(graph.add(node)?)
    }

    fn cube(g: &mut Graph) -> Result<NodeId, BoxError> {
        Ok(primitives::cuboid(g, [10.0, 10.0, 10.0])?)
    }
    fn cylinder(g: &mut Graph) -> Result<NodeId, BoxError> {
        add(g, Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))
    }
    fn cone(g: &mut Graph) -> Result<NodeId, BoxError> {
        Ok(primitives::cone(g, 5.0, 2.0, 8.0)?)
    }
    fn torus(g: &mut Graph) -> Result<NodeId, BoxError> {
        Ok(primitives::torus(g, 6.0, 2.0)?)
    }
    fn sphere(g: &mut Graph) -> Result<NodeId, BoxError> {
        Ok(primitives::sphere(g, 5.0)?)
    }
    /// An L of polygon, extruded from z = 0 to 2: one concave edge.
    fn ell(g: &mut Graph) -> Result<NodeId, BoxError> {
        let l = vec![[0.0, 0.0], [4.0, 0.0], [4.0, 1.0], [1.0, 1.0], [1.0, 3.0], [0.0, 3.0]];
        add(g, Node::Extrusion(Extrusion::new(l, 0.0, 2.0)))
    }
    /// tests/occt.rs's blade, as Q11's spike built it.
    fn blade(g: &mut Graph) -> Result<NodeId, BoxError> {
        let line = add(g, Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, 0.7 * LENGTH]])))?;
        let mut paths = Vec::new();
        for z in [0.0, 3.0] {
            let disc = add(g, Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
            let map = add(g, Node::MeridionalMap(MeridionalMap::new(disc)))?;
            paths.push(add(g, Node::OnMap(OnMap::new(map, line)))?);
        }
        let surface = add(g, Node::Ruled(Ruled::new(paths[0], paths[1])))?;
        let law = add(g, Node::Law(Law::linear(0.4, 1.2)))?;
        add(g, Node::Thickening(Thickening::new(surface, law, 1.0)))
    }
    /// M1's outer scroll, as Q11's spike built it.
    fn scroll(g: &mut Graph) -> Result<NodeId, BoxError> {
        let gon: Vec<[f64; 2]> =
            (0..24_u32).map(|k| f64::from(k) * PI / 12.0).map(|a| [a.cos(), a.sin()]).collect();
        let centre = add(g, Node::Law(Law::linear(46.0, 54.0)))?;
        let scale = add(g, Node::Law(Law::linear(7.0, 12.0)))?;
        let angles = [Value::Number(0.0), Value::Number(1.9 * PI)];
        add(g, Node::Scroll(Scroll::new(Profile::Polygon(gon), [centre, scale], 4.0, angles, 1.5)))
    }
    /// M3's bracket, as its acceptance test reads it.
    fn bracket(_: &mut Graph) -> Result<NodeId, BoxError> {
        Err("read from its file".into())
    }

    type Make = fn(&mut Graph) -> Result<NodeId, BoxError>;

    /// A solid: its name, how it is made, the fillet's radii, the shell's thickness, and a
    /// point on the face opened, if any.
    struct Case {
        name: &'static str,
        make: Make,
        radii: &'static [f64],
        thickness: f64,
        opening: Option<[f64; 3]>,
    }

    const CASES: [Case; 9] = [
        Case { name: "cube", make: cube, radii: &[1.0], thickness: 1.0, opening: Some([0.0, 0.0, 5.0]) },
        Case { name: "cylinder", make: cylinder, radii: &[1.0], thickness: 1.0, opening: Some([0.0, 0.0, 10.0]) },
        Case { name: "cone", make: cone, radii: &[1.0], thickness: 0.5, opening: Some([0.0, 0.0, 8.0]) },
        Case { name: "torus", make: torus, radii: &[0.5], thickness: 0.5, opening: None },
        Case { name: "sphere", make: sphere, radii: &[0.5], thickness: 1.0, opening: None },
        Case { name: "ell", make: ell, radii: &[0.25], thickness: 0.2, opening: Some([0.5, 0.5, 2.0]) },
        Case { name: "bracket", make: bracket, radii: &[1.0], thickness: 1.0, opening: None },
        Case { name: "blade", make: blade, radii: &[0.1, 0.02], thickness: 0.1, opening: None },
        Case { name: "scroll", make: scroll, radii: &[0.5], thickness: 0.5, opening: None },
    ];

    fn midpoint(m: &Model, e: Edge) -> Result<Option<Point3>, BoxError> {
        let entity = m.edge(e.id)?;
        Ok(match entity.curve() {
            Some((curve, range)) => Some(m.curve(curve)?.point(range.midpoint())),
            None => None,
        })
    }

    fn keep(dir: &str, name: &str, m: &Model, body: Body) -> Result<(), BoxError> {
        std::fs::write(format!("{dir}/{name}.stp"), step::write(m, &[body])?)?;
        Ok(())
    }

    /// The kind of a refusal: its variant and its reason, with every entity named in it
    /// (`Shape { … }`, `EdgeId { … }`, `FaceId { … }`) left out, so that refusals group by kind.
    fn kind(e: &impl std::fmt::Debug) -> String {
        let mut text = format!("{e:?}");
        for open in ["Shape {", "EdgeId {", "FaceId {", "VertexId {"] {
            while let Some(at) = text.find(open) {
                let mut depth = 0;
                let mut end = at;
                for (i, c) in text[at..].char_indices() {
                    match c {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                end = at + i + 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                text.replace_range(at..end, "_");
            }
        }
        text.chars().take(200).collect()
    }

    fn volume(m: &Model, body: Body) -> String {
        match mass_properties(m, body, &Control::NONE) {
            Ok(p) => format!("{:.6}", p.volume),
            Err(e) => format!("none ({})", kind(&e)),
        }
    }

    fn point(p: Point3) -> String {
        format!("{:?} {:?} {:?}", p.x, p.y, p.z)
    }

    pub fn run(dir: &str, only: &BTreeSet<String>) -> Result<(), BoxError> {
        std::fs::create_dir_all(dir)?;
        let mut tcl = String::from("set fillets {}\nset shells {}\n");
        for case in &CASES {
            if !only.is_empty() && !only.contains(case.name) {
                continue;
            }
            let brep = if case.name == "bracket" {
                let golden = concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/stampino/tests/golden/m3_bracket.json");
                let (graph, root) = stampino_param::read(&std::fs::read(golden)?)?;
                built(&graph, root)?
            } else {
                let mut graph = Graph::new();
                let root = (case.make)(&mut graph)?;
                built(&graph, root)?
            };
            for (index, &body) in brep.bodies().iter().enumerate() {
                let name = if brep.bodies().len() == 1 {
                    case.name.to_string()
                } else {
                    format!("{}-{index}", case.name)
                };
                let model = brep.model().clone();
                let faces = model.faces(body)?.len();
                let edges = model.edges(body)?;
                println!("\n{name}: {faces} faces, {} edges, volume {}", edges.len(), volume(&model, body));
                keep(dir, &name, &model, body)?;

                for &radius in case.radii {
                let tag = if case.radii.len() == 1 { name.clone() } else { format!("{name}-r{radius}") };
                // Each edge alone.
                let start = Instant::now();
                let mut alone: Vec<Edge> = Vec::new();
                let mut refusals: BTreeMap<String, u32> = BTreeMap::new();
                let mut slowest = 0.0_f64;
                for &e in &edges {
                    let mut m = model.clone();
                    let t = Instant::now();
                    let made = fillet(&mut m, body, &[e], radius, &Control::NONE);
                    slowest = slowest.max(t.elapsed().as_secs_f64());
                    match made {
                        Ok(_) => alone.push(e),
                        Err(err) => *refusals.entry(kind(&err)).or_default() += 1,
                    }
                }
                println!(
                    "  fillet r = {radius}, each edge alone: {} of {} made, in {:.3} s, the slowest {:.3} s",
                    alone.len(),
                    edges.len(),
                    start.elapsed().as_secs_f64(),
                    slowest
                );
                for (reason, n) in &refusals {
                    println!("    refused {n}: {reason}");
                }

                // Every edge made alone, together.
                if !alone.is_empty() {
                    let mut m = model.clone();
                    let t = Instant::now();
                    let made = fillet(&mut m, body, &alone, radius, &Control::NONE);
                    let time = t.elapsed().as_secs_f64();
                    let mut mids = Vec::new();
                    for &e in &alone {
                        if let Some(p) = midpoint(&model, e)? {
                            mids.push(format!("{{{}}}", point(p)));
                        }
                    }
                    match made {
                        Ok((b, _)) => {
                            println!(
                                "  fillet r = {radius}, those {} together: made in {time:.3} s, {} faces, volume {}",
                                alone.len(),
                                m.faces(b)?.len(),
                                volume(&m, b)
                            );
                            keep(dir, &format!("{tag}-fillet"), &m, b)?;
                            writeln!(tcl, "lappend fillets [list {name} {tag} 1 {radius} {{{}}}]", mids.join(" "))?;
                        }
                        Err(err) => {
                            println!("  fillet r = {radius}, those {} together: refused in {time:.3} s: {}", alone.len(), kind(&err));
                            writeln!(tcl, "lappend fillets [list {name} {tag} 0 {radius} {{{}}}]", mids.join(" "))?;
                        }
                    }
                }
                }

                // The shell, closed, and open at the case's face.
                let opened = match case.opening {
                    Some([x, y, z]) => {
                        let p = Point3::new(x, y, z);
                        let mut hit = None;
                        for f in model.faces(body)? {
                            if classify_point(&model, body, p)? == Classification::On(f.shape()) {
                                hit = Some(f);
                            }
                        }
                        hit.map(|f| (f, [x, y, z]))
                    }
                    None => None,
                };
                let mut shells = vec![("closed", Vec::new(), None)];
                if let Some((f, at)) = opened {
                    shells.push(("open", vec![f], Some(at)));
                }
                for (how, openings, at) in shells {
                    let mut m = model.clone();
                    let t = Instant::now();
                    let made = shell(&mut m, body, &openings, case.thickness, ShellSide::Inward, &Control::NONE);
                    let time = t.elapsed().as_secs_f64();
                    let at = at.map_or_else(String::new, |[x, y, z]: [f64; 3]| format!("{x:?} {y:?} {z:?}"));
                    match made {
                        Ok((b, _)) => {
                            println!(
                                "  shell {how}, t = {}: made in {time:.3} s, {} faces, volume {}",
                                case.thickness,
                                m.faces(b)?.len(),
                                volume(&m, b)
                            );
                            keep(dir, &format!("{name}-shell-{how}"), &m, b)?;
                            writeln!(tcl, "lappend shells [list {name} {how} 1 {} {{{at}}}]", case.thickness)?;
                        }
                        Err(err) => {
                            println!("  shell {how}, t = {}: refused in {time:.3} s: {}", case.thickness, kind(&err));
                            writeln!(tcl, "lappend shells [list {name} {how} 0 {} {{{at}}}]", case.thickness)?;
                        }
                    }
                }
            }
        }
        std::fs::write(format!("{dir}/cases.tcl"), tcl)?;
        Ok(())
    }
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("joins") => joins(),
        Some("corner") => {
            corner();
            Ok(())
        }
        Some("brep") => {
            let dir = args.get(1).ok_or("brep <dir> [case…]")?;
            let only = args.iter().skip(2).cloned().collect();
            brep::run(dir, &only).map_err(|e| e.to_string().into())
        }
        _ => Err("usage: q13-smooth joins | corner | brep <dir> [case…]".into()),
    }
}
