//! Q30d: Q30 from the consumers' side. A dilation D distributes over a union, an erosion E
//! over an intersection and a difference (E(A ∖ B) = E(A) ∖ D(B)), each exactly; what they
//! do not distribute over, a union eroded and an intersection or a difference dilated, is
//! where φ is no distance, inside a union's seams and outside a difference's convex edges.
//! (A) At every leaf voxel's centre within the band, the stage by which φ is shown to be the
//! distance (`stampino::q30c`, Q30c's), counted by the range each consumer needs: inside, an
//! erosion's sign within 0.5 (an inward offset, an opening's first step, thin walls), a
//! shell's within 1, its values over the band; outside, a dilation's sign within 0.5 (an
//! outward offset, a closing's first step), its values over the band. Of each, what is left
//! unshown: hidden, a deciding term's nearest point inside another operand, or no distance,
//! a term that is not one. (B) A thickening dilated by r as the same thickening of τ + 2r,
//! and `HEAD`'s offset by r of its SDF, each set against the dilation's membership by the
//! distance to the plate's mesh at an eighth of the voxel, where that lies past the mesh's
//! error from r.

use std::collections::BTreeMap;

use stampino::q30c::Stage;
use stampino::{Settings, Unit, evaluate, offset};
use stampino_param::{
    CircularPattern, Curve, Cylinder, Difference, Extrusion, Graph, Intersection, Law, MeridionalMap, Node, NodeId,
    OnMap, Ruled, Thickening, Transform, Union,
};

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type Build = fn(&mut Graph) -> Result<NodeId, BoxError>;

fn cuboid(g: &mut Graph, lo: [f64; 3], hi: [f64; 3]) -> Result<NodeId, BoxError> {
    let square = vec![[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]];
    Ok(g.add(Node::Extrusion(Extrusion::new(square, lo[2], hi[2])))?)
}

fn stack(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-2.0, -2.0, -2.0], [2.0, 2.0, 0.0])?;
    let b = cuboid(g, [-2.0, -2.0, 0.0], [2.0, 2.0, 2.0])?;
    Ok(g.add(Node::Union(Union::new(vec![a, b])))?)
}

fn edge(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-2.0, -2.0, -2.0], [0.0, 2.0, 0.0])?;
    let b = cuboid(g, [0.0, -2.0, 0.0], [2.0, 2.0, 2.0])?;
    Ok(g.add(Node::Union(Union::new(vec![a, b])))?)
}

fn flush(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-3.0, -3.0, -2.0], [3.0, 3.0, 2.0])?;
    let b = cuboid(g, [-1.0, -1.0, 0.0], [1.0, 1.0, 2.0])?;
    Ok(g.add(Node::Difference(Difference::new(a, b)))?)
}

fn coplanar(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-2.0, -2.0, -2.0], [2.0, 2.0, 2.0])?;
    let b = cuboid(g, [0.0, -2.0, -2.0], [4.0, 2.0, 2.0])?;
    Ok(g.add(Node::Intersection(Intersection::new(a, b)))?)
}

fn ring(g: &mut Graph) -> Result<NodeId, BoxError> {
    let block = cuboid(g, [0.0, 0.0, -1.0], [2.0, 2.0, 1.0])?;
    Ok(g.add(Node::CircularPattern(CircularPattern::new(block, 4)))?)
}

fn boss(g: &mut Graph) -> Result<NodeId, BoxError> {
    let a = cuboid(g, [-3.0, -3.0, -2.0], [3.0, 3.0, 0.0])?;
    let c = g.add(Node::Cylinder(Cylinder::new(1.5, 0.0, 3.0)))?;
    Ok(g.add(Node::Union(Union::new(vec![a, c])))?)
}

/// A plate thickened by `thickness` from a ruled surface between two meridians, as
/// `tests/write.rs`' plate.
fn plate(g: &mut Graph, thickness: f64) -> Result<NodeId, BoxError> {
    const LENGTH: f64 = 1.386_294_361_119_890_6;
    let line = g.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, 0.0]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = g.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = g.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(g.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = g.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = g.add(Node::Law(Law::constant(thickness)))?;
    Ok(g.add(Node::Thickening(Thickening::new(surface, law, 1.0)))?)
}

/// A golden graph, as read from the repository.
fn golden(name: &str) -> Result<(Graph, NodeId), BoxError> {
    let path = format!("{}/../../crates/stampino/tests/golden/{name}.json", env!("CARGO_MANIFEST_DIR"));
    Ok(stampino_param::read(&std::fs::read(path)?)?)
}

/// The ranges, each its name, its side (inside where true), and its reach from the
/// boundary in φ, none for the whole band.
const RANGES: [(&str, bool, Option<f64>); 5] = [
    ("erosion's sign, inside within 0.5", true, Some(0.5)),
    ("shell's sign, inside within 1", true, Some(1.0)),
    ("erosion's values, inside the band", true, None),
    ("dilation's sign, outside within 0.5", false, Some(0.5)),
    ("dilation's values, outside the band", false, None),
];

#[derive(Default)]
struct Tally(BTreeMap<(usize, Stage), u64>);

fn tally(t: &mut Tally, graph: &Graph, root: NodeId, h: f64) -> Result<(), BoxError> {
    let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
    for (_, phi, stage) in stampino::q30c::stages(graph, root, &settings, settings.band_width())? {
        for (k, (_, inside, reach)) in RANGES.iter().enumerate() {
            if (phi < 0.0) == *inside && reach.is_none_or(|r| phi.abs() <= r) {
                *t.0.entry((k, stage)).or_insert(0) += 1;
            }
        }
    }
    Ok(())
}

fn print(name: &str, t: &Tally) {
    for (k, (range, _, _)) in RANGES.iter().enumerate() {
        let n = |s: Stage| t.0.get(&(k, s)).copied().unwrap_or(0);
        let all: u64 = [Stage::Values, Stage::Witness, Stage::Hidden, Stage::NotDistance].iter().map(|&s| n(s)).sum();
        #[expect(clippy::cast_precision_loss, reason = "counts far below 2^52")]
        let share = |c: u64| 100.0 * c as f64 / all.max(1) as f64;
        println!(
            "{name}, {range}: {all} voxels, shown {} ({:.3}%), hidden {} ({:.3}%), no distance {} ({:.3}%)",
            n(Stage::Values) + n(Stage::Witness), share(n(Stage::Values) + n(Stage::Witness)),
            n(Stage::Hidden), share(n(Stage::Hidden)), n(Stage::NotDistance), share(n(Stage::NotDistance))
        );
    }
}

/// (B) at a voxel of `h`, the plate of thickness 1 dilated by 0.5: the plate of thickness 2,
/// and `HEAD`'s offset of the plate's SDF, each set against membership by the mesh.
fn thickened(h: f64) -> Result<(), BoxError> {
    let r = 0.5;
    let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
    let fine = Settings::new(h / 8.0, Settings::DEFAULT_BAND)?;
    let mut g = Graph::new(Unit::Millimetre);
    let thin = plate(&mut g, 1.0)?;
    let thick = plate(&mut g, 1.0 + 2.0 * r)?;
    let by_thickness = evaluate(&g, thick, &settings)?;
    let by_offset = offset(&evaluate(&g, thin, &settings)?, r, Settings::DEFAULT_MAX_REGIONS)?;
    let thin_sdf = evaluate(&g, thin, &settings)?;
    // The error of a mesh's distance near its edges: 1.1547 voxels of its own (Q30).
    let margin = 1.2 * h / 8.0;
    for (name, sdf) in [("by thickness", &by_thickness), ("HEAD's offset", &by_offset)] {
        let t = sdf.grid.topology();
        let mut points = Vec::new();
        let mut signs = Vec::new();
        for n in t.leaf_numbers() {
            for (v, value) in t.leaf_voxels(n)?.zip(sdf.grid.field().leaf(t, n)?) {
                points.push(v.map(|i| (f64::from(i) + 0.5) * h));
                signs.push(*value < 0.0);
            }
        }
        let distances = stampino::q30c::mesh_distances(&g, thin, &fine, &points, 4.0 * r)?;
        let (mut compared, mut wrong, mut near) = (0_u64, 0_u64, 0_u64);
        for ((p, inside), d) in points.iter().zip(&signs).zip(&distances) {
            let in_thin = thin_sdf.grid.value_at(p.map(|c| (c / h - 0.5).round() as i32))? < 0.0;
            if !in_thin && (d - r).abs() <= margin {
                near += 1;
                continue;
            }
            compared += 1;
            wrong += u64::from(*inside != (in_thin || *d <= r));
        }
        #[expect(clippy::cast_precision_loss, reason = "counts far below 2^52")]
        let share = 100.0 * wrong as f64 / compared.max(1) as f64;
        println!("plate h {h} dilated by {r} {name}: {compared} voxels compared, {wrong} wrong ({share:.3}%), {near} within the mesh's error of r");
    }
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let small: [(&str, Build); 6] = [("stack", stack), ("edge", edge), ("flush", flush), ("coplanar", coplanar), ("ring", ring), ("boss", boss)];
    let h = 0.25;
    for (name, build) in small {
        let mut t = Tally::default();
        for m in [[0.0; 3], [0.5 * h; 3], [0.0371 * h, 0.0529 * h, 0.0613 * h]] {
            let mut g = Graph::new(Unit::Millimetre);
            let local = build(&mut g)?;
            let root = if m == [0.0; 3] { local } else { g.add(Node::Transform(Transform::new(local).moved(m)))? };
            tally(&mut t, &g, root, h)?;
        }
        print(&format!("{name} h {h}, three placements"), &t);
    }
    for (name, label, h) in [("m3_bracket", "m3", 0.5), ("m1_radial_impeller", "m1", 1.0)] {
        let (graph, root) = golden(name)?;
        let mut t = Tally::default();
        tally(&mut t, &graph, root, h)?;
        print(&format!("{label} h {h}"), &t);
    }
    for h in [0.25, 0.5] {
        thickened(h)?;
    }
    Ok(())
}
