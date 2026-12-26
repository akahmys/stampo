//! Q39 measured again: stampo's offsets, shells, nearest points and Dual Contouring against
//! pentola 3.1.0's as released, one switched for the other inside stampo (`stampo::q39b`).
mod costs;
mod solids;

use std::path::Path;

use solids::{Error, PLACES, against, apart, back, solids, to_box};
use stampo::brodo::grid::Grid;
use stampo::brodo::hermite::Hermite;
use stampo::brodo::tree::Axis;
use stampo::q39b::{self, ALL, DC, FAULT, SNAP, TELL, pentola};
use stampo::{Sdf, Settings, Unit, evaluate};
use stampo_param::primitives::{cuboid, torus};
use stampo_param::{
    Blend, BlendOperation, Closing, Cylinder, Graph, Node, NodeId, Offset, Opening, Shell, Tpms,
    TpmsKind, Transform, Union, read,
};

use pentola::contour::{Options as Contour, dual_contour, dual_contour_with};
use pentola::offset::{self, Options};
use pentola::solid::Solid as Whole;

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;
type Turn = Option<([f64; 3], f64)>;

pub fn settings(h: f64) -> Result<Settings, BoxError> {
    Ok(Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?)
}

pub fn rotation(axis: [f64; 3], angle: f64) -> [[f64; 3]; 3] {
    let n = apart(axis, [0.0; 3]);
    let [x, y, z] = axis.map(|a| a / n);
    let (s, c) = angle.sin_cos();
    let k = 1.0 - c;
    [
        [c + x * x * k, x * y * k - z * s, x * z * k + y * s],
        [y * x * k + z * s, c + y * y * k, y * z * k - x * s],
        [z * x * k - y * s, z * y * k + x * s, c + z * z * k],
    ]
}

pub fn placed(g: &mut Graph, n: NodeId, turn: Turn, by: [f64; 3]) -> Result<NodeId, BoxError> {
    let mut t = Transform::new(n).moved(by);
    if let Some((axis, angle)) = turn {
        t = t.turned(axis, angle);
    }
    Ok(g.add(Node::Transform(t))?)
}

fn theirs(s: &Sdf) -> Result<pentola::sdf::Sdf, BoxError> {
    Ok(pentola::sdf::Sdf::from_parts(s.grid.clone(), s.meta.clone())?)
}

fn set_of(s: &Sdf) -> Result<&Hermite, BoxError> {
    s.hermite.as_ref().ok_or_else(|| "no Hermite data".into())
}

/// Crossings: how many, the farthest from the surface in voxels, those whose normal lies
/// over 0.1 rad from the closed form's, and over 1.5.
#[derive(Clone, Copy, Default)]
struct Normals {
    count: usize,
    far: f64,
    off: usize,
    wrong: usize,
}

fn normals(set: &Hermite, h: f64, want: impl Fn([f64; 3]) -> f64) -> Result<Normals, BoxError> {
    let t = set.topology();
    let mut out = Normals::default();
    for l in t.leaf_numbers() {
        for (a, axis) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(l)?.enumerate() {
                let Some(c) = set.crossings().get(l, axis, i) else { continue };
                let mut p = v.map(|x| f64::from(x) * h);
                p[a] += f64::from(c.fraction) * h;
                out.far = out.far.max(want(p).abs() / h);
                let e = 1e-4 * h;
                let g = [0, 1, 2].map(|k| {
                    let (mut q, mut r) = (p, p);
                    q[k] += e;
                    r[k] -= e;
                    (want(q) - want(r)) / (2.0 * e)
                });
                let dot = (0..3).map(|k| g[k] * f64::from(c.normal[k])).sum::<f64>();
                let angle = (dot / apart(g, [0.0; 3])).clamp(-1.0, 1.0).acos();
                out.count += 1;
                out.off += usize::from(angle > 0.1);
                out.wrong += usize::from(angle > 1.5);
            }
        }
    }
    Ok(out)
}

/// The six operations, a shell by its thickness.
const OPS: [(&str, f64, bool); 6] = [
    ("offset 4.3", 4.3, false),
    ("offset 0.4", 0.4, false),
    ("offset -0.4", -0.4, false),
    ("offset -2.7", -2.7, false),
    ("shell 2.3", 2.3, true),
    ("shell 0.6", 0.6, true),
];

/// One solid's cases under the switch as it stands: each named, its SDF's error, its Hermite
/// data's as stampo makes them, and `solid::Solid`'s.
fn cases(s: &solids::Solid, h: f64) -> Result<Vec<(String, Error, Normals, Normals)>, BoxError> {
    let mut out = Vec::new();
    for (place, turn, by) in PLACES {
        let by = by.map(|x| x * h);
        let mut g = Graph::new(Unit::Millimetre);
        let n = (s.build)(&mut g)?;
        let root = placed(&mut g, n, turn, by)?;
        let sdf = evaluate(&g, root, &settings(h)?)?;
        for (name, r, shell) in OPS {
            let mut g = g.clone();
            let node = if shell {
                Node::Shell(Shell::new(root, r))
            } else {
                Node::Offset(Offset::new(root, r))
            };
            let top = g.add(node)?;
            let want = |p: [f64; 3]| {
                let d = (s.exact)(back(p, turn, by));
                if shell { d.max(-d - r) } else { d - r }
            };
            let made = evaluate(&g, top, &settings(h)?)?;
            let error = against(&made.grid, h, 26.0, want)?;
            let ours = normals(set_of(&made)?, h, want)?;
            let whole = Whole::from_parts(theirs(&sdf)?, set_of(&sdf)?.clone());
            let o = Options::new();
            let whole = if shell { whole.shell(r, &o)? } else { whole.offset(r, &o)? };
            let solid = normals(whole.hermite(), h, want)?;
            out.push((format!("{} {place} h {h} {name}", s.name), error, ours, solid));
        }
    }
    Ok(out)
}

/// Every solid's cases at `h` under `flags`, a thread to a solid.
fn all(h: f64, flags: u32) -> Result<Vec<(String, Error, Normals, Normals)>, BoxError> {
    q39b::set(flags);
    let solids = solids();
    let made: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = solids.iter().map(|s| scope.spawn(move || cases(s, h))).collect();
        threads.into_iter().map(|t| t.join()).collect()
    });
    q39b::set(0);
    let mut out = Vec::new();
    for m in made {
        out.extend(m.map_err(|_| "a thread panicked")??);
    }
    Ok(out)
}

fn closed(h: f64) -> Result<(), BoxError> {
    let modes = [
        ("stampo", 0),
        ("pentola's Dual Contouring", DC),
        ("pentola", ALL),
        ("pentola at fault", ALL | FAULT),
    ];
    let ours = all(h, 0)?;
    for (mode, flags) in modes {
        let made = if flags == 0 { ours.clone() } else { all(h, flags)? };
        let (mut worse, mut more, mut solid) = (0, 0, 0);
        let mut total = Error::default();
        let (mut n, mut s) = (Normals::default(), Normals::default());
        let sum = |t: &mut Normals, x: &Normals| {
            t.count += x.count;
            t.far = t.far.max(x.far);
            t.off += x.off;
            t.wrong += x.wrong;
        };
        for (a, b) in ours.iter().zip(&made) {
            worse += usize::from(b.1.worst > a.1.worst + 1e-6 || b.1.wrong > a.1.wrong);
            more += usize::from(b.2.off > a.2.off);
            solid += usize::from(b.3.off > a.2.off);
            total.with(&b.1);
            sum(&mut n, &b.2);
            sum(&mut s, &b.3);
            if flags == 0 || flags == ALL {
                println!(
                    "closed {}: {mode} {:.3e} voxels, {} wrong; normals over 0.1 rad {}, Solid's {} of {}",
                    b.0, b.1.worst, b.1.wrong, b.2.off, b.3.off, b.3.count
                );
            }
        }
        println!(
            "RESULT closed h {h} {mode}: {} cases, worst {:.4e} voxels, mean {:.4e}, {} of {} voxels on the wrong side; worse than stampo in {worse}",
            made.len(),
            total.worst,
            total.sum / total.count as f64,
            total.wrong,
            total.count
        );
        println!(
            "RESULT normals h {h} {mode}: {} crossings, farthest {:.3e} voxels, {} over 0.1 rad, {} over 1.5; more than stampo in {more} cases",
            n.count, n.far, n.off, n.wrong
        );
        if flags == ALL {
            println!(
                "RESULT normals h {h} pentola's Solid: {} crossings, farthest {:.3e} voxels, {} over 0.1 rad, {} over 1.5; more than stampo in {solid} cases",
                s.count, s.far, s.off, s.wrong
            );
        }
    }
    Ok(())
}

/// Openings and closings of a box, by radii of a twentieth of a voxel to three.
fn small() -> Result<(), BoxError> {
    let h = 1.0;
    let (mut cases, mut worse) = (0, 0);
    let mut apart_most = 0.0_f64;
    for (place, turn, by) in PLACES {
        let mut g = Graph::new(Unit::Millimetre);
        let b = cuboid(&mut g, [20.0, 16.0, 12.0])?;
        let b = placed(&mut g, b, turn, by)?;
        for closing in [false, true] {
            for r in [0.05, 0.1, 0.2, 0.25, 0.28, 0.3, 0.32, 0.35, 0.4, 0.6, 1.0, 3.0] {
                let mut g = g.clone();
                let top = g.add(if closing {
                    Node::Closing(Closing::new(b, r))
                } else {
                    Node::Opening(Opening::new(b, r))
                })?;
                let want = |p: [f64; 3]| {
                    let q = back(p, turn, by);
                    if closing {
                        to_box(q, [10.0, 8.0, 6.0])
                    } else {
                        to_box(q, [10.0 - r, 8.0 - r, 6.0 - r]) - r
                    }
                };
                let bare = Settings::new(h, Settings::DEFAULT_BAND)?;
                let mut line = Vec::new();
                let mut e = [Error::default(); 2];
                for (e, (mode, flags)) in e.iter_mut().zip([("stampo", 0), ("pentola", ALL)]) {
                    q39b::set(flags);
                    let made = evaluate(&g, top, &bare)?;
                    q39b::set(0);
                    *e = against(&made.grid, h, 20.0, want)?;
                    line.push(format!("{mode} {:.3e} voxels, {} wrong", e.worst, e.wrong));
                }
                cases += 1;
                worse += usize::from(e[1].worst > e[0].worst + 1e-6);
                apart_most = apart_most.max((e[0].worst - e[1].worst).abs());
                let name = if closing { "closing" } else { "opening" };
                println!("small {name} {place} r {r}: {}", line.join("; "));
            }
        }
    }
    println!(
        "RESULT small: {cases} cases, pentola worse in {worse}, the worst errors at most {apart_most:.1e} voxels apart"
    );
    Ok(())
}

/// How far two grids lie apart, in voxels: at most, and over how many voxels by more than a
/// thousandth, over the leaves of either; and whether they hold the same leaves and tiles.
fn differ(a: &Grid<f32>, b: &Grid<f32>, h: f64) -> Result<String, BoxError> {
    let (s, t) = (a.topology(), b.topology());
    let (mut most, mut over, mut sides, mut count) = (0.0_f64, 0, 0, 0);
    for (own, other) in [(a, b), (b, a)] {
        let t = own.topology();
        for n in t.leaf_numbers() {
            for (v, x) in t.leaf_voxels(n)?.zip(own.field().leaf(t, n)?) {
                let y = other.value_at(v)?;
                let d = (f64::from(*x) - f64::from(y)).abs() / h;
                most = most.max(d);
                over += usize::from(d > 1e-3);
                sides += usize::from((*x < 0.0) != (y < 0.0));
                count += 1;
            }
        }
    }
    Ok(format!(
        "{} and {} leaves, {} and {} tiles; at most {most:.3e} voxels apart, {over} of {count} by over 1e-3, {sides} on other sides",
        s.leaf_count(),
        t.leaf_count(),
        s.tile_count(),
        t.tile_count()
    ))
}

fn stem(path: &str) -> String {
    Path::new(path).file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

fn both(
    name: &str,
    h: f64,
    make: impl Fn() -> Result<Grid<f32>, BoxError>,
) -> Result<(), BoxError> {
    q39b::set(0);
    let ours = make()?;
    for (mode, flags) in [("by pentola", ALL), ("at fault", ALL | FAULT)] {
        q39b::set(flags);
        let made = make();
        q39b::set(0);
        println!("RESULT {name} h {h} {mode}: {}", differ(&ours, &made?, h)?);
    }
    Ok(())
}

/// A part offset and hollowed, stampo's grid against pentola's: no closed form.
fn part(path: &str, h: f64) -> Result<(), BoxError> {
    let (g, root) = read(&std::fs::read(path)?)?;
    let bare = Settings::new(h, Settings::DEFAULT_BAND)?;
    for (name, node) in [
        ("offset 1.3", Node::Offset(Offset::new(root, 1.3))),
        ("offset -0.4", Node::Offset(Offset::new(root, -0.4))),
        ("shell 0.7", Node::Shell(Shell::new(root, 0.7))),
    ] {
        let mut g = g.clone();
        let top = g.add(node)?;
        both(&format!("part {} {name}", stem(path)), h, || Ok(evaluate(&g, top, &bare)?.grid))?;
    }
    Ok(())
}

/// The other users of the search and the mesh: a blend's operand redistanced, a TPMS's sheet,
/// a grid redistanced, a thickness field, thin walls.
fn users() -> Result<(), BoxError> {
    let h = 0.5;
    let bare = Settings::new(h, Settings::DEFAULT_BAND)?;
    let mut g = Graph::new(Unit::Millimetre);
    let a = g.add(Node::Cylinder(Cylinder::new(5.0, -4.0, 4.137)))?;
    let b = g.add(Node::Cylinder(Cylinder::new(2.0, -9.0, 9.0)))?;
    let b = placed(&mut g, b, None, [4.13, 0.27, 0.0])?;
    let u = g.add(Node::Union(Union::new(vec![a, b])))?;
    let c = cuboid(&mut g, [9.0, 5.0, 5.0])?;
    let c = placed(&mut g, c, None, [7.21, 0.31, 0.17])?;
    let blend = g.add(Node::Blend(Blend::new(BlendOperation::Union, u, c, 1.0)))?;
    let body = torus(&mut g, 10.0, 4.0)?;
    let tpms = g.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, body, 6.0, 1.0)))?;
    both("a blend of a redistanced union", h, || Ok(evaluate(&g, blend, &bare)?.grid))?;
    both("a gyroid cut by a torus", h, || Ok(evaluate(&g, tpms, &bare)?.grid))?;
    both("the union redistanced", h, || Ok(stampo::redistance(&g, u, &bare)?.grid))?;
    both("the union's thickness", h, || Ok(stampo::thickness_field(&g, u, &bare)?.grid))?;
    for (mode, flags) in [("stampo", 0), ("pentola", ALL)] {
        q39b::set(flags);
        let thin = stampo::thin_walls(&g, tpms, &bare, 1.1)?;
        q39b::set(0);
        println!("RESULT thin walls of the gyroid, {mode}: {} voxels", thin.len());
    }
    Ok(())
}

/// Dual Contouring of a part: the area, the facets' order, the repaired mesh.
fn contour(path: &str, h: f64) -> Result<(), BoxError> {
    let (g, root) = read(&std::fs::read(path)?)?;
    let sdf = evaluate(&g, root, &settings(h)?)?;
    let set = set_of(&sdf)?;
    let bare = Contour::new().with_repair(false);
    let a = stampo::surface_area(&sdf)?;
    let b = pentola::mass::surface_area_with(&theirs(&sdf)?, Some(set), &bare)?;
    let mesh = dual_contour_with(set, &sdf.meta, &bare)?;
    let corner = |i: u32| mesh.vertices[i as usize];
    let area = |t: &[u32; 3]| {
        let [p, q, r] = t.map(corner);
        let (e, f) = ([0, 1, 2].map(|k| q[k] - p[k]), [0, 1, 2].map(|k| r[k] - p[k]));
        let n = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
        0.5 * apart(n, [0.0; 3])
    };
    let facets = stampo::facets(&sdf)?;
    let shifted = usize::from(std::env::var("SHIFT").is_ok());
    let mut same = 0;
    for (k, f) in facets.iter().enumerate() {
        let k = (k + shifted) % facets.len();
        let quad = area(&mesh.triangles[2 * k]) + area(&mesh.triangles[2 * k + 1]);
        same += usize::from((quad - f.area).abs() <= 1e-12 * h * h);
    }
    let (m, n) = (stampo::dual_contouring(&sdf)?, dual_contour(set, &sdf.meta)?);
    let far = m.vertices.iter().zip(&n.vertices).map(|(p, q)| apart(*p, *q) / h);
    let far = far.fold(0.0, f64::max);
    // A quad split on its other diagonal holds the same four corners.
    let (mut diagonal, mut other) = (0, 0);
    for (p, q) in m.triangles.chunks(2).zip(n.triangles.chunks(2)) {
        if p != q {
            let corners = |t: &[[u32; 3]]| {
                t.iter().flatten().copied().collect::<std::collections::BTreeSet<_>>()
            };
            if corners(p) == corners(q) { diagonal += 1 } else { other += 1 }
        }
    }
    println!(
        "RESULT contour {} h {h}: area {a:.6} and {b:.6}, {:.1e} of it apart; {same} of {} facets have their triangles' area; \
         repaired {} and {} triangles, {diagonal} quads split otherwise, {other} of other corners, vertices at most {far:.2e} voxels apart",
        stem(path),
        (a - b).abs() / a,
        facets.len(),
        m.triangles.len(),
        n.triangles.len()
    );
    Ok(())
}

fn same_bits(a: &pentola::sdf::Sdf, b: &pentola::sdf::Sdf) -> Result<bool, BoxError> {
    let (a, b) = (a.grid(), b.grid());
    let (s, t) = (a.topology(), b.topology());
    if s.leaf_count() != t.leaf_count() || s.tile_count() != t.tile_count() {
        return Ok(false);
    }
    for n in s.leaf_numbers() {
        for (v, x) in s.leaf_voxels(n)?.zip(a.field().leaf(s, n)?) {
            if b.value_at(v)?.to_bits() != x.to_bits() {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// Every way pentola's public API gives an offset, a shell and a nearest point.
fn ways() -> Result<(), BoxError> {
    let h = 1.0;
    let mut g = Graph::new(Unit::Millimetre);
    let t = torus(&mut g, 10.0, 4.0)?;
    let t = placed(&mut g, t, Some(([1.0, 2.0, 3.0], 0.7)), [0.0371, 0.0529, 0.0613])?;
    let sdf = evaluate(&g, t, &settings(h)?)?;
    let set = set_of(&sdf)?;
    let mesh = dual_contour_with(set, &sdf.meta, &Contour::new().with_repair(false))?;
    let near = pentola::nearest::Nearest::new(&mesh)?;
    let o = Options::new();
    let whole = || Ok::<_, BoxError>(Whole::from_parts(theirs(&sdf)?, set.clone()));
    let (r, w) = (1.3, 0.7);
    let first = offset::offset(theirs(&sdf)?, Some(set), r, &o)?;
    let from = offset::offset_from(theirs(&sdf)?, &near, r, &o)?;
    println!("RESULT ways: offset_from gives offset's bits: {}", same_bits(&first, &from)?);
    println!(
        "RESULT ways: Solid::offset gives offset's bits: {}",
        same_bits(&first, whole()?.offset(r, &o)?.sdf())?
    );
    let shell = offset::shell(theirs(&sdf)?, Some(set), w, &o)?;
    let from = offset::shell_from(theirs(&sdf)?, &near, w, &o)?;
    println!("RESULT ways: shell_from gives shell's bits: {}", same_bits(&shell, &from)?);
    println!(
        "RESULT ways: Solid::shell gives shell's bits: {}",
        same_bits(&shell, whole()?.shell(w, &o)?.sdf())?
    );
    println!(
        "RESULT ways: an offset by {r} gives one by {w}'s bits: {}",
        same_bits(&first, &offset::offset(theirs(&sdf)?, Some(set), w, &o)?)?
    );
    let d = sdf.grid.clone();
    let want = |p: [f64; 3]| {
        let q = back(p, Some(([1.0, 2.0, 3.0], 0.7)), [0.0371, 0.0529, 0.0613]);
        (q[0].hypot(q[1]) - 10.0).hypot(q[2]) - 4.0 - r
    };
    let by_hermite = against(first.grid(), h, 24.0, want)?;
    let by_nets = against(offset::offset(theirs(&sdf)?, None, r, &o)?.grid(), h, 24.0, want)?;
    println!(
        "RESULT ways: the torus offset by {r} errs by {:.3e} voxels from Hermite data and {:.3e} from surface nets",
        by_hermite.worst, by_nets.worst
    );
    let (mut points, mut same) = (0, 0);
    let topology = d.topology();
    for n in topology.leaf_numbers() {
        for v in topology.leaf_voxels(n)? {
            let p = v.map(|x| (f64::from(x) + 0.5) * h);
            points += 1;
            same += usize::from(near.nearest(p) == near.within(p, 1e3));
        }
    }
    println!("RESULT ways: within gives nearest's point at {same} of {points} voxels");
    Ok(())
}

/// The offset refused for want of a normal: what is refused, whether the snap at an f32's
/// rounding lets it through, and over cylinders whose offsets lie on lattice points.
fn normal() -> Result<(), BoxError> {
    let build = |r: f64, d: f64| -> Result<(Graph, NodeId), BoxError> {
        let mut g = Graph::new(Unit::Millimetre);
        let c = g.add(Node::Cylinder(Cylinder::new(r, 0.0, 10.0)))?;
        let top = g.add(Node::Offset(Offset::new(c, d)))?;
        Ok((g, top))
    };
    let (g, top) = build(5.0, 1.0)?;
    q39b::set(TELL);
    let made = evaluate(&g, top, &settings(0.2)?);
    println!(
        "normal, radius 5 by 1 at 0.2: {}",
        made.err().map_or("made".to_owned(), |e| e.to_string())
    );
    let (mut cases, mut refused) = (0, [0; 2]);
    let mut worst = [Normals::default(); 2];
    for r in [2.0, 3.0, 4.0, 5.0, 7.0, 9.0] {
        for d in [1.0, 0.5, -0.5, -1.0] {
            for h in [0.2, 0.25, 0.4, 0.5, 1.0] {
                cases += 1;
                let (g, top) = build(r, d)?;
                let want = |[x, y, z]: [f64; 3]| {
                    let (a, b) = (x.hypot(y) - r, (z - 5.0).abs() - 5.0);
                    a.max(0.0).hypot(b.max(0.0)) + a.max(b).min(0.0) - d
                };
                for (k, flags) in [0, SNAP].into_iter().enumerate() {
                    q39b::set(flags);
                    let made = evaluate(&g, top, &settings(h)?);
                    match made {
                        Ok(s) => {
                            let n = normals(set_of(&s)?, h, want)?;
                            worst[k].count += n.count;
                            worst[k].off += n.off;
                            worst[k].wrong += n.wrong;
                        }
                        Err(e) => {
                            refused[k] += 1;
                            println!(
                                "normal, radius {r} by {d} at {h}, {}: {e}",
                                ["as it is", "snapped"][k]
                            );
                        }
                    }
                }
            }
        }
    }
    q39b::set(0);
    for (k, name) in ["as it is", "snapped at an f32's rounding"].into_iter().enumerate() {
        println!(
            "RESULT normal {name}: {} of {cases} cylinders refused; of {} crossings {} over 0.1 rad, {} over 1.5",
            refused[k], worst[k].count, worst[k].off, worst[k].wrong
        );
    }
    Ok(())
}

/// The refused offset as `Solid` makes it: its normals pointing into the solid.
fn flipped() -> Result<(), BoxError> {
    let h = 0.2;
    let mut g = Graph::new(Unit::Millimetre);
    let c = g.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
    let sdf = evaluate(&g, c, &settings(h)?)?;
    let made =
        Whole::from_parts(theirs(&sdf)?, set_of(&sdf)?.clone()).offset(1.0, &Options::new())?;
    let set = made.hermite();
    let t = set.topology();
    let (mut count, mut inwards) = (0, 0);
    for l in t.leaf_numbers() {
        for (a, axis) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(l)?.enumerate() {
                let Some(c) = set.crossings().get(l, axis, i) else { continue };
                let mut p = v.map(|x| f64::from(x) * h);
                p[a] += f64::from(c.fraction) * h;
                count += 1;
                let n = c.normal.map(f64::from);
                if p[0] * n[0] + p[1] * n[1] + (p[2] - 5.0) * n[2] < 0.0 {
                    inwards += 1;
                    println!("flipped at {p:.3?} along axis {a}: normal {n:.3?}");
                }
            }
        }
    }
    println!("RESULT flipped: {inwards} of {count} crossings of pentola's Solid point into it");
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["closed", h] => closed(h.parse()?),
        ["small"] => small(),
        ["part", path, h] => part(path, h.parse()?),
        ["users"] => users(),
        ["ties", path, h] => ties(path, h.parse()?),
        ["brute", path, h, step] => brute(path, h.parse()?, step.parse()?),
        ["pieces", path, h] => pieces(path, h.parse()?),
        ["contour", path, h] => contour(path, h.parse()?),
        ["ways"] => ways(),
        ["normal"] => normal(),
        ["flipped"] => flipped(),
        ["route", op, size, mode] => costs::route(op, size.parse()?, mode),
        ["row", size, stage] => costs::row(size.parse()?, stage),
        ["mesh", what, mode, path, h, n] => costs::mesh(what, mode, path, h.parse()?, n.parse()?),
        _ => Err("see run.sh".into()),
    }
}

/// Which of pentola's pieces parts a part's offset from stampo's, twice each, and where.
fn pieces(path: &str, h: f64) -> Result<(), BoxError> {
    let (g, root) = read(&std::fs::read(path)?)?;
    let mut g = g;
    let bare = Settings::new(h, Settings::DEFAULT_BAND)?;
    let top = g.add(Node::Offset(Offset::new(root, -0.4)))?;
    let make = |flags| -> Result<Grid<f32>, BoxError> {
        q39b::set(flags);
        let made = evaluate(&g, top, &bare);
        q39b::set(0);
        Ok(made?.grid)
    };
    let ours = make(0)?;
    for (name, flags) in [
        ("stampo again", 0),
        ("its search", q39b::NEAR),
        ("its Dual Contouring", DC),
        ("both", q39b::NEAR | DC),
        ("all", ALL),
        ("all again", ALL),
    ] {
        let made = make(flags)?;
        println!("RESULT pieces {} h {h}, {name}: {}", stem(path), differ(&ours, &made, h)?);
        let t = ours.topology();
        let mut far = Vec::new();
        for n in t.leaf_numbers() {
            for (v, x) in t.leaf_voxels(n)?.zip(ours.field().leaf(t, n)?) {
                let y = made.value_at(v)?;
                if (x - y).abs() > 1e-3 {
                    far.push(((x - y).abs(), v, *x, y));
                }
            }
        }
        far.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (d, v, x, y) in far.iter().take(4) {
            println!("   {v:?}: {x:.4} and {y:.4}, {d:.4} apart");
        }
    }
    let sdf = evaluate(&g, root, &settings(h)?)?;
    let set = set_of(&sdf)?;
    let bare = Contour::new().with_repair(false);
    let a = stampo::q39b::unrepaired(&sdf)?;
    let b = dual_contour_with(set, &sdf.meta, &bare)?;
    let far =
        a.vertices.iter().zip(&b.vertices).map(|(p, q)| apart(*p, *q) / h).fold(0.0, f64::max);
    let other = a.triangles.iter().zip(&b.triangles).filter(|(p, q)| p != q).count();
    println!(
        "RESULT pieces {} unrepaired: {} and {} vertices, {far:.2e} voxels apart; {other} of {} triangles other",
        stem(path),
        a.vertices.len(),
        b.vertices.len(),
        a.triangles.len()
    );
    for (k, (p, q)) in a.triangles.chunks(2).zip(b.triangles.chunks(2)).enumerate() {
        if p != q {
            let place = p[0].map(|i| a.vertices[i as usize].map(|x| (x / h * 1e3).round() / 1e3));
            println!("   quad {k}: {p:?} and {q:?} at {place:?}");
        }
    }
    Ok(())
}

/// The distance from `p` to a triangle by its edges and its plane, no region told apart: the
/// reference both searches are held to.
fn to_triangle(p: [f64; 3], t: [[f64; 3]; 3]) -> f64 {
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
    };
    let mut least = f64::INFINITY;
    for k in 0..3 {
        let (a, b) = (t[k], t[(k + 1) % 3]);
        let e = sub(b, a);
        let s = dot(e, e);
        let u = if s > 0.0 { (dot(sub(p, a), e) / s).clamp(0.0, 1.0) } else { 0.0 };
        least = least.min(apart(p, [0, 1, 2].map(|i| a[i] + u * e[i])));
    }
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    let area = dot(n, n);
    let inside = |k: usize| dot(cross(sub(t[(k + 1) % 3], t[k]), sub(p, t[k])), n) >= 0.0;
    if area > 0.0 && (0..3).all(inside) {
        least = least.min(dot(sub(p, t[0]), n).abs() / area.sqrt());
    }
    least
}

/// Both searches over a part's unrepaired mesh, at every `step`th voxel of its leaves,
/// against every triangle in turn.
fn brute(path: &str, h: f64, step: usize) -> Result<(), BoxError> {
    let (g, root) = read(&std::fs::read(path)?)?;
    let sdf = evaluate(&g, root, &settings(h)?)?;
    let mesh = stampo::q39b::unrepaired(&sdf)?;
    let of = |t: &[u32; 3]| t.map(|i| mesh.vertices[i as usize]);
    let theirs = pentola::nearest::Nearest::new(&stampo::q39b::colino::mesh::Mesh::new(
        mesh.vertices.clone(),
        mesh.triangles.clone(),
    ))?;
    let ours = stampo::q39b::Search::new(mesh.clone(), h);
    let t = sdf.grid.topology();
    let mut points = Vec::new();
    for n in t.leaf_numbers() {
        points.extend(t.leaf_voxels(n)?.map(|v| v.map(|x| (f64::from(x) + 0.5) * h)));
    }
    let points: Vec<_> = points.into_iter().step_by(step).collect();
    let each = points.len().div_ceil(8);
    // Per search: points off by over 1e-9 voxel too far, too near, the most too far.
    let tallies: Vec<[(usize, usize, f64); 2]> = std::thread::scope(|scope| {
        let threads: Vec<_> = points
            .chunks(each)
            .map(|some| {
                let (ours, theirs, mesh, of) = (&ours, &theirs, &mesh, &of);
                scope.spawn(move || {
                    let mut out = [(0, 0, 0.0_f64); 2];
                    for p in some {
                        let true_one = mesh.triangles.iter().map(|t| to_triangle(*p, of(t)));
                        let true_one = true_one.fold(f64::INFINITY, f64::min);
                        let d = [
                            ours.within(*p, 1e3 * h),
                            theirs.nearest(*p).map_or(f64::INFINITY, |f| f.distance),
                        ];
                        for (o, d) in out.iter_mut().zip(d) {
                            let off = (d - true_one) / h;
                            o.0 += usize::from(off > 1e-9);
                            o.1 += usize::from(off < -1e-9);
                            o.2 = o.2.max(off.abs());
                        }
                    }
                    out
                })
            })
            .collect();
        threads.into_iter().filter_map(|t| t.join().ok()).collect()
    });
    for (k, name) in ["stampo's", "pentola's"].into_iter().enumerate() {
        let far: usize = tallies.iter().map(|t| t[k].0).sum();
        let near: usize = tallies.iter().map(|t| t[k].1).sum();
        let most = tallies.iter().map(|t| t[k].2).fold(0.0, f64::max);
        println!(
            "RESULT brute {} h {h}, {name} search: too far at {far} and too near at {near} of {} points, at most {most:.3e} voxels",
            stem(path),
            points.len()
        );
    }
    Ok(())
}

/// A part's own Hermite data by stampo's search against pentola's: the crossings whose
/// normals part, and how far each solid's grid lies from the other's.
fn ties(path: &str, h: f64) -> Result<(), BoxError> {
    let (g, root) = read(&std::fs::read(path)?)?;
    let make = |flags| -> Result<Sdf, BoxError> {
        q39b::set(flags);
        let made = evaluate(&g, root, &settings(h)?);
        q39b::set(0);
        Ok(made?)
    };
    let near = q39b::NEAR | std::env::var("AT_CAP").map_or(0, |_| q39b::AT_CAP);
    let (a, b) = (make(0)?, make(near)?);
    println!("RESULT ties {} h {h}, the grids: {}", stem(path), differ(&a.grid, &b.grid, h)?);
    let (s, u) = (set_of(&a)?, set_of(&b)?);
    let t = s.topology();
    let (mut count, mut other, mut most) = (0, 0, 0.0_f64);
    let mut shown = 0;
    for l in t.leaf_numbers() {
        for (k, axis) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(l)?.enumerate() {
                let (Some(c), Some(d)) =
                    (s.crossings().get(l, axis, i), u.crossings().get(l, axis, i))
                else {
                    continue;
                };
                count += 1;
                let dot: f64 =
                    (0..3).map(|j| f64::from(c.normal[j]) * f64::from(d.normal[j])).sum();
                let angle = dot.clamp(-1.0, 1.0).acos();
                if angle > 1e-3 {
                    other += 1;
                    if shown < 12 {
                        shown += 1;
                        println!(
                            "   {v:?} axis {k}: fractions {:.4} {:.4}, normals {:.3?} and {:.3?}",
                            c.fraction, d.fraction, c.normal, d.normal
                        );
                    }
                }
                most = most.max(angle);
            }
        }
    }
    println!(
        "RESULT ties {} h {h}: {other} of {count} normals over 1e-3 rad apart, at most {most:.3} rad",
        stem(path)
    );
    Ok(())
}
