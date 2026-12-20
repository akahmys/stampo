//! Q15: what a beam lattice of many struts costs to evaluate, and how its struts are found
//! at a point. See REPORT.md.
//!
//!     q15-lattice run FIXTURE CELLS H MODE [x]   one evaluation, MODE all|region|periodic,
//!                                                 x: its crossings bisected too
//!     q15-lattice check FIXTURE CELLS H          the three modes' bits, and the reference
//!     q15-lattice baseline CELLS H               today's nodes: cylinders, a union, patterns

use std::f64::consts::PI;
use std::time::Instant;

use stampo::brodo::grid::Grid;
use stampo::lattice_spike::{Cell, Lattice, Mode, evaluate};
use stampo::{Settings, evaluate as evaluate_graph};
use stampo_param::primitives::{cuboid, sphere};
use stampo_param::{
    Cylinder, Graph, Intersection, LinearPattern, Node, NodeId, Transform, Union, Unit,
};

/// The cell's edge.
const A: f64 = 4.0;
/// An origin off the voxels' lattice for `bcc-off`.
const OFF: [f64; 3] = [0.0313, 0.0171, 0.0229];

struct Fixture {
    lattice: Lattice,
    graph: Graph,
    body: NodeId,
}

/// The body: a box of CELLS cells less 0.3, or a sphere of their half less 0.15, its faces
/// off the voxels' lattice by 0.0137.
fn fixture(name: &str, n: u32) -> Fixture {
    let side = A * f64::from(n) - 0.3;
    let mid = 0.5 * A * f64::from(n) + 0.0137;
    let mut graph = Graph::new(Unit::Millimetre);
    let shape = if name == "sphere" {
        sphere(&mut graph, 0.5 * side).unwrap()
    } else {
        cuboid(&mut graph, [side, side, side]).unwrap()
    };
    let body = graph.add(Node::Transform(Transform::new(shape).moved([mid, mid, mid]))).unwrap();
    let (lo, hi) = (mid - 0.5 * side, mid + 0.5 * side);
    let base =
        Lattice { cell: Cell::BodyCentred, size: A, r0: 0.4, r1: 0.4, z0: lo, z1: hi, origin: [0.0; 3] };
    let lattice = match name {
        "sc" => Lattice { cell: Cell::Simple, ..base },
        "bcc" | "sphere" => base,
        "oct" => Lattice { cell: Cell::Octet, r0: 0.3, r1: 0.3, ..base },
        "bcc-off" => Lattice { origin: OFF, ..base },
        "graded" => Lattice { r0: 0.2, r1: 0.8, ..base },
        "steep" => Lattice { r0: 0.2, r1: 1.0, z0: mid, z1: mid + 2.0, ..base },
        _ => panic!("fixture sc|bcc|oct|bcc-off|graded|steep|sphere, not {name}"),
    };
    Fixture { lattice, graph, body }
}

fn mode(name: &str) -> Mode {
    match name {
        "all" => Mode::All,
        "region" => Mode::Region,
        "periodic" => Mode::Periodic,
        "cube" => Mode::Cube,
        _ => panic!("mode all|region|periodic|cube, not {name}"),
    }
}

fn settings(h: f64) -> Settings {
    Settings::new(h, 3).unwrap().with_max_regions(u64::from(u32::MAX)).unwrap()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let parse_n = |s: &str| s.parse::<u32>().unwrap();
    let parse_h = |s: &str| s.parse::<f64>().unwrap();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["run", f, n, h, m, rest @ ..] => run(f, parse_n(n), parse_h(h), mode(m), rest == ["x"]),
        ["check", f, n, h] => check(f, parse_n(n), parse_h(h)),
        ["baseline", n, h] => baseline(parse_n(n), parse_h(h)),
        ["points", f, n, h, k] => points(f, parse_n(n), parse_h(h), k.parse().unwrap(), false),
        ["corners", f, n, h, k] => points(f, parse_n(n), parse_h(h), k.parse().unwrap(), true),
        _ => panic!(
            "run FIXTURE CELLS H MODE [x] | check FIXTURE CELLS H | baseline CELLS H \
             | points FIXTURE CELLS H COUNT"
        ),
    }
}

fn run(name: &str, n: u32, h: f64, m: Mode, crossings: bool) {
    let f = fixture(name, n);
    let s = settings(h);
    let t = Instant::now();
    let (cut, _, st) = evaluate(&f.graph, f.body, &f.lattice, m, &s, crossings).unwrap();
    let total = t.elapsed().as_secs_f64();
    let leaf_voxels = st.leaves as f64 * 512.0;
    println!(
        "run {name} cells {} h {h} mode {m:?}: struts per cell {}, body regions {}, lattice leaves {} tiles {}, \
         cut leaves {}, held {}, tested per voxel {:.1}, crossings {}, slope {:.4} (declared {:.4}); \
         body {:.3} s, lists {:.3} s, raster {:.3} s, crossings {:.3} s, join {:.3} s, total {:.3} s, \
         lattice {:.4} us per leaf voxel",
        n * n * n,
        struts_per_cell(f.lattice.cell),
        st.regions,
        st.leaves,
        st.tiles,
        cut.topology().leaf_count(),
        st.held,
        st.tested as f64 / leaf_voxels,
        st.crossings,
        st.slope,
        f.lattice.lipschitz(),
        st.body_s,
        st.list_s,
        st.raster_s,
        st.hermite_s,
        st.join_s,
        total,
        (st.list_s + st.raster_s + st.hermite_s) * 1e6 / leaf_voxels,
    );
    println!(
        "bytes run {name} cells {} h {h} mode {m:?}: lists {}, leaf values: body {}, lattice {}, cut {}",
        n * n * n,
        st.list_bytes,
        st.leaf_bytes[0],
        st.leaf_bytes[1],
        st.leaf_bytes[2]
    );
    cpu_line(&format!("run {name} cells {} h {h} mode {m:?}", n * n * n), st.leaves);
}

/// A point query's field by the list of the region holding the point (C) against every
/// strut (B), unclamped, at COUNT points spread over the body's box grown by a cell, by
/// a Halton sequence (bases 2, 3, 5): bit for bit within the classifying limit of B's
/// value, and beyond it, where C's list may leave out a strut, how often and by how much.
///
/// With `corners`, each point is moved to the nearest corner of its leaf-sized region, a
/// thousandth of a voxel inside: the points farthest from the region's centre, 4√3 voxels,
/// past the reach to its farthest voxel centre, 3.5√3, that the lists are kept within.
fn points(name: &str, n: u32, h: f64, count: u32, corners: bool) {
    let f = fixture(name, n);
    let side = A * f64::from(n) - 0.3;
    let mid = 0.5 * A * f64::from(n) + 0.0137;
    let (lo, size) = (mid - 0.5 * side - A, side + 2.0 * A);
    let halton = |mut i: u32, b: u32| {
        let (mut f, mut r) = (1.0, 0.0);
        while i > 0 {
            f /= f64::from(b);
            r += f * f64::from(i % b);
            i /= b;
        }
        r
    };
    let edge = 8.0 * h;
    let corner = |x: f64| {
        let k = (x / edge).round();
        let inward = if x < k * edge { -1e-3 * h } else { 1e-3 * h };
        k * edge + inward
    };
    let pts: Vec<[f64; 3]> = (1..=count)
        .map(|i| [2, 3, 5].map(|b| lo + size * halton(i, b)))
        .map(|p| if corners { p.map(corner) } else { p })
        .collect();
    let name = if corners { format!("{name} at corners") } else { name.to_string() };
    let name = name.as_str();
    let (limit, values) = stampo::lattice_spike::pointwise(&f.lattice, &settings(h), &pts);
    let c = values.iter().map(|&(b, c, _)| (b, c)).collect::<Vec<_>>();
    let whole = values.iter().map(|&(b, _, w)| (b, w)).collect::<Vec<_>>();
    tally(&format!("points {name} cells {} h {h}: C", n * n * n), count, h, limit, c);
    tally(&format!("points {name} cells {} h {h}: C′", n * n * n), count, h, limit, whole);
}

/// One list's values against B's, as `points` describes.
fn tally(what: &str, count: u32, h: f64, limit: f64, values: Vec<(f64, f64)>) {
    let (mut near, mut near_differ, mut far, mut far_differ) = (0_u64, 0_u64, 0_u64, 0_u64);
    let (mut worst_near, mut worst_far, mut below, mut signs) = (0.0_f64, 0.0_f64, 0_u64, 0_u64);
    let band = 3.0 * h;
    let (mut band_differ, mut band_near) = (0_u64, 0_u64);
    for (b, c) in values {
        let d = (c - b).abs();
        below += u64::from(c < b);
        signs += u64::from((c < 0.0) != (b < 0.0));
        if b.abs() < band {
            band_near += 1;
            band_differ += u64::from(c.to_bits() != b.to_bits());
        }
        if b.abs() < limit {
            near += 1;
            near_differ += u64::from(c.to_bits() != b.to_bits());
            worst_near = worst_near.max(d);
        } else {
            far += 1;
            far_differ += u64::from(c.to_bits() != b.to_bits());
            worst_far = worst_far.max(d);
        }
    }
    println!(
        "{what}: {count} points; within the band {band_near}, {band_differ} differing; \
         within the limit {limit:.4} {near}, {near_differ} differing, largest {worst_near:.3e}; \
         beyond it {far}, {far_differ} differing, largest {worst_far:.3e}; below B {below}, signs apart {signs}"
    );
}

/// The process's CPU so far, user and system, in seconds.
fn cpu() -> f64 {
    let mut u = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: getrusage writes the struct it is given.
    let u = unsafe {
        libc::getrusage(libc::RUSAGE_SELF, u.as_mut_ptr());
        u.assume_init()
    };
    let s = |t: libc::timeval| t.tv_sec as f64 + f64::from(t.tv_usec) * 1e-6;
    s(u.ru_utime) + s(u.ru_stime)
}

/// The line the rule reads: the process's CPU, user and system, and that over the leaf
/// voxels of the grid the run makes.
fn cpu_line(what: &str, leaves: usize) {
    let c = cpu();
    println!("cpu {what}: {c:.3} s, {:.4} us per leaf voxel", c * 1e6 / (leaves as f64 * 512.0));
}

fn struts_per_cell(c: Cell) -> u32 {
    match c {
        Cell::Simple => 3,
        Cell::BodyCentred => 8,
        Cell::Octet => 24,
    }
}

/// The three modes' grids set against each other by bits, and the lattice's against the
/// reference below.
fn check(name: &str, n: u32, h: f64) {
    let f = fixture(name, n);
    let s = settings(h);
    let run = |m| evaluate(&f.graph, f.body, &f.lattice, m, &s, false).unwrap();
    let (cut_a, lat_a, _) = run(Mode::All);
    for m in [Mode::Region, Mode::Periodic, Mode::Cube, Mode::Narrowed] {
        let (cut, lat, _) = run(m);
        println!(
            "check {name} cells {} h {h}: {m:?} against All: lattice {}, cut {}",
            n * n * n,
            differ(&lat_a, &lat),
            differ(&cut_a, &cut)
        );
    }
    let (worst, voxels, past) = reference(&f.lattice, &lat_a, h, 3.0 * h);
    println!(
        "check {name} cells {} h {h}: All against the reference at {voxels} lattice voxels: \
         largest difference {worst:.3e}, {past} past half an f32 ulp of the band",
        n * n * n
    );
}

/// How two grids differ: the same topology and every value's bits, or what differs first.
fn differ(a: &Grid<f32>, b: &Grid<f32>) -> String {
    let (ta, tb) = (a.topology(), b.topology());
    if ta.leaf_count() != tb.leaf_count() || ta.tile_count() != tb.tile_count() {
        return format!(
            "topology differs: {} / {} leaves, {} / {} tiles",
            ta.leaf_count(),
            tb.leaf_count(),
            ta.tile_count(),
            tb.tile_count()
        );
    }
    let mut values = 0_u64;
    let mut differing = 0_u64;
    for (na, nb) in ta.leaf_numbers().zip(tb.leaf_numbers()) {
        if ta.leaf_origin(na).unwrap() != tb.leaf_origin(nb).unwrap() {
            return "leaf origins differ".into();
        }
        let (va, vb) = (a.field().leaf(ta, na).unwrap(), b.field().leaf(tb, nb).unwrap());
        for (x, y) in va.iter().zip(vb) {
            values += 1;
            differing += u64::from(x.to_bits() != y.to_bits());
        }
    }
    for (na, nb) in ta.tile_numbers().zip(tb.tile_numbers()) {
        values += 1;
        let same = ta.tile(na).unwrap() == tb.tile(nb).unwrap()
            && a.field().tile(ta, na).unwrap().to_bits() == b.field().tile(tb, nb).unwrap().to_bits();
        differing += u64::from(!same);
    }
    if differing == 0 { format!("the same ({values} values)") } else { format!("{differing} of {values} differ") }
}

/// The lattice's field worked out apart from the patch: its struts enumerated afresh for
/// every cell near the voxel, each strut's distance as the least of the distances to its
/// ends and, where the foot of the perpendicular falls between them, to its line by the
/// cross product; the radius at the voxel's height; clamped to the band. Returns the
/// largest difference from the grid's leaf voxels, their count, and how many differ by more
/// than half an f32 ulp of the band.
fn reference(l: &Lattice, grid: &Grid<f32>, h: f64, band: f64) -> (f64, u64, u64) {
    let t = grid.topology();
    let half_ulp = 0.5 * f64::from(f32::EPSILON) * band;
    let (mut worst, mut count, mut past) = (0.0_f64, 0_u64, 0_u64);
    for n in t.leaf_numbers() {
        let values = grid.field().leaf(t, n).unwrap();
        for (v, value) in t.leaf_voxels(n).unwrap().zip(values) {
            let p = v.map(|i| (f64::from(i) + 0.5) * h);
            let reference = (by_cells(l, p) - radius(l, p[2])).clamp(-band, band);
            let d = (f64::from(*value) - reference).abs();
            worst = worst.max(d);
            count += 1;
            past += u64::from(d > half_ulp);
        }
    }
    (worst, count, past)
}

fn radius(l: &Lattice, z: f64) -> f64 {
    let t = ((z - l.z0) / (l.z1 - l.z0)).clamp(0.0, 1.0);
    l.r0 + (l.r1 - l.r0) * t
}

/// The least distance from `p` to the struts of the cells within two of its own.
fn by_cells(l: &Lattice, p: [f64; 3]) -> f64 {
    let a = l.size;
    let k = p.iter().zip(l.origin).map(|(c, o)| ((c - o) / a).floor() as i64).collect::<Vec<_>>();
    let mut best = f64::INFINITY;
    for dz in -2..=2 {
        for dy in -2..=2 {
            for dx in -2..=2 {
                let o = [
                    (k[0] + dx) as f64 * a + l.origin[0],
                    (k[1] + dy) as f64 * a + l.origin[1],
                    (k[2] + dz) as f64 * a + l.origin[2],
                ];
                for (s, e) in cell_struts(l.cell, a) {
                    let s = [s[0] + o[0], s[1] + o[1], s[2] + o[2]];
                    let e = [e[0] + o[0], e[1] + o[1], e[2] + o[2]];
                    best = best.min(to_segment(p, s, e));
                }
            }
        }
    }
    best
}

fn cell_struts(c: Cell, a: f64) -> Vec<([f64; 3], [f64; 3])> {
    let h = a / 2.0;
    match c {
        Cell::Simple => vec![([0.0; 3], [a, 0.0, 0.0]), ([0.0; 3], [0.0, a, 0.0]), ([0.0; 3], [0.0, 0.0, a])],
        Cell::BodyCentred => (0..8)
            .map(|i| ([f64::from(i & 1) * a, f64::from(i >> 1 & 1) * a, f64::from(i >> 2) * a], [h; 3]))
            .collect(),
        Cell::Octet => {
            // each point's six bonds to the half of its twelve neighbours lying ahead
            let points = [[0.0, 0.0, 0.0], [h, h, 0.0], [h, 0.0, h], [0.0, h, h]];
            let mut out = Vec::new();
            for p in points {
                for (i, j) in [(0, 1), (0, 2), (1, 2)] {
                    for sj in [h, -h] {
                        let mut q = p;
                        q[i] += h;
                        q[j] += sj;
                        out.push((p, q));
                    }
                }
            }
            out
        }
    }
}

fn to_segment(p: [f64; 3], s: [f64; 3], e: [f64; 3]) -> f64 {
    let d = |a: [f64; 3], b: [f64; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    let u = [e[0] - s[0], e[1] - s[1], e[2] - s[2]];
    let w = [p[0] - s[0], p[1] - s[1], p[2] - s[2]];
    let dot = u[0] * w[0] + u[1] * w[1] + u[2] * w[2];
    let len = d(s, e);
    let ends = d(p, s).min(d(p, e));
    if dot <= 0.0 || dot >= len * len {
        return ends;
    }
    let c = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
    let line = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt() / len;
    line.min(ends)
}

/// Today's nodes: a strut a cylinder of radius 0.4 turned and moved, a cell the union of
/// eight, CELLS cells a side by linear patterns, cut by the `bcc` fixture's box.
fn baseline(n: u32, h: f64) {
    let mut g = Graph::new(Unit::Millimetre);
    let half = 0.5 * A;
    let len = 3.0_f64.sqrt() * half;
    let mut struts = Vec::new();
    for i in 0..8 {
        let s = [i & 1, i >> 1 & 1, i >> 2].map(|b| if b == 1 { 1.0 } else { -1.0 });
        let c = g.add(Node::Cylinder(Cylinder::new(0.4, 0.0, len))).unwrap();
        let axis = [s[1], -s[0], 0.0];
        let angle = PI - (s[2] / 3.0_f64.sqrt()).acos();
        let t = Transform::new(c).turned(axis, angle).moved(s.map(|x| (x + 1.0) * half));
        struts.push(g.add(Node::Transform(t)).unwrap());
    }
    let cell = g.add(Node::Union(Union::new(struts))).unwrap();
    let k = f64::from(n);
    let px = g.add(Node::LinearPattern(LinearPattern::new(cell, [A, 0.0, 0.0], k))).unwrap();
    let py = g.add(Node::LinearPattern(LinearPattern::new(px, [0.0, A, 0.0], k))).unwrap();
    let pz = g.add(Node::LinearPattern(LinearPattern::new(py, [0.0, 0.0, A], k))).unwrap();
    let side = A * k - 0.3;
    let mid = 0.5 * A * k + 0.0137;
    let b = cuboid(&mut g, [side, side, side]).unwrap();
    let bt = g.add(Node::Transform(Transform::new(b).moved([mid, mid, mid]))).unwrap();
    let root = g.add(Node::Intersection(Intersection::new(pz, bt))).unwrap();
    let t = Instant::now();
    let sdf = evaluate_graph(&g, root, &settings(h)).unwrap();
    let dt = t.elapsed().as_secs_f64();
    let leaves = sdf.grid.topology().leaf_count();
    println!(
        "baseline cells {} struts {} h {h}: total {dt:.3} s, {leaves} leaves, {:.4} us per leaf voxel",
        n * n * n,
        8 * n * n * n,
        dt * 1e6 / (leaves as f64 * 512.0)
    );
    cpu_line(&format!("baseline cells {} h {h}", n * n * n), leaves);
}
