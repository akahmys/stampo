//! Q12's spike (ROADMAP.md §3): how an instance placed by a rigid transform is keyed and
//! walked. The walk of `crates/stampino/src/instance.rs` and `crates/stampino-brep/src/
//! instance.rs` is copied here with its key replaced, three ways:
//!
//! - `k0`, today's: the node and the bits of an angle about z, a pattern's copy adding
//!   `stampino::copy_angle`;
//! - `a`: the node, an angle about z and a general 3 × 4 matrix G, the placement G · Rz(α):
//!   a pattern's copy adds to α as today, a transform T makes G · Rz(α) · T the new G and α
//!   zero;
//! - `b`: the node and one 3 × 4 matrix, a pattern's copy multiplying it by Rz(2πk/n), a
//!   transform by T, in the walk's order;
//! - `c`, added once `a` and `b` were measured past the gate's 2 GB: `a`'s placement, its
//!   G kept once in a table and the key holding its number, 32 bits, in its place. Only a
//!   transform adds a row; a pattern's copy adds to α alone. Its instances are `a`'s, one
//!   G one number, so the fixtures print `a`'s alone.
//!
//! stampino has no transform node yet: a union of one operand, repeated as a union takes
//! two at least, named in a table here stands for one.
//!
//!     q12-placement fixtures        every fixture's instances, keys, numbering and rounding
//!     q12-placement limit <k0|a|b|c>  the walk of `uses` over a pattern of 2^22 + 1 copies
//!     q12-placement limit-turned <a|c>  the same, each copy through a transform, so that
//!                                     every copy's G differs, c's table growing a row each
//!
//! Every figure the report quotes is printed here.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::time::Instant;

use stampino::copy_angle;
use stampino_param::{CircularPattern, Cylinder, Graph, Node, NodeId, Union, read};

type Matrix = [[f64; 4]; 3];

const IDENTITY: Matrix = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];

/// `a` · `b`, as affine maps: `b` first. Each entry summed in one order.
fn mul(a: &Matrix, b: &Matrix) -> Matrix {
    let mut c = [[0.0; 4]; 3];
    for i in 0..3 {
        for j in 0..4 {
            let mut s = if j == 3 { a[i][3] } else { 0.0 };
            for k in 0..3 {
                s += a[i][k] * b[k][j];
            }
            c[i][j] = s;
        }
    }
    c
}

/// A turn about z by `angle`, as `stampino`'s `Rotation::about_z` makes it.
fn rz(angle: f64) -> Matrix {
    let (s, c) = angle.sin_cos();
    [[c, -s, 0.0, 0.0], [s, c, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]
}

/// A turn by `angle` about the axis through the origin along `axis`, by Rodrigues' formula.
fn turn(axis: [f64; 3], angle: f64) -> Matrix {
    let n = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    let [x, y, z] = axis.map(|e| e / n);
    let (s, c) = angle.sin_cos();
    let t = 1.0 - c;
    [
        [c + x * x * t, x * y * t - z * s, x * z * t + y * s, 0.0],
        [y * x * t + z * s, c + y * y * t, y * z * t - x * s, 0.0],
        [z * x * t - y * s, z * y * t + x * s, c + z * z * t, 0.0],
    ]
}

fn translate([x, y, z]: [f64; 3]) -> Matrix {
    [[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, y], [0.0, 0.0, 1.0, z]]
}

fn scale(s: f64) -> Matrix {
    [[s, 0.0, 0.0, 0.0], [0.0, s, 0.0, 0.0], [0.0, 0.0, s, 0.0]]
}

fn bits(m: &Matrix) -> [u64; 12] {
    let mut out = [0; 12];
    for (k, e) in m.iter().flatten().enumerate() {
        out[k] = e.to_bits();
    }
    out
}

/// A float's place in the order of all floats, so that a difference of two is their ulps.
fn ordered(x: f64) -> i64 {
    let b = x.to_bits() as i64;
    if b < 0 { i64::MIN - b } else { b }
}

/// One path's placement, kept the three ways at once.
#[derive(Clone, Copy)]
struct Placed {
    angle: f64,
    general: Matrix,
    matrix: Matrix,
    transformed: bool,
}

impl Placed {
    const ROOT: Self =
        Self { angle: 0.0, general: IDENTITY, matrix: IDENTITY, transformed: false };

    fn copy(self, k: u32, count: u32) -> Self {
        let step = rz(TAU * f64::from(k) / f64::from(count));
        Self { angle: copy_angle(self.angle, k, count), matrix: mul(&self.matrix, &step), ..self }
    }

    fn then(self, t: &Matrix) -> Self {
        let general = mul(&mul(&self.general, &rz(self.angle)), t);
        Self { angle: 0.0, general, matrix: mul(&self.matrix, t), transformed: true }
    }

    fn k0(&self) -> u64 {
        self.angle.to_bits()
    }

    fn a(&self) -> (u64, [u64; 12]) {
        (self.angle.to_bits(), bits(&self.general))
    }

    fn b(&self) -> [u64; 12] {
        bits(&self.matrix)
    }
}

/// A graph, its root, the unions that stand for transforms, and how many distinct places
/// its shapes have, worked out by its construction.
struct Fixture {
    name: &'static str,
    graph: Graph,
    root: NodeId,
    transforms: BTreeMap<NodeId, Matrix>,
    exact: Option<usize>,
}

/// Every path from the root to a shape, as `parts` takes them: a union's repeated operand
/// once, a pattern's copies, a composite's root, a difference's and an intersection's both
/// operands, a TPMS's body.
fn paths(f: &Fixture) -> Vec<(NodeId, Placed)> {
    let (mut out, mut stack) = (Vec::new(), vec![(f.root, Placed::ROOT)]);
    while let Some((id, placed)) = stack.pop() {
        match f.graph.get(id).expect("a node") {
            Node::Cylinder(_)
            | Node::Extrusion(_)
            | Node::Revolution(_)
            | Node::Thickening(_)
            | Node::Scroll(_) => out.push((id, placed)),
            Node::Union(union) => {
                if let Some(t) = f.transforms.get(&id) {
                    stack.push((union.operands()[0], placed.then(t)));
                } else {
                    let mut seen = BTreeSet::new();
                    for operand in union.operands() {
                        if seen.insert(*operand) {
                            stack.push((*operand, placed));
                        }
                    }
                }
            }
            Node::CircularPattern(p) => {
                let count = f.graph.copies(id, p.count()).expect("a count");
                for k in 0..count {
                    stack.push((p.operand(), placed.copy(k, count)));
                }
            }
            Node::Composite(c) => stack.push((c.root().expect("a root"), placed)),
            Node::Difference(d) => {
                stack.push((d.minus(), placed));
                stack.push((d.from(), placed));
            }
            Node::Intersection(i) => {
                for operand in i.operands() {
                    stack.push((operand, placed));
                }
            }
            Node::Tpms(t) => stack.push((t.body(), placed)),
            Node::Curve(_)
            | Node::Law(_)
            | Node::MeridionalMap(_)
            | Node::OnMap(_)
            | Node::Ruled(_)
            | Node::Parameter(_)
            | Node::Formula(_) => {}
        }
    }
    out
}

/// Each path's copy number `j`: its key's place among its node's distinct keys in order.
fn numbers<K: Ord + Copy>(paths: &[(NodeId, Placed)], key: impl Fn(&Placed) -> K) -> Vec<usize> {
    let mut by_node: BTreeMap<NodeId, BTreeSet<K>> = BTreeMap::new();
    for (id, placed) in paths {
        by_node.entry(*id).or_default().insert(key(placed));
    }
    paths
        .iter()
        .map(|(id, placed)| by_node[id].iter().position(|k| *k == key(placed)).expect("a key"))
        .collect()
}

fn distinct<K: Ord>(paths: &[(NodeId, Placed)], key: impl Fn(&Placed) -> K) -> usize {
    paths.iter().map(|(id, p)| (*id, key(p))).collect::<BTreeSet<_>>().len()
}

fn fixture_line(f: &Fixture) {
    let paths = paths(f);
    let transformed = paths.iter().any(|(_, p)| p.transformed);
    let (k0, a, b) =
        (distinct(&paths, Placed::k0), distinct(&paths, Placed::a), distinct(&paths, Placed::b));
    let (ja, jb) = (numbers(&paths, Placed::a), numbers(&paths, Placed::b));
    let mut line = format!(
        "fixture {} paths {} exact {} a {a} b {b}",
        f.name,
        paths.len(),
        f.exact.map_or("-".to_owned(), |e| e.to_string())
    );
    if transformed {
        let moved = ja.iter().zip(&jb).filter(|(x, y)| x != y).count();
        line += &format!(" j(b)≠j(a) {moved}");
    } else {
        let j0 = numbers(&paths, Placed::k0);
        let moved_a = j0.iter().zip(&ja).filter(|(x, y)| x != y).count();
        let moved_b = j0.iter().zip(&jb).filter(|(x, y)| x != y).count();
        // b's matrix against the turn by today's summed angle, entry by entry.
        // Ulps only where today's entry is 10⁻³ or more: near zero they count the exponent.
        let (mut ulps, mut far, mut differ) = (0_i64, 0.0_f64, 0_usize);
        for (_, p) in &paths {
            let today = rz(p.angle);
            if bits(&today) != bits(&p.matrix) {
                differ += 1;
            }
            for (x, y) in p.matrix.iter().flatten().zip(today.iter().flatten()) {
                if y.abs() >= 1e-3 {
                    ulps = ulps.max((ordered(*x) - ordered(*y)).abs());
                }
                far = far.max((x - y).abs());
            }
        }
        line += &format!(
            " k0 {k0} j(a)≠j(k0) {moved_a} j(b)≠j(k0) {moved_b} b≠rz(k0) {differ} max-ulps {ulps} max-diff {far:e}"
        );
    }
    println!("{line}");
}

fn add(graph: &mut Graph, node: Node) -> NodeId {
    graph.add(node).expect("a node")
}

fn cylinder(graph: &mut Graph) -> NodeId {
    add(graph, Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))
}

fn pattern(graph: &mut Graph, operand: NodeId, count: u32) -> NodeId {
    add(graph, Node::CircularPattern(CircularPattern::new(operand, count)))
}

fn union(graph: &mut Graph, operands: Vec<NodeId>) -> NodeId {
    add(graph, Node::Union(Union::new(operands)))
}

/// A stand-in transform node: a union of one operand repeated, named in `transforms`.
fn placed(
    graph: &mut Graph,
    transforms: &mut BTreeMap<NodeId, Matrix>,
    operand: NodeId,
    t: Matrix,
) -> NodeId {
    let id = union(graph, vec![operand, operand]);
    transforms.insert(id, t);
    id
}

fn golden(name: &'static str, file: &str) -> Fixture {
    let bytes = std::fs::read(file).expect("the golden graph");
    let (graph, root) = read(&bytes).expect("a graph");
    Fixture { name, graph, root, transforms: BTreeMap::new(), exact: None }
}

/// A fixture built by `build`, from a fresh graph and table.
fn built(
    name: &'static str,
    exact: usize,
    build: impl FnOnce(&mut Graph, &mut BTreeMap<NodeId, Matrix>) -> NodeId,
) -> Fixture {
    let (mut graph, mut transforms) = (Graph::new(), BTreeMap::new());
    let root = build(&mut graph, &mut transforms);
    Fixture { name, graph, root, transforms, exact: Some(exact) }
}

fn fixtures(golden_dir: &str) -> Vec<Fixture> {
    vec![
        golden("m1-impeller", &format!("{golden_dir}/m1_radial_impeller.json")),
        golden("m1-volute", &format!("{golden_dir}/m1_volute.json")),
        // 16 × 8 × 8 copies about one axis, 1024 paths to 16 places: every turn is a
        // multiple of 2π/16, taken modulo 2π.
        built("nested-1024", 16, |g, _| {
            let c = cylinder(g);
            let inner = pattern(g, c, 8);
            let middle = pattern(g, inner, 8);
            pattern(g, middle, 16)
        }),
        // Eight turns of 2π/8, and the same eight as two of four.
        built("z-two-routes", 8, |g, _| {
            let c = cylinder(g);
            let eight = pattern(g, c, 8);
            let four = pattern(g, c, 4);
            let two = pattern(g, four, 2);
            union(g, vec![eight, two])
        }),
        // A quarter turn about x twice is the half turn.
        built("x-quarter-twice", 1, |g, t| {
            let c = cylinder(g);
            let q1 = placed(g, t, c, turn([1.0, 0.0, 0.0], FRAC_PI_2));
            let q2 = placed(g, t, q1, turn([1.0, 0.0, 0.0], FRAC_PI_2));
            let half = placed(g, t, c, turn([1.0, 0.0, 0.0], PI));
            union(g, vec![q2, half])
        }),
        // 1 then 2 along x is 3.
        built("translate-sum", 1, |g, t| {
            let c = cylinder(g);
            let one = placed(g, t, c, translate([2.0, 0.0, 0.0]));
            let two = placed(g, t, one, translate([1.0, 0.0, 0.0]));
            let three = placed(g, t, c, translate([3.0, 0.0, 0.0]));
            union(g, vec![two, three])
        }),
        // A third turn about (1, 1, 1) three times is none.
        built("axis-thirds", 1, |g, t| {
            let c = cylinder(g);
            let mut x = c;
            for _ in 0..3 {
                x = placed(g, t, x, turn([1.0, 1.0, 1.0], TAU / 3.0));
            }
            union(g, vec![x, c])
        }),
        // Twice then half the size is the size.
        built("scale-back", 1, |g, t| {
            let c = cylinder(g);
            let half = placed(g, t, c, scale(0.5));
            let back = placed(g, t, half, scale(2.0));
            union(g, vec![back, c])
        }),
        // A quarter turn about z by a transform is a pattern of four's second copy.
        built("z-by-transform", 4, |g, t| {
            let c = cylinder(g);
            let four = pattern(g, c, 4);
            let quarter = placed(g, t, c, turn([0.0, 0.0, 1.0], FRAC_PI_2));
            union(g, vec![four, quarter])
        }),
        // Six copies turned a quarter about x, and four copies of three moved out along x.
        built("transform-over-pattern", 6, |g, t| {
            let c = cylinder(g);
            let six = pattern(g, c, 6);
            placed(g, t, six, turn([1.0, 0.0, 0.0], FRAC_PI_2))
        }),
        built("pattern-over-transform", 12, |g, t| {
            let c = cylinder(g);
            let three = pattern(g, c, 3);
            let out = placed(g, t, three, translate([10.0, 0.0, 0.0]));
            pattern(g, out, 4)
        }),
    ]
}

/// The walk of `uses` over a pattern of 2^22 + 1 copies of a cylinder with the key `key`,
/// stopping past 2^22 instances as the budget does: its keys held as `uses` holds them, in
/// a map of uses and a set seen.
fn limit<K: Ord + Copy>(name: &str, key: impl Fn(&Placed) -> K) {
    const MOST: usize = 1 << 22;
    let mut graph = Graph::new();
    let c = cylinder(&mut graph);
    let count = u32::try_from(MOST + 1).expect("within u32");
    let p = pattern(&mut graph, c, count);
    let start = Instant::now();
    let root = (p, key(&Placed::ROOT));
    let mut uses: BTreeMap<(NodeId, K), usize> = BTreeMap::from([(root, 1)]);
    let mut seen: BTreeSet<(NodeId, K)> = BTreeSet::from([root]);
    let mut stopped = false;
    for k in 0..count {
        let part = (c, key(&Placed::ROOT.copy(k, count)));
        *uses.entry(part).or_insert(0) += 1;
        seen.insert(part);
        if seen.len() > MOST {
            stopped = true;
            break;
        }
    }
    let size = std::mem::size_of::<(NodeId, K)>();
    println!(
        "limit {name} key {size} bytes instances {} stopped {stopped} in {:.3} s",
        seen.len(),
        start.elapsed().as_secs_f64()
    );
}

/// `limit` for `c`, and for `a` too where `turned`: each copy of the pattern is a transform's
/// operand, a quarter turn about x, so that each copy's G is a row of its own; `c`'s table,
/// a map from G's bits to its number and the rows in order, held beside the keys.
fn limit_table(name: &str, turned: bool) {
    const MOST: usize = 1 << 22;
    let quarter = turn([1.0, 0.0, 0.0], FRAC_PI_2);
    let mut graph = Graph::new();
    let c = cylinder(&mut graph);
    let count = u32::try_from(MOST + 1).expect("within u32");
    let p = pattern(&mut graph, c, count);
    let start = Instant::now();
    let mut rows: Vec<[u64; 12]> = vec![bits(&IDENTITY)];
    let mut numbers: BTreeMap<[u64; 12], u32> = BTreeMap::from([(bits(&IDENTITY), 0)]);
    let root = (p, (0.0_f64.to_bits(), 0_u32));
    let mut uses: BTreeMap<(NodeId, (u64, u32)), usize> = BTreeMap::from([(root, 1)]);
    let mut seen: BTreeSet<(NodeId, (u64, u32))> = BTreeSet::from([root]);
    let mut stopped = false;
    for k in 0..count {
        let copy = Placed::ROOT.copy(k, count);
        let placed = if turned { copy.then(&quarter) } else { copy };
        let g = bits(&placed.general);
        let next = u32::try_from(rows.len()).expect("within u32");
        let number = *numbers.entry(g).or_insert_with(|| {
            rows.push(g);
            next
        });
        let part = (c, (placed.angle.to_bits(), number));
        *uses.entry(part).or_insert(0) += 1;
        seen.insert(part);
        if seen.len() > MOST {
            stopped = true;
            break;
        }
    }
    let size = std::mem::size_of::<(NodeId, (u64, u32))>();
    println!(
        "limit {name} key {size} bytes instances {} rows {} stopped {stopped} in {:.3} s",
        seen.len(),
        rows.len(),
        start.elapsed().as_secs_f64()
    );
}

/// `limit` for `a` with each copy through the transform, as `limit_table` turns them.
fn limit_turned_a() {
    const MOST: usize = 1 << 22;
    let quarter = turn([1.0, 0.0, 0.0], FRAC_PI_2);
    let mut graph = Graph::new();
    let c = cylinder(&mut graph);
    let count = u32::try_from(MOST + 1).expect("within u32");
    let p = pattern(&mut graph, c, count);
    let start = Instant::now();
    let root = (p, Placed::ROOT.a());
    let mut uses: BTreeMap<(NodeId, (u64, [u64; 12])), usize> = BTreeMap::from([(root, 1)]);
    let mut seen: BTreeSet<(NodeId, (u64, [u64; 12]))> = BTreeSet::from([root]);
    let mut stopped = false;
    for k in 0..count {
        let part = (c, Placed::ROOT.copy(k, count).then(&quarter).a());
        *uses.entry(part).or_insert(0) += 1;
        seen.insert(part);
        if seen.len() > MOST {
            stopped = true;
            break;
        }
    }
    let size = std::mem::size_of::<(NodeId, (u64, [u64; 12]))>();
    println!(
        "limit a-turned key {size} bytes instances {} stopped {stopped} in {:.3} s",
        seen.len(),
        start.elapsed().as_secs_f64()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("fixtures") => {
            for f in fixtures(args.get(2).map_or("../../crates/stampino/tests/golden", |s| s)) {
                fixture_line(&f);
            }
        }
        Some("limit") => match args.get(2).map(String::as_str) {
            Some("k0") => limit("k0", Placed::k0),
            Some("a") => limit("a", Placed::a),
            Some("b") => limit("b", Placed::b),
            Some("c") => limit_table("c", false),
            _ => eprintln!("limit <k0|a|b|c>"),
        },
        Some("limit-turned") => match args.get(2).map(String::as_str) {
            Some("a") => limit_turned_a(),
            Some("c") => limit_table("c-turned", true),
            _ => eprintln!("limit-turned <a|c>"),
        },
        _ => eprintln!("q12-placement fixtures [golden dir] | limit <k0|a|b|c> | limit-turned <a|c>"),
    }
}
