//! Q39's measurements (REPORT.md): each of stampo's grid operations against pentola 3.0.0's,
//! switched inside stampo by `stampo::q39::set`.
//!
//! - `bits` and `parts GRAPH VOXEL…`: SDFs, Hermite data and closed voids, bit for bit.
//! - `mass`, `m1mass H`: the voxels' shares, the repaired and the unrepaired Dual Contouring
//!   mesh against closed forms, and against arris's integral over M1's B-rep.
//! - `offset`, `opening`: offsets and shells against closed forms, and an opened box.
//! - `sign`: a voxel's centre on the mesh, its solid's value just below zero.
//! - `groups GRAPH VOXEL`: the triangles' names against the crossings'.
//! - `grown SIZE`, `time OP MODE N`: work and time, for `timed.py`.

mod mass;
mod offset;

use std::time::Instant;

use stampo::q39::brodo::grid::Grid;
use stampo::q39::brodo::tree::Axis;
use stampo::q39::{brodo, pentola};
use stampo::q39::{self, CONTOUR, CSG, NEAR, OFFSET, REPAIRED, VOIDS};
use stampo::{Sdf, Settings, Unit, closed_voids, evaluate};
use stampo_param::primitives::{cuboid, sphere};
use stampo_param::{
    Blend, BlendOperation, Chamfer, Cylinder, Difference, Graph, Intersection, Node, NodeId,
    Shell, Transform, Union,
};

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// Offsets by pentola, their meshes unrepaired as stampo's are.
pub const PENTOLA: u32 = NEAR | OFFSET | CONTOUR;
/// Offsets by pentola as 3.0.0 makes them, their meshes repaired.
pub const PENTOLA_REPAIRED: u32 = NEAR | OFFSET | REPAIRED;

pub fn settings(h: f64) -> Result<Settings, BoxError> {
    Ok(Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?)
}

/// `a` and `b`, topologies and values: how many leaves, tiles and values there are, or what
/// differs first.
fn same_grid(a: &Grid<f32>, b: &Grid<f32>) -> Result<Result<[usize; 3], String>, BoxError> {
    let (s, t) = (a.topology(), b.topology());
    if (s.leaf_count(), s.tile_count()) != (t.leaf_count(), t.tile_count()) {
        let say = |t: &brodo::topology::Topology| format!("{} {}", t.leaf_count(), t.tile_count());
        return Ok(Err(format!("leaves and tiles {} against {}", say(s), say(t))));
    }
    let mut values = 0;
    for (n, m) in s.leaf_numbers().zip(t.leaf_numbers()) {
        if s.leaf_origin(n)? != t.leaf_origin(m)? {
            return Ok(Err(format!("a leaf at {:?}", s.leaf_origin(n)?)));
        }
        for (x, y) in a.field().leaf(s, n)?.iter().zip(b.field().leaf(t, m)?) {
            if x.to_bits() != y.to_bits() {
                return Ok(Err(format!("a value {x:e} against {y:e}")));
            }
            values += 1;
        }
    }
    for (n, m) in s.tile_numbers().zip(t.tile_numbers()) {
        let (x, y) = (a.field().tile(s, n)?, b.field().tile(t, m)?);
        if s.tile(n)? != t.tile(m)? || x.to_bits() != y.to_bits() {
            return Ok(Err(format!("a tile at {:?}", s.tile(n)?.1)));
        }
    }
    Ok(Ok([s.leaf_count(), s.tile_count(), values]))
}

/// Every crossing of `sdf`'s Hermite data: its bits and its group's name.
fn crossings(sdf: &Sdf) -> Result<Vec<([u32; 4], String)>, BoxError> {
    let set = sdf.hermite.as_ref().ok_or("no Hermite data")?;
    let mut out = Vec::new();
    for n in set.topology().leaf_numbers() {
        for axis in Axis::ALL {
            for i in 0..512 {
                if let Some(c) = set.crossings().get(n, axis, i) {
                    let [x, y, z] = c.normal.map(f32::to_bits);
                    let name = set.group_names().get(c.group as usize).cloned();
                    out.push(([c.fraction.to_bits(), x, y, z], name.unwrap_or_default()));
                }
            }
        }
    }
    Ok(out)
}

/// `root` evaluated by stampo's and by pentola's Booleans and voids: whether every bit is
/// the same.
fn compare(name: &str, g: &Graph, root: NodeId, h: f64) -> Result<bool, BoxError> {
    q39::set(0);
    let mut s = settings(h)?;
    let ours = match evaluate(g, root, &s) {
        // stampo makes no Hermite data where a lattice's point lies on its surface.
        Err(e @ stampo::EvalError::LatticePoint { .. }) => {
            println!("bits {name} h {h}: without Hermite data, refused by stampo: {e}");
            s = Settings::new(h, Settings::DEFAULT_BAND)?;
            evaluate(g, root, &s)?
        }
        made => made?,
    };
    let our_voids = closed_voids(&ours)?;
    q39::set(CSG | VOIDS);
    let theirs = evaluate(g, root, &s);
    let refused = q39::refusals();
    let theirs = match theirs {
        Ok(sdf) => sdf,
        Err(e) => {
            q39::set(0);
            println!("bits {name} h {h}: refused: {e}: {refused:?}");
            return Ok(false);
        }
    };
    let their_voids = closed_voids(&theirs)?;
    q39::set(0);
    let grid = same_grid(&ours.grid, &theirs.grid)?;
    let hermite = s.hermite_steps().is_none() || crossings(&ours)? == crossings(&theirs)?;
    let voids = our_voids == their_voids;
    let ok = grid.is_ok() && hermite && voids;
    let grid = match grid {
        Ok([leaves, tiles, values]) => {
            format!("the same: {leaves} leaves, {tiles} tiles, {values} values")
        }
        Err(e) => format!("DIFFERENT: {e}"),
    };
    println!(
        "bits {name} h {h}: grid {grid}; Hermite data {}; {} voids {}",
        if hermite { "the same" } else { "DIFFERENT" },
        our_voids.len(),
        if voids { "the same" } else { "DIFFERENT" }
    );
    if !voids {
        println!("  ours {our_voids:?}\n  pentola's {their_voids:?}");
    }
    Ok(ok)
}

type Build = Box<dyn Fn(&mut Graph) -> Result<NodeId, BoxError>>;

/// Two solids that overlap, off the lattice, with tiles inside: a box and a cylinder through
/// its top, the cylinder tilted where `tilted`.
fn pair(g: &mut Graph, tilted: bool) -> Result<[NodeId; 2], BoxError> {
    let a = cuboid(g, [24.0, 20.0, 16.0])?;
    let a = g.add(Node::Transform(Transform::new(a).moved([0.137, 0.271, 0.311])))?;
    let b = g.add(Node::Cylinder(Cylinder::new(8.0, -14.0, 17.0)))?;
    let turn = if tilted { 0.4 } else { 0.0 };
    let t = Transform::new(b).turned([1.0, 0.3, 0.0], turn).moved([5.113, 3.377, 0.171]);
    Ok([a, g.add(Node::Transform(t))?])
}

fn moved(g: &mut Graph, id: NodeId, by: [f64; 3]) -> Result<NodeId, BoxError> {
    Ok(g.add(Node::Transform(Transform::new(id).moved(by)))?)
}

/// The Booleans' fixtures: each operation hard, blended and chamfered, its operands along
/// the lattice and tilted; operands that touch, coincide and miss; closed voids of leaves,
/// of tiles and across background; nested blends.
fn fixtures() -> Vec<(String, Build)> {
    use BlendOperation::{Difference as D, Intersection as I, Union as U};
    let mut out: Vec<(String, Build)> = Vec::new();
    for tilted in [false, true] {
        let turn = if tilted { " tilted" } else { "" };
        for (name, op) in [("union", U), ("difference", D), ("intersection", I)] {
            out.push((
                format!("{name} hard{turn}"),
                Box::new(move |g| {
                    let [a, b] = pair(g, tilted)?;
                    Ok(g.add(match op {
                        U => Node::Union(Union::new(vec![a, b])),
                        D => Node::Difference(Difference::new(a, b)),
                        I => Node::Intersection(Intersection::new(a, b)),
                    })?)
                }),
            ));
            for r in [0.7, 2.9] {
                out.push((
                    format!("{name} round {r}{turn}"),
                    Box::new(move |g| {
                        let [a, b] = pair(g, tilted)?;
                        Ok(g.add(Node::Blend(Blend::new(op, a, b, r)))?)
                    }),
                ));
            }
            for c in [[1.1, 1.1], [0.6, 2.3], [2.5, 0.001]] {
                out.push((
                    format!("{name} bevel {c:?}{turn}"),
                    Box::new(move |g| {
                        let [a, b] = pair(g, tilted)?;
                        Ok(g.add(Node::Chamfer(Chamfer::asymmetric(op, [a, b], c)))?)
                    }),
                ));
            }
        }
    }
    for (name, by) in [("touching", 16.0), ("coincident", 0.0), ("apart", 60.0)] {
        for op in [U, D] {
            out.push((
                format!("{name} {op:?}"),
                Box::new(move |g| {
                    let a = cuboid(g, [16.0; 3])?;
                    let b = moved(g, a, [by, 0.0, 0.0])?;
                    Ok(g.add(match op {
                        D => Node::Difference(Difference::new(a, b)),
                        _ => Node::Union(Union::new(vec![a, b])),
                    })?)
                }),
            ));
        }
    }
    for (name, wall) in [("a void of leaves", 6.0), ("a void across background", 24.0)] {
        out.push((
            name.to_owned(),
            Box::new(move |g| {
                let a = cuboid(g, [wall + 8.0; 3])?;
                let b = cuboid(g, [wall; 3])?;
                let b = moved(g, b, [0.37, 0.11, 0.23])?;
                Ok(g.add(Node::Difference(Difference::new(a, b)))?)
            }),
        ));
    }
    out.push((
        "two voids and an open pocket".to_owned(),
        Box::new(|g| {
            let mut x = cuboid(g, [40.0, 20.0, 20.0])?;
            for (r, at) in [(4.3, [-12.0, 0.0, 0.0]), (3.1, [0.5, 1.0, 0.0]), (4.0, [12.0, 0.0, 9.0])] {
                let s = sphere(g, r)?;
                let s = moved(g, s, at)?;
                x = g.add(Node::Difference(Difference::new(x, s)))?;
            }
            Ok(x)
        }),
    ));
    out.push((
        "a shell of a blend".to_owned(),
        Box::new(|g| {
            let [a, b] = pair(g, true)?;
            let x = g.add(Node::Blend(Blend::new(U, a, b, 2.0)))?;
            Ok(g.add(Node::Shell(Shell::new(x, 1.5)))?)
        }),
    ));
    out.push((
        "a chamfer of a blend".to_owned(),
        Box::new(|g| {
            let [a, b] = pair(g, true)?;
            let x = g.add(Node::Blend(Blend::new(U, a, b, 2.0)))?;
            let c = g.add(Node::Cylinder(Cylinder::new(3.0, -20.0, 20.0)))?;
            Ok(g.add(Node::Chamfer(Chamfer::new(D, x, c, 0.8)))?)
        }),
    ));
    out
}

fn bits() -> Result<(), BoxError> {
    let (mut same, mut all) = (0, 0);
    for (name, build) in fixtures() {
        for h in [1.0, 0.5] {
            let mut g = Graph::new(Unit::Millimetre);
            let root = build(&mut g)?;
            all += 1;
            same += usize::from(compare(&name, &g, root, h)?);
        }
    }
    println!("RESULT bits: {same} of {all} fixtures the same");
    Ok(())
}

fn read(path: &str) -> Result<(Graph, NodeId), BoxError> {
    Ok(stampo_param::read(&std::fs::read(path)?)?)
}

/// A graph's file name, without its directory and suffix.
fn stem(path: &str) -> String {
    let name = std::path::Path::new(path).file_stem();
    name.map_or_else(|| path.to_owned(), |s| s.to_string_lossy().into_owned())
}

fn parts(args: &[String]) -> Result<(), BoxError> {
    let (mut same, mut all) = (0, 0);
    for pair in args.chunks(2) {
        let [path, h] = pair else { return Err("parts GRAPH VOXEL …".into()) };
        let (g, root) = read(path)?;
        all += 1;
        same += usize::from(compare(&stem(path), &g, root, h.parse()?)?);
    }
    println!("RESULT parts: {same} of {all} graphs the same");
    Ok(())
}

/// Whether each triangle of pentola's mesh carries its crossing's name, repaired or not, and
/// whether its places are stampo's meshes'.
fn groups(path: &str, h: f64) -> Result<(), BoxError> {
    use pentola::contour::{Options, dual_contour_with};
    let (g, root) = read(path)?;
    let sdf = evaluate(&g, root, &settings(h)?)?;
    let set = sdf.hermite.as_ref().ok_or("no Hermite data")?;
    let want = crossings(&sdf)?;
    let bits = |v: &[[f64; 3]]| -> Vec<[u64; 3]> { v.iter().map(|p| p.map(f64::to_bits)).collect() };
    let meta = q39::meta(h);
    for (name, options, ours) in [
        ("unrepaired", Options::new().without_repair(), q39::dc_mesh(&sdf)?),
        ("repaired", Options::new(), stampo::dual_contouring(&sdf)?),
    ] {
        let mesh = dual_contour_with(set, &meta, &options)?;
        mesh.check_groups()?;
        let named = |t: usize| mesh.group_names.get(mesh.group(t) as usize);
        let right = (0..mesh.triangles.len())
            .filter(|t| named(*t) == want.get(t / 2).map(|(_, name)| name))
            .count();
        let distinct: std::collections::BTreeSet<_> = mesh.groups.iter().collect();
        let far = mesh.vertices.iter().zip(&ours.vertices).map(|(p, q)| offset::apart(*p, *q) / h);
        println!(
            "groups {} h {h} {name}: {right} of {} triangles named as their crossings, {} names; \
             triangles {}, vertices {}, at most {:.3e} voxels apart",
            stem(path),
            mesh.triangles.len(),
            distinct.len(),
            if mesh.triangles == ours.triangles { "stampo's" } else { "DIFFERENT" },
            if bits(&mesh.vertices) == bits(&ours.vertices) { "stampo's bits" } else { "other bits" },
            far.fold(0.0, f64::max)
        );
    }
    Ok(())
}

/// A box of `size` voxels grown inwards by a quarter of it: `offset::grown`'s regions.
fn grown(size: f64, mode: &str) -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let root = cuboid(&mut g, [size; 3])?;
    let root = moved(&mut g, root, [0.137, 0.271, 0.311])?;
    let sdf = evaluate(&g, root, &settings(1.0)?)?;
    let leaves = sdf.grid.topology().leaf_count();
    let start = Instant::now();
    if mode == "grown" {
        let regions = q39::grown(&sdf, 0.25 * size, false)?;
        let t = start.elapsed().as_secs_f64();
        println!("grown {size}: {leaves} leaves, {regions} regions, {t:.4} s");
        return Ok(());
    }
    q39::set(flags(mode)?);
    let out = q39::shifted(&sdf, -0.25 * size)?;
    let t = start.elapsed().as_secs_f64();
    println!("offset inwards {size} {mode}: {leaves} leaves to {}, {t:.4} s", out.topology().leaf_count());
    Ok(())
}

fn flags(mode: &str) -> Result<u32, BoxError> {
    Ok(match mode {
        "stampo" | "unrepaired" => 0,
        "csg" => CSG | VOIDS,
        "pentola" => PENTOLA,
        "repaired" => PENTOLA_REPAIRED,
        "all" => CSG | VOIDS | PENTOLA,
        _ => return Err(format!("no mode {mode}").into()),
    })
}

/// One operation run `n` times on two operands or one evaluated beforehand, for `timed.py`,
/// and the whole process's time in the operation alone.
fn time(op: &str, mode: &str, n: usize) -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let [a, b] = pair(&mut g, true)?;
    let big = |g: &mut Graph, id| g.add(Node::Transform(Transform::new(id).scaled(6.0)));
    let (a, b) = (big(&mut g, a)?, big(&mut g, b)?);
    let both = g.add(Node::Union(Union::new(vec![a, b])))?;
    let s = settings(1.0)?;
    let mut spent = 0.0;
    let mut leaves = 0;
    if ["union", "difference", "intersection"].contains(&op.trim_end_matches("-round")) {
        let plain = Settings::new(1.0, 5)?;
        let (a, b) = (evaluate(&g, a, &plain)?, evaluate(&g, b, &plain)?);
        let round = op.ends_with("-round").then_some(4.5);
        if mode == "held" {
            // pentola's operation alone, its operands its SDFs already, checked before.
            use pentola::csg::{Options, difference, intersection, union};
            let options = round.map_or_else(Options::new, |r| Options::new().with_round(r));
            let (a, b) = (q39::held(a.grid)?, q39::held(b.grid)?);
            for _ in 0..n {
                let first = a.clone();
                let start = Instant::now();
                let out = match op.trim_end_matches("-round") {
                    "union" => union(first, &b, &options)?,
                    "difference" => difference(first, &b, &options)?,
                    _ => intersection(first, &b, &options)?,
                };
                spent += start.elapsed().as_secs_f64();
                leaves = out.grid().topology().leaf_count();
            }
            println!("time {op} {mode}: {n} runs, {leaves} leaves or voids made, {:.3} ms each", 1e3 * spent / n as f64);
            return Ok(());
        }
        q39::set(flags(mode)?);
        for _ in 0..n {
            let first = a.clone();
            let start = Instant::now();
            let out = q39::boolean(op.trim_end_matches("-round"), round, first, &b)?;
            spent += start.elapsed().as_secs_f64();
            leaves = out.topology().leaf_count();
        }
    } else if op == "voids" {
        // The two hollowed, closed, so that each cavity is a void.
        let hollow = g.add(Node::Shell(Shell::new(both, 4.3)))?;
        let sdf = evaluate(&g, hollow, &Settings::new(1.0, 5)?)?;
        if mode == "held" {
            let theirs = q39::held(sdf.grid)?;
            for _ in 0..n {
                let start = Instant::now();
                leaves = pentola::voids::voids(&theirs)?.len();
                spent += start.elapsed().as_secs_f64();
            }
        } else {
            q39::set(flags(mode)?);
            for _ in 0..n {
                let start = Instant::now();
                leaves = closed_voids(&sdf)?.len();
                spent += start.elapsed().as_secs_f64();
            }
        }
    } else if op == "mass" && matches!(mode, "held" | "copied") {
        // pentola's shares: its operand its SDF already, moved there so that no second one is
        // held, or copied and checked at each run.
        let Sdf { grid, meta, hermite, .. } = evaluate(&g, both, &s)?;
        let h = meta.transform[0][0];
        let held = mass::theirs(grid, h)?;
        for _ in 0..n {
            let start = Instant::now();
            let p = if mode == "held" {
                pentola::mass::mass_properties(&held, None)?
            } else {
                pentola::mass::mass_properties(&mass::theirs(held.grid().clone(), h)?, None)?
            };
            spent += start.elapsed().as_secs_f64();
            std::hint::black_box(p);
        }
        // Held to the end, as stampo's run holds them.
        drop(hermite);
    } else {
        let sdf = evaluate(&g, both, &s)?;
        q39::set(flags(mode)?);
        for _ in 0..n {
            let start = Instant::now();
            leaves = match op {
                "offset-out" => q39::shifted(&sdf, 6.3)?.topology().leaf_count(),
                "offset-in" => q39::shifted(&sdf, -6.3)?.topology().leaf_count(),
                "shell" => q39::hollowed(&sdf, 4.3)?.topology().leaf_count(),
                "mass" if mode == "stampo" => {
                    stampo::mass_properties(&sdf)?;
                    0
                }
                "mass" => {
                    mass::integrated(&sdf, mode)?;
                    0
                }
                _ => return Err(format!("no operation {op}").into()),
            };
            spent += start.elapsed().as_secs_f64();
        }
    }
    println!("time {op} {mode}: {n} runs, {leaves} leaves or voids made, {:.3} ms each", 1e3 * spent / n as f64);
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["bits"] => bits(),
        ["parts", ..] => parts(args.get(1..).unwrap_or(&[])),
        ["mass"] => mass::closed_forms(),
        ["m1mass", path, h] => mass::m1(path, h.parse()?),
        ["offset"] => offset::closed_forms(),
        ["opening"] => offset::opened(),
        ["sign"] => offset::sign(),
        ["groups", path, h] => groups(path, h.parse()?),
        ["grown", size, mode] => grown(size.parse()?, mode),
        ["time", op, mode, n] => time(op, mode, n.parse()?),
        _ => Err("see the program's documentation for its commands".into()),
    }
}
