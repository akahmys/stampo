//! Q36: nested shells' time and bits, at the base commit and with a candidate's patch.
//!
//!     q36-nested-shells time LEVELS [h]     a box of 100 hollowed LEVELS times to 2, h 1,
//!                                           with Hermite data if `h`, as `xtask boundary s2`
//!     q36-nested-shells dump FIXTURE FILE   a fixture's grid and Hermite data, every bit,
//!                                           written to FILE; its figures printed
//!     q36-nested-shells compare FILE FILE   how two dumps differ
//!
//! Built with `counts`, against candidate A's patch, it prints A's counters: the shell steps
//! a walk for a value asked of, and those whose solid's φ it took from the grid.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::Write as _;
use std::io::Write as _;

use stampino::brodo::tree::Axis;
use stampino::{Sdf, Settings, evaluate};
use stampino_param::primitives::cuboid;
use stampino_param::{
    Curve, Extrusion, Graph, Law, MeridionalMap, Node, NodeId, OnMap, Ruled, Shell, Thickening,
    Tpms, TpmsKind, Transform, Union, Unit,
};

type BoxError = Box<dyn Error + Send + Sync>;

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["time", levels] => time(levels.parse()?, false),
        ["time", levels, "h"] => time(levels.parse()?, true),
        ["dump", fixture, file] => dump(fixture, file),
        ["compare", a, b] => compare(a, b),
        _ => Err("time LEVELS [h] | dump FIXTURE FILE | compare FILE FILE".into()),
    }
}

fn counts() -> String {
    #[cfg(feature = "counts")]
    {
        let [asked, taken] = stampino::q36_counts();
        format!("; A's counters: {asked} shell steps asked, {taken} taken from the grid")
    }
    #[cfg(not(feature = "counts"))]
    String::new()
}

/// `xtask boundary s2 LEVELS [h]`'s graph and settings.
fn time(levels: u32, hermite: bool) -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let mut x = cuboid(&mut g, [100.0, 100.0, 100.0])?;
    for _ in 0..levels {
        x = g.add(Node::Shell(Shell::new(x, 2.0)))?;
    }
    let mut settings = Settings::new(1.0, Settings::DEFAULT_BAND)?;
    if hermite {
        settings = settings.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    }
    let sdf = evaluate(&g, x, &settings)?;
    let crossings = sdf.hermite.as_ref().map_or(0, |s| s.crossings().len());
    println!(
        "time {levels}{}: {} leaves, {crossings} crossings{}",
        if hermite { " h" } else { "" },
        sdf.grid.topology().leaf_numbers().count(),
        counts()
    );
    Ok(())
}

fn moved(g: &mut Graph, id: NodeId, by: [f64; 3]) -> Result<NodeId, BoxError> {
    Ok(g.add(Node::Transform(Transform::new(id).moved(by)))?)
}

fn shells(g: &mut Graph, mut x: NodeId, thicknesses: &[f64]) -> Result<NodeId, BoxError> {
    for t in thicknesses {
        x = g.add(Node::Shell(Shell::new(x, *t)))?;
    }
    Ok(x)
}

const LENGTH: f64 = 1.386_294_361_119_890_6;

/// Q25's blade: a ruled strip on a cone's map thickened by `thickness`.
fn blade(g: &mut Graph, thickness: f64) -> Result<NodeId, BoxError> {
    let line = g.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, 0.3 * LENGTH]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = g.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = g.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(g.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = g.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = g.add(Node::Law(Law::constant(thickness)))?;
    Ok(g.add(Node::Thickening(Thickening::new(surface, law, 1.5)))?)
}

const OFF: [f64; 3] = [0.37, 0.21, 0.13];
const OTHER: [f64; 3] = [4.31, 3.17, 2.73];

/// A fixture's graph, root, voxel size and what it is chosen to exercise.
fn fixture(name: &str, g: &mut Graph) -> Result<(NodeId, f64, &'static str), BoxError> {
    Ok(match name {
        "nested" => {
            let c = cuboid(g, [30.0, 30.0, 30.0])?;
            let c = moved(g, c, OFF)?;
            (shells(g, c, &[2.0; 4])?, 0.5, "four levels, each the one before hollowed to 2")
        }
        "seam" => {
            let (a, b) = (cuboid(g, [10.0; 3])?, cuboid(g, [10.0; 3])?);
            let (a, b) = (moved(g, a, OFF)?, moved(g, b, OTHER)?);
            let u = g.add(Node::Union(Union::new(vec![a, b])))?;
            (shells(g, u, &[1.0, 0.5])?, 0.5, "a union's seam hollowed to 1, then to 0.5")
        }
        "blade" => {
            let b = blade(g, 1.6)?;
            (shells(g, b, &[0.5, 0.2])?, 0.5, "a thickening's numerical field, 0.5 then 0.2")
        }
        "thin" => {
            let b = blade(g, 0.6)?;
            (shells(g, b, &[0.2, 0.2])?, 0.25, "walls of 0.2 at h 0.25, within the margin")
        }
        "sheet" => {
            let square = vec![[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]];
            let cube = g.add(Node::Extrusion(Extrusion::new(square, -2.0, 5.0)))?;
            let s = g.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, cube, 4.0, 1.0)))?;
            (shells(g, s, &[0.2, 0.2])?, 0.5, "a gyroid's sheet, its surface meshed, 0.2 twice")
        }
        _ => return Err(format!("no fixture {name}").into()),
    })
}

/// A box of 10 about `centre`'s signed distance.
fn box10(p: [f64; 3], centre: [f64; 3]) -> f64 {
    let q: [f64; 3] = [0, 1, 2].map(|k| (p[k] - centre[k]).abs() - 5.0);
    let out = q.iter().map(|v| v.max(0.0).powi(2)).sum::<f64>().sqrt();
    out + q[0].max(q[1]).max(q[2]).min(0.0)
}

fn dump(name: &str, file: &str) -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let (root, h, what) = fixture(name, &mut g)?;
    let settings = Settings::new(h, Settings::DEFAULT_BAND)?
        .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(&g, root, &settings)?;
    let (text, figures) = records(&sdf, h, name == "seam")?;
    std::fs::File::create(file)?.write_all(text.as_bytes())?;
    println!("dump {name} ({what}), h {h}: {figures}{}", counts());
    Ok(())
}

/// Every bit of the grid and the Hermite data as lines, and the fixture's figures: leaves,
/// crossings, their groups' names counted, and for `seam` the crossings within h of both
/// boxes' surfaces.
fn records(sdf: &Sdf, h: f64, seam: bool) -> Result<(String, String), BoxError> {
    let mut out = String::new();
    let t = sdf.grid.topology();
    for n in t.leaf_numbers() {
        let o = t.leaf_origin(n)?;
        write!(out, "L {},{},{}", o[0], o[1], o[2])?;
        for v in sdf.grid.field().leaf(t, n)? {
            write!(out, " {:08x}", v.to_bits())?;
        }
        out.push('\n');
    }
    for n in t.tile_numbers() {
        let (level, o) = t.tile(n)?;
        let v = sdf.grid.field().tile(t, n)?;
        writeln!(out, "T {},{},{} {level:?} {:08x}", o[0], o[1], o[2], v.to_bits())?;
    }
    let set = sdf.hermite.as_ref().ok_or("no Hermite data")?;
    let ht = set.topology();
    let names = set.group_names();
    let mut groups: BTreeMap<&str, usize> = BTreeMap::new();
    let mut at_seam = 0;
    for n in ht.leaf_numbers() {
        let o = ht.leaf_origin(n)?;
        let signs: String = set.signs().leaf(ht, n)?.iter().map(|s| char::from(b'0' + s)).collect();
        writeln!(out, "S {},{},{} {signs}", o[0], o[1], o[2])?;
        for (a, axis) in [Axis::X, Axis::Y, Axis::Z].into_iter().enumerate() {
            for place in 0..512_usize {
                let Some(c) = set.crossings().get(n, axis, place) else { continue };
                let name = names.get(c.group as usize).map_or("?", String::as_str);
                *groups.entry(name).or_default() += 1;
                let [x, y, z] = [place % 8, (place / 8) % 8, place / 64];
                let mut p = [0, 1, 2]
                    .map(|k| f64::from(o[k] + i32::try_from([x, y, z][k]).unwrap_or(0)) * h);
                p[a] += f64::from(c.fraction) * h;
                if box10(p, OFF).abs() < h && box10(p, OTHER).abs() < h {
                    at_seam += 1;
                }
                let [nx, ny, nz] = c.normal.map(f32::to_bits);
                writeln!(
                    out,
                    "C {},{},{} {a} {place} {:08x} {nx:08x} {ny:08x} {nz:08x} {name}",
                    o[0],
                    o[1],
                    o[2],
                    c.fraction.to_bits()
                )?;
            }
        }
    }
    let mut figures = format!(
        "{} leaves, {} crossings, groups {groups:?}",
        t.leaf_numbers().count(),
        set.crossings().len()
    );
    if seam {
        write!(figures, ", {at_seam} crossings within h of both boxes' surfaces")?;
    }
    Ok((out, figures))
}

/// A dump's lines by their key: the kind and place.
fn read(file: &str) -> Result<BTreeMap<String, Vec<String>>, BoxError> {
    let text = std::fs::read_to_string(file)?;
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let words: Vec<String> = line.split(' ').map(str::to_owned).collect();
        let key_len = if words.first().map(String::as_str) == Some("C") { 4 } else { 2 };
        let key = words.get(..key_len).ok_or("short line")?.join(" ");
        map.insert(key, words.get(key_len..).ok_or("short line")?.to_vec());
    }
    Ok(map)
}

fn float(word: &str) -> Result<f64, BoxError> {
    Ok(f64::from(f32::from_bits(u32::from_str_radix(word, 16)?)))
}

/// How two dumps differ: by kind, the records on one side only, those whose bits differ,
/// and the largest difference of their values.
fn compare(a: &str, b: &str) -> Result<(), BoxError> {
    let (left, right) = (read(a)?, read(b)?);
    let mut lines = BTreeMap::new();
    for kind in ["L", "T", "S", "C"] {
        let (mut one_side, mut records, mut differing, mut largest) = (0, 0, 0_usize, 0.0_f64);
        let (mut groups, mut values) = (0, 0);
        for (key, l) in left.range(kind.to_owned()..).take_while(|(k, _)| k.starts_with(kind)) {
            records += 1;
            let Some(r) = right.get(key) else {
                one_side += 1;
                continue;
            };
            for (i, (x, y)) in l.iter().zip(r).enumerate() {
                if x == y {
                    continue;
                }
                differing += 1;
                match kind {
                    "S" => values += x.chars().zip(y.chars()).filter(|(p, q)| p != q).count(),
                    "C" if i == 4 => groups += 1,
                    "T" if i == 0 => {}
                    _ => {
                        values += 1;
                        largest = largest.max((float(x)? - float(y)?).abs());
                    }
                }
            }
        }
        let only_right = right
            .range(kind.to_owned()..)
            .take_while(|(k, _)| k.starts_with(kind))
            .filter(|(k, _)| !left.contains_key(*k))
            .count();
        lines.insert(
            kind,
            format!(
                "{kind}: {records} records, {one_side} on the first side only, {only_right} on \
                 the second only, {differing} fields differing ({values} values, {groups} \
                 groups), largest |Δ| {largest:e}"
            ),
        );
    }
    println!("compare {a} {b}:");
    for line in lines.values() {
        println!("  {line}");
    }
    Ok(())
}
