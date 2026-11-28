//! Q29d: φ in f64 at given points, and Hermite data's cost, on the fixtures whose profile is
//! M3's curve (`m3_bracket.json` node 9, a circle of radius 2 about (8, 0) in four rational
//! quadratic spans): revolved (`rev`), extruded (`ext`), scrolled half a turn with constant
//! laws (`scroll`), and M3 itself (`m3`, or `m3:N`, its nodes up to N, N the root), each
//! as `name@h@f` moved by f·h along each axis. Built
//! only in the copy patched by `copy.patch`; `Q29D` names the nearest point's search
//! (`stampino::q29b::search_mode`), `Q29B` the procedure.
//!
//! `q29d phi <points>`: each line of `<points>`, `fixture label x y z` with each coordinate
//! as its f64's bits in hexadecimal, printed back with φ's bits and value.
//! `q29d time <h>`: Hermite data of `rev`, `ext` and `scroll` at the voxel `h`, moved off
//! the lattice, each one's crossings counted and digested; timed by the caller.

use std::collections::BTreeMap;

use brodo::tree::Axis;
use stampino::{Settings, evaluate};
use stampino_param::{Graph, Node, NodeId, Transform};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// M3's golden graph's JSON.
fn m3_json() -> Result<serde_json::Value, BoxError> {
    let path = format!(
        "{}/../../crates/stampino/tests/golden/m3_bracket.json",
        env!("CARGO_MANIFEST_DIR")
    );
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

fn hex(x: f64) -> serde_json::Value {
    serde_json::Value::String(format!("0x{:016x}", x.to_bits()))
}

/// The fixture `name`'s graph and root: `base@h@f` is `base` moved by f·h along each axis,
/// as Q29c placed its fixtures.
fn fixture(name: &str) -> Result<(Graph, NodeId), BoxError> {
    let mut parts = name.split('@');
    let base = parts.next().ok_or("no fixture")?;
    let (mut graph, root) = unmoved(base)?;
    match (parts.next(), parts.next()) {
        (Some(h), Some(f)) => {
            let m = f.parse::<f64>()? * h.parse::<f64>()?;
            let root = graph.add(Node::Transform(Transform::new(root).moved([m; 3])))?;
            Ok((graph, root))
        }
        _ => Ok((graph, root)),
    }
}

/// The fixture `name`'s graph and root, unmoved.
fn unmoved(name: &str) -> Result<(Graph, NodeId), BoxError> {
    let m3 = m3_json()?;
    let curve = m3["nodes"][9].clone();
    let law = |a: f64| {
        serde_json::json!({"Law": {"degree": 1,
            "knots": [hex(0.0), hex(0.0), hex(1.0), hex(1.0)],
            "values": [hex(a), hex(a)], "weights": [hex(1.0), hex(1.0)]}})
    };
    let nodes = match name {
        "rev" => serde_json::json!([curve, {"Revolution": {"profile": {"Curve": 0}}}]),
        "ext" => serde_json::json!([curve, {"Extrusion": {"profile": {"Curve": 0},
            "z_min": {"Number": hex(-3.0)}, "z_max": {"Number": hex(3.0)}}}]),
        "scroll" => serde_json::json!([curve, law(0.0), law(1.0), {"Scroll": {
            "profile": {"Curve": 0}, "centre_rho": 1, "scale": 2,
            "centre_z": {"Number": hex(0.0)}, "from": {"Number": hex(0.0)},
            "to": {"Number": hex(std::f64::consts::PI)}, "lipschitz": {"Number": hex(1.0)}}}]),
        "m3" => m3["nodes"].clone(),
        other => {
            let n: usize = other.strip_prefix("m3:").ok_or("no such fixture")?.parse()?;
            let all = m3["nodes"].as_array().ok_or("no nodes")?;
            serde_json::Value::Array(all.get(..=n).ok_or("no such node")?.to_vec())
        }
    };
    let value = serde_json::json!({"format": m3["format"], "unit": m3["unit"], "nodes": nodes});
    Ok(stampino_param::read(&serde_json::to_vec(&value)?)?)
}

fn bits(s: &str) -> Result<f64, BoxError> {
    Ok(f64::from_bits(u64::from_str_radix(s.trim_start_matches("0x"), 16)?))
}

/// φ at each point of the file, fixture by fixture, in the file's order.
fn phi(path: &str) -> Result<(), BoxError> {
    let text = std::fs::read_to_string(path)?;
    let mut by: BTreeMap<String, Vec<(String, [f64; 3])>> = BTreeMap::new();
    let mut order = Vec::new();
    for line in text.lines().filter(|l| !l.is_empty()) {
        let w: Vec<&str> = line.split_whitespace().collect();
        let [f, label, x, y, z] = w[..] else { return Err(format!("bad line {line}").into()) };
        if !by.contains_key(f) {
            order.push(f.to_owned());
        }
        by.entry(f.to_owned()).or_default().push((label.to_owned(), [bits(x)?, bits(y)?, bits(z)?]));
    }
    let settings = Settings::new(0.25, Settings::DEFAULT_BAND)?;
    for f in order {
        let (graph, root) = fixture(&f)?;
        let points = &by[&f];
        let at: Vec<[f64; 3]> = points.iter().map(|(_, p)| *p).collect();
        let values = stampino::q29b::phi_at(&graph, root, &settings, &at)?;
        for ((label, p), v) in points.iter().zip(values) {
            println!("phi {f} {label} {:?} 0x{:016x} {v:e}", p, v.to_bits());
        }
    }
    Ok(())
}

struct Fold(u64);
impl Fold {
    fn eat(&mut self, w: u32) {
        for b in w.to_le_bytes() {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// Hermite data of the three curve fixtures at `h`, moved by Q29a's overlap series'
/// fractions of a voxel.
fn time(h: f64) -> Result<(), BoxError> {
    for name in ["rev", "ext", "scroll"] {
        let (mut graph, root) = fixture(name)?;
        let root = graph
            .add(Node::Transform(Transform::new(root).moved([0.0371 * h, 0.0529 * h, 0.0613 * h])))?;
        let settings =
            Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let set = evaluate(&graph, root, &settings)?.hermite.ok_or("no Hermite data")?;
        let t = set.topology();
        let (mut f, mut crossings) = (Fold(0xcbf2_9ce4_8422_2325), 0_u64);
        for n in t.leaf_numbers() {
            for a in Axis::ALL {
                for (i, v) in t.leaf_voxels(n)?.enumerate() {
                    if let Some(c) = set.crossings().get(n, a, i) {
                        crossings += 1;
                        v.iter().for_each(|x| f.eat(x.cast_unsigned()));
                        f.eat(c.fraction.to_bits());
                        c.normal.iter().for_each(|x| f.eat(x.to_bits()));
                        f.eat(c.group);
                    }
                }
            }
        }
        println!("time {name} h {h}: {} leaves, {crossings} crossings, digest {:016x}", t.leaf_count(), f.0);
    }
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("phi") => phi(args.get(2).ok_or("phi <points>")?),
        Some("time") => time(args.get(2).ok_or("time <h>")?.parse()?),
        _ => Err("q29d phi <points> | q29d time <h>".into()),
    }
}
