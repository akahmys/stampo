//! Q29c: Q29b's bed, copied, under the procedure `Q29B` names in the patched copy's
//! `stampino::q29b`; added, each sample M_d's sign is not taken at classed by its residual,
//! the least nonzero value of a face's function at it in f64 in units of its coordinates'
//! rounding, so that a reference leaving P3 unjudged can be bounded; each run's crossings;
//! Q28's row of ten boxes and chain of 200 unions as fixtures; the sine and cosine each
//! procedure takes at quarter turns. Q29b's: M_d, a sample M finds on the boundary set
//! against M at the sample moved 10⁻⁹ of a voxel along the procedure's direction d, and E,
//! the values exactly zero whose sign d did not decide. Q29a's: CAD-like
//! fixtures where operands meet, each at placements on the lattice and off it, every
//! output path set against M, the intended solid as a closed set; R, a solid equal to it
//! with no meeting faces; N, a crossing's normal on a plane face across its edge.

use std::collections::BTreeMap;

use brodo::tree::Axis;
use stampino::{Sdf, Settings, Unit, closing, evaluate, faces_at, named_mesh, offset, opening};
use stampino::{surface_nets, thin_walls};
use stampino_param::{
    CircularPattern, Cylinder, Difference, Extrusion, Graph, Intersection, LinearPattern, Node,
    NodeId, Representation, Shell, Transform, Union,
};

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type Build = fn(&mut Graph) -> Result<NodeId, BoxError>;

const M3_VOXELS: [f64; 14] =
    [0.25, 0.3, 0.4, 0.5, 0.6, 0.75, 0.8, 6.0 / 7.0, 0.9, 1.0, 1.2, 1.5, 2.0, 3.0];
const SMALL_VOXELS: [f64; 3] = [0.25, 0.5, 1.0];
/// The offsets, closing and opening's distance, and the shell's wall and thin walls' least.
const R_OFFSET: f64 = 0.5;
const WALL: f64 = 1.0;

struct Fixture {
    name: &'static str,
    voxels: &'static [f64],
    build: Build,
    /// The same solid with no tie, for R; none where no simple one is written.
    merged: Option<Build>,
    /// The intended solid, a closed set, in the fixture's own frame.
    inside: fn([f64; 3]) -> bool,
    /// Its plane faces along each axis, in its own frame.
    planes: [&'static [f64]; 3],
    /// Points on a face two operands share, in its own frame, asked of `faces_at`.
    ties: &'static [[f64; 3]],
    /// Its curved faces' functions at a point in its own frame, each zero on its face.
    curved: fn([f64; 3]) -> Vec<f64>,
}

fn no_curve(_: [f64; 3]) -> Vec<f64> {
    Vec::new()
}

/// The boss's cylinder.
fn boss_curves([x, y, _]: [f64; 3]) -> Vec<f64> {
    vec![x.hypot(y) - 1.5]
}

/// M3's bosses' cones, its upright's arc and its tori, as `in_m3` writes them.
fn m3_curves([x, y, z]: [f64; 3]) -> Vec<f64> {
    let mut out = Vec::new();
    for cx in [-20.0, 0.0, 20.0] {
        for cy in [-15.0, 15.0] {
            out.push((x - cx).hypot(y - cy) - (3.0 - (z - 3.0) / 8.0));
        }
    }
    out.push(x.hypot(z - 13.0) - 12.0);
    for cx in [-31.0, 31.0] {
        out.push((y.hypot(z) - 8.0).hypot(x - cx) - 2.0);
    }
    out
}

/// Q28's row of ten boxes: [1, 5] × [−2, 2] × [1, 5], every 6 along x.
fn row10(g: &mut Graph) -> Result<NodeId, BoxError> {
    let b = cuboid(g, [1.0, -2.0, 1.0], [5.0, 2.0, 5.0])?;
    Ok(g.add(Node::LinearPattern(LinearPattern::new(b, [6.0, 0.0, 0.0], 10.0)))?)
}
fn in_row10(p: [f64; 3]) -> bool {
    (0..10).any(|i| {
        let x = 6.0 * f64::from(i);
        in_cuboid(p, [1.0 + x, -2.0, 1.0], [5.0 + x, 2.0, 5.0])
    })
}

/// Q28's chain of 200 unions along a row: the cube [0, 2]³ and each next 3 along x.
fn chain200(g: &mut Graph) -> Result<NodeId, BoxError> {
    let mut last = cuboid(g, [0.0, 0.0, 0.0], [2.0, 2.0, 2.0])?;
    for i in 1..200 {
        let x = 3.0 * f64::from(i);
        let next = cuboid(g, [x, 0.0, 0.0], [x + 2.0, 2.0, 2.0])?;
        last = g.add(Node::Union(Union::new(vec![last, next])))?;
    }
    Ok(last)
}
fn in_chain200(p: [f64; 3]) -> bool {
    let i = (p[0] / 3.0).floor();
    [i - 1.0, i, i + 1.0].iter().any(|&j| {
        (0.0..200.0).contains(&j) && in_cuboid(p, [3.0 * j, 0.0, 0.0], [3.0 * j + 2.0, 2.0, 2.0])
    })
}

/// The planes of a row of `n` boxes along x, from `lo` to `hi`, every `step`.
fn row_planes(n: u32, lo: f64, hi: f64, step: f64) -> &'static [f64] {
    let v: Vec<f64> = (0..n).flat_map(|i| [lo + step * f64::from(i), hi + step * f64::from(i)]).collect();
    Box::leak(v.into_boxed_slice())
}

fn cuboid(g: &mut Graph, lo: [f64; 3], hi: [f64; 3]) -> Result<NodeId, BoxError> {
    let square = vec![[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]];
    Ok(g.add(Node::Extrusion(Extrusion::new(square, lo[2], hi[2])))?)
}

fn in_cuboid(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> bool {
    (0..3).all(|i| lo[i] <= p[i] && p[i] <= hi[i])
}

/// Strictly inside, an open set: what a difference takes out.
fn in_open_cuboid(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> bool {
    (0..3).all(|i| lo[i] < p[i] && p[i] < hi[i])
}

fn stack(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-2.0, -2.0, -2.0], [2.0, 2.0, 0.0])?;
    let b = cuboid(g, [-2.0, -2.0, 0.0], [2.0, 2.0, 2.0])?;
    Ok(g.add(Node::Union(Union::new(vec![a, b])))?)
}
fn stack_merged(g: &mut Graph) -> Result<NodeId, BoxError> {
    cuboid(g, [-2.0, -2.0, -2.0], [2.0, 2.0, 2.0])
}
fn in_stack(p: [f64; 3]) -> bool {
    in_cuboid(p, [-2.0, -2.0, -2.0], [2.0, 2.0, 2.0])
}

fn edge(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-2.0, -2.0, -2.0], [0.0, 2.0, 0.0])?;
    let b = cuboid(g, [0.0, -2.0, 0.0], [2.0, 2.0, 2.0])?;
    Ok(g.add(Node::Union(Union::new(vec![a, b])))?)
}
fn in_edge(p: [f64; 3]) -> bool {
    in_cuboid(p, [-2.0, -2.0, -2.0], [0.0, 2.0, 0.0])
        || in_cuboid(p, [0.0, -2.0, 0.0], [2.0, 2.0, 2.0])
}

fn flush(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-3.0, -3.0, -2.0], [3.0, 3.0, 2.0])?;
    let b = cuboid(g, [-1.0, -1.0, 0.0], [1.0, 1.0, 2.0])?;
    Ok(g.add(Node::Difference(Difference::new(a, b)))?)
}
fn flush_merged(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-3.0, -3.0, -2.0], [3.0, 3.0, 2.0])?;
    let b = cuboid(g, [-1.0, -1.0, 0.0], [1.0, 1.0, 3.0])?;
    Ok(g.add(Node::Difference(Difference::new(a, b)))?)
}
fn in_flush(p: [f64; 3]) -> bool {
    in_cuboid(p, [-3.0, -3.0, -2.0], [3.0, 3.0, 2.0])
        && !in_open_cuboid(p, [-1.0, -1.0, 0.0], [1.0, 1.0, 3.0])
}

fn coplanar(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-2.0, -2.0, -2.0], [2.0, 2.0, 2.0])?;
    let b = cuboid(g, [0.0, -2.0, -2.0], [4.0, 2.0, 2.0])?;
    Ok(g.add(Node::Intersection(Intersection::new(a, b)))?)
}
fn coplanar_merged(g: &mut Graph) -> Result<NodeId, BoxError> {
    cuboid(g, [0.0, -2.0, -2.0], [2.0, 2.0, 2.0])
}
fn in_coplanar(p: [f64; 3]) -> bool {
    in_cuboid(p, [0.0, -2.0, -2.0], [2.0, 2.0, 2.0])
}

fn ring(g: &mut Graph) -> Result<NodeId, BoxError> {
    let block = cuboid(g, [0.0, 0.0, -1.0], [2.0, 2.0, 1.0])?;
    Ok(g.add(Node::CircularPattern(CircularPattern::new(block, 4)))?)
}
fn ring_merged(g: &mut Graph) -> Result<NodeId, BoxError> {
    cuboid(g, [-2.0, -2.0, -1.0], [2.0, 2.0, 1.0])
}
fn in_ring(p: [f64; 3]) -> bool {
    in_cuboid(p, [-2.0, -2.0, -1.0], [2.0, 2.0, 1.0])
}

fn row(g: &mut Graph) -> Result<NodeId, BoxError> {
    let cube = cuboid(g, [0.0, 0.0, 0.0], [0.3, 0.3, 0.3])?;
    Ok(g.add(Node::LinearPattern(LinearPattern::new(cube, [0.3, 0.0, 0.0], 5.0)))?)
}
fn row_merged(g: &mut Graph) -> Result<NodeId, BoxError> {
    cuboid(g, [0.0, 0.0, 0.0], [1.5, 0.3, 0.3])
}
fn in_row(p: [f64; 3]) -> bool {
    in_cuboid(p, [0.0, 0.0, 0.0], [1.5, 0.3, 0.3])
}

fn boss(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-3.0, -3.0, -2.0], [3.0, 3.0, 0.0])?;
    let c = g.add(Node::Cylinder(Cylinder::new(1.5, 0.0, 3.0)))?;
    Ok(g.add(Node::Union(Union::new(vec![a, c])))?)
}
fn boss_merged(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-3.0, -3.0, -2.0], [3.0, 3.0, 0.0])?;
    let c = g.add(Node::Cylinder(Cylinder::new(1.5, -1.0, 3.0)))?;
    Ok(g.add(Node::Union(Union::new(vec![a, c])))?)
}
fn in_boss(p: [f64; 3]) -> bool {
    in_cuboid(p, [-3.0, -3.0, -2.0], [3.0, 3.0, 0.0])
        || (p[0].hypot(p[1]) <= 1.5 && (0.0..=3.0).contains(&p[2]))
}

/// M3's golden graph's JSON, as read from the repository.
fn m3_json() -> Result<serde_json::Value, BoxError> {
    let path = format!(
        "{}/../../crates/stampino/tests/golden/m3_bracket.json",
        env!("CARGO_MANIFEST_DIR")
    );
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

/// `value`'s graph added to `g`: its nodes read, then copied in by reading the JSON again
/// into `g`'s place. Read as a whole, so the golden graph's root is returned in a graph of
/// its own; `g` is replaced by it.
fn read_into(g: &mut Graph, value: &serde_json::Value) -> Result<NodeId, BoxError> {
    let (graph, root) = stampino_param::read(&serde_json::to_vec(value)?)?;
    *g = graph;
    Ok(root)
}

fn m3(g: &mut Graph) -> Result<NodeId, BoxError> {
    read_into(g, &m3_json()?)
}

/// M3 with no tie: the upright's box taken down from −10 to −11 in its own y, into the
/// plate, and the bosses' profile from z 0 to −1 along the same cone, radius 3.125.
fn m3_merged(g: &mut Graph) -> Result<NodeId, BoxError> {
    let hex = |x: f64| format!("0x{:016x}", x.to_bits());
    let mut v = m3_json()?;
    let nodes = v["nodes"].as_array_mut().ok_or("no nodes")?;
    let upright = nodes[2]["Extrusion"]["profile"]["Polygon"].as_array_mut().ok_or("node 2")?;
    for point in upright.iter_mut() {
        if point[1] == serde_json::Value::String(hex(-10.0)) {
            point[1] = serde_json::Value::String(hex(-11.0));
        }
    }
    let cone = nodes[5]["Revolution"]["profile"]["Polygon"].as_array_mut().ok_or("node 5")?;
    *cone = vec![
        serde_json::json!([hex(0.0), hex(-1.0)]),
        serde_json::json!([hex(3.125), hex(-1.0)]),
        serde_json::json!([hex(2.0), hex(8.0)]),
        serde_json::json!([hex(0.0), hex(8.0)]),
    ];
    read_into(g, &v)
}

/// M3's bracket, each operand a closed set (as `spikes/q29-lattice-position` has it).
fn in_m3([x, y, z]: [f64; 3]) -> bool {
    let plate = x.abs() <= 30.0 && y.abs() <= 20.0 && z.abs() <= 3.0;
    let [lx, ly, lz] = [x, z - 13.0, -y];
    let upright = lx.abs() <= 15.0
        && ly.abs() <= 10.0
        && lz.abs() <= 15.0
        && lx.hypot(ly) <= 12.0
        && lz.abs() <= 10.0;
    let boss = |cx: f64, cy: f64| {
        let h = z - 3.0;
        (0.0..=8.0).contains(&h) && (x - cx).hypot(y - cy) <= 3.0 - h / 8.0
    };
    let bosses = [-20.0, 0.0, 20.0].iter().any(|cx| [-15.0, 15.0].iter().any(|cy| boss(*cx, *cy)));
    let torus = |cx: f64| (y.hypot(z) - 8.0).powi(2) + (x - cx).powi(2) <= 4.0;
    plate || upright || bosses || torus(-31.0) || torus(31.0)
}

fn fixtures() -> Vec<Fixture> {
    vec![
        Fixture {
            name: "stack",
            voxels: &SMALL_VOXELS,
            build: stack,
            merged: Some(stack_merged),
            inside: in_stack,
            planes: [&[-2.0, 2.0], &[-2.0, 2.0], &[-2.0, 0.0, 2.0]],
            ties: &[[0.5, 0.25, 0.0]],
            curved: no_curve,
        },
        Fixture {
            name: "edge",
            voxels: &SMALL_VOXELS,
            build: edge,
            merged: None,
            inside: in_edge,
            planes: [&[-2.0, 0.0, 2.0], &[-2.0, 2.0], &[-2.0, 0.0, 2.0]],
            ties: &[[0.0, 0.5, 0.0]],
            curved: no_curve,
        },
        Fixture {
            name: "flush",
            voxels: &SMALL_VOXELS,
            build: flush,
            merged: Some(flush_merged),
            inside: in_flush,
            planes: [&[-3.0, -1.0, 1.0, 3.0], &[-3.0, -1.0, 1.0, 3.0], &[-2.0, 0.0, 2.0]],
            ties: &[[1.0, 0.5, 2.0]],
            curved: no_curve,
        },
        Fixture {
            name: "coplanar",
            voxels: &SMALL_VOXELS,
            build: coplanar,
            merged: Some(coplanar_merged),
            inside: in_coplanar,
            planes: [&[-2.0, 0.0, 2.0, 4.0], &[-2.0, 2.0], &[-2.0, 2.0]],
            ties: &[[1.0, 2.0, 0.5]],
            curved: no_curve,
        },
        Fixture {
            name: "ring",
            voxels: &SMALL_VOXELS,
            build: ring,
            merged: Some(ring_merged),
            inside: in_ring,
            planes: [&[-2.0, 0.0, 2.0], &[-2.0, 0.0, 2.0], &[-1.0, 1.0]],
            ties: &[[0.0, 1.0, 0.25]],
            curved: no_curve,
        },
        Fixture {
            name: "row",
            voxels: &SMALL_VOXELS,
            build: row,
            merged: Some(row_merged),
            inside: in_row,
            planes: [&[0.0, 0.3, 0.6, 0.8999999999999999, 1.2, 1.5], &[0.0, 0.3], &[0.0, 0.3]],
            ties: &[[0.3, 0.1, 0.1]],
            curved: no_curve,
        },
        Fixture {
            name: "boss",
            voxels: &SMALL_VOXELS,
            build: boss,
            merged: Some(boss_merged),
            inside: in_boss,
            planes: [&[-3.0, 3.0], &[-3.0, 3.0], &[-2.0, 0.0, 3.0]],
            ties: &[[0.5, 0.25, 0.0]],
            curved: boss_curves,
        },
        Fixture {
            name: "m3",
            voxels: &M3_VOXELS,
            build: m3,
            merged: Some(m3_merged),
            inside: in_m3,
            planes: [&[-30.0, 30.0, -15.0, 15.0], &[-20.0, 20.0, -10.0, 10.0], &[-3.0, 3.0, 11.0, 23.0]],
            ties: &[[0.0, 15.0, 3.0], [0.5, 5.0, 3.0]],
            curved: m3_curves,
        },
        Fixture {
            name: "row10",
            voxels: &[0.25],
            build: row10,
            merged: None,
            inside: in_row10,
            planes: [row_planes(10, 1.0, 5.0, 6.0), &[-2.0, 2.0], &[1.0, 5.0]],
            ties: &[],
            curved: no_curve,
        },
        Fixture {
            name: "chain200",
            voxels: &[0.5],
            build: chain200,
            merged: None,
            inside: in_chain200,
            planes: [row_planes(200, 0.0, 2.0, 3.0), &[0.0, 2.0], &[0.0, 2.0]],
            ties: &[],
            curved: no_curve,
        },
    ]
}

/// The fixture's placements, as fractions of a voxel along x, y and z: on the lattice; alike
/// along the axes by ½, ¼ and the golden ratio's fraction; unlike, six from a seeded
/// SplitMix64.
fn placements() -> Vec<(String, [f64; 3])> {
    let mut out = vec![("on".to_owned(), [0.0; 3])];
    for f in [0.5, 0.25, 0.6180339887498949] {
        out.push((format!("alike {f}"), [f; 3]));
    }
    let mut state: u64 = 29;
    let mut next = || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        let f = (z >> 11) as f64 / (1u64 << 53) as f64;
        f
    };
    for k in 0..6 {
        let m = [next(), next(), next()];
        out.push((format!("unlike {k} ({:.4}, {:.4}, {:.4})", m[0], m[1], m[2]), m));
    }
    out
}

/// Where `p` lies against `inside`: inside where it and its 26 neighbours on the cube of
/// `e` all are (−1), outside where none is (+1), else on the boundary within `e` (0). Q29a
/// took inside by the six along the axes alone, which a point on a concave edge passes, and
/// outside by `p` alone, which a point the reference rounds off its own face passes.
fn side(inside: &dyn Fn([f64; 3]) -> bool, p: [f64; 3], e: f64) -> i8 {
    let mut count = 0;
    for k in 0..27 {
        let offset = [k % 3, (k / 3) % 3, k / 9].map(|i| (f64::from(i) - 1.0) * e);
        count += u32::from(inside([p[0] + offset[0], p[1] + offset[1], p[2] + offset[2]]));
    }
    match count {
        27 => -1,
        0 => 1,
        _ => 0,
    }
}

/// Whether `p` moved 10⁻⁹ of a voxel along Q29b's direction d, (1, √2, √3)/√6, is inside.
fn in_d(inside: &dyn Fn([f64; 3]) -> bool, p: [f64; 3], h: f64) -> bool {
    let n = 6.0_f64.sqrt();
    let d = [1.0 / n, 2.0_f64.sqrt() / n, 3.0_f64.sqrt() / n];
    inside([0, 1, 2].map(|a| p[a] + 1e-9 * h * d[a]))
}

/// The least distance, in voxels, from a voxel corner or centre to a plane face, moved.
fn least_distance(f: &Fixture, h: f64, m: [f64; 3]) -> f64 {
    let mut least = f64::INFINITY;
    for (axis, planes) in f.planes.iter().enumerate() {
        for c in planes.iter() {
            for offset in [0.0, 0.5] {
                let x = (c + m[axis]) / h - offset;
                least = least.min((x - x.round()).abs());
            }
        }
    }
    least
}

/// Whether `local`, a point before the fixture is moved, lies exactly on one of its plane
/// faces' planes: a tie M_d decides, not one a rounding of the point leaves within 10⁻⁹·h.
fn on_a_plane(f: &Fixture, local: [f64; 3]) -> bool {
    f.planes.iter().zip(local).any(|(planes, x)| planes.contains(&x))
}

/// A sample's residual class: the least j ≥ 0 such that some face's function at `local` is
/// nonzero and within 2^j units of the coordinates' rounding, f64's epsilon times the
/// largest of 1 and the coordinates' magnitudes; `None` where none is within 2^40, the
/// sample then on its faces exactly or off them, and judged.
fn residual(f: &Fixture, local: [f64; 3]) -> Option<u32> {
    let unit = f64::EPSILON * local.iter().fold(1.0_f64, |m, x| m.max(x.abs()));
    let mut values: Vec<f64> = (f.curved)(local);
    for (axis, planes) in f.planes.iter().enumerate() {
        values.extend(planes.iter().map(|c| local[axis] - c));
    }
    let least = values.iter().filter(|g| **g != 0.0).fold(f64::INFINITY, |m, g| m.min(g.abs() / unit));
    (0..=40_i32).find(|j| least <= 2.0_f64.powi(*j)).map(i32::unsigned_abs)
}

/// The faces whose function at `local` is within 10⁻³ of zero, by their index in
/// `residual`'s order (the curved faces first, then the planes along x, y and z), with it.
fn near(f: &Fixture, local: [f64; 3]) -> Vec<(usize, f64)> {
    let mut values: Vec<f64> = (f.curved)(local);
    for (axis, planes) in f.planes.iter().enumerate() {
        values.extend(planes.iter().map(|c| local[axis] - c));
    }
    values.into_iter().enumerate().filter(|(_, g)| g.abs() < 1e-3).collect()
}

/// Counts of one run, by path.
#[derive(Default, Clone)]
struct Counts(BTreeMap<&'static str, u64>, BTreeMap<(&'static str, Option<u32>), u64>);

impl Counts {
    /// A sample M_d's sign is not taken at on `path`, by its residual class.
    fn miss(&mut self, path: &'static str, class: Option<u32>) {
        *self.1.entry((path, class)).or_insert(0) += 1;
    }
    fn add(&mut self, path: &'static str, n: u64) {
        *self.0.entry(path).or_insert(0) += n;
    }
}

fn sign_of(v: f32) -> bool {
    v < 0.0
}

/// Voxels whose sign differs between `a` and `b`, over either's leaves, each counted once.
fn sign_mismatches(a: &Sdf, b: &Sdf) -> Result<u64, BoxError> {
    let mut found = std::collections::BTreeSet::new();
    for (x, y) in [(a, b), (b, a)] {
        let t = x.grid.topology();
        for leaf in t.leaf_numbers() {
            for v in t.leaf_voxels(leaf)? {
                if sign_of(x.grid.value_at(v)?) != sign_of(y.grid.value_at(v)?) {
                    if std::env::var_os("Q29A_TRACE").is_some() && found.len() < 3 {
                        println!("trace sign differs at voxel {v:?}");
                    }
                    found.insert(v);
                }
            }
        }
    }
    Ok(found.len() as u64)
}

/// The mesh's vertices in a cell whose eight voxel centres all lie inside by the reference:
/// a surface where the solid has none. A vertex lies in the cell of eight centres whose
/// signs it was made from.
fn skin(sdf: &Sdf, inside: &dyn Fn([f64; 3]) -> bool, h: f64) -> Result<u64, BoxError> {
    let mesh = surface_nets(sdf)?;
    let deep = |p: &[f64; 3]| {
        let lo = p.map(|x| (x / h - 0.5).floor());
        (0..8).all(|k| {
            let c = [0, 1, 2].map(|a| (lo[a] + f64::from((k >> a) & 1) + 0.5) * h);
            side(inside, c, 1e-6 * h) < 0
        })
    };
    let found: Vec<&[f64; 3]> = mesh.vertices.iter().filter(|p| deep(p)).collect();
    if std::env::var_os("Q29A_TRACE").is_some() {
        for p in found.iter().take(5) {
            println!("trace skin vertex {p:?}");
        }
    }
    Ok(found.len() as u64)
}

/// Whether the surface at `p` is locally a plane across `axis`, by the reference: its side
/// flips across `axis`, 10⁻⁷ of a voxel either way, at `p` and at four points a quarter of
/// a voxel beside it, so that a curved face's shift over a quarter voxel is seen.
fn planar_across(inside: &dyn Fn([f64; 3]) -> bool, p: [f64; 3], axis: usize, h: f64) -> Option<bool> {
    let d = 1e-7 * h;
    let flip = |q: [f64; 3]| {
        let (mut lo, mut hi) = (q, q);
        lo[axis] -= d;
        hi[axis] += d;
        (inside(lo), inside(hi))
    };
    let here = flip(p);
    if here.0 == here.1 {
        return None;
    }
    let others: Vec<usize> = (0..3).filter(|a| *a != axis).collect();
    for s in [-0.25 * h, 0.25 * h] {
        for t in [-0.25 * h, 0.25 * h] {
            let mut q = p;
            q[others[0]] += s;
            q[others[1]] += t;
            if flip(q) != here {
                return None;
            }
        }
    }
    // Inside on the low side: the outward normal is +e.
    Some(here.0)
}

fn moved(g: &mut Graph, root: NodeId, m: [f64; 3]) -> Result<NodeId, BoxError> {
    if m == [0.0; 3] {
        return Ok(root);
    }
    Ok(g.add(Node::Transform(Transform::new(root).moved(m)))?)
}

fn run(f: &Fixture, h: f64, label: &str, frac: [f64; 3], totals: &mut Totals) -> Result<(), BoxError> {
    let m = frac.map(|x| x * h);
    let inside = |p: [f64; 3]| (f.inside)([p[0] - m[0], p[1] - m[1], p[2] - m[2]]);
    let control = least_distance(f, h, m) >= 1e-3;
    let mut c = Counts::default();
    let _ = stampino::q29b::take_unresolved();
    let mut g = Graph::new(Unit::Millimetre);
    let local = (f.build)(&mut g)?;
    let root = moved(&mut g, local, m)?;
    let plain = Settings::new(h, Settings::DEFAULT_BAND)?;
    let sdf = evaluate(&g, root, &plain)?;
    let t = sdf.grid.topology();
    for leaf in t.leaf_numbers() {
        for v in t.leaf_voxels(leaf)? {
            let p = v.map(|i| (f64::from(i) + 0.5) * h);
            let (a, b) = (side(&inside, p, 1e-6 * h), side(&inside, p, 1e-7 * h));
            c.add("M unsure", u64::from(a != b));
            c.add("M boundary", u64::from(a == 0));
            let value = sdf.grid.value_at(v)?;
            let decided = value == 0.0 || value.abs() == stampino::q29b::EPSILON;
            if a == 0 && !decided && f64::from(value.abs()) < 1e-9 * h
                && in_d(&inside, p, h) != sign_of(value)
            {
                c.add("sdf sign near a tie, by rounding", 1);
            }
            if a == 0 && decided && in_d(&inside, p, h) != sign_of(value) {
                let local = [p[0] - m[0], p[1] - m[1], p[2] - m[2]];
                if std::env::var_os("Q29A_TRACE").is_some() && c.0.get("sdf sign on the boundary, decided (M_d)").copied().unwrap_or(0) < 3 {
                    println!("trace decided M_d at local {local:?}: inside by d {}, value {value}, on a plane {}", in_d(&inside, p, h), on_a_plane(f, local));
                }
                if on_a_plane(f, local) {
                    c.add("sdf sign on the boundary, decided, on a plane exactly (M_d)", 1);
                }
                c.add("sdf sign on the boundary, decided (M_d)", 1);
            }
            if a == 0 && in_d(&inside, p, h) != sign_of(sdf.grid.value_at(v)?) {
                if std::env::var_os("Q29A_TRACE").is_some() && c.0.get("sdf sign on the boundary (M_d)").copied().unwrap_or(0) < 3 {
                    println!("trace M_d at {p:?}: inside by d {}, value {}", in_d(&inside, p, h), sdf.grid.value_at(v)?);
                }
                c.add("sdf sign on the boundary (M_d)", 1);
                let lc = [p[0] - m[0], p[1] - m[1], p[2] - m[2]];
                if std::env::var_os("Q29C_TRACE").is_some() && residual(f, lc).is_none() {
                    println!("judged sdf h {h} {label}: local {lc:?}, value {value:e}, inside by d {}, faces near {:?}", in_d(&inside, p, h), near(f, lc));
                }
                c.miss("sdf", residual(f, lc));
            }
            if a != 0 && (a < 0) != sign_of(sdf.grid.value_at(v)?) {
                if std::env::var_os("Q29A_TRACE").is_some() && c.0.get("sdf sign").copied().unwrap_or(0) < 3 {
                    println!("trace sdf sign at {p:?}: M {a}, value {}", sdf.grid.value_at(v)?);
                }
                c.add("sdf sign", 1);
            }
        }
    }
    c.add("sdf skin", skin(&sdf, &inside, h)?);
    let mut crossings = None;
    let with = plain.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    match evaluate(&g, root, &with) {
        Err(e) => {
            if std::env::var_os("Q29A_TRACE").is_some() {
                println!("trace refused {e:?}");
            }
            c.add("hermite refused", 1);
        }
        Ok(made) => {
            let set = made.hermite.ok_or("no Hermite data")?;
            crossings = Some(set.crossings().len());
            let t = set.topology();
            for leaf in t.leaf_numbers() {
                let signs = set.signs().leaf(t, leaf)?;
                for (i, v) in t.leaf_voxels(leaf)?.enumerate() {
                    let p = v.map(|k| f64::from(k) * h);
                    let a = side(&inside, p, 1e-6 * h);
                    if a != 0 && (a < 0) != (signs[i] == 1) {
                        if std::env::var_os("Q29A_TRACE").is_some() && c.0.get("hermite sign").copied().unwrap_or(0) < 3 {
                            println!("trace hermite sign at {p:?}: M {a}, sign {}", signs[i]);
                        }
                        c.add("hermite sign", 1);
                    }
                    if a == 0 && in_d(&inside, p, h) != (signs[i] == 1) {
                        if std::env::var_os("Q29A_TRACE").is_some() && c.0.get("hermite sign on the boundary (M_d)").copied().unwrap_or(0) < 5 {
                            let local = [p[0] - m[0], p[1] - m[1], p[2] - m[2]];
                            println!("trace hermite M_d at {p:?}, local {local:?}: inside by d {}, sign {}", in_d(&inside, p, h), signs[i]);
                        }
                        c.add("hermite sign on the boundary (M_d)", 1);
                        let local = [p[0] - m[0], p[1] - m[1], p[2] - m[2]];
                        if std::env::var_os("Q29C_TRACE").is_some() && residual(f, local).is_none() {
                            println!("judged hermite h {h} {label}: local {local:?}, sign {}, inside by d {}, faces near {:?}", signs[i], in_d(&inside, p, h), near(f, local));
                        }
                        c.miss("hermite", residual(f, local));
                        if on_a_plane(f, local) {
                            c.add("hermite sign on the boundary, on a plane exactly (M_d)", 1);
                        }
                    }
                    for (axis, ax) in Axis::ALL.into_iter().enumerate() {
                        let Some(x) = set.crossings().get(leaf, ax, i) else { continue };
                        let mut q = p;
                        q[axis] += f64::from(x.fraction) * h;
                        let Some(low_inside) = planar_across(&inside, q, axis, h) else { continue };
                        c.add("hermite normals checked", 1);
                        let want = if low_inside { 1.0 } else { -1.0 };
                        let along = f64::from(x.normal[axis]) * want;
                        if 1.0 - along > 5e-13 {
                            c.add("hermite normal", 1);
                            if std::env::var_os("Q29A_TRACE").is_some() && c.0["hermite normal"] <= 5 {
                                println!("trace normal at {q:?} axis {axis}: {:?}, want {want} along it", x.normal);
                            }
                        }
                    }
                }
            }
        }
    }
    if named_mesh(&g, root, &plain).is_err() {
        c.add("named refused", 1);
    }
    let mut g2 = g.clone();
    let shell = g2.add(Node::Shell(Shell::new(root, WALL)))?;
    let shelled = evaluate(&g2, shell, &plain)?;
    let shifted = [
        offset(&sdf, R_OFFSET, Settings::DEFAULT_MAX_REGIONS)?,
        offset(&sdf, -R_OFFSET, Settings::DEFAULT_MAX_REGIONS)?,
        closing(&sdf, R_OFFSET, Settings::DEFAULT_MAX_REGIONS)?,
        opening(&sdf, R_OFFSET, Settings::DEFAULT_MAX_REGIONS)?,
    ];
    let thin = thin_walls(&sdf, WALL)?.len() as u64;
    if let Some(merged) = f.merged {
        let mut r = Graph::new(Unit::Millimetre);
        let rl = merged(&mut r)?;
        let rr = moved(&mut r, rl, m)?;
        let rsdf = evaluate(&r, rr, &plain)?;
        c.add("R sdf sign", sign_mismatches(&sdf, &rsdf)?);
        let rshell = r.add(Node::Shell(Shell::new(rr, WALL)))?;
        c.add("R shell sign", sign_mismatches(&shelled, &evaluate(&r, rshell, &plain)?)?);
        let rshifted = [
            offset(&rsdf, R_OFFSET, Settings::DEFAULT_MAX_REGIONS)?,
            offset(&rsdf, -R_OFFSET, Settings::DEFAULT_MAX_REGIONS)?,
            closing(&rsdf, R_OFFSET, Settings::DEFAULT_MAX_REGIONS)?,
            opening(&rsdf, R_OFFSET, Settings::DEFAULT_MAX_REGIONS)?,
        ];
        for (name, (a, b)) in ["R offset out", "R offset in", "R closing", "R opening"]
            .into_iter()
            .zip(shifted.iter().zip(rshifted.iter()))
        {
            c.add(name, sign_mismatches(a, b)?);
        }
        let rthin = thin_walls(&rsdf, WALL)?.len() as u64;
        c.add("R thin walls more", thin.saturating_sub(rthin));
        c.add("R thin walls fewer", rthin.saturating_sub(thin));
        // The seam's middle, a voxel's centre nearest the fixture's first shared point:
        // the inward offset's sign there, and R's.
        if let Some(tie) = f.ties.first() {
            let q = [tie[0] + m[0], tie[1] + m[1], tie[2] + m[2]];
            let v = q.map(|x| {
                let i = (x / h - 0.5).round();
                #[allow(clippy::cast_possible_truncation)]
                let i = i as i32;
                i
            });
            let (mine, theirs) = (shifted[1].grid.value_at(v)?, rshifted[1].grid.value_at(v)?);
            c.add("seam offset in outside", u64::from(!sign_of(mine)));
            c.add("seam offset in outside in R", u64::from(!sign_of(theirs)));
        }
    }
    let points: Vec<[f64; 3]> =
        f.ties.iter().map(|p| [p[0] + m[0], p[1] + m[1], p[2] + m[2]]).collect();
    let names = faces_at(&g, root, &plain, &points)?;
    c.add("E unresolved", stampino::q29b::take_unresolved());
    let line: Vec<String> = c.0.iter().filter(|(_, n)| **n > 0).map(|(k, n)| format!("{k} {n}")).collect();
    println!(
        "{} h {h:.6} {label}{}: {}; crossings {crossings:?}; faces_at {names:?}",
        f.name,
        if control { " (control)" } else { "" },
        if line.is_empty() { "nothing".to_owned() } else { line.join(", ") },
    );
    totals.add(f.name, control, &c);
    Ok(())
}

/// Totals by fixture and path, and over the control placements by path.
#[derive(Default)]
struct Totals {
    by: BTreeMap<(&'static str, &'static str), (u64, u64)>,
    control: BTreeMap<&'static str, (u64, u64)>,
    runs: BTreeMap<&'static str, (u64, u64)>,
    residuals: BTreeMap<(&'static str, &'static str, Option<u32>), u64>,
}

impl Totals {
    fn add(&mut self, fixture: &'static str, control: bool, c: &Counts) {
        for ((path, class), n) in &c.1 {
            *self.residuals.entry((fixture, path, *class)).or_insert(0) += n;
        }
        let runs = self.runs.entry(fixture).or_insert((0, 0));
        runs.0 += 1;
        runs.1 += u64::from(control);
        for (path, n) in &c.0 {
            let e = self.by.entry((fixture, path)).or_insert((0, 0));
            e.0 += u64::from(*n > 0);
            e.1 += n;
            if control {
                let e = self.control.entry(path).or_insert((0, 0));
                e.0 += u64::from(*n > 0);
                e.1 += n;
            }
        }
    }
}

/// Two boxes, one on the other, overlapping by `o` along z, moved off the lattice: φ at the
/// overlap's middle, which the solid, one box, holds 2 deep, and the inward offset and the
/// opening there by `R_OFFSET`, against the one box's. No tie but at `o` zero.
fn overlaps() -> Result<(), BoxError> {
    let h = 0.25;
    let m = [0.0371, 0.0529, 0.0613];
    let v = m.map(|x: f64| {
        #[allow(clippy::cast_possible_truncation)]
        let i = (x / h - 0.5).round() as i32;
        i
    });
    let mut r = Graph::new(Unit::Millimetre);
    let one = cuboid(&mut r, [-2.0, -2.0, -2.0], [2.0, 2.0, 2.0])?;
    let one = moved(&mut r, one, m)?;
    let rsdf = evaluate(&r, one, &Settings::new(h, Settings::DEFAULT_BAND)?)?;
    let rin = offset(&rsdf, -R_OFFSET, Settings::DEFAULT_MAX_REGIONS)?.grid.value_at(v)?;
    let ropen = opening(&rsdf, R_OFFSET, Settings::DEFAULT_MAX_REGIONS)?.grid.value_at(v)?;
    println!("overlap one box: φ at the middle {}, inward offset {rin}, opening {ropen}", rsdf.grid.value_at(v)?);
    for o in [0.0_f64, 0.2, 0.6, 0.9, 1.2] {
        let mut g = Graph::new(Unit::Millimetre);
        let a = cuboid(&mut g, [-2.0, -2.0, -2.0], [2.0, 2.0, 0.5 * o])?;
        let b = cuboid(&mut g, [-2.0, -2.0, -0.5 * o], [2.0, 2.0, 2.0])?;
        let u = g.add(Node::Union(Union::new(vec![a, b])))?;
        let root = moved(&mut g, u, m)?;
        let sdf = evaluate(&g, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?;
        let inward = offset(&sdf, -R_OFFSET, Settings::DEFAULT_MAX_REGIONS)?.grid.value_at(v)?;
        let open = opening(&sdf, R_OFFSET, Settings::DEFAULT_MAX_REGIONS)?.grid.value_at(v)?;
        let said = |x: f32| if x < 0.0 { "inside" } else { "outside, parted" };
        println!(
            "overlap {o}: φ at the middle {}, inward offset {inward} ({}), opening {open} ({})",
            sdf.grid.value_at(v)?,
            said(inward),
            said(open)
        );
    }
    Ok(())
}

fn breps() -> Result<(), BoxError> {
    for f in fixtures() {
        let mut g = Graph::new(Unit::Millimetre);
        let root = (f.build)(&mut g)?;
        let mine = match g.representation(root)? {
            Representation::Brep(b) => match stampino_brep::brep(&b) {
                Ok(brep) => format!("made, {} faces", brep.face_names().len()),
                Err(e) => format!("refused {e:?}"),
            },
            _ => "SDF only".to_owned(),
        };
        let theirs = match f.merged {
            None => "none".to_owned(),
            Some(merged) => {
                let mut r = Graph::new(Unit::Millimetre);
                let rr = merged(&mut r)?;
                match r.representation(rr)? {
                    Representation::Brep(b) => match stampino_brep::brep(&b) {
                        Ok(brep) => format!("made, {} faces", brep.face_names().len()),
                        Err(e) => format!("refused {e:?}"),
                    },
                    _ => "SDF only".to_owned(),
                }
            }
        };
        println!("brep {}: {mine}; its R {theirs}", f.name);
    }
    Ok(())
}

fn main() -> Result<(), BoxError> {
    println!("## procedure {}", stampino::q29b::mode());
    let pi2 = std::f64::consts::FRAC_PI_2;
    for (what, angle) in [
        ("π/2's f64", pi2),
        ("3 of a pattern of 4, as copy_angle", std::f64::consts::TAU * 3.0 / 4.0),
        ("11·(π/2)'s rounding", 11.0 * pi2),
        ("11π/2's nearest f64", 17.278_759_594_743_864),
        ("1.5707963267949, written short", 1.570_796_326_794_9),
    ] {
        let (sin, cos) = stampino::q29b::sin_cos(angle);
        let exact = [sin, cos].iter().all(|x| *x == 0.0 || x.abs() == 1.0);
        println!("turn {what} {angle:e}: sin {sin:e} cos {cos:e}, exact {exact}");
    }
    let only = std::env::args().nth(1);
    let mut totals = Totals::default();
    for f in fixtures() {
        if only.as_deref().is_some_and(|o| o != f.name && o != "brep") {
            continue;
        }
        if matches!(only.as_deref(), Some("brep" | "overlaps")) {
            break;
        }
        for &h in f.voxels {
            if let Ok(only_h) = std::env::var("Q29B_ONLY_H") {
                if format!("{h:.6}") != only_h {
                    continue;
                }
            }
            for (label, frac) in placements() {
                run(&f, h, &label, frac, &mut totals)?;
            }
        }
    }
    if only.is_none() || only.as_deref() == Some("brep") {
        breps()?;
    }
    if only.is_none() || only.as_deref() == Some("overlaps") {
        overlaps()?;
    }
    println!("## totals: runs failing and count, by fixture and path");
    for (fixture, (runs, control)) in &totals.runs {
        println!("{fixture}: {runs} runs, {control} of them control placements");
    }
    for ((fixture, path), (runs, n)) in &totals.by {
        println!("{fixture} {path}: {runs} runs, {n}");
    }
    println!("## totals over the control placements, by path");
    for (path, (runs, n)) in &totals.control {
        println!("control {path}: {runs} runs, {n}");
    }
    println!("## samples whose sign M_d does not take, by fixture, path and residual class (j: within 2^j units, none: judged)");
    for ((fixture, path, class), n) in &totals.residuals {
        let class = class.map_or("none".to_owned(), |j| format!("j {j}"));
        println!("residual {fixture} {path} {class}: {n}");
    }
    Ok(())
}
