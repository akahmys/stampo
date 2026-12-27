//! Q47's measurements (REPORT.md): one part to a run, named by the first argument.

mod axis;
mod shapes;

use std::collections::BTreeMap;
use std::hint::black_box;
use std::time::Instant;

use shapes::{Fails, Form, P2, USES, closed, cubic, moved, profiles, solid, stadium, star};
use stampo::brodo::tree::Axis;
use stampo::curve::{Search, orientation, signed_distance};
use stampo::section::{self, BROKEN, FRONT, HEAD, PARITY, Edges, Plane, SEARCHED, SPANS, Section, TYPED};
use stampo::{Sdf, Settings, Unit, evaluate, faces_at, sensitivity};
use stampo_param::*;

pub const MODES: [(&str, u8); 6] = [
    ("today", HEAD),
    ("B", SPANS),
    ("B unpruned", SEARCHED),
    ("C", FRONT),
    ("D", PARITY),
    ("D by type", TYPED),
];

fn main() -> Result<(), Fails> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["bits", how] => bits(how),
        ["parts", ref files @ ..] => parts(files),
        ["exact"] => exact(),
        ["points"] => points(),
        ["corners"] => corners(),
        ["knots"] => axis::knots(),
        ["cost", "point"] => cost_point(),
        ["cost", "solid", n] => cost_solid(n.parse()?),
        ["cost", "curve"] => cost_curve(),
        ["axis"] => axis::run(),
        ["pole"] => axis::pole(),
        ["crossing"] => crossing(),
        ["lattice"] => lattice(),
        _ => Err("no such part".into()),
    }
}

pub fn settings(voxel: f64) -> Result<Settings, Fails> {
    Ok(Settings::new(voxel, Settings::DEFAULT_BAND)?
        .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?)
}

/// A crossing: its fraction, its normal and its name.
type Cross = (f32, [f32; 3], String);

/// A grid's and its Hermite data's records, by place.
struct Records {
    values: BTreeMap<([i32; 3], usize), f32>,
    tiles: BTreeMap<String, u32>,
    crossings: BTreeMap<([i32; 3], usize, usize), Cross>,
}

fn records(sdf: &Sdf) -> Result<Records, Fails> {
    let (t, f) = (sdf.grid.topology(), sdf.grid.field());
    let mut out = Records {
        values: BTreeMap::new(),
        tiles: BTreeMap::new(),
        crossings: BTreeMap::new(),
    };
    for n in t.leaf_numbers() {
        let o = t.leaf_origin(n)?;
        for (i, v) in f.leaf(t, n)?.iter().enumerate() {
            out.values.insert((o, i), *v);
        }
    }
    for n in t.tile_numbers() {
        let (level, o) = t.tile(n)?;
        out.tiles.insert(format!("{level:?} {o:?}"), f.tile(t, n)?.to_bits());
    }
    let set = sdf.hermite.as_ref().ok_or("no Hermite data")?;
    let (ht, names) = (set.topology(), set.group_names());
    for n in ht.leaf_numbers() {
        let o = ht.leaf_origin(n)?;
        for (a, axis) in [Axis::X, Axis::Y, Axis::Z].into_iter().enumerate() {
            for place in 0..512 {
                if let Some(c) = set.crossings().get(n, axis, place) {
                    let name = names[c.group as usize].clone();
                    out.crossings.insert((o, a, place), (c.fraction, c.normal, name));
                }
            }
        }
    }
    Ok(out)
}

/// How two evaluations differ.
#[derive(Default, Clone)]
struct Apart {
    values: usize,
    worst: f32,
    crossings: usize,
    shifted: f32,
    turned: f32,
    renamed: usize,
    shape: usize,
}

fn apart(a: &Records, b: &Records) -> Apart {
    let mut out = Apart::default();
    let missing = |x: usize, y: usize, both: usize| x + y - 2 * both;
    let both = a.values.keys().filter(|k| b.values.contains_key(*k)).count();
    out.shape = missing(a.values.len(), b.values.len(), both) + usize::from(a.tiles != b.tiles);
    let both = a.crossings.keys().filter(|k| b.crossings.contains_key(*k)).count();
    out.shape += missing(a.crossings.len(), b.crossings.len(), both);
    for (k, x) in &a.values {
        if let Some(y) = b.values.get(k)
            && x.to_bits() != y.to_bits()
        {
            out.values += 1;
            out.worst = out.worst.max((x - y).abs());
        }
    }
    for (k, x) in &a.crossings {
        let Some(y) = b.crossings.get(k) else { continue };
        let same = x.0.to_bits() == y.0.to_bits() && x.1.map(f32::to_bits) == y.1.map(f32::to_bits);
        out.crossings += usize::from(!same);
        out.shifted = out.shifted.max((x.0 - y.0).abs());
        let turned = (0..3).map(|i| (x.1[i] - y.1[i]).powi(2)).sum::<f32>().sqrt();
        out.turned = out.turned.max(turned);
        out.renamed += usize::from(x.2 != y.2);
    }
    out
}

impl Apart {
    fn same(&self) -> bool {
        self.values + self.crossings + self.renamed + self.shape == 0
    }
    fn say(&self) -> String {
        if self.same() {
            return "the same".into();
        }
        format!(
            "{} values (worst {:.3e}), {} crossings (shifted {:.3e}, normal {:.3e}), {} names, {} of the shape",
            self.values, self.worst, self.crossings, self.shifted, self.turned, self.renamed, self.shape
        )
    }
}

fn made(g: &Graph, root: NodeId, set: &Settings, mode: u8) -> Result<Records, Fails> {
    section::set(mode);
    let made = evaluate(g, root, set);
    section::set(HEAD);
    records(&made?)
}

/// Triangles and quadrilaterals of whole vertices, as a user types them, with Hermite data
/// at voxels their corners lie on: how many each mechanism refuses for want of a normal.
fn lattice() -> Result<(), Fails> {
    let mut seed = 7_u64;
    let mut whole = |low: f64, wide: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        low + ((seed >> 33) % wide) as f64
    };
    let mut shapes = Vec::new();
    while shapes.len() < 200 {
        let n = 3 + shapes.len() % 2;
        let p: Vec<P2> = (0..n).map(|_| [whole(1.0, 8), whole(-4.0, 9)]).collect();
        let mut g = Graph::new(Unit::Millimetre);
        if g.add(Node::Extrusion(Extrusion::new(p.clone(), 0.0, 2.0))).is_ok() {
            shapes.push(p);
        }
    }
    for voxel in [0.5, 1.0] {
        for turned in [false, true] {
            let how = if turned { "turned" } else { "extruded" };
            for curve in [false, true] {
                let kind = if curve { "polylines" } else { "polygons" };
                let mut line = format!("LATTICE {} {kind} {how} at {voxel}, refused:", shapes.len());
                for (label, mode) in MODES {
                    let (mut none, mut other) = (0, 0);
                    for p in &shapes {
                        let mut g = Graph::new(Unit::Millimetre);
                        let form = if curve {
                            Form::Curve(Curve::polyline(closed(p)))
                        } else {
                            Form::Polygon(p.clone())
                        };
                        let p = form.profile(&mut g)?;
                        let root = g.add(if turned {
                            Node::Revolution(Revolution::of(p))
                        } else {
                            Node::Extrusion(Extrusion::of(p, 0.0, 2.0))
                        })?;
                        section::set(mode);
                        match evaluate(&g, root, &settings(voxel)?) {
                            Err(stampo::EvalError::NoNormal { .. }) => none += 1,
                            Err(_) => other += 1,
                            Ok(_) => {}
                        }
                    }
                    line += &format!(" {label} {none}");
                    if other > 0 {
                        line += &format!(" and {other} otherwise");
                    }
                    line += ";";
                }
                println!("{line}");
            }
        }
    }
    section::set(HEAD);
    Ok(())
}

/// Every profile by one use: today's against itself, B, C and B broken on purpose.
fn bits(how: &str) -> Result<(), Fails> {
    if !USES.contains(&how) {
        return Err("no such use".into());
    }
    let set = settings(0.5)?;
    let mut sums = BTreeMap::<(&str, bool), [usize; 2]>::new();
    for (name, form) in profiles() {
        let mut g = Graph::new(Unit::Millimetre);
        let (body, _, _) = solid(&mut g, &form, how)?;
        let today = made(&g, body, &set, HEAD).map_err(|e| e.to_string());
        match &today {
            Ok(today) => println!(
                "{how} {name}: {} leaves, {} tiles, {} crossings",
                today.values.len() / 512,
                today.tiles.len(),
                today.crossings.len()
            ),
            Err(e) => println!("REFUSED {how} {name}, today: {e}"),
        }
        let others = [
            ("today again", HEAD),
            ("B", SPANS),
            ("C", FRONT),
            ("D", PARITY),
            ("D by type", TYPED),
            ("B broken", BROKEN),
        ];
        for (label, mode) in others {
            let other = made(&g, body, &set, mode).map_err(|e| e.to_string());
            let (same, say) = match (&today, &other) {
                (Ok(today), Ok(other)) => {
                    let a = apart(today, other);
                    (a.same(), a.say())
                }
                (Err(a), Err(b)) => (a == b, format!("refused too: {b}")),
                (Err(_), Ok(_)) => (false, "made, where today's is refused".into()),
                (Ok(_), Err(b)) => (false, format!("REFUSED: {b}")),
            };
            let sum = sums.entry((label, form.is_polygon())).or_default();
            sum[usize::from(!same)] += 1;
            if !same {
                println!("  {label}: {say}");
            }
        }
    }
    for ((label, polygon), [same, differing]) in sums {
        let form = if polygon { "polygons" } else { "curves" };
        println!("TOTAL {how}, {form}, {label}: {same} the same, {differing} differing");
    }
    Ok(())
}

/// Whole parts read from their canonical files, each FILE:VOXEL.
fn parts(files: &[&str]) -> Result<(), Fails> {
    for word in files {
        let (file, voxel) = word.rsplit_once(':').ok_or("FILE:VOXEL")?;
        let (g, root) = read(&std::fs::read(file)?)?;
        let set = settings(voxel.parse()?)?;
        let today = made(&g, root, &set, HEAD)?;
        let name = file.rsplit('/').next().unwrap_or(file);
        println!(
            "PART {name} at {voxel}: {} leaves, {} tiles, {} crossings",
            today.values.len() / 512,
            today.tiles.len(),
            today.crossings.len()
        );
        for (label, mode) in [("B", SPANS), ("C", FRONT), ("D", PARITY), ("D by type", TYPED), ("B broken", BROKEN)] {
            match made(&g, root, &set, mode) {
                Ok(other) => println!("  {label}: {}", apart(&today, &other).say()),
                Err(e) => println!("  {label}: REFUSED: {e}"),
            }
        }
    }
    Ok(())
}

/// Points about a curve's reach, a low-discrepancy sequence.
pub fn spread(count: usize, r: f64) -> impl Iterator<Item = P2> {
    (0..count).map(move |k| {
        let k = k as f64 + 0.5;
        [(k * 0.754_877_666_246_693).fract(), (k * 0.569_840_290_998_053_3).fract()]
            .map(|e| r * (2.0 * e - 1.0))
    })
}

/// The distance to a stadium about the origin, worked out apart.
fn stadium_distance(a: f64, r: f64, [x, y]: P2) -> f64 {
    (x.abs() - a).max(0.0).hypot(y) - r
}

/// Each curve's distance by each mechanism against one worked out apart.
fn exact() -> Result<(), Fails> {
    let wide = Search { samples_per_span: 256, max_steps: 400, tolerance: 1e-13 };
    let wider = Search { samples_per_span: 1024, max_steps: 400, tolerance: 1e-13 };
    let form = |name: &str| profiles().into_iter().find(|(n, _)| n == name).map(|(_, f)| f);
    let square = star(4, [0.03, 0.07], 3.0, 1.0);
    let notched = star(10, [0.03, 0.07], 4.0, 0.5);
    let tip = vec![[4.1, 0.07], [-2.3, 1.03], [-2.3, -0.89]];
    let lines = |p: Vec<P2>| {
        let c = Curve::polyline(closed(&p));
        (c, Box::new(move |q: P2| Ok(stampo::sdf::polygon(q, &p))) as Exact)
    };
    let mut cases: Vec<(&str, Curve, Exact)> = Vec::new();
    for (name, p) in [("polyline of 4", square), ("polyline of a star", notched), ("polyline of 17 degrees", tip)] {
        let (c, f) = lines(p);
        cases.push((name, c, f));
    }
    cases.push((
        "circle",
        Curve::circle([0.03, 0.07], 2.9),
        Box::new(|q| Ok((q[0] - 0.03).hypot(q[1] - 0.07) - 2.9)),
    ));
    cases.push((
        "stadium",
        stadium(1.53, 1.61),
        Box::new(|q| Ok(stadium_distance(1.53, 1.61, q))),
    ));
    for name in ["cubic curve", "weighted cubic curve"] {
        let Some(Form::Curve(c)) = form(name) else { return Err("no such curve".into()) };
        let mut g = Graph::new(Unit::Millimetre);
        let id = g.add(Node::Curve(c.clone()))?;
        let turn = orientation(id, &c)?;
        let mut own = 0.0_f64;
        for q in spread(2000, 5.0) {
            let (a, b) = (signed_distance(&c, q, turn, &wide)?, signed_distance(&c, q, turn, &wider)?);
            own = own.max((a - b).abs());
        }
        println!("reference of the {name}: 256 and 1024 samples a span agree within {own:.3e}");
        let d = c.clone();
        cases.push((name, c, Box::new(move |q| Ok(signed_distance(&d, q, turn, &wide)?))));
    }
    for (name, c, reference) in cases {
        let mut g = Graph::new(Unit::Millimetre);
        let id = g.add(Node::Curve(c.clone()))?;
        let turn = orientation(id, &c)?;
        let mut points: Vec<P2> = spread(20_000, 5.0).collect();
        // About each control point, within a thousandth.
        for p in c.points() {
            points.extend(spread(200, 1e-3).map(|e| [p[0] + e[0], p[1] + e[1]]));
        }
        let truth: Vec<f64> = points.iter().map(|q| reference(*q)).collect::<Result<_, _>>()?;
        let mut line = format!("EXACT {name}, {} points:", points.len());
        for (label, mode) in MODES {
            section::set(if mode == HEAD { FRONT } else { mode });
            let s = Section::curve(&c, turn, false)?;
            let (mut worst, mut signs) = (0.0_f64, 0);
            for (q, want) in points.iter().zip(&truth) {
                let got = if mode == HEAD {
                    signed_distance(&c, *q, turn, &Search::DEFAULT)?
                } else {
                    s.distance(*q)?
                };
                worst = worst.max((got.abs() - want.abs()).abs());
                signs += usize::from(want.abs() > 1e-9 && (got < 0.0) != (*want < 0.0));
            }
            line += &format!(" {label} {worst:.3e} and {signs} signs;");
        }
        section::set(HEAD);
        println!("{line}");
    }
    Ok(())
}
type Exact = Box<dyn Fn(P2) -> Result<f64, Fails>>;

/// The point's value, name and sensitivity by each mechanism.
fn points() -> Result<(), Fails> {
    let set = Settings::new(0.5, Settings::DEFAULT_BAND)?;
    for how in USES {
        for polygon in [true, false] {
            let mut worst = [[0.0_f64; 2]; 3];
            let (mut names, mut count, mut bits, mut refused) = ([0; 3], 0, [0; 3], 0);
            for (_, form) in profiles().into_iter().filter(|(_, f)| f.is_polygon() == polygon) {
                let mut g = Graph::new(Unit::Millimetre);
                let (body, moved, by) = solid(&mut g, &form, how)?;
                let r = if how == "extruded" || how == "cut" || how == "hollowed" { 5.0 } else { 11.0 };
                let at: Vec<[f64; 3]> =
                    spread(400, r).enumerate().map(|(k, [x, y])| [x, y, -2.9 + 0.015 * k as f64]).collect();
                section::set(HEAD);
                let Ok(named) = faces_at(&g, body, &set, &at) else {
                    println!("  {how}: a form's faces refused today, left out");
                    continue;
                };
                let today = sensitivity(&g, moved, &set, by, &at);
                count += at.len();
                for (i, mode) in [SPANS, FRONT, PARITY].into_iter().enumerate() {
                    section::set(mode);
                    let other = faces_at(&g, body, &set, &at)?;
                    names[i] += named.iter().zip(&other).filter(|(a, b)| a != b).count();
                    let (Ok(today), Ok(now)) = (&today, sensitivity(&g, moved, &set, by, &at)) else {
                        refused += 1;
                        continue;
                    };
                    for (a, b) in today.iter().zip(&now) {
                        worst[i][0] = worst[i][0].max((a.value - b.value).abs());
                        worst[i][1] = worst[i][1].max((a.derivative - b.derivative).abs());
                        bits[i] += usize::from(
                            a.value.to_bits() != b.value.to_bits()
                                || a.derivative.to_bits() != b.derivative.to_bits(),
                        );
                    }
                }
                section::set(HEAD);
            }
            let form = if polygon { "polygons" } else { "curves" };
            for (i, label) in ["B", "C", "D"].into_iter().enumerate() {
                println!(
                    "POINTS {how}, {form}, {label}: of {count}, {} names apart, {} not today's bits, value within {:.3e}, sensitivity within {:.3e}{}",
                    names[i], bits[i], worst[i][0], worst[i][1],
                    if refused > 0 { ", no sensitivity through a shell" } else { "" }
                );
            }
        }
    }
    Ok(())
}

/// Each sensitivity by a move along x against the central difference of the values 1e-4
/// either side, where those either side of the point agree within 1e-3 (elsewhere the
/// distance has a crease): how many are over 1e-2 apart. Then a square's against its
/// closed form.
fn corners() -> Result<(), Fails> {
    let set = Settings::new(0.5, Settings::DEFAULT_BAND)?;
    for how in ["extruded", "turned", "scroll", "swept", "loft", "cut"] {
        let r = if how == "extruded" || how == "cut" { 5.0 } else { 11.0 };
        let at: Vec<[f64; 3]> =
            spread(400, r).enumerate().map(|(k, [x, y])| [x, y, -2.9 + 0.015 * k as f64]).collect();
        let step = 1e-4;
        for (kind, chosen) in [
            ("polygons", ["polygon", "reversed"].as_slice()),
            ("polylines", ["polyline"].as_slice()),
            ("smooth curves", ["curve"].as_slice()),
        ] {
            let mut line = format!("CORNERS {how}, {kind}:");
            for (label, mode) in MODES {
                section::set(mode);
                let (mut count, mut over, mut worst) = (0, 0, 0.0_f64);
                for (name, form) in profiles() {
                    let of_kind = chosen.iter().any(|e| name.ends_with(e));
                    if !of_kind || (kind == "polygons") != form.is_polygon() {
                        continue;
                    }
                    let mut g = Graph::new(Unit::Millimetre);
                    let (_, moved, by) = solid(&mut g, &form, how)?;
                    let aside = |s: f64| at.iter().map(|p| [p[0] - s, p[1], p[2]]).collect::<Vec<_>>();
                    let here = sensitivity(&g, moved, &set, by, &at)?;
                    let on = sensitivity(&g, moved, &set, by, &aside(step))?;
                    let back = sensitivity(&g, moved, &set, by, &aside(-step))?;
                    for ((h, a), b) in here.iter().zip(&on).zip(&back) {
                        let (after, before) = ((a.value - h.value) / step, (h.value - b.value) / step);
                        if (after - before).abs() > 1e-3 {
                            continue;
                        }
                        let d = (h.derivative - 0.5 * (after + before)).abs();
                        count += 1;
                        over += usize::from(d > 1e-2);
                        worst = worst.max(d);
                    }
                }
                line += &format!(" {label} {over} of {count}, worst {worst:.3e};");
            }
            println!("{line}");
        }
    }
    // A square's side moved along x, seen from past its corner (2.11, 1.63).
    let (p, q) = (0.37_f64, [4.0_f64, 5.0_f64]);
    let (dx, dy) = (q[0] - 2.11 - p, q[1] - 1.63);
    let exact = -dx / dx.hypot(dy);
    for (label, mode) in MODES {
        section::set(mode);
        let mut found = Vec::new();
        for (name, form) in profiles() {
            if name == "square polygon" || name == "square polyline" {
                let mut g = Graph::new(Unit::Millimetre);
                let (_, moved, by) = solid(&mut g, &form, "extruded")?;
                let s = sensitivity(&g, moved, &set, by, &[[q[0], q[1], 0.5]])?;
                found.push(format!("{:.6}", s[0].derivative));
            }
        }
        println!("CORNERS past a square's corner, exact {exact:.6}, polygon and polyline {label}: {}", found.join(" "));
    }
    section::set(HEAD);
    Ok(())
}

/// The least seconds of each of `runs`, taken in turn, each round beginning one later, for
/// 10 s in all, 5 rounds at least and 300 at most, after a round not counted.
fn least(runs: &mut [Box<dyn FnMut() -> Result<(), Fails> + '_>]) -> Result<Vec<f64>, Fails> {
    let count = runs.len();
    let mut out = vec![f64::INFINITY; count];
    for run in runs.iter_mut() {
        run()?;
    }
    let start = Instant::now();
    for round in 0..300 {
        if round >= 5 && start.elapsed().as_secs_f64() > 10.0 {
            break;
        }
        for k in 0..count {
            let at = (round + k) % count;
            let t = Instant::now();
            runs[at]()?;
            out[at] = out[at].min(t.elapsed().as_secs_f64());
        }
    }
    Ok(out)
}

fn ratios(label: &str, times: &[f64], per: f64) {
    let base = times[0];
    let rest: Vec<String> = ["today", "today again", "B", "B unpruned", "C", "D", "D by type"]
        .iter()
        .zip(times)
        .map(|(l, t)| format!("{l} {:.4} us ({:.3})", t / per * 1e6, t / base))
        .collect();
    println!("{label}: {}", rest.join(", "));
}

/// One thread's cost of a point's distance, today's, today's again and each mode's.
fn cost_point() -> Result<(), Fails> {
    for n in [4_usize, 64, 1024, 99_990] {
        let p = star(n, [0.03, 0.07], 3.0, 0.9);
        let count = (8_000_000 / n.max(16)).max(40);
        let at: Vec<P2> = spread(count, 4.0).collect();
        let mut made = Vec::new();
        for mode in [SPANS, SEARCHED, FRONT, PARITY] {
            section::set(mode);
            made.push(Section::polygon(&p, false));
        }
        let today = || -> Box<dyn FnMut() -> Result<(), Fails>> {
            Box::new(|| {
                for q in &at {
                    black_box(stampo::sdf::polygon(black_box(*q), &p));
                }
                Ok(())
            })
        };
        let mut runs = vec![today(), today()];
        for s in &made {
            let at = &at;
            runs.push(Box::new(move || {
                for q in at {
                    black_box(s.distance(black_box(*q))?);
                }
                Ok(())
            }));
        }
        let typed = Edges::<false>(&p);
        let at = &at;
        runs.push(Box::new(move || {
            for q in at {
                black_box(typed.distance(black_box(*q))?);
            }
            Ok(())
        }));
        let times = least(&mut runs)?;
        ratios(&format!("COST a point, a polygon of {n}"), &times, count as f64);
    }
    section::set(HEAD);
    Ok(())
}

fn curves(n: usize) -> Vec<(String, Curve)> {
    vec![
        (format!("a polyline of {n}"), Curve::polyline(closed(&star(n, [0.03, 0.07], 3.0, 0.9)))),
        (format!("a cubic of {n} spans"), cubic(n, 3.0)),
    ]
}

/// The same of curves.
fn cost_curve() -> Result<(), Fails> {
    let mut cases = vec![
        ("a circle of 4 spans".to_owned(), Curve::circle([0.03, 0.07], 2.9)),
        ("a stadium of 6 spans".to_owned(), moved(&stadium(1.53, 1.61), 1.0, [0.03, 0.07])),
    ];
    for n in [4, 64, 1024] {
        cases.extend(curves(n));
    }
    for (name, c) in cases {
        let mut g = Graph::new(Unit::Millimetre);
        let id = g.add(Node::Curve(c.clone()))?;
        let turn = orientation(id, &c)?;
        let spans = c.knots().windows(2).filter(|w| w[0] < w[1]).count();
        let count = (8_000 / spans).max(30);
        let at: Vec<P2> = spread(count, 4.0).collect();
        let mut made = Vec::new();
        for mode in [SPANS, SEARCHED, FRONT, PARITY] {
            section::set(mode);
            made.push(Section::curve(&c, turn, false)?);
        }
        let today = || -> Box<dyn FnMut() -> Result<(), Fails>> {
            Box::new(|| {
                for q in &at {
                    black_box(signed_distance(&c, black_box(*q), turn, &Search::DEFAULT)?);
                }
                Ok(())
            })
        };
        let mut runs = vec![today(), today()];
        for s in &made {
            let at = &at;
            runs.push(Box::new(move || {
                for q in at {
                    black_box(s.distance(black_box(*q))?);
                }
                Ok(())
            }));
        }
        let times = least(&mut runs)?;
        ratios(&format!("COST a point, {name}"), &times, count as f64);
    }
    section::set(HEAD);
    Ok(())
}

/// Whole solids of `n` vertices or spans, the SDF alone at 0.1.
fn cost_solid(n: usize) -> Result<(), Fails> {
    let set = Settings::new(if n > 10_000 { 0.5 } else { 0.1 }, Settings::DEFAULT_BAND)?;
    let polygon = Form::Polygon(star(n, [0.03, 0.07], 3.0, 0.9));
    let mut forms = vec![(format!("a polygon of {n}"), polygon)];
    if n <= 64 {
        forms.extend(curves(n).into_iter().map(|(l, c)| (l, Form::Curve(c))));
    }
    for (name, form) in forms {
        for how in ["extruded", "turned", "swept", "loft"] {
            if n > 64 && (how == "swept" || how == "loft") {
                continue;
            }
            let set = if how == "extruded" || how == "turned" { set } else { Settings::new(0.5, 3)? };
            let mut g = Graph::new(Unit::Millimetre);
            let (body, _, _) = solid(&mut g, &form, how)?;
            let g = &g;
            let run = |mode: u8| -> Box<dyn FnMut() -> Result<(), Fails> + '_> {
                Box::new(move || {
                    section::set(mode);
                    black_box(evaluate(g, body, &set)?);
                    Ok(())
                })
            };
            let mut runs =
                [HEAD, HEAD, SPANS, SEARCHED, FRONT, PARITY, TYPED].map(run).into_iter().collect::<Vec<_>>();
            let times = least(&mut runs)?;
            ratios(&format!("COST {how}, {name}"), &times, 1.0);
        }
    }
    section::set(HEAD);
    Ok(())
}

/// The check of a curve's crossing where its turn is taken, against a polygon's when added.
fn crossing() -> Result<(), Fails> {
    for n in [1000_usize, 10_000, 99_990] {
        let p = star(n, [0.03, 0.07], 3.0, 1.0);
        let t = Instant::now();
        Graph::new(Unit::Millimetre).add(Node::Extrusion(Extrusion::new(p.clone(), 0.0, 1.0)))?;
        println!("CROSSING a polygon of {n}, its whole check: {:.4} s", t.elapsed().as_secs_f64());
        for degree in [1_usize, 3, 25] {
            let spans = n - degree;
            let ring = star(spans + degree - 1, [0.03, 0.07], 3.0, 1.0);
            let mut knots = vec![0.0; degree + 1];
            knots.extend((1..spans).map(|k| k as f64));
            knots.extend(vec![spans as f64; degree + 1]);
            let c = Curve::new(degree as u32, knots, closed(&ring), vec![1.0; spans + degree]);
            let mut g = Graph::new(Unit::Millimetre);
            let t = Instant::now();
            let id = g.add(Node::Curve(c.clone()))?;
            let added = t.elapsed().as_secs_f64();
            let t = Instant::now();
            let turn = orientation(id, &c)?;
            println!(
                "CROSSING a curve of degree {degree}, {spans} spans: added in {added:.4} s, its turn and crossing {:.4} s, turn {turn}",
                t.elapsed().as_secs_f64()
            );
        }
    }
    Ok(())
}
