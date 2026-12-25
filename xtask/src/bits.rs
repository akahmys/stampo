//! A grid's and Hermite data's bits, written and compared, so that a change claimed to
//! keep them, a refactoring's among them (PLANNING.md §7), is shown to: each tree's own
//! `xtask` writes the records of one graph, and `compare` reads the two files.
//!
//! `bits graph CASE SIZE FILE` writes a probe case's graph (`boundary.rs`) in the canonical
//! format; `bits write GRAPH VOXEL [h] FILE` evaluates a canonical graph at that voxel size,
//! `h` asking for Hermite data, and writes one record a line: `B` the background, `L` a
//! leaf's origin and its 512 values, `T` a tile's origin, level and value, `S` a Hermite
//! leaf's origin and its signs, `C` a crossing's leaf, axis and place, its fraction, its
//! normal and its group's name, quoted and escaped as Rust's `{:?}` writes it, every
//! number its bits in hex. `bits compare FILE FILE`
//! fails when a record is in one file alone or a field differs, naming the first, and else
//! says how many leaves, tiles and crossings the records hold, so that a graph holding none
//! of a kind is seen to compare none.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use stampo::brodo::tree::Axis;
use stampo::{Sdf, Settings, evaluate};
use stampo_param::{Graph, Unit, canonical, read};

use crate::boundary;

/// How many differing records `compare` names.
const NAMED: usize = 5;

/// Runs `bits …`: the line to print, or what went wrong, a difference among it.
pub fn run(args: &[String]) -> Result<String, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["graph", case, size, file] => graph(case, size, file),
        ["write", graph, voxel, file] => write(graph, voxel, false, file),
        ["write", graph, voxel, "h", file] => write(graph, voxel, true, file),
        ["compare", a, b] => compare(&text(a)?, &text(b)?),
        _ => {
            Err("bits graph CASE SIZE FILE | write GRAPH VOXEL [h] FILE | compare FILE FILE"
                .to_owned())
        }
    }
}

fn text(file: &str) -> Result<String, String> {
    std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))
}

fn graph(case: &str, size: &str, file: &str) -> Result<String, String> {
    let size: u32 = size.parse().map_err(|e| format!("SIZE {size}: {e}"))?;
    let mut g = Graph::new(Unit::Millimetre);
    let (root, voxel) = boundary::shape(&mut g, case, size).map_err(|e| e.to_string())?;
    let bytes = canonical(&g, root).map_err(|e| e.to_string())?;
    std::fs::write(file, bytes).map_err(|e| format!("{file}: {e}"))?;
    Ok(format!("RESULT graph {case} {size} written, its voxel {voxel}"))
}

fn write(graph: &str, voxel: &str, hermite: bool, file: &str) -> Result<String, String> {
    let bytes = std::fs::read(graph).map_err(|e| format!("{graph}: {e}"))?;
    let (g, root) = read(&bytes).map_err(|e| format!("{graph}: {e}"))?;
    let voxel: f64 = voxel.parse().map_err(|e| format!("VOXEL {voxel}: {e}"))?;
    let mut settings = Settings::new(voxel, Settings::DEFAULT_BAND).map_err(|e| e.to_string())?;
    if hermite {
        settings =
            settings.with_hermite(Settings::DEFAULT_HERMITE_STEPS).map_err(|e| e.to_string())?;
    }
    let sdf = evaluate(&g, root, &settings).map_err(|e| e.to_string())?;
    let (text, counts) = records(&sdf).map_err(|e| e.to_string())?;
    std::fs::write(file, text).map_err(|e| format!("{file}: {e}"))?;
    Ok(format!("RESULT written {counts}"))
}

/// The records of `sdf`, and how many of each kind.
fn records(sdf: &Sdf) -> Result<(String, String), Box<dyn std::error::Error>> {
    let mut out = String::new();
    let (t, field) = (sdf.grid.topology(), sdf.grid.field());
    writeln!(out, "B {:08x}", field.background().to_bits())?;
    let (mut leaves, mut tiles, mut crossings) = (0_usize, 0_usize, 0_usize);
    for n in t.leaf_numbers() {
        let o = t.leaf_origin(n)?;
        write!(out, "L {},{},{}", o[0], o[1], o[2])?;
        for v in field.leaf(t, n)? {
            write!(out, " {:08x}", v.to_bits())?;
        }
        out.push('\n');
        leaves += 1;
    }
    for n in t.tile_numbers() {
        let (level, o) = t.tile(n)?;
        let v = field.tile(t, n)?;
        writeln!(out, "T {},{},{} {level:?} {:08x}", o[0], o[1], o[2], v.to_bits())?;
        tiles += 1;
    }
    if let Some(set) = &sdf.hermite {
        let ht = set.topology();
        let names = set.group_names();
        for n in ht.leaf_numbers() {
            let o = ht.leaf_origin(n)?;
            let signs: String =
                set.signs().leaf(ht, n)?.iter().map(|s| format!("{s:02x}")).collect();
            writeln!(out, "S {},{},{} {signs}", o[0], o[1], o[2])?;
            for (a, axis) in [Axis::X, Axis::Y, Axis::Z].into_iter().enumerate() {
                for place in 0..512_usize {
                    let Some(c) = set.crossings().get(n, axis, place) else { continue };
                    let group = usize::try_from(c.group).ok();
                    let name = group.and_then(|g| names.get(g)).map_or("?", String::as_str);
                    let [nx, ny, nz] = c.normal.map(f32::to_bits);
                    writeln!(
                        out,
                        "C {},{},{} {a} {place} {:08x} {nx:08x} {ny:08x} {nz:08x} {name:?}",
                        o[0],
                        o[1],
                        o[2],
                        c.fraction.to_bits()
                    )?;
                    crossings += 1;
                }
            }
        }
    }
    Ok((out, format!("{leaves} leaves, {tiles} tiles, {crossings} crossings")))
}

/// The records of a file by their key, its kind and place: `C`'s four words, the rest's two.
fn keyed(text: &str) -> Result<BTreeMap<String, Vec<&str>>, String> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        let key_len = match words.first() {
            Some(&"B") => 1,
            Some(&"C") => 4,
            _ => 2,
        };
        let (key, rest) = words.split_at_checked(key_len).ok_or(format!("short line: {line}"))?;
        if map.insert(key.join(" "), rest.to_vec()).is_some() {
            return Err(format!("a record twice: {}", key.join(" ")));
        }
    }
    Ok(map)
}

/// Compares two files' records: the line when every record and field is the same, else
/// what differs.
fn compare(a: &str, b: &str) -> Result<String, String> {
    let (left, right) = (keyed(a)?, keyed(b)?);
    let only_left: Vec<&String> = left.keys().filter(|k| !right.contains_key(*k)).collect();
    let only_right: Vec<&String> = right.keys().filter(|k| !left.contains_key(*k)).collect();
    let mut differing = Vec::new();
    for (key, l) in &left {
        if let Some(r) = right.get(key)
            && l != r
        {
            differing.push(key);
        }
    }
    if only_left.is_empty() && only_right.is_empty() && differing.is_empty() {
        let held = |kind: &str| left.keys().filter(|k| k.starts_with(kind)).count();
        return Ok(format!(
            "RESULT the same: {} records, {} leaves, {} tiles, {} crossings",
            left.len(),
            held("L "),
            held("T "),
            held("C ")
        ));
    }
    let named = |keys: &[&String]| {
        keys.iter().take(NAMED).map(|k| k.as_str()).collect::<Vec<_>>().join("; ")
    };
    Err(format!(
        "{} first only ({}), {} second only ({}), {} differing ({})",
        only_left.len(),
        named(&only_left),
        only_right.len(),
        named(&only_right),
        differing.len(),
        named(&differing)
    ))
}

#[cfg(test)]
mod tests {
    use stampo::brodo::tree::Axis;
    use stampo::{Sdf, Settings, evaluate};
    use stampo_param::primitives::cuboid;
    use stampo_param::{Graph, Node, Transform, Unit};

    use super::{compare, keyed, records};

    type BoxError = Box<dyn std::error::Error>;

    /// A box of 3.3 off the lattice, moved `shift` more along x, with Hermite data at 1.
    fn cube(shift: f64) -> Result<Sdf, BoxError> {
        let mut g = Graph::new(Unit::Millimetre);
        let c = cuboid(&mut g, [3.3, 3.3, 3.3])?;
        let root = g.add(Node::Transform(Transform::new(c).moved([0.17 + shift, 0.23, 0.29])))?;
        let settings = Settings::new(1.0, Settings::DEFAULT_BAND)?
            .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        Ok(evaluate(&g, root, &settings)?)
    }

    #[test]
    fn a_graph_s_records_written_twice_are_the_same() -> Result<(), BoxError> {
        let (a, _) = records(&cube(0.0)?)?;
        let (b, _) = records(&cube(0.0)?)?;
        let line = compare(&a, &b)?;
        assert!(line.starts_with("RESULT the same"), "{line}");
        Ok(())
    }

    /// Records found the same are counted by kind, a kind none holds as zero.
    #[test]
    fn the_same_records_are_counted_by_kind() -> Result<(), BoxError> {
        let text = "B 1\nL 0,0,0 1\nL 8,0,0 1\nT 16,0,0 Lower 1\nS 0,0,0 1\n";
        let want = "RESULT the same: 5 records, 2 leaves, 1 tiles, 0 crossings";
        assert_eq!(compare(text, text)?, want);
        Ok(())
    }

    /// Each leaf, tile and crossing has its record, and a crossing's holds its bits.
    #[test]
    fn the_records_hold_every_leaf_and_crossing_s_bits() -> Result<(), BoxError> {
        let sdf = cube(0.0)?;
        let (text, _) = records(&sdf)?;
        let set = sdf.hermite.as_ref().ok_or("no Hermite data")?;
        let count = |kind: &str| text.lines().filter(|l| l.starts_with(kind)).count();
        assert_eq!(count("L "), sdf.grid.topology().leaf_count());
        assert_eq!(count("S "), set.topology().leaf_count());
        assert_eq!(count("C "), set.crossings().len());
        assert!(count("C ") > 20, "{} crossings", count("C "));
        let (axes, mut checked) = ([Axis::X, Axis::Y, Axis::Z], 0);
        for (key, fields) in keyed(&text)?.into_iter().filter(|(k, _)| k.starts_with("C ")) {
            let words: Vec<&str> = key.split(' ').collect();
            let origin: Vec<i32> = words[1].split(',').map(str::parse).collect::<Result<_, _>>()?;
            let n = set
                .topology()
                .leaf_numbers()
                .find(|&n| set.topology().leaf_origin(n).is_ok_and(|o| o[..] == origin[..]));
            let c = set
                .crossings()
                .get(n.ok_or("no leaf")?, axes[words[2].parse::<usize>()?], words[3].parse()?)
                .ok_or("no crossing")?;
            let want = [c.fraction, c.normal[0], c.normal[1], c.normal[2]].map(f32::to_bits);
            let got: Vec<u32> =
                fields[..4].iter().map(|f| u32::from_str_radix(f, 16)).collect::<Result<_, _>>()?;
            assert_eq!(got, want, "{key}");
            // A group's name, the record's last field, may hold spaces.
            let name = fields[4..].join(" ");
            let want = format!("{:?}", set.group_names()[usize::try_from(c.group)?]);
            assert_eq!(name, want, "{key}");
            checked += 1;
        }
        assert_eq!(checked, set.crossings().len());
        let (t, field) = (sdf.grid.topology(), sdf.grid.field());
        for n in t.leaf_numbers() {
            let o = t.leaf_origin(n)?;
            let key = format!("L {},{},{}", o[0], o[1], o[2]);
            let want: Vec<String> =
                field.leaf(t, n)?.iter().map(|v| format!("{:08x}", v.to_bits())).collect();
            let line = text.lines().find(|l| l.starts_with(&format!("{key} "))).ok_or("no leaf")?;
            let got: Vec<&str> = line.split(' ').skip(2).collect();
            assert!(got == want, "{key}: its values not the leaf's bits");
        }
        Ok(())
    }

    #[test]
    fn a_box_moved_a_thousandth_of_a_voxel_differs() -> Result<(), BoxError> {
        let (a, _) = records(&cube(0.0)?)?;
        let (b, _) = records(&cube(1e-3)?)?;
        let found = compare(&a, &b).err().ok_or("found the same")?;
        assert!(found.starts_with("0 first only (), 0 second only (), "), "{found}");
        Ok(())
    }

    /// One field of one crossing changed, its group's name or a bit of its normal, is named.
    #[test]
    fn one_field_changed_is_named() -> Result<(), BoxError> {
        let (a, _) = records(&cube(0.0)?)?;
        let line = a.lines().find(|l| l.starts_with("C ")).ok_or("no crossing")?;
        let words: Vec<&str> = line.split(' ').collect();
        let key = words[..4].join(" ");
        let mut renamed = words.clone();
        renamed[8] = "zz";
        let flipped = format!("{:08x}", u32::from_str_radix(words[6], 16)? ^ 1);
        let mut bit = words.clone();
        bit[6] = &flipped;
        for changed in [renamed, bit] {
            let b = a.replacen(line, &changed.join(" "), 1);
            let found = compare(&a, &b).err().ok_or("found the same")?;
            assert!(found.ends_with(&format!("1 differing ({key})")), "{found}");
        }
        Ok(())
    }

    /// A record in one file alone is named, either way round.
    #[test]
    fn a_record_left_out_is_named() -> Result<(), BoxError> {
        let (a, _) = records(&cube(0.0)?)?;
        let line = a.lines().find(|l| l.starts_with("C ")).ok_or("no crossing")?;
        let key = line.split(' ').take(4).collect::<Vec<_>>().join(" ");
        let b = a.replacen(&format!("{line}\n"), "", 1);
        let found = compare(&a, &b).err().ok_or("found the same")?;
        assert!(found.starts_with(&format!("1 first only ({key})")), "{found}");
        let found = compare(&b, &a).err().ok_or("found the same")?;
        assert!(found.contains(&format!("1 second only ({key})")), "{found}");
        Ok(())
    }
}
