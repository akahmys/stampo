//! M6's acceptance (ROADMAP.md): a part filled with a graded lattice written as an SDF and
//! an STL here; its STEP is refused, by `stampo-brep`'s acceptance, which reads its graph as
//! checked in, `tests/golden/m6_filled.json` (ADR-0059).
//!
//! The part, in millimetres:
//! - a box of 40 × 30 × 20 about the origin, less a box of 36 × 26 × 16 about it: a closed
//!   wall of 2;
//! - its cavity filled with a body-centred lattice of cells of 8, its corners on the
//!   multiples of 8, its struts' radius 0.8 at z = −8 growing linearly to 1.6 at z = 8,
//!   cut by the cavity's box;
//! - the two joined by the union.

/// What the tests share.
pub mod common;

use common::hex;

use std::error::Error;
use std::sync::OnceLock;

use brodo::cache::{self, CacheEntry, from_bytes};
use brodo::frozen::freeze;
use brodo::meta::SDF_KEY;
use brodo::slice::{Axis, ColorMap, Slice, render, to_bytes};
use stampo::{Sdf, Settings, Unit, evaluate, surface_nets, write_stl};
use stampo_param::primitives::cuboid;
use stampo_param::{
    Difference, Graph, Lattice, LatticeCell, Law, Node, NodeId, Union, canonical, graph_hash, read,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;
const SIZE: f64 = 8.0;
const OUTER: [f64; 3] = [20.0, 15.0, 10.0];
const INNER: [f64; 3] = [18.0, 13.0, 8.0];

/// The part's graph and its root.
fn filled() -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let outer = cuboid(&mut graph, OUTER.map(|e| 2.0 * e))?;
    let inner = cuboid(&mut graph, INNER.map(|e| 2.0 * e))?;
    let wall = graph.add(Node::Difference(Difference::new(outer, inner)))?;
    let radius = graph.add(Node::Law(Law::through(&[[-8.0, 0.8], [8.0, 1.6]])?))?;
    let lattice = Lattice::new(LatticeCell::BodyCentred, inner, radius, SIZE);
    let lattice = graph.add(Node::Lattice(lattice))?;
    let root = graph.add(Node::Union(Union::new(vec![wall, lattice])))?;
    Ok((graph, root))
}

/// The part's SDF, evaluated once for every test of the binary that reads it.
fn sdf() -> Result<&'static Sdf, BoxError> {
    static CELL: OnceLock<Result<Sdf, String>> = OnceLock::new();
    CELL.get_or_init(|| {
        let (graph, root) = filled().map_err(|e| e.to_string())?;
        let settings: Settings = common::settings(H).map_err(|e| e.to_string())?;
        evaluate(&graph, root, &settings).map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(|e| e.clone().into())
}

/// The part's graph's hash, written in format 4. It changes only with the canonical format
/// or `filled`, and is changed like a tolerance: by ADR (TESTING.md T2).
const FILLED_HASH: &str = "7298baaacec8ff5c3ba47859ef4cc91594a5248c1d327e9a46501d8ef4ee842b";

/// The graph reads back to its own bytes, keeps its hash, and is the file checked in for
/// `stampo-brep`'s acceptance, byte for byte.
#[test]
fn the_part_s_graph_is_the_file_checked_in() -> Result<(), BoxError> {
    let (graph, root) = filled()?;
    let bytes = canonical(&graph, root)?;
    let (again, again_root) = read(&bytes)?;
    assert!(canonical(&again, again_root)? == bytes, "read back otherwise");
    assert_eq!(hex(graph_hash(&graph, root)?), FILLED_HASH);
    let name = format!("{}/tests/golden/m6_filled.json", env!("CARGO_MANIFEST_DIR"));
    assert!(std::fs::read(&name)? == bytes, "{name}");
    Ok(())
}

/// The distance to a box of half sizes `half` about the origin.
fn cube(p: [f64; 3], half: [f64; 3]) -> f64 {
    let q = [0, 1, 2].map(|k| p[k].abs() - half[k]);
    let outside = q.iter().map(|e| e.max(0.0).powi(2)).sum::<f64>().sqrt();
    outside + q[0].max(q[1]).max(q[2]).min(0.0)
}

/// The distance from `p` to the segment from `a` to `b`, by its foot's parameter clamped.
fn segment(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [0, 1, 2].map(|k| b[k] - a[k]);
    let w = [0, 1, 2].map(|k| p[k] - a[k]);
    let t = ((w[0] * d[0] + w[1] * d[1] + w[2] * d[2]) / (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]))
        .clamp(0.0, 1.0);
    let e = [0, 1, 2].map(|k| w[k] - t * d[k]);
    (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt()
}

/// The radius at `z`: 0.8 to z = −8, 1.6 from z = 8, the line between.
fn radius(z: f64) -> f64 {
    0.8 + 0.8 * ((z + 8.0) / 16.0).clamp(0.0, 1.0)
}

/// The least distance from `p` to a body-centred strut, each from a cell's corner to its
/// centre. A strut nearer than a cell's edge lies in a cell within one of `p`'s, since a
/// strut lies within its own cell: the 27 cells about `p`'s.
fn struts(p: [f64; 3]) -> f64 {
    let at = p.map(|c| (c / SIZE).floor());
    let mut least = f64::INFINITY;
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let o = [at[0] + f64::from(dx), at[1] + f64::from(dy), at[2] + f64::from(dz)]
                    .map(|c| c * SIZE);
                let centre = o.map(|c| c + 0.5 * SIZE);
                for corner in 0..8 {
                    let a = [0, 1, 2].map(|k| o[k] + SIZE * f64::from((corner >> k) & 1));
                    least = least.min(segment(p, a, centre));
                }
            }
        }
    }
    least
}

/// The part's field worked out apart from the code (TESTING.md T8): the wall, the larger of
/// the outer box's distance and the inner's negated; the lattice, the larger of the inner
/// box's distance and the struts' least less the radius; the smaller of the two.
fn want(p: [f64; 3]) -> f64 {
    let (o, i) = (cube(p, OUTER), cube(p, INNER));
    o.max(-i).min(i.max(struts(p) - radius(p[2])))
}

/// Every voxel of the box from (−22, −17, −12) to (22, 17, 12), the part and its band, is
/// `want` clamped to the band and rounded to `f32`, bit for bit.
#[test]
fn the_part_s_sdf_is_its_wall_and_lattice_worked_out() -> Result<(), BoxError> {
    let grid = &sdf()?.grid;
    let (mut lattice, mut apart) = (0_usize, 0_usize);
    for z in -24..24 {
        for y in -34..34 {
            for x in -44..44 {
                let v = [x, y, z];
                let p = common::centre(v, H);
                let wanted = want(p).clamp(-BAND, BAND);
                #[expect(clippy::cast_possible_truncation, reason = "the grid's f32")]
                let wanted = wanted as f32;
                let got = grid.value_at(v)?;
                apart += usize::from(got.to_bits() != wanted.to_bits());
                lattice += usize::from(cube(p, INNER) < 0.0 && wanted < 0.0);
            }
        }
    }
    assert_eq!(apart, 0, "voxels apart from the worked-out field");
    assert!(lattice > 10_000, "{lattice} voxels of struts inside");
    Ok(())
}

/// The part's SDF written as a cache file's bytes states the SDF convention and reads back
/// as evaluated, bit for bit.
#[test]
fn the_part_s_sdf_is_written_and_read_back() -> Result<(), BoxError> {
    let sdf = sdf()?;
    let entry = CacheEntry::new(&sdf.meta, sdf.grid.topology(), sdf.grid.field())?;
    let file = from_bytes(&cache::to_bytes(&[entry], &cache::WriteOptions::new())?)?;
    let grids = file.grids();
    let first = grids.first().ok_or("no grid")?;
    assert!(first.meta().extra.contains_key(SDF_KEY), "{:?}", first.meta());
    let (t, f) = first.view::<f32>()?.thaw()?;
    let frozen = freeze(sdf.grid.topology(), sdf.grid.field())?;
    assert!(freeze(&t, &f)?.as_bytes() == frozen.as_bytes(), "the SDF read back differs");
    Ok(())
}

/// The triangles of a binary STL: an 80-byte header, a count, and 50 bytes a triangle, its
/// normal's three `f32`s, its corners' nine, and two bytes.
fn triangles(stl: &[u8]) -> Result<Vec<[[f64; 3]; 3]>, BoxError> {
    let count = u32::from_le_bytes(stl.get(80..84).ok_or("no count")?.try_into()?);
    let (records, rest) = stl[84..].as_chunks::<50>();
    assert!(rest.is_empty(), "a record cut short");
    let mut out = Vec::new();
    for record in records {
        let mut corners = [[0.0; 3]; 3];
        for (value, bytes) in corners.iter_mut().flatten().zip(record[12..48].as_chunks::<4>().0) {
            *value = f64::from(f32::from_le_bytes(*bytes));
        }
        out.push(corners);
    }
    assert_eq!(out.len(), usize::try_from(count)?, "the count written");
    Ok(out)
}

/// How far a vertex of the STL may lie from the surface worked out, by `want`: half a
/// voxel, 0.2211 at most measured (2026-12-22), where the mesh cuts a sharp edge.
const OFF: f64 = 0.25;

/// How far the STL's volume may be from the part's, as a fraction of it: 1.5e-4 measured
/// (2026-12-22).
const VOLUME: f64 = 1e-3;

/// The part's mesh is closed, every edge shared by an even number of triangles, with no
/// edge pinched, and is written as an STL, whose triangles read back lie within `OFF` of the
/// surface worked out and enclose, facing outwards, its volume within `VOLUME`: that of the
/// cells of half a voxel whose centres `want` puts inside.
#[test]
fn the_part_s_mesh_is_closed_and_written_as_stl() -> Result<(), BoxError> {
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
    let written = triangles(&stl)?;
    assert_eq!(written.len(), mesh.triangles.len(), "triangles written");
    let off = written.iter().flatten().map(|p| want(*p).abs()).fold(0.0, f64::max);
    // By the divergence theorem, each triangle's tetrahedron to the origin.
    let volume: f64 = written
        .iter()
        .map(|[a, b, c]| {
            (a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0
        })
        .sum();
    let half = 0.5 * H;
    let mut cells = 0_usize;
    for z in -40..40 {
        for y in -60..60 {
            for x in -80..80 {
                cells += usize::from(want(common::centre([x, y, z], half)) < 0.0);
            }
        }
    }
    let exact = common::float(cells) * half.powi(3);
    let apart = (volume - exact).abs() / exact;
    assert!(off <= OFF, "a vertex {off} from the surface");
    assert!(apart <= VOLUME, "volume {volume}, worked out {exact}");
    Ok(())
}

/// Writes the part's SDF, its frozen bytes, its STL, its graph and two sections, across y
/// by the struts' centres and across z, to `out/m6/`, for a look. Ignored: it writes files.
#[test]
#[ignore = "needs a person or agent to look at out/m6/"]
fn write_the_part_for_a_look() -> Result<(), BoxError> {
    let dir = format!("{}/../../out/m6", env!("CARGO_MANIFEST_DIR"));
    std::fs::create_dir_all(&dir)?;
    let sdf = sdf()?;
    let frozen = freeze(sdf.grid.topology(), sdf.grid.field())?;
    std::fs::write(format!("{dir}/filled.sdf.bin"), frozen.as_bytes())?;
    std::fs::write(format!("{dir}/filled.stl"), write_stl(&surface_nets(sdf)?)?)?;
    let (graph, root) = filled()?;
    std::fs::write(format!("{dir}/filled.json"), canonical(&graph, root)?)?;
    let map = ColorMap::Diverging { limit: BAND };
    for (name, slice) in [
        ("across_y", Slice::new(Axis::Y, 8, [-44, -24], [44, 24])),
        ("across_z", Slice::new(Axis::Z, 8, [-44, -34], [44, 34])),
    ] {
        let image = render(sdf.grid.topology(), sdf.grid.field(), slice, map)?;
        std::fs::write(format!("{dir}/{name}.png"), to_bytes(&image)?)?;
    }
    Ok(())
}
