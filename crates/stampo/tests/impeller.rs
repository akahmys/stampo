//! M0's example impeller (ROADMAP.md): an open impeller, a hub turned from an L-shaped
//! profile and six cylindrical blades, each a curved band extruded along z, in a circular
//! pattern. Its cross-sections keep the pixels of their golden images (TESTING.md §1,
//! ADR-0010).
//!
//! The graph is built here, by the test, as a user's template would build it.

use std::error::Error;
use std::f64::consts::{PI, TAU};

use brodo::grid::Grid;
use brodo::slice::{Axis, ColorMap, Image, Slice, encode_png, render};
use stampo::{Settings, Unit, evaluate, surface_nets, write_stl};
use stampo_param::{
    CircularPattern, Extrusion, Graph, Node, NodeId, Revolution, Union, graph_hash,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
/// The blades.
const BLADES: u32 = 6;
/// A blade's centreline: an arc of radius 24 from radius 11, inside the boss, to radius 38
/// on the disc, turned back 50°; the blade is 2 thick and spans z from 3, in the disc, to 14.
const BLADE_ARC: f64 = 24.0;
const BLADE_FROM: f64 = 11.0;
const BLADE_TO: f64 = 38.0;
const BLADE_TURN_DEGREES: f64 = -50.0;
const BLADE_HALF_THICKNESS: f64 = 1.0;
const BLADE_Z: (f64, f64) = (3.0, 14.0);
/// Points along each side of a blade.
const BLADE_POINTS: u32 = 16;

/// The hub's profile in (ρ, z): a disc from ρ 6 to 40, z 0 to 4, and a boss from ρ 6 to 12
/// up to z 14; below ρ 6, the bore.
const HUB: [[f64; 2]; 6] =
    [[6.0, 0.0], [40.0, 0.0], [40.0, 4.0], [12.0, 4.0], [12.0, 14.0], [6.0, 14.0]];

/// A blade's profile: the arc's points offset each side by half the thickness, out along
/// one side and back along the other.
fn blade() -> Vec<[f64; 2]> {
    let (from, to) = ([BLADE_FROM, 0.0], {
        let (s, c) = BLADE_TURN_DEGREES.to_radians().sin_cos();
        [BLADE_TO * c, BLADE_TO * s]
    });
    // The arc's centre: on the chord's bisector, on the side where the blade's radius grows
    // and its angle falls all the way out; on the other side it runs along the boss, then
    // hooks back.
    let mid = [0.5 * (from[0] + to[0]), 0.5 * (from[1] + to[1])];
    let chord = [to[0] - from[0], to[1] - from[1]];
    let length = chord[0].hypot(chord[1]);
    let off = (BLADE_ARC * BLADE_ARC - 0.25 * length * length).sqrt() / length;
    let centre = [mid[0] + chord[1] * off, mid[1] - chord[0] * off];
    let angle = |p: [f64; 2]| (p[1] - centre[1]).atan2(p[0] - centre[0]);
    // The short way round from one end to the other: atan2 wraps at ±π.
    let a0 = angle(from);
    let a1 = a0 + (angle(to) - a0 + PI).rem_euclid(TAU) - PI;
    let side = |radius: f64| -> Vec<[f64; 2]> {
        (0..BLADE_POINTS)
            .map(|i| {
                let a = a0 + (a1 - a0) * f64::from(i) / f64::from(BLADE_POINTS - 1);
                [centre[0] + radius * a.cos(), centre[1] + radius * a.sin()]
            })
            .collect()
    };
    let mut profile = side(BLADE_ARC + BLADE_HALF_THICKNESS);
    profile.extend(side(BLADE_ARC - BLADE_HALF_THICKNESS).into_iter().rev());
    profile
}

/// The impeller's graph, and its root.
fn graph() -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new();
    let hub = graph.add(Node::Revolution(Revolution::new(HUB.to_vec())))?;
    let blade = graph.add(Node::Extrusion(Extrusion::new(blade(), BLADE_Z.0, BLADE_Z.1)))?;
    let blades = graph.add(Node::CircularPattern(CircularPattern::new(blade, BLADES)))?;
    let root = graph.add(Node::Union(Union::new(vec![hub, blades])))?;
    Ok((graph, root))
}

fn impeller() -> Result<Grid<f32>, BoxError> {
    let (graph, root) = graph()?;
    Ok(evaluate(&graph, root, &Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?)?.grid)
}

/// The cross-sections kept: across the axis at z = 8.75, halfway up the blades, and along
/// it through the plane y = 0.25, the voxels' centres nearest those planes.
fn slices() -> Result<[(&'static str, Image); 2], BoxError> {
    let grid = impeller()?;
    let map = ColorMap::Diverging { limit: f64::from(Settings::DEFAULT_BAND) * H };
    let axial = Slice { axis: Axis::Z, position: 17, min: [-88, -88], max: [88, 88] };
    let meridional = Slice { axis: Axis::Y, position: 0, min: [-88, -6], max: [88, 34] };
    let (t, f) = (grid.topology(), grid.field());
    Ok([
        ("impeller_axial", render(t, f, axial, map)?),
        ("impeller_meridional", render(t, f, meridional, map)?),
    ])
}

fn decode(bytes: &[u8]) -> Result<Image, BoxError> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info()?;
    let mut rgba = vec![0; reader.output_buffer_size().ok_or("no buffer size")?];
    let info = reader.next_frame(&mut rgba)?;
    rgba.truncate(info.buffer_size());
    Ok(Image { width: info.width, height: info.height, rgba })
}

/// The blade's profile is what it is meant to be (TESTING.md T9): along each side, out from
/// the boss, the distance from the axis grows and the angle falls, from about radius 11 at
/// 0° to about 38 at −50°. Worked out for this blade (2026-10-24): each side's radius grows
/// by at least 1.29 a step, from 10.6 or 11.4 to 37.2 or 38.8, its angle from +4.6° or −5.0°
/// to −49.2° or −50.8°.
#[test]
fn the_blade_is_built_as_meant() {
    let profile = blade();
    let points = usize::try_from(BLADE_POINTS).unwrap_or(usize::MAX);
    assert_eq!(profile.len(), 2 * points);
    let (outer, inner) = profile.split_at(points);
    let inner: Vec<[f64; 2]> = inner.iter().rev().copied().collect();
    for (name, side) in [("outer", outer), ("inner", &inner[..])] {
        let radius: Vec<f64> = side.iter().map(|[x, y]| x.hypot(*y)).collect();
        let degrees: Vec<f64> = side.iter().map(|[x, y]| y.atan2(*x).to_degrees()).collect();
        assert!(radius.windows(2).all(|w| w[1] > w[0]), "{name}: radius grows {radius:?}");
        assert!(degrees.windows(2).all(|w| w[1] < w[0]), "{name}: angle falls {degrees:?}");
        let (r0, r1) = (radius[0], radius[points - 1]);
        let (a0, a1) = (degrees[0], degrees[points - 1]);
        assert!((10.0..12.0).contains(&r0) && (37.0..40.0).contains(&r1), "{name}: {r0} to {r1}");
        assert!(
            (-6.0..6.0).contains(&a0) && (-52.0..-48.0).contains(&a1),
            "{name}: {a0}° to {a1}°"
        );
    }
}

/// The impeller graph's hash, as written in format 3 (2026-10-25; format 1's was 8f49c0c7…,
/// changed by ADR-0012's amendment on profiles, format 2's 2b285aaa…, changed by its
/// amendment on scalars and templates). It changes only with the
/// canonical format or the graph, and is changed like a tolerance: by ADR (TESTING.md T2).
const IMPELLER_HASH: &str = "494054b48843b0bf3b6a304acab474e653f7140deb584f52ca39005bd65f7a73";

#[test]
fn the_impeller_keeps_its_hash() -> Result<(), BoxError> {
    let (graph, root) = graph()?;
    let hex: String = graph_hash(&graph, root)?.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(hex, IMPELLER_HASH);
    Ok(())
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

#[test]
fn the_same_image_encodes_to_the_same_bytes_and_decodes_back() -> Result<(), BoxError> {
    for (name, image) in slices()? {
        let bytes = encode_png(&image)?;
        assert!(encode_png(&image)? == bytes, "{name}");
        assert!(decode(&bytes)? == image, "{name}");
    }
    Ok(())
}

/// Writes the cross-sections to `out/slices/`, and the impeller as STL to `out/`, for a
/// look (TESTING.md T7). Ignored: it writes files.
#[test]
#[ignore = "needs a person or agent to look at out/slices/impeller_*.png and out/impeller.stl"]
fn write_cross_sections_for_a_look() -> Result<(), BoxError> {
    let dir = format!("{}/../../out/slices", env!("CARGO_MANIFEST_DIR"));
    std::fs::create_dir_all(&dir)?;
    for (name, image) in slices()? {
        std::fs::write(format!("{dir}/{name}.png"), encode_png(&image)?)?;
    }
    let (graph, root) = graph()?;
    let sdf = evaluate(&graph, root, &Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?)?;
    let stl = format!("{}/../../out/impeller.stl", env!("CARGO_MANIFEST_DIR"));
    std::fs::write(stl, write_stl(&surface_nets(&sdf)?)?)?;
    Ok(())
}
