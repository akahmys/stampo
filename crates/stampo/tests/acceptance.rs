//! M1's acceptance (ROADMAP.md): an impeller with curved blades and a volute casing, each a
//! template, the user's code, expanded into a graph and output as an SDF and an STL.
//!
//! - `radial_impeller`: a hub turned from a disc and a boss, and n blades, each the ruled
//!   surface between a backswept logarithmic spiral, θ = −k·m′, on the discs' maps at
//!   z = −1 and z = h, from radius r₁ to r₂, k the wrap over ln(r₂/r₁), thickened by a law
//!   thin at the leading edge, in a circular pattern.
//! - `volute`: a casing, an outer scroll less an inner one, the passage, less the impeller's
//!   room, a cylinder; both scrolls a regular 24-gon turned 1.9π about z, its centre from
//!   ρ = 46 to 54 and its radius growing from 4 to 9, the outer by the wall's thickness more.

/// What the tests share.
pub mod common;

use common::hex;

use std::error::Error;
use std::f64::consts::PI;
use std::sync::OnceLock;

use brodo::cache::{CacheEntry, WriteOptions, from_bytes, to_bytes};
use brodo::frozen::freeze;
use brodo::hermite::HermiteView;
use brodo::meta::SDF_KEY;
use brodo::slice::{Axis, ColorMap, Image, Slice, render};
use stampo::{Sdf, Settings, Unit, evaluate, surface_nets, thin_walls, write_stl};
use stampo_param::{
    CircularPattern, Curve, Cylinder, Difference, Graph, GraphError, Law, MeridionalMap, Node,
    NodeId, OnMap, Profile, Revolution, Ruled, Scroll, Template, Thickening, Union, Value,
    canonical, graph_hash, instantiate, read,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 1.0;

/// The value of the parameter node `id`.
fn value(graph: &Graph, id: NodeId) -> Result<f64, GraphError> {
    graph.number(Value::Scalar(id))
}

struct RadialImpeller;

impl Template for RadialImpeller {
    fn name(&self) -> &str {
        "radial_impeller"
    }

    fn parameters(&self) -> Vec<(String, f64)> {
        [("n", 7.0), ("r1", 12.0), ("r2", 38.0), ("h", 8.0), ("wrap", 60.0), ("thickness", 2.0)]
            .into_iter()
            .map(|(name, v)| (name.to_owned(), v))
            .collect()
    }

    fn unit(&self) -> Unit {
        Unit::Millimetre
    }

    fn build(&self, graph: &mut Graph, parameters: &[NodeId]) -> Result<NodeId, GraphError> {
        let &[n, r1, r2, h, wrap, thickness] = parameters else { return Err(GraphError::NoNodes) };
        let [r1, r2, h, wrap, thickness] = [r1, r2, h, wrap, thickness].map(|id| value(graph, id));
        let (r1, r2, h, wrap, thickness) = (r1?, r2?, h?, wrap?, thickness?);
        let hub =
            vec![[0.0, -3.0], [40.0, -3.0], [40.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]];
        let hub = graph.add(Node::Revolution(Revolution::new(hub)))?;
        // On a disc's map ρ = r₁·e^{m′}, so the blade runs over m′ from 0 to ln(r₂/r₁).
        let length = (r2 / r1).ln();
        let line = Curve::polyline(vec![[0.0, 0.0], [length, -wrap.to_radians()]]);
        let line = graph.add(Node::Curve(line))?;
        let mut paths = Vec::new();
        for z in [-1.0, h] {
            let disc = graph.add(Node::Curve(Curve::polyline(vec![[r1, z], [r2, z]])))?;
            let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
            paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
        }
        let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
        // 0.3 of the thickness at the leading edge, 0.5 at the trailing, all of it midway.
        let middle = 2.0 * thickness - 0.4 * thickness;
        let law = Law::new(
            2,
            vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            vec![0.3 * thickness, middle, 0.5 * thickness],
            vec![1.0; 3],
        );
        let law = graph.add(Node::Law(law))?;
        let blade = graph.add(Node::Thickening(Thickening::new(surface, law, 1.7)))?;
        let blades = graph.add(Node::CircularPattern(CircularPattern::of(blade, n)))?;
        graph.add(Node::Union(Union::new(vec![hub, blades])))
    }
}

struct Volute;

/// A regular 24-gon of radius 1 about the origin.
fn polygon() -> Vec<[f64; 2]> {
    (0..24_u32).map(|k| f64::from(k) * PI / 12.0).map(|a| [a.cos(), a.sin()]).collect()
}

impl Template for Volute {
    fn name(&self) -> &str {
        "volute"
    }

    fn parameters(&self) -> Vec<(String, f64)> {
        [
            ("r_from", 4.0),
            ("r_to", 9.0),
            ("rho_from", 46.0),
            ("rho_to", 54.0),
            ("wall", 3.0),
            ("z", 4.0),
        ]
        .into_iter()
        .map(|(name, v)| (name.to_owned(), v))
        .collect()
    }

    fn unit(&self) -> Unit {
        Unit::Millimetre
    }

    fn build(&self, graph: &mut Graph, parameters: &[NodeId]) -> Result<NodeId, GraphError> {
        let &[r_from, r_to, rho_from, rho_to, wall, z] = parameters else {
            return Err(GraphError::NoNodes);
        };
        let [r_from, r_to, rho_from, rho_to, wall] =
            [r_from, r_to, rho_from, rho_to, wall].map(|id| value(graph, id));
        let (r_from, r_to, rho_from, rho_to, wall) = (r_from?, r_to?, rho_from?, rho_to?, wall?);
        let span = [Value::Number(0.0), Value::Number(1.9 * PI)];
        let centre = graph.add(Node::Law(Law::linear(rho_from, rho_to)))?;
        let scroll = |graph: &mut Graph, grow: f64| -> Result<NodeId, GraphError> {
            let scale = graph.add(Node::Law(Law::linear(r_from + grow, r_to + grow)))?;
            let profile = Profile::Polygon(polygon());
            graph.add(Node::Scroll(Scroll::new(profile, [centre, scale], z, span, 1.5)))
        };
        let outer = scroll(graph, wall)?;
        let passage = scroll(graph, 0.0)?;
        let shell = graph.add(Node::Difference(Difference::new(outer, passage)))?;
        // The slot into the passage: through the inner wall, at most at ρ 45, to ρ 46, and 3
        // up and down from the passage's centre, within its smallest radius, 4, where the
        // wall stands about upright, so that it is cut across, not grazed.
        let z = value(graph, z)?;
        let room = graph.add(Node::Cylinder(Cylinder::new(46.0, z - 3.0, z + 3.0)))?;
        graph.add(Node::Difference(Difference::new(shell, room)))
    }
}

fn expanded(template: &dyn Template) -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = instantiate(&mut graph, template, &[])?;
    Ok((graph, root))
}

fn sdf((graph, root): &(Graph, NodeId)) -> Result<Sdf, BoxError> {
    Ok(evaluate(graph, *root, &Settings::new(H, Settings::DEFAULT_BAND)?)?)
}

/// A part's SDF, evaluated once for every test of the binary that reads it.
fn part(
    cell: &'static OnceLock<Result<Sdf, String>>,
    template: &dyn Template,
) -> Result<&'static Sdf, BoxError> {
    cell.get_or_init(|| expanded(template).and_then(|g| sdf(&g)).map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| e.clone().into())
}

fn impeller() -> Result<&'static Sdf, BoxError> {
    static CELL: OnceLock<Result<Sdf, String>> = OnceLock::new();
    part(&CELL, &RadialImpeller)
}

fn volute() -> Result<&'static Sdf, BoxError> {
    static CELL: OnceLock<Result<Sdf, String>> = OnceLock::new();
    part(&CELL, &Volute)
}

/// The parts' graphs' hashes, written in format 4 (2026-11-22; format 3's were a757f521… and
/// ecf6bd7e…, changed by ADR-0019's amendment, the graph carrying its unit). They change only
/// with the canonical format or the templates, and are changed like a tolerance: by ADR
/// (TESTING.md T2).
const IMPELLER_HASH: &str = "37f3d0edba1038851a0e36462212c8e9f1b0495577f48fffd3f78caf5bbfaeb4";
const VOLUTE_HASH: &str = "04ab5c0079c6c685d05dabbb66a34cb3ab92d899aca7bd32523245c424f4ec10";

#[test]
fn the_parts_write_read_back_and_keep_their_hashes() -> Result<(), BoxError> {
    for (template, pinned) in
        [(&RadialImpeller as &dyn Template, IMPELLER_HASH), (&Volute, VOLUTE_HASH)]
    {
        let (graph, root) = expanded(template)?;
        let bytes = canonical(&graph, root)?;
        let (again, again_root) = read(&bytes)?;
        assert!(canonical(&again, again_root)? == bytes, "{}", template.name());
        assert_eq!(hex(graph_hash(&graph, root)?), pinned, "{}", template.name());
    }
    Ok(())
}

/// The parts' graphs as checked in, `tests/golden/m1_<template>.json`, for M2's acceptance
/// to write as B-reps (ROADMAP.md): each is its template's canonical serialization, byte for
/// byte, so its hash is the one pinned above.
#[test]
fn the_parts_graphs_are_the_files_checked_in() -> Result<(), BoxError> {
    for template in [&RadialImpeller as &dyn Template, &Volute] {
        let (graph, root) = expanded(template)?;
        let name =
            format!("{}/tests/golden/m1_{}.json", env!("CARGO_MANIFEST_DIR"), template.name());
        assert!(std::fs::read(&name)? == canonical(&graph, root)?, "{name}");
    }
    Ok(())
}

/// Around the circle of radius 25 at z = 4, halfway up, the impeller is inside along as
/// many arcs as it has blades. Worked out first: at radius 25 a blade is 0.64 of the way
/// along, by ln(25/12)/ln(38/12), so about 1.8 thick, wider than a voxel, and the blades
/// are 51° apart.
#[test]
fn the_impeller_has_its_blades() -> Result<(), BoxError> {
    let sdf = impeller()?;
    let steps = 3600_u32;
    let inside: Vec<bool> = (0..steps)
        .map(|k| {
            let a = f64::from(k) * 2.0 * PI / f64::from(steps);
            let v = [25.0 * a.cos(), 25.0 * a.sin(), 4.0].map(|c| (c / H - 0.5).round());
            #[expect(clippy::cast_possible_truncation, reason = "voxel indices of a small box")]
            let v = v.map(|c| c as i32);
            sdf.grid.value_at(v).is_ok_and(|d| d < 0.0)
        })
        .collect();
    let arcs =
        inside.iter().zip(inside.iter().cycle().skip(1)).filter(|(a, b)| !**a && **b).count();
    assert_eq!(arcs, 7);
    Ok(())
}

/// The casing's walls, 3 thick, have no medial voxel shallower than 1.5 / 2 (TESTING.md T11).
/// The impeller declares no minimum wall: its blades thin to 0.6 at their leading edges by
/// design, under a voxel at 1 mm, so the check would report their edges.
#[test]
fn the_casing_s_walls_are_thick_enough() -> Result<(), BoxError> {
    let (graph, root) = expanded(&Volute)?;
    let s = Settings::new(1.0, Settings::DEFAULT_BAND)?;
    let thin = thin_walls(&graph, root, &s, 1.5)?;
    assert!(thin.is_empty(), "{} thin voxels, the first at {:?}", thin.len(), thin.first());
    Ok(())
}

/// Each part's mesh is closed: every edge of its triangles is shared by an even number,
/// none lying on a hole.
#[test]
fn the_parts_meshes_are_closed() -> Result<(), BoxError> {
    for (name, sdf) in [("volute", volute()?), ("impeller", impeller()?)] {
        let mesh = surface_nets(sdf)?;
        let mut edges = std::collections::BTreeMap::new();
        for [a, b, c] in &mesh.triangles {
            for (p, q) in [(a, b), (b, c), (c, a)] {
                *edges.entry((p.min(q), p.max(q))).or_insert(0_u32) += 1;
            }
        }
        let open = edges.values().filter(|n| **n % 2 == 1).count();
        let pinched = edges.values().filter(|n| **n > 2).count();
        assert!(!mesh.triangles.is_empty(), "{name}: no triangles");
        assert_eq!(open, 0, "{name}: {open} edges of {} triangles on a hole", mesh.triangles.len());
        // Surface Nets pinches where a part is thinner than a cell: two sheets meet at an
        // edge of four triangles (ARCHITECTURE.md §5.1). Measured (2026-10-25) at 1 mm: 98 on
        // the volute, some on the impeller's thin leading edges; none on a hole.
        assert!(pinched < mesh.triangles.len() / 100, "{name}: {pinched} pinched edges");
        assert!(!write_stl(&mesh)?.is_empty());
    }
    Ok(())
}

/// The cross-sections kept: across the impeller's axis halfway up its blades, z = 4.5, and
/// along the axis through each part, the plane y = 0.5, the voxels' centres nearest those.
fn slices() -> Result<[(&'static str, Image); 3], BoxError> {
    let map = ColorMap::Diverging { limit: f64::from(Settings::DEFAULT_BAND) * H };
    let (impeller, volute) = (&impeller()?.grid, &volute()?.grid);
    let axial = Slice::new(Axis::Z, 4, [-45, -45], [45, 45]);
    let meridional = Slice::new(Axis::Y, 0, [-70, -10], [70, 20]);
    Ok([
        ("m1_impeller_axial", render(impeller.topology(), impeller.field(), axial, map)?),
        ("m1_impeller_meridional", render(impeller.topology(), impeller.field(), meridional, map)?),
        ("m1_volute_meridional", render(volute.topology(), volute.field(), meridional, map)?),
    ])
}

fn decode(bytes: &[u8]) -> Result<Image, BoxError> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info()?;
    let mut rgba = vec![0; reader.output_buffer_size().ok_or("no buffer size")?];
    let info = reader.next_frame(&mut rgba)?;
    rgba.truncate(info.buffer_size());
    Ok(Image::new(info.width, info.height, rgba))
}

#[test]
fn cross_sections_keep_their_golden_pixels() -> Result<(), BoxError> {
    for (name, image) in slices()? {
        let path = format!("{}/tests/golden/{name}.png", env!("CARGO_MANIFEST_DIR"));
        let golden = decode(&std::fs::read(&path)?)?;
        assert_eq!((image.width, image.height), (golden.width, golden.height), "{name}: size");
        assert!(image.rgba == golden.rgba, "{name}: pixels differ from {path}");
    }
    Ok(())
}

/// The impeller's SDF and its Hermite data, as the entries of one brodo cache file: the SDF
/// first, named `sdf` by brodo's SDF convention, then the set `impeller` (ADR-0020).
fn impeller_entries() -> Result<Vec<CacheEntry>, BoxError> {
    let (graph, root) = expanded(&RadialImpeller)?;
    let settings =
        Settings::new(H, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(&graph, root, &settings)?;
    let set = sdf.hermite.as_ref().ok_or("no Hermite data")?;
    let mut entries = vec![CacheEntry::new(&sdf.meta, sdf.grid.topology(), sdf.grid.field())?];
    entries.extend(set.entries("impeller", &sdf.hermite_meta())?);
    Ok(entries)
}

/// Writes the impeller's cache file, its SDF and its Hermite data, to
/// `out/m1/impeller.cache` by `brodo::cache::write`, a file for other readers to be checked
/// against (ROADMAP.md §1), and reads it back by brodo's reader: `to_bytes`'s bytes, its SDF
/// the one evaluated without Hermite data, bit for bit, stating the SDF convention, and the
/// set checked whole (brodo's formats §3.4, §4.2). Ignored: it writes a file, and its Hermite
/// data takes about 110 s in the dev profile (2026-10-28).
#[test]
#[ignore = "needs a reader outside the repository to check out/m1/impeller.cache against"]
fn write_the_impeller_s_cache_file() -> Result<(), BoxError> {
    let dir = format!("{}/../../out/m1", env!("CARGO_MANIFEST_DIR"));
    std::fs::create_dir_all(&dir)?;
    let path = std::path::PathBuf::from(format!("{dir}/impeller.cache"));
    let entries = impeller_entries()?;
    let options = WriteOptions::new();
    brodo::cache::write(&path, &entries, &options)?;
    let bytes = std::fs::read(&path)?;
    assert!(bytes == to_bytes(&entries, &options)?, "the file is not to_bytes's");
    let file = from_bytes(&bytes)?;
    let (grids, entries) = (file.grids(), file.bytes_entries());
    assert_eq!((grids.len(), entries.len()), (2, 1), "the SDF, the set's signs and crossings");
    let first = grids.first().ok_or("no grid")?;
    let meta = first.meta();
    assert!(meta.name == "sdf" && meta.extra.contains_key(SDF_KEY), "{meta:?}");
    let (t, f) = first.view::<f32>()?.thaw()?;
    let plain = impeller()?;
    let frozen = freeze(plain.grid.topology(), plain.grid.field())?;
    assert!(freeze(&t, &f)?.as_bytes() == frozen.as_bytes(), "the SDF read back differs");
    HermiteView::find(&file, "impeller")?;
    Ok(())
}

/// Writes each part's SDF, its frozen bytes, and its STL to `out/m1/`, and the
/// cross-sections to `out/slices/`, for a look (TESTING.md T7). Ignored: it writes files.
#[test]
#[ignore = "needs a person or agent to look at out/m1/ and out/slices/m1_*.png"]
fn write_the_parts_for_a_look() -> Result<(), BoxError> {
    let root = format!("{}/../../out", env!("CARGO_MANIFEST_DIR"));
    std::fs::create_dir_all(format!("{root}/m1"))?;
    std::fs::create_dir_all(format!("{root}/slices"))?;
    for (name, sdf) in [("impeller", impeller()?), ("volute", volute()?)] {
        let frozen = freeze(sdf.grid.topology(), sdf.grid.field())?;
        std::fs::write(format!("{root}/m1/{name}.sdf.bin"), frozen.as_bytes())?;
        std::fs::write(format!("{root}/m1/{name}.stl"), write_stl(&surface_nets(sdf)?)?)?;
    }
    for (name, image) in slices()? {
        std::fs::write(format!("{root}/slices/{name}.png"), brodo::slice::to_bytes(&image)?)?;
    }
    Ok(())
}
