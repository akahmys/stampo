//! How many points across a thickening's quarter put a skewed blade's faces within 10⁻⁴ of
//! its zero set, and at what cost? Built against copies of the workspace whose
//! `crates/stampino-brep/src/blade.rs` sets `ACROSS` to 17, 21, 25, 29 and 33, it prints, for
//! `tests/write.rs`'s blade and its two skewed blades, how far their faces lie from the
//! zero set at most, by `write.rs`'s `farthest`, and for M1's impeller, read from its golden
//! graph, its B-rep's time, faces and STEP text's bytes.

use std::time::Instant;

use stampino::curve::Search;
use stampino::surface::Ruled as RuledSurface;
use stampino_brep::{Brep, BrepError, brep};
use stampino_param::{
    Curve, Graph, Law, MeridionalMap, Node, NodeId, OnMap, Representation, Ruled, Thickening,
    Unit, read,
};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

const LENGTH: f64 = 1.386_294_361_119_890_6;

/// write.rs's skewed blade, its first path on the disc z = 0 from ρ 1.5, its second at
/// z = 3 from `inner` turned by `phase`; `inner` 1.5 and `phase` 0 give write.rs's blade.
fn blade(k: f64, inner: f64, phase: f64) -> Result<(Graph, NodeId, NodeId), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let mut paths = Vec::new();
    for (z, rho, theta) in [(0.0, 1.5, 0.0), (3.0, inner, phase)] {
        let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, theta], [LENGTH, theta + k * LENGTH]])))?;
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[rho, z], [4.0 * rho, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(Law::linear(0.4, 1.2)))?;
    let root = graph.add(Node::Thickening(Thickening::new(surface, law, 1.0)))?;
    Ok((graph, root, surface))
}

fn b_rep(graph: &Graph, root: NodeId) -> Result<Brep, BoxError> {
    match graph.representation(root)? {
        Representation::Brep(shape) => Ok(brep(&shape)?),
        Representation::SdfOnly(shape) => Err(BrepError::Unsupported { node: shape.node() }.into()),
    }
}

/// write.rs's `farthest`: φ at (k + 1/3)/9 on each face, by stampino's nearest point.
fn farthest(b: &Brep, ruled: &RuledSurface<'_>, law: &Law) -> Result<f64, BoxError> {
    let m = b.model();
    let samples: Vec<f64> = (0..9).map(|k| (f64::from(k) + 1.0 / 3.0) / 9.0).collect();
    let mut worst: f64 = 0.0;
    for h in m.faces(b.bodies()[0])? {
        let surface = m.surface(m.face(h.id)?.surface())?;
        for &u in &samples {
            for &v in &samples {
                let p = surface.eval(u, v).point;
                let near = ruled.nearest([p.x, p.y, p.z], &Search::DEFAULT)?;
                let phi = near.distance - 0.5 * stampino::law::value::<f64>(law, near.t)?;
                worst = worst.max(phi.abs());
            }
        }
    }
    Ok(worst)
}

fn main() -> Result<(), BoxError> {
    let law = Law::linear(0.4, 1.2);
    for (name, inner, phase) in [("unskewed", 1.5, 0.0), ("skewed 1", 1.5, 0.3), ("skewed 2", 3.0, 0.5)] {
        let (graph, root, surface) = blade(0.7, inner, phase)?;
        let b = b_rep(&graph, root)?;
        let worst = farthest(&b, &RuledSurface::of(&graph, surface)?, &law)?;
        println!("{name} blade: farthest {worst:e}");
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/stampino/tests/golden/m1_radial_impeller.json");
    let (graph, root) = read(&std::fs::read(path)?)?;
    let start = Instant::now();
    let b = b_rep(&graph, root)?;
    let built = start.elapsed().as_millis();
    let text = b.step()?;
    println!(
        "M1's impeller: B-rep in {built} ms, {} faces, STEP {} bytes",
        b.face_names().len(),
        text.len()
    );
    Ok(())
}
