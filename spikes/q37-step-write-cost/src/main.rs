//! Q37: what a fitted B-rep costs to write as STEP, and which count of its faces predicts
//! that cost before it is built.
//!
//!     q37-step-write-cost build CASE N   builds the B-rep alone
//!     q37-step-write-cost write CASE N   builds it and writes its STEP text
//!     q37-step-write-cost count CASE N   builds, writes, and prints the counts
//!
//! `build` and `write` are timed from outside, by `timed.py` (`run.sh`); `count` is not timed,
//! its parsing of the file being no part of a write. The counts, from the STEP text: the
//! faces; the B-spline surfaces (S); their control points (P); their knot cells, (distinct u
//! knots − 1) × (distinct v knots − 1), summed (C); the oriented edges bounding the faces
//! on a B-spline surface (E); and the SHA-256 of the text.

use std::collections::HashMap;
use std::error::Error;
use std::f64::consts::PI;

use sha2::{Digest, Sha256};
use stampino::Unit;
use stampino_brep::{Brep, BrepError};
use stampino_param::{
    CircularPattern, Curve, Curve3d, Graph, Law, Loft, MeridionalMap, Node, NodeId, OnMap, Profile,
    Representation, Ruled, Scroll, Section, Sweep, Thickening, Value,
};

type BoxError = Box<dyn Error>;

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [mode, file] = &args[..]
        && mode == "fit"
    {
        return fit(&std::fs::read_to_string(file)?);
    }
    let [mode, case, n] = &args[..] else {
        return Err("build|write|count CASE N".into());
    };
    let n: u32 = n.parse()?;
    let (graph, root, what) = fixture(case, n)?;
    let made = brep(&graph, root);
    let b = match made {
        Ok(b) => b,
        Err(e) => {
            println!("RESULT {case} {n} {mode}: refused: {e}");
            return Ok(());
        }
    };
    match mode.as_str() {
        "build" => println!("RESULT {case} {n} build: ok"),
        "dump" => print!("{}", b.step()?),
        "write" => {
            let text = b.step()?;
            println!("RESULT {case} {n} write: ok, {} bytes", text.len());
        }
        "count" => {
            let text = b.step()?;
            let c = counts(&text)?;
            let digest: String =
                Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
            println!(
                "COUNT {case} {n}: {what}; faces {}, S {}, P {}, C {}, E {}, degrees {}, bytes {}, sha256 {}",
                c.faces,
                c.surfaces,
                c.points,
                c.cells,
                c.edges,
                c.degrees,
                text.len(),
                &digest[..16]
            );
        }
        _ => return Err(format!("no mode {mode}").into()),
    }
    Ok(())
}

fn brep(graph: &Graph, root: NodeId) -> Result<Brep, BrepError> {
    match graph.representation(root)? {
        Representation::Brep(shape) => stampino_brep::brep(&shape),
        Representation::SdfOnly(shape) => Err(BrepError::Unsupported { node: shape.node() }),
    }
}

fn gon(n: u32, r: f64) -> Vec<[f64; 2]> {
    (0..n).map(|k| f64::from(k) * 2.0 * PI / f64::from(n)).map(|a| [r * a.cos(), r * a.sin()]).collect()
}

/// A polyline helix of three turns through `n` points, or a bend of 4 points.
fn path(g: &mut Graph, helix: Option<u32>) -> Result<NodeId, BoxError> {
    let c = match helix {
        Some(n) => Curve3d::polyline(
            (0..n)
                .map(|k| {
                    let s = f64::from(k) / f64::from(n - 1);
                    let t = 6.0 * PI * s;
                    [5.0 * t.cos(), 5.0 * t.sin(), 10.0 * s]
                })
                .collect(),
        ),
        None => Curve3d::polyline(vec![
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 4.0],
            [3.0, 0.0, 7.0],
            [7.0, 0.0, 8.0],
        ]),
    };
    Ok(g.add(Node::Curve3d(c))?)
}

/// The plate of `stampino-brep`'s `tests/names.rs`, the rectangle 4.5 × 3 thickened to 1.
fn plate(g: &mut Graph) -> Result<NodeId, BoxError> {
    const LENGTH: f64 = 1.386_294_361_119_890_6;
    let line = g.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, 0.0]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = g.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = g.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(g.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = g.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = g.add(Node::Law(Law::constant(1.0)))?;
    Ok(g.add(Node::Thickening(Thickening::new(surface, law, 1.0)))?)
}

/// The graph of `case` at size `n`, its root, and the property it exercises.
fn fixture(case: &str, n: u32) -> Result<(Graph, NodeId, &'static str), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let (root, what) = match case {
        "w2" => {
            let p = path(&mut g, None)?;
            let r = g.add(Node::Sweep(Sweep::new(Profile::Polygon(gon(n, 1.0)), p, 2.0)))?;
            (r, "an n-gon swept along a bend: many small surfaces")
        }
        "w1" => {
            let p = path(&mut g, Some(n))?;
            let r = g.add(Node::Sweep(Sweep::new(Profile::Polygon(gon(4, 1.0)), p, 2.0)))?;
            (r, "a square swept along a helix of n points: many pieces along")
        }
        "wc" => {
            let p = path(&mut g, Some(n))?;
            let c = g.add(Node::Curve(Curve::circle([0.0, 0.0], 0.7)))?;
            let r = g.add(Node::Sweep(Sweep::new(Profile::Curve(c), p, 2.0)))?;
            (r, "a circle swept along a helix of n points: wide surfaces")
        }
        "l2" => {
            let p = path(&mut g, None)?;
            let s = [0.0, 1.0].map(|at| Section::new(at, Profile::Polygon(gon(n, 1.0))));
            let r = g.add(Node::Loft(Loft::new(p, s.to_vec(), 2.0)))?;
            (r, "two n-gons lofted along a bend: a loft's points along")
        }
        "lc" => {
            let p = path(&mut g, None)?;
            let a = g.add(Node::Curve(Curve::circle([0.0, 0.0], 0.8)))?;
            let b = g.add(Node::Curve(Curve::circle([0.1, 0.0], 1.2)))?;
            let s = vec![Section::new(0.0, Profile::Curve(a)), Section::new(1.0, Profile::Curve(b))];
            let r = g.add(Node::Loft(Loft::new(p, s, 2.5)))?;
            (r, "two circles lofted along a bend: a loft's curve profile")
        }
        "sc" => {
            let laws = [Law::linear(46.0, 54.0), Law::linear(7.0, 12.0)];
            let laws = [g.add(Node::Law(laws[0].clone()))?, g.add(Node::Law(laws[1].clone()))?];
            let angles = [Value::Number(0.0), Value::Number(1.9 * PI)];
            let profile = Profile::Polygon(gon(n, 1.0));
            let r = g.add(Node::Scroll(Scroll::new(profile, laws, 4.0, angles, 1.5)))?;
            (r, "an n-gon scrolled 1.9 pi: a scroll's points along")
        }
        "blade" => (plate(&mut g)?, "a plate thickened: a blade's points"),
        // The heaviest writes the limits admit: copies of a shape, its points counted once
        // and its faces once a copy (`counted`), up to `MAX_SOLIDS` 1024 and `MAX_FACES`.
        "pb" => {
            let one = plate(&mut g)?;
            let r = g.add(Node::CircularPattern(CircularPattern::new(one, n)))?;
            (r, "n blades in a pattern: 42 faces of 3 x 3 a copy, as ADR-0030 measured 1024")
        }
        "pw" => {
            let p = path(&mut g, Some(17))?;
            let c = g.add(Node::Curve(Curve::circle([0.0, 0.0], 0.7)))?;
            let one = g.add(Node::Sweep(Sweep::new(Profile::Curve(c), p, 2.0)))?;
            let r = g.add(Node::CircularPattern(CircularPattern::new(one, n)))?;
            (r, "n circles swept along a helix of 17 points: 66 faces a copy, 992 under MAX_FACES")
        }
        "m1" | "volute" => {
            let part = if case == "m1" { "radial_impeller" } else { "volute" };
            let golden = format!(
                "{}/../../crates/stampino/tests/golden/m1_{part}.json",
                env!("CARGO_MANIFEST_DIR")
            );
            let (graph, root) = stampino_param::read(&std::fs::read(golden)?)?;
            return Ok((graph, root, "M1's part as checked in: the product's own"));
        }
        _ => return Err(format!("no case {case}").into()),
    };
    Ok((g, root, what))
}

#[derive(Default)]
struct Counts {
    faces: usize,
    surfaces: usize,
    points: usize,
    cells: usize,
    edges: usize,
    degrees: String,
}

/// The entities of a STEP text by their number: `#12=...;` read up to its `;`.
fn entities(text: &str) -> HashMap<usize, String> {
    let data = text.split("DATA;").nth(1).unwrap_or("");
    let mut out = HashMap::new();
    for item in data.split(";\n") {
        let item = item.trim();
        let Some(rest) = item.strip_prefix('#') else { continue };
        let Some((id, body)) = rest.split_once('=') else { continue };
        if let Ok(id) = id.trim().parse() {
            out.insert(id, body.replace('\n', "").trim().to_owned());
        }
    }
    out
}

/// The `#n` references of an entity's text, in order.
fn refs(body: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(at) = rest.find('#') {
        rest = &rest[at + 1..];
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if let Ok(n) = digits.parse() {
            out.push(n);
        }
    }
    out
}

/// The top-level parenthesised lists of `body` after its first `(`, as text.
fn lists(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0_i32, 0);
    for (i, ch) in body.char_indices() {
        match ch {
            '(' => {
                depth += 1;
                if depth == 2 {
                    start = i;
                }
            }
            ')' => {
                if depth == 2 {
                    out.push(body[start..=i].to_owned());
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    out
}

/// A B-spline surface's degrees, control points and knot cells, from its entity's text.
fn surface(body: &str) -> Option<(String, usize, usize)> {
    // Only the simple form is written by every fixture (checked by `dump`, 2026-12-03):
    // ('', du, dv, ((points)...), form, flags ×3, (u mults), (v mults), (u knots), (v knots), spec)
    let args = body.strip_prefix("B_SPLINE_SURFACE_WITH_KNOTS")?;
    let mut words = args.trim_start_matches('(').split(',');
    words.next()?;
    let (du, dv) = (words.next()?.trim().to_owned(), words.next()?.trim().to_owned());
    let parts = lists(args);
    let [grid, _, _, ku, kv] = &parts[..] else { return None };
    let count = |s: &String| s.trim_matches(|c| c == '(' || c == ')').split(',').count();
    Some((format!("{du}x{dv}"), refs(grid).len(), (count(ku) - 1) * (count(kv) - 1)))
}

fn counts(text: &str) -> Result<Counts, BoxError> {
    let map = entities(text);
    let mut c = Counts::default();
    let mut degrees: HashMap<String, usize> = HashMap::new();
    for body in map.values() {
        if !body.starts_with("ADVANCED_FACE(") {
            continue;
        }
        c.faces += 1;
        let r = refs(body);
        let Some(&geometry) = r.last() else { continue };
        let Some(surf) = map.get(&geometry) else { continue };
        let Some((d, points, cells)) = surface(surf) else { continue };
        c.surfaces += 1;
        c.points += points;
        c.cells += cells;
        *degrees.entry(d).or_default() += 1;
        for bound in &r[..r.len() - 1] {
            let Some(b) = map.get(bound) else { continue };
            for lp in refs(b) {
                if let Some(l) = map.get(&lp)
                    && l.starts_with("EDGE_LOOP(")
                {
                    c.edges += refs(l).len();
                }
            }
        }
    }
    let mut d: Vec<_> = degrees.into_iter().collect();
    d.sort();
    c.degrees = d.iter().map(|(k, v)| format!("{k}:{v}")).collect::<Vec<_>>().join(" ");
    Ok(c)
}

/// One fixture's figures read back from `run.sh`'s output: the CPU of `build` and of
/// `write`, and its counts.
struct Row {
    name: String,
    build: f64,
    write: f64,
    s: f64,
    p: f64,
    c: f64,
    e: f64,
    cubic: bool,
    held: bool,
}

/// The fixtures of `run.sh`'s output, in order.
fn rows(text: &str) -> Result<Vec<Row>, BoxError> {
    let mut out: Vec<Row> = Vec::new();
    let mut times: Vec<f64> = Vec::new();
    let mut held = false;
    for line in text.lines() {
        held |= line == "## held out";
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.len() >= 4 && words[1] == "real" && words[3] == "user" {
            times.push(words[2].parse()?);
        }
        if let Some(rest) = line.strip_prefix("COUNT ") {
            let name = rest.split(':').next().ok_or("no name")?.to_owned();
            let field = |key: &str| -> Result<f64, BoxError> {
                let at = rest.find(&format!(" {key} ")).ok_or(format!("no {key}"))?;
                let n: String =
                    rest[at + key.len() + 2..].chars().take_while(char::is_ascii_digit).collect();
                Ok(n.parse()?)
            };
            let [build, write] = times[..] else { return Err(format!("{name}: times").into()) };
            out.push(Row {
                name,
                build,
                write,
                s: field("S")?,
                p: field("P")?,
                c: field("C")?,
                e: field("E")?,
                cubic: rest.contains("degrees 3x3"),
                held,
            });
            times.clear();
        }
    }
    Ok(out)
}

/// The spread of `values`: the largest over the smallest.
fn spread(values: &[f64]) -> f64 {
    let max = values.iter().copied().fold(f64::MIN, f64::max);
    let min = values.iter().copied().fold(f64::MAX, f64::min);
    max / min
}

/// Solves the 3 × 3 system `a x = b` by Cramer's rule.
fn solve(a: [[f64; 3]; 3], b: [f64; 3]) -> [f64; 3] {
    let det = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det(a);
    let mut x = [0.0; 3];
    for (k, xk) in x.iter_mut().enumerate() {
        let mut m = a;
        for r in 0..3 {
            m[r][k] = b[r];
        }
        *xk = det(m) / d;
    }
    x
}

/// The figures REPORT.md quotes, from `run.sh`'s own output.
fn fit(text: &str) -> Result<(), BoxError> {
    let all = rows(text)?;
    let rows: Vec<&Row> = all.iter().filter(|r| !r.held).collect();
    println!("## fit: the write's CPU (write less build), per unit of each count");
    println!(
        "fixture | build CPU | write CPU | write less build | per surface (ms) | per point (us) | per cell (us) | per edge (ms)"
    );
    let mut per = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for r in &rows {
        let w = r.write - r.build;
        let u = [1e3 * w / r.s, 1e6 * w / r.p, 1e6 * w / r.c, 1e3 * w / r.e];
        println!(
            "{} | {:.2} | {:.2} | {:.2} | {:.1} | {:.0} | {:.0} | {:.2}",
            r.name, r.build, r.write, w, u[0], u[1], u[2], u[3]
        );
        for (v, x) in per.iter_mut().zip(u) {
            v.push(x);
        }
    }
    for (name, v) in ["S", "P", "C", "E"].iter().zip(&per) {
        println!("spread of {name}'s cost a unit, largest over smallest: {:.2}", spread(v));
    }
    println!("## growth: each fixture at two sizes, the write's ratio against each count's");
    for pair in rows.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let stem = |n: &str| n.split(' ').next().unwrap_or("").to_owned();
        if stem(&a.name) == stem(&b.name) {
            println!(
                "{} to {}: write {:.2}, S {:.2}, P {:.2}, C {:.2}, E {:.2}",
                a.name,
                b.name,
                (b.write - b.build) / (a.write - a.build),
                b.s / a.s,
                b.p / a.p,
                b.c / a.c,
                b.e / a.e
            );
        }
    }
    // Model: write = a1 · S(degree 1 × 3) + a3 · S(degree 3 × 3) + b · C, by least squares on
    // the relative error, each fixture weighted by 1 / its write.
    let mut m = [[0.0; 3]; 3];
    let mut v = [0.0; 3];
    for r in &rows {
        let w = r.write - r.build;
        let x = [if r.cubic { 0.0 } else { r.s }, if r.cubic { r.s } else { 0.0 }, r.c]
            .map(|x| x / w);
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += x[i] * x[j];
            }
            v[i] += x[i];
        }
    }
    let [a1, a3, b] = solve(m, v);
    println!(
        "## model, fitted after measuring: per surface of degrees 1 x 3 {:.2}, of 3 x 3 {:.2}, per knot cell {:.4} (ms)",
        1e3 * a1,
        1e3 * a3,
        1e3 * b
    );
    let mut ratios = Vec::new();
    for r in &rows {
        let w = r.write - r.build;
        let p = if r.cubic { a3 } else { a1 } * r.s + b * r.c;
        println!("{}: measured {:.2}, modelled {:.2}, ratio {:.2}", r.name, w, p, w / p);
        ratios.push(w / p);
    }
    println!("## held out: fixtures the model was not fitted on");
    for r in all.iter().filter(|r| r.held) {
        let w = r.write - r.build;
        let p = if r.cubic { a3 } else { a1 } * r.s + b * r.c;
        println!(
            "{}: build {:.2}, write {:.2}, measured {:.2}, modelled {:.2}, ratio {:.2}",
            r.name,
            r.build,
            r.write,
            w,
            p,
            w / p
        );
    }
    let worst = ratios.iter().copied().fold(f64::MIN, f64::max);
    println!(
        "model's spread, largest ratio over smallest: {:.2}; largest ratio {:.2}",
        spread(&ratios),
        worst
    );
    println!("in knot cells: a surface of 1 x 3 weighs {:.0}, of 3 x 3 {:.0}", a1 / b, a3 / b);
    for t in [5.0, 30.0, 60.0] {
        println!(
            "a write held to {t:.0} seconds by the model, its largest ratio as margin: {:.0} cells' weight",
            t / (b * worst)
        );
    }
    Ok(())
}
