//! M3's acceptance (ROADMAP.md): a part placed by translations and by rotations about other
//! axes than z, an intersection and a linear pattern among its nodes, written as an SDF and
//! an STL here, and as STEP by `stampino-brep`'s acceptance, which reads its graph as checked
//! in, `tests/golden/m3_bracket.json`.
//!
//! The bracket, in millimetres:
//! - a base, a box of 60 × 40 × 6 about the origin;
//! - a boss, a cylinder of radius 12 from z = −10 to 10 less what lies past y = ±10, the
//!   intersection with a box of 30 × 20 × 30, turned 90° about x and moved up 13, so that
//!   its axis lies along y, its ends at y = ±10, and its flats lie on the base, z = 3, and
//!   on top, z = 23;
//! - six pins, a frustum of radius 3 at its foot and 2 at its top, 8 high, in a row of three
//!   20 apart along x, the row twice 30 apart along y, moved by (−20, −15, 3) onto the base;
//! - two lugs: a torus of radius 8, its tube 2, turned 90° about y and moved to x = −31, so
//!   that its tube crosses the base's end at x = −30; and that lug mirrored in x = 0.

use std::error::Error;
use std::sync::OnceLock;

use brodo::frozen::freeze;
use stampino::{Sdf, Settings, Unit, evaluate, surface_nets, write_stl};
use stampino_param::primitives::{cone, cuboid, torus};
use stampino_param::{
    Cylinder, Graph, GraphError, Intersection, LinearPattern, Node, NodeId, Transform, Union,
    canonical, graph_hash, read,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;

/// The bracket's graph and its root.
fn bracket() -> Result<(Graph, NodeId), GraphError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let base = cuboid(&mut graph, [60.0, 40.0, 6.0])?;
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(12.0, -10.0, 10.0)))?;
    let block = cuboid(&mut graph, [30.0, 20.0, 30.0])?;
    let boss = graph.add(Node::Intersection(Intersection::new(cylinder, block)))?;
    let quarter = 90.0_f64.to_radians();
    let boss = Transform::new(boss).turned([1.0, 0.0, 0.0], quarter).moved([0.0, 0.0, 13.0]);
    let boss = graph.add(Node::Transform(boss))?;
    let pin = cone(&mut graph, 3.0, 2.0, 8.0)?;
    let row = graph.add(Node::LinearPattern(LinearPattern::new(pin, [20.0, 0.0, 0.0], 3.0)))?;
    let grid = graph.add(Node::LinearPattern(LinearPattern::new(row, [0.0, 30.0, 0.0], 2.0)))?;
    let pins = graph.add(Node::Transform(Transform::new(grid).moved([-20.0, -15.0, 3.0])))?;
    let ring = torus(&mut graph, 8.0, 2.0)?;
    let lug = Transform::new(ring).turned([0.0, 1.0, 0.0], quarter).moved([-31.0, 0.0, 0.0]);
    let lug = graph.add(Node::Transform(lug))?;
    let other = graph.add(Node::Transform(Transform::new(lug).mirrored([1.0, 0.0, 0.0])))?;
    let root = graph.add(Node::Union(Union::new(vec![base, boss, pins, lug, other])))?;
    Ok((graph, root))
}

fn settings() -> Result<Settings, BoxError> {
    Ok(Settings::new(H, Settings::DEFAULT_BAND)?)
}

/// The bracket's SDF, evaluated once for every test of the binary that reads it.
fn sdf() -> Result<&'static Sdf, BoxError> {
    static CELL: OnceLock<Result<Sdf, String>> = OnceLock::new();
    CELL.get_or_init(|| {
        let (graph, root) = bracket().map_err(|e| e.to_string())?;
        let settings = settings().map_err(|e| e.to_string())?;
        evaluate(&graph, root, &settings).map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(|e| e.clone().into())
}

fn hex(hash: [u8; 32]) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// The bracket's graph's hash, written in format 4 (2026-11-22; format 3's 934c16df…). It changes only with the
/// canonical format or `bracket`, and is changed like a tolerance: by ADR (TESTING.md T2).
const BRACKET_HASH: &str = "b8e4f0f25473d0cbb5056857fac4192d8c4f877f0f1020214a11a506aea19969";

/// The graph reads back to its own bytes, keeps its hash, and is the file checked in for
/// `stampino-brep`'s acceptance, byte for byte.
#[test]
fn the_bracket_s_graph_is_the_file_checked_in() -> Result<(), BoxError> {
    let (graph, root) = bracket()?;
    let bytes = canonical(&graph, root)?;
    let (again, again_root) = read(&bytes)?;
    assert!(canonical(&again, again_root)? == bytes, "read back otherwise");
    assert_eq!(hex(graph_hash(&graph, root)?), BRACKET_HASH);
    let name = format!("{}/tests/golden/m3_bracket.json", env!("CARGO_MANIFEST_DIR"));
    assert!(std::fs::read(&name)? == bytes, "{name}");
    Ok(())
}

/// The signed distance in the plane to the closed polygon `vertices`, negative inside
/// (tests/primitives.rs's).
fn polygon(p: [f64; 2], vertices: &[[f64; 2]]) -> f64 {
    let (mut nearest, mut inside) = (f64::INFINITY, false);
    for (k, a) in vertices.iter().enumerate() {
        let b = vertices[(k + 1) % vertices.len()];
        let (e, w) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0.0, 1.0);
        nearest = nearest.min((w[0] - t * e[0]).hypot(w[1] - t * e[1]));
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * e[0] {
            inside = !inside;
        }
    }
    if inside { -nearest } else { nearest }
}

/// The distance to a box of half sizes `half` about the origin.
fn cube(p: [f64; 3], half: [f64; 3]) -> f64 {
    let q = [0, 1, 2].map(|k| p[k].abs() - half[k]);
    let outside = q.iter().map(|e| e.max(0.0).powi(2)).sum::<f64>().sqrt();
    outside + q[0].max(q[1]).max(q[2]).min(0.0)
}

/// The bracket's field worked out apart from the code (TESTING.md T8): the least of its
/// parts', each by its closed form at the point taken back by its placement. The boss's
/// point is (x, z − 13, −y), a quarter turn about x undone; a lug's tube is the circle of
/// radius 8 about the x axis at x = ∓31, the mirror's sign; the boss is the larger of its
/// operands', as an intersection is (ARCHITECTURE.md §5).
fn want([x, y, z]: [f64; 3]) -> f64 {
    let base = cube([x, y, z], [30.0, 20.0, 3.0]);
    let q = [x, z - 13.0, -y];
    let d = [q[0].hypot(q[1]) - 12.0, q[2].abs() - 10.0];
    let cylinder = d[0].max(0.0).hypot(d[1].max(0.0)) + d[0].max(d[1]).min(0.0);
    let boss = cylinder.max(cube(q, [15.0, 10.0, 15.0]));
    let section = [[-3.0, 0.0], [3.0, 0.0], [2.0, 8.0], [-2.0, 8.0]];
    let pins = [-20.0, 0.0, 20.0]
        .into_iter()
        .flat_map(|i| [-15.0, 15.0].map(|j| polygon([(x - i).hypot(y - j), z - 3.0], &section)))
        .fold(f64::INFINITY, f64::min);
    let lugs = [-31.0, 31.0].map(|c| (z.hypot(y) - 8.0).hypot(x - c) - 2.0);
    base.min(boss).min(pins).min(lugs[0]).min(lugs[1])
}

/// Every voxel of the box from (−42, −24, −8) to (42, 24, 28), the bracket and its band, is
/// `want` within 2 × 10⁻⁶ (tests/primitives.rs's), measured (2026-11-09) at 0 over all of
/// them. A part a quarter of a voxel off its place, a lug moved by 0.25, differs by up to
/// 0.25 at its surface (measured the same day), far past the bound.
#[test]
fn the_bracket_s_sdf_is_its_parts_worked_out() -> Result<(), BoxError> {
    let grid = &sdf()?.grid;
    let mut inside = 0_usize;
    for z in -16..56 {
        for y in -48..48 {
            for x in -84..84 {
                let v = [x, y, z];
                let p = v.map(|i| (f64::from(i) + 0.5) * H);
                #[expect(clippy::cast_possible_truncation, reason = "the SDF stores f32")]
                let wanted = want(p).clamp(-BAND, BAND) as f32;
                let got = grid.value_at(v)?;
                assert!((got - wanted).abs() <= 2e-6, "{v:?}: {got} instead of {wanted}");
                inside += usize::from(wanted < 0.0);
            }
        }
    }
    assert!(inside > 100_000, "{inside} voxels inside");
    // Each placed part is inside where it alone puts it, so that a part lost or left
    // unplaced is not hidden by another: the boss above the base, a pin's axis and each lug's
    // tube above the base, at the voxels whose centres these points are.
    for p in [[0.25, 0.25, 20.25], [20.25, 15.25, 8.25], [-30.75, 0.25, 8.25], [30.75, 0.25, 8.25]]
    {
        #[expect(clippy::cast_possible_truncation, reason = "voxel indices of a small box")]
        let v = p.map(|c| (c / H - 0.5).round() as i32);
        assert!(grid.value_at(v)? < 0.0 && want(p) < 0.0, "{p:?}: outside");
    }
    Ok(())
}

/// The bracket's mesh is closed, every edge shared by an even number of triangles, and is
/// written as an STL.
#[test]
fn the_bracket_s_mesh_is_closed_and_written_as_stl() -> Result<(), BoxError> {
    let mesh = surface_nets(sdf()?)?;
    let mut edges = std::collections::BTreeMap::new();
    for [a, b, c] in &mesh.triangles {
        for (p, q) in [(a, b), (b, c), (c, a)] {
            *edges.entry((p.min(q), p.max(q))).or_insert(0_u32) += 1;
        }
    }
    let open = edges.values().filter(|n| **n % 2 == 1).count();
    let pinched = edges.values().filter(|n| **n > 2).count();
    assert!(!mesh.triangles.is_empty(), "no triangles");
    assert_eq!(open, 0, "{open} edges of {} triangles on a hole", mesh.triangles.len());
    // Surface Nets pinches where two sheets meet at an edge of four triangles
    // (ARCHITECTURE.md §5.1): 8 of 84 368 triangles' edges, measured (2026-11-09).
    assert!(pinched < mesh.triangles.len() / 100, "{pinched} pinched edges");
    let stl = write_stl(&mesh)?;
    // A binary STL: an 80-byte header, a count, and 50 bytes a triangle.
    assert_eq!(stl.len(), 84 + 50 * mesh.triangles.len());
    Ok(())
}

/// Writes the bracket's SDF, its frozen bytes, and its STL to `out/m3/`, for a look
/// (TESTING.md T7). Ignored: it writes files.
#[test]
#[ignore = "needs a person or agent to look at out/m3/"]
fn write_the_bracket_for_a_look() -> Result<(), BoxError> {
    let dir = format!("{}/../../out/m3", env!("CARGO_MANIFEST_DIR"));
    std::fs::create_dir_all(&dir)?;
    let sdf = sdf()?;
    let frozen = freeze(sdf.grid.topology(), sdf.grid.field())?;
    std::fs::write(format!("{dir}/bracket.sdf.bin"), frozen.as_bytes())?;
    std::fs::write(format!("{dir}/bracket.stl"), write_stl(&surface_nets(sdf)?)?)?;
    Ok(())
}
