//! Q2's spike, reading (ROADMAP.md M2, ADR-0018): does truck read STEP that another program
//! wrote, its triangulation closed and its faces' names kept, and how does it meet a broken
//! file?
//!
//! `read`: each file of `target/corpus/` read by truck in a child process, set against
//! OpenCASCADE's reading of it (`target/occt.tsv`, from `check.tcl`). `mutants N`: N files
//! broken from the corpus with a fixed seed, each read the same way, the outcomes counted.
//! `one FILE`: the child's own reading, one line on standard output.

use std::collections::BTreeMap;
use std::io::Read;
use std::panic;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use truck_meshalgo::prelude::{MeshableShape, MeshedShape, OptimizingFilter, PolygonMesh};

const LIMIT: Duration = Duration::from_secs(10);

/// Directed edges of a triangulation without their reverse, and those more than once.
fn holes(mesh: &PolygonMesh) -> (usize, usize) {
    let mut count: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for face in mesh.face_iter() {
        for k in 0..face.len() {
            let (a, b) = (face[k].pos, face[(k + 1) % face.len()].pos);
            if a != b {
                *count.entry((a, b)).or_default() += 1;
            }
        }
    }
    let unmatched = count.keys().filter(|(a, b)| !count.contains_key(&(*b, *a))).count();
    (unmatched, count.values().filter(|n| **n > 1).count())
}

/// The faces each CLOSED_SHELL or OPEN_SHELL lists, and each face's name, read from the
/// text itself: truck's reading keeps no name.
fn listed(step: &str) -> (Vec<Vec<u64>>, BTreeMap<u64, String>) {
    let mut shells = Vec::new();
    let mut names = BTreeMap::new();
    for record in step.split(';') {
        let record = record.trim();
        let Some((id, body)) = record.strip_prefix('#').and_then(|r| r.split_once('=')) else {
            continue;
        };
        let Ok(id) = id.trim().parse::<u64>() else { continue };
        let body = body.trim();
        if body.starts_with("CLOSED_SHELL") || body.starts_with("OPEN_SHELL") {
            let start = body.find("(#").map_or(body.len(), |i| i + 1);
            let end = body.rfind(')').unwrap_or(body.len()).max(start);
            shells.push(
                body[start..end]
                    .split(',')
                    .filter_map(|w| w.trim().trim_matches(|c| c == '#' || c == ')').parse().ok())
                    .collect(),
            );
        }
        if body.starts_with("ADVANCED_FACE") || body.starts_with("FACE_SURFACE") {
            names.insert(id, body.split('\'').nth(1).unwrap_or("").to_string());
        }
    }
    (shells, names)
}

/// The child's reading of one file: outcome, faces read, faces listed, holes, size, names
/// in the order of the shells' lists, and the first error.
fn one(path: &str) -> String {
    let step = match std::fs::read(path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(e) => return format!("unreadable\t0\t0\t-\t-\t-\t{e}"),
    };
    let (lists, names) = listed(&step);
    let listed_faces: usize = lists.iter().map(Vec::len).sum();
    let named: Vec<&str> = lists
        .iter()
        .flatten()
        .filter_map(|id| names.get(id))
        .map(String::as_str)
        .filter(|n| !n.is_empty())
        .collect();
    let exchange = match ruststep::parser::parse(&step) {
        Ok(e) => e,
        Err(e) => {
            return format!(
                "parse\t0\t{listed_faces}\t-\t-\t-\t{}",
                e.to_string().lines().next().unwrap_or("")
            );
        }
    };
    let Some(data) = exchange.data.first() else {
        return format!("parse\t0\t{listed_faces}\t-\t-\t-\tno data section");
    };
    let table = truck_stepio::r#in::Table::from_data_section(data);
    let (mut read_faces, mut errors, mut mesh) = (0, Vec::new(), PolygonMesh::default());
    for held in table.shell.values() {
        match table.to_compressed_shell(held) {
            Err(e) => errors.push(format!("convert: {e}")),
            Ok(compressed) => {
                read_faces += compressed.faces.len();
                match truck_topology::Shell::extract(compressed) {
                    Err(e) => errors.push(format!("extract: {e}")),
                    Ok(shell) => mesh.merge(shell.triangulation(0.01).to_polygon()),
                }
            }
        }
    }
    mesh.put_together_same_attrs(1e-6);
    let size = if mesh.positions().is_empty() {
        "-".to_string()
    } else {
        let d = mesh.bounding_box().diagonal();
        format!("{:.6} {:.6} {:.6}", d.x, d.y, d.z)
    };
    let outcome = if table.shell.is_empty() {
        "noshell"
    } else if errors.is_empty() {
        "read"
    } else {
        "error"
    };
    format!(
        "{outcome}\t{read_faces}\t{listed_faces}\t{:?}\t{size}\t{}\t{}",
        holes(&mesh),
        named.join("|"),
        errors.first().map(String::as_str).unwrap_or("")
    )
}

/// One file read in a child: its line, how many lines truck wrote to standard error (each
/// a record or a face it skipped), and whether it panicked or ran out of time.
struct Reading {
    line: String,
    skipped: usize,
    how: &'static str,
    seconds: f64,
}

fn child(path: &str) -> Reading {
    let started = Instant::now();
    let me = std::env::current_exe().expect("the spike's own path");
    let mut process = Command::new(me)
        .args(["one", path])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("a child process");
    loop {
        if let Ok(Some(status)) = process.try_wait() {
            let (mut out, mut err) = (String::new(), String::new());
            process.stdout.take().map(|mut s| s.read_to_string(&mut out));
            process.stderr.take().map(|mut s| s.read_to_string(&mut err));
            let panicked = err.contains("panicked at");
            let skipped = err
                .lines()
                .filter(|l| {
                    !l.trim().is_empty() && !l.contains("panicked at") && !l.starts_with("note:")
                })
                .count();
            let how = if panicked {
                "panic"
            } else if !status.success() {
                "crash"
            } else {
                "done"
            };
            // A panic's place, the crate's file and line, without the registry's path.
            let place = |l: &str| {
                l.split("panicked at ").nth(1).map(|p| {
                    p.rsplit("src/index.crates.io-")
                        .next()
                        .unwrap_or(p)
                        .split_once('/')
                        .map_or(p, |(_, rest)| rest)
                        .trim_end_matches(':')
                        .to_string()
                })
            };
            let line = if panicked {
                err.lines().find_map(place).unwrap_or_default()
            } else {
                out.trim().to_string()
            };
            return Reading { line, skipped, how, seconds: started.elapsed().as_secs_f64() };
        }
        if started.elapsed() > LIMIT {
            let _ = process.kill();
            let _ = process.wait();
            return Reading {
                line: String::new(),
                skipped: 0,
                how: "timeout",
                seconds: LIMIT.as_secs_f64(),
            };
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn corpus() -> Vec<String> {
    let mut files: Vec<String> = std::fs::read_dir("target/corpus")
        .expect("target/corpus, from gen.tcl")
        .filter_map(|e| e.ok().map(|e| e.path().display().to_string()))
        .filter(|p| p.ends_with(".stp"))
        .collect();
    files.sort();
    files
}

/// OpenCASCADE's row for each file: valid, solids, faces, volume, size.
fn reference() -> BTreeMap<String, Vec<String>> {
    let text = std::fs::read_to_string("target/occt.tsv").expect("target/occt.tsv, from check.tcl");
    text.lines()
        .skip(1)
        .filter_map(|l| {
            let cells: Vec<String> = l.split('\t').map(String::from).collect();
            Some((cells.first()?.clone(), cells[1..].to_vec()))
        })
        .collect()
}

/// Whether two sizes agree within 1 % in each direction.
fn same_size(truck: &str, occt: &[String]) -> bool {
    let a: Vec<f64> = truck.split(' ').filter_map(|v| v.parse().ok()).collect();
    let b: Vec<f64> = occt.iter().filter_map(|v| v.parse().ok()).collect();
    a.len() == 3
        && b.len() == 3
        && a.iter().zip(&b).all(|(x, y)| (x - y).abs() <= 0.01 * y.abs().max(1e-9))
}

fn read() {
    let occt = reference();
    println!(
        "file\toutcome\tfaces read/listed\tholes\tsize, against OpenCASCADE's\tnames\tskipped\ts\tfirst error"
    );
    for path in corpus() {
        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
        let r = child(&path);
        let cells: Vec<&str> = r.line.split('\t').collect();
        let get = |i: usize| cells.get(i).copied().unwrap_or("");
        let outcome = if r.how == "done" { get(0) } else { r.how };
        let size = match occt.get(&name) {
            Some(row) if get(4) != "-" && !get(4).is_empty() => {
                if same_size(get(4), &row[4..7]) {
                    "same".to_string()
                } else {
                    format!("{} against {} {} {}", get(4), row[4], row[5], row[6])
                }
            }
            _ => "-".to_string(),
        };
        println!(
            "{name}\t{outcome}\t{}/{}\t{}\t{size}\t{}\t{}\t{:.2}\t{}",
            get(1),
            get(2),
            get(3),
            get(5).split('|').filter(|n| !n.is_empty()).count(),
            r.skipped,
            r.seconds,
            if r.how == "panic" { &r.line } else { get(6) }
        );
    }
}

/// A generator of the mutants: xorshift64, seeded.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

const NAMES: [&str; 8] = [
    "OFFSET_SURFACE",
    "PLANE",
    "CIRCLE",
    "B_SPLINE_SURFACE_WITH_KNOTS",
    "EDGE_LOOP",
    "VERTEX_POINT",
    "FACE_BOUND",
    "CARTESIAN_POINT",
];

/// The file broken in one of four ways: bytes changed, an entity renamed, a record
/// removed, or the file cut short.
fn mutate(text: &str, kind: usize, rng: &mut Rng) -> String {
    let data = text.find("DATA;").unwrap_or(0);
    match kind {
        0 => {
            let mut bytes = text.as_bytes().to_vec();
            for _ in 0..1 + rng.below(8) {
                let at = data + rng.below(bytes.len() - data);
                bytes[at] = b"#0123456789,()'.;=EAZ"[rng.below(21)];
            }
            String::from_utf8_lossy(&bytes).into_owned()
        }
        1 | 2 => {
            let records: Vec<&str> = text[data..].split_inclusive(";\n").collect();
            let at = 1 + rng.below(records.len().saturating_sub(2));
            let mut out = text[..data].to_string();
            for (i, r) in records.iter().enumerate() {
                if i != at {
                    out.push_str(r);
                } else if kind == 1 {
                    let name =
                        r.split('=').nth(1).and_then(|b| b.trim().split('(').next()).unwrap_or("");
                    out.push_str(&if name.is_empty() {
                        r.to_string()
                    } else {
                        r.replacen(name, NAMES[rng.below(NAMES.len())], 1)
                    });
                }
            }
            out
        }
        _ => text[..data + rng.below(text.len() - data)].to_string(),
    }
}

fn mutants(n: usize) {
    let files = corpus();
    let mut rng = Rng(0x5eed_0001);
    std::fs::create_dir_all("target/mutants").expect("target/mutants");
    let kinds = ["bytes", "renamed", "removed", "truncated"];
    let mut tally: BTreeMap<(&str, String), usize> = BTreeMap::new();
    let mut slowest = 0.0f64;
    let mut named_errors = (0, 0);
    let mut panics: BTreeMap<String, usize> = BTreeMap::new();
    for i in 0..n {
        let source = &files[rng.below(files.len())];
        let kind = i % 4;
        let text = std::fs::read_to_string(source).expect("a corpus file");
        let path = format!("target/mutants/{i:04}.stp");
        std::fs::write(&path, mutate(&text, kind, &mut rng)).expect("a mutant written");
        let r = child(&path);
        slowest = slowest.max(r.seconds);
        let cells: Vec<&str> = r.line.split('\t').collect();
        let outcome = match r.how {
            "done" => {
                let (read, listed) = (
                    cells.get(1).and_then(|v| v.parse::<usize>().ok()),
                    cells.get(2).and_then(|v| v.parse::<usize>().ok()),
                );
                match (cells[0], read, listed) {
                    ("read", Some(a), Some(b)) if a < b => "read, faces dropped".to_string(),
                    ("read", _, _) if r.skipped > 0 => "read, records skipped".to_string(),
                    (o, _, _) => o.to_string(),
                }
            }
            how => how.to_string(),
        };
        if outcome == "error" || outcome == "parse" {
            named_errors.1 += 1;
            if cells.get(6).is_some_and(|e| e.contains('#')) {
                named_errors.0 += 1;
            }
        }
        if r.how == "panic" {
            *panics.entry(r.line.trim().to_string()).or_default() += 1;
        }
        *tally.entry((kinds[kind], outcome)).or_default() += 1;
    }
    for ((kind, outcome), count) in &tally {
        println!("{kind}\t{outcome}\t{count}");
    }
    for (message, count) in &panics {
        println!("panic\t{count}\t{message}");
    }
    println!(
        "errors naming an entity's #id: {} of {}; slowest {:.2} s",
        named_errors.0, named_errors.1, slowest
    );
}

/// The checks shown to catch what they look for: a face's surface removed from a file, so
/// that its face is dropped while the shell still lists it, read where names are written
/// and where they are not.
fn breaks() {
    std::fs::create_dir_all("target/breaks").expect("target/breaks");
    for source in ["box_fillet", "named"] {
        let text =
            std::fs::read_to_string(format!("target/corpus/{source}.stp")).expect("a corpus file");
        let data = text.find("DATA;").unwrap_or(0);
        let records: Vec<&str> = text[data..].split_inclusive(";\n").collect();
        let gone = records
            .iter()
            .position(|r| r.split('=').nth(1).is_some_and(|b| b.trim().starts_with("PLANE(")))
            .expect("a plane");
        let kept: String =
            records.iter().enumerate().filter(|(i, _)| *i != gone).map(|(_, r)| *r).collect();
        let path = format!("target/breaks/{source}-no-plane.stp");
        std::fs::write(&path, format!("{}{kept}", &text[..data])).expect("a break written");
        let r = child(&path);
        let cells: Vec<&str> = r.line.split('\t').collect();
        let get = |i: usize| cells.get(i).copied().unwrap_or("");
        println!(
            "{source} without its first plane: {} {}, faces read/listed {}/{}, names {}, skipped {}, {}",
            r.how,
            get(0),
            get(1),
            get(2),
            get(5).split('|').filter(|n| !n.is_empty()).count(),
            r.skipped,
            get(6)
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("one") => {
            let path = args.get(2).expect("one FILE");
            let line = panic::catch_unwind(|| one(path));
            match line {
                Ok(l) => println!("{l}"),
                Err(_) => std::process::exit(101),
            }
        }
        Some("breaks") => breaks(),
        Some("mutants") => mutants(args.get(2).and_then(|n| n.parse().ok()).unwrap_or(1000)),
        _ => read(),
    }
}
