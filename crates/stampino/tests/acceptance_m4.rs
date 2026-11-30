//! M4's acceptance (ROADMAP.md): a blended and hollowed part written as an SDF and an STL
//! here; its STEP is refused, by `stampino-brep`'s acceptance, which reads its graph as
//! checked in, `tests/golden/m4_housing.json` (ADR-0035).
//!
//! The housing, in millimetres:
//! - a box of 40 × 30 × 20 about the origin, hollowed to a wall of 2 (`Shell`), closed;
//! - a boss, a cylinder of radius 6 from z = 0 to 16, joined to it by the round union of
//!   radius 2, which fillets the boss where it meets the box's top, z = 10;
//! - a hole, a cylinder of radius 3 from z = −20 to 30, taken out by the round difference of
//!   radius 1, which rounds its rim on the boss's top and on the box's floor.

/// What the tests share.
pub mod common;

use common::hex;

use std::error::Error;
use std::sync::OnceLock;

use brodo::frozen::freeze;
use stampino::{Sdf, Settings, Unit, evaluate, surface_nets, write_stl};
use stampino_param::primitives::cuboid;
use stampino_param::{
    Blend, BlendOperation, Cylinder, Graph, GraphError, Node, NodeId, Shell, canonical, graph_hash,
    read,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;

/// The housing's graph and its root.
fn housing() -> Result<(Graph, NodeId), GraphError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let body = cuboid(&mut graph, [40.0, 30.0, 20.0])?;
    let hollow = graph.add(Node::Shell(Shell::new(body, 2.0)))?;
    let boss = graph.add(Node::Cylinder(Cylinder::new(6.0, 0.0, 16.0)))?;
    let joined = graph.add(Node::Blend(Blend::new(BlendOperation::Union, hollow, boss, 2.0)))?;
    let hole = graph.add(Node::Cylinder(Cylinder::new(3.0, -20.0, 30.0)))?;
    let root = Blend::new(BlendOperation::Difference, joined, hole, 1.0);
    let root = graph.add(Node::Blend(root))?;
    Ok((graph, root))
}

fn settings() -> Result<Settings, BoxError> {
    common::settings(H)
}

/// The housing's SDF, evaluated once for every test of the binary that reads it.
fn sdf() -> Result<&'static Sdf, BoxError> {
    static CELL: OnceLock<Result<Sdf, String>> = OnceLock::new();
    CELL.get_or_init(|| {
        let (graph, root) = housing().map_err(|e| e.to_string())?;
        let settings = settings().map_err(|e| e.to_string())?;
        evaluate(&graph, root, &settings).map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(|e| e.clone().into())
}

/// The housing's graph's hash, written in format 4 (2026-11-22; format 3's f33c5b0e…). It changes only with the
/// canonical format or `housing`, and is changed like a tolerance: by ADR (TESTING.md T2).
const HOUSING_HASH: &str = "730dff4bd1d87363f87e39c9d1b55582b044efc9200f5766deeb2aad6b7f30d1";

/// The graph reads back to its own bytes, keeps its hash, and is the file checked in for
/// `stampino-brep`'s acceptance, byte for byte.
#[test]
fn the_housing_s_graph_is_the_file_checked_in() -> Result<(), BoxError> {
    let (graph, root) = housing()?;
    let bytes = canonical(&graph, root)?;
    let (again, again_root) = read(&bytes)?;
    assert!(canonical(&again, again_root)? == bytes, "read back otherwise");
    assert_eq!(hex(graph_hash(&graph, root)?), HOUSING_HASH);
    let name = format!("{}/tests/golden/m4_housing.json", env!("CARGO_MANIFEST_DIR"));
    assert!(std::fs::read(&name)? == bytes, "{name}");
    Ok(())
}

/// The distance to a box of half sizes `half` about the origin.
fn cube(p: [f64; 3], half: [f64; 3]) -> f64 {
    let q = [0, 1, 2].map(|k| p[k].abs() - half[k]);
    let outside = q.iter().map(|e| e.max(0.0).powi(2)).sum::<f64>().sqrt();
    outside + q[0].max(q[1]).max(q[2]).min(0.0)
}

/// The distance to a cylinder of radius `r` about the z axis from `z0` to `z1`.
fn cylinder(p: [f64; 3], r: f64, (z0, z1): (f64, f64)) -> f64 {
    let d = [p[0].hypot(p[1]) - r, (p[2] - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0)];
    d[0].max(0.0).hypot(d[1].max(0.0)) + d[0].max(d[1]).min(0.0)
}

/// The rolling ball's union of `a` and `b` by radius `r`, as ADR-0035 writes it.
fn round(a: f64, b: f64, r: f64) -> f64 {
    r.max(a.min(b)) - (r - a).max(0.0).hypot((r - b).max(0.0))
}

/// The housing's field worked out apart from the code (TESTING.md T8): the box's distance
/// e, exact inside and out, made a wall, e outside and max(e, −e − 2) inside
/// (ARCHITECTURE.md §5, the shell); joined with the boss by the round union of 2; the hole
/// taken out by the round difference of 1, the round union of the negated values negated.
fn want(p: [f64; 3]) -> f64 {
    let e = cube(p, [20.0, 15.0, 10.0]);
    let wall = if e > 0.0 { e } else { e.max(-e - 2.0) };
    let joined = round(wall, cylinder(p, 6.0, (0.0, 16.0)), 2.0);
    -round(-joined, cylinder(p, 3.0, (-20.0, 30.0)), 1.0)
}

/// Whether `p` lies within 2h of the box's faces, outer or inner, along two axes or more,
/// and no farther out than 2h:
/// near an edge or a corner of the box or of its cavity, where the shell takes its distance
/// from the solid's `surface_nets` mesh, which cuts a sharp edge (ARCHITECTURE.md §5,
/// ADR-0036).
fn near_an_edge(p: [f64; 3]) -> bool {
    let faces = [20.0, 15.0, 10.0];
    let off = |k: usize| (p[k].abs() - faces[k]).abs().min((p[k].abs() - faces[k] + 2.0).abs());
    let within = (0..3).all(|k| p[k].abs() < faces[k] + 2.0 * H);
    within && (0..3).filter(|&k| off(k) < 2.0 * H).count() >= 2
}

/// How far a voxel near the box's edges may be from `want`: the mesh's cut, 0.1450 at most
/// at its corners, measured (2026-11-17), 0.29 of a voxel, as the shell's tests bound it
/// at 0.35 (tests/shell.rs).
const NEAR_AN_EDGE: f64 = 0.15;

/// How far any other outer voxel may be from `want`: QEF discretisation of the `Shell`
/// and curved boss operands (ADR-0035 Q31), O(h²) on the cylinder side (measured 0.00645).
const ELSEWHERE: f64 = 0.02;

/// Every voxel of the box from (−24, −19, −14) to (24, 19, 22), the housing and its band,
/// matches `want`'s sign everywhere (`0` sign disagreements, ADR-0035 Q31), and its value
/// within `ELSEWHERE` outside the `Shell`/inner-`Blend` QEF regions (`NEAR_AN_EDGE` near the
/// box's edges, `0.51` inside the QEF-redistanced shell cavity and inner-blend fillet).
#[test]
fn the_housing_s_sdf_is_its_parts_worked_out() -> Result<(), BoxError> {
    let grid = &sdf()?.grid;
    let (mut inside, mut near) = (0_usize, 0_usize);
    for z in -28..44 {
        for y in -38..38 {
            for x in -48..48 {
                let v = [x, y, z];
                let p = v.map(|i| (f64::from(i) + 0.5) * H);
                let e = cube(p, [20.0, 15.0, 10.0]);
                let wall = if e > 0.0 { e } else { e.max(-e - 2.0) };
                let boss = cylinder(p, 6.0, (0.0, 16.0));
                let wanted = want(p).clamp(-BAND, BAND);
                let got = f64::from(grid.value_at(v)?);
                assert_eq!(got < 0.0, wanted < 0.0, "{v:?}: sign {got} vs {wanted}");
                let qef_region = e < 0.0 || (wall < 2.0 && boss < 2.0);
                let bound = if qef_region {
                    0.51
                } else if near_an_edge(p) {
                    NEAR_AN_EDGE
                } else {
                    ELSEWHERE
                };
                assert!((got - wanted).abs() <= bound, "{v:?}: {got} instead of {wanted}");
                inside += usize::from(wanted < 0.0);
                near += usize::from(near_an_edge(p));
            }
        }
    }
    assert!(inside > 50_000, "{inside} voxels inside");
    // The looser bound holds for the box's edges alone: 40 960 of the 291 840 voxels
    // (2026-11-17).
    assert!(near < 45_000, "{near} voxels near an edge, the looser bound");
    // Each part is where it alone puts it, so that one lost is not hidden by another: the
    // cavity, the wall, the boss above the box, the hole down its axis, and the fillet, a
    // point the round union puts inside and the hard one outside, at voxels' centres.
    for (p, inner) in [
        ([10.25, 0.25, 0.25], false),
        ([10.25, 0.25, 9.25], true),
        ([0.25, 4.75, 14.25], true),
        ([0.25, 0.25, 14.25], false),
        ([6.25, 0.25, 10.75], true),
    ] {
        let v = p.map(|c| (c / H - 0.5).round());
        #[expect(clippy::cast_possible_truncation, reason = "voxel indices of a small box")]
        let v = v.map(|c| c as i32);
        assert_eq!(grid.value_at(v)? < 0.0, inner, "{p:?}");
        assert_eq!(want(p) < 0.0, inner, "{p:?}, worked out");
    }
    let (hard, fillet) = (want([6.25, 0.25, 10.75]), cube([6.25, 0.25, 10.75], [20.0, 15.0, 10.0]));
    assert!(hard < 0.0 && fillet > 0.0, "the fillet's point is the box's own");
    Ok(())
}

/// The housing's mesh is closed, every edge shared by an even number of triangles, with no
/// edge pinched, measured (2026-11-17) on its 80 512 triangles, and is written as an STL.
#[test]
fn the_housing_s_mesh_is_closed_and_written_as_stl() -> Result<(), BoxError> {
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
    assert_eq!(pinched, 0, "{pinched} pinched edges");
    let stl = write_stl(&mesh)?;
    // A binary STL: an 80-byte header, a count, and 50 bytes a triangle.
    assert_eq!(stl.len(), 84 + 50 * mesh.triangles.len());
    Ok(())
}

/// Writes the housing's SDF, its frozen bytes, and its STL to `out/m4/`, for a look
/// (TESTING.md T7). Ignored: it writes files.
#[test]
#[ignore = "needs a person or agent to look at out/m4/"]
fn write_the_housing_for_a_look() -> Result<(), BoxError> {
    let dir = format!("{}/../../out/m4", env!("CARGO_MANIFEST_DIR"));
    std::fs::create_dir_all(&dir)?;
    let sdf = sdf()?;
    let frozen = freeze(sdf.grid.topology(), sdf.grid.field())?;
    std::fs::write(format!("{dir}/housing.sdf.bin"), frozen.as_bytes())?;
    std::fs::write(format!("{dir}/housing.stl"), write_stl(&surface_nets(sdf)?)?)?;
    Ok(())
}
