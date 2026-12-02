//! The source-node fields' checks the binaries of `operand_sources*.rs` share: a node's
//! source against its law over its operands' sources evaluated alone, as
//! `operand_sources.rs` states it.

use std::error::Error;

use brodo::grid::Grid;
use stampino::{Settings, Source, Sourced, Unit, evaluate_with_sources, redistance};
use stampino_param::{
    Blend, BlendOperation, Chamfer, Cylinder, Difference, Graph, Intersection, Node, NodeId, Union,
};

use super::{blade, settings, sheet, voxels};

type BoxError = Box<dyn Error + Send + Sync>;

/// The voxel's size.
pub const H: f64 = 0.25;
/// The band's width.
pub const BAND: f64 = 3.0 * H;
/// The fewest voxels each candidate the law takes decides.
pub const DECIDED: usize = 100;

/// `root` evaluated with its sources.
pub fn sourced(graph: &Graph, root: NodeId, settings: &Settings) -> Result<Sourced, BoxError> {
    Ok(evaluate_with_sources(graph, root, settings)?)
}

/// The value at `v`.
pub fn value(s: &Sourced, v: [i32; 3]) -> f64 {
    f64::from(s.sdf.grid.value_at(v).expect("every voxel has a value"))
}

/// The source at `v`.
pub fn source(s: &Sourced, v: [i32; 3]) -> Source {
    s.source_at(v).expect("every voxel has a source")
}

/// Beyond the band: the value the grid holds there.
pub fn beyond(s: &Sourced, v: [i32; 3]) -> bool {
    value(s, v) >= BAND
}

/// `node`'s source at every voxel of the box: nothing beyond the band, else what `law`
/// gives, a source and its candidate's number, or none for a voxel left unchecked. Each of
/// `candidates` decides at least [`DECIDED`] voxels.
pub fn check(
    name: &str,
    node: &Sourced,
    candidates: usize,
    law: impl Fn([i32; 3]) -> Option<(Source, usize)>,
) {
    let mut decided = vec![0; candidates];
    for v in voxels() {
        let got = source(node, v);
        if beyond(node, v) {
            assert_eq!(got, Source::Beyond, "{name} {v:?}: beyond the band");
            continue;
        }
        let Some((want, k)) = law(v) else { continue };
        assert_eq!(got, want, "{name} {v:?}: the source is not the law's");
        decided[k] += 1;
    }
    assert!(decided.iter().all(|d| *d >= DECIDED), "{name}: decided by {decided:?}");
}

fn boolean_with<'a>(
    operation: BlendOperation,
    (a, ga): (&'a Sourced, &'a Grid<f32>),
    (b, gb): (&'a Sourced, &'a Grid<f32>),
) -> impl Fn([i32; 3]) -> Option<(Source, usize)> + 'a {
    move |v| {
        let va = f64::from(ga.value_at(v).expect("valid voxel"));
        let vb = f64::from(gb.value_at(v).expect("valid voxel"));
        let other = match operation {
            BlendOperation::Union => vb < va,
            BlendOperation::Difference => -vb > va,
            BlendOperation::Intersection => vb > va,
        };
        let (src, idx) = if other { (source(b, v), 1) } else { (source(a, v), 0) };
        if src == Source::Beyond {
            return None;
        }
        Some((src, idx))
    }
}

/// N: the blade and a hub; M: the sheet and a cylinder.
fn pairs(graph: &mut Graph) -> Result<[(&'static str, NodeId, NodeId); 2], BoxError> {
    let n = blade(graph, 0.6)?;
    let hub = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.5, 2.5)))?;
    let m = sheet(graph, [-5.0, -5.0, -2.0], [5.0, 5.0, 5.0])?;
    let c = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 3.5)))?;
    Ok([("N", n, hub), ("M", m, c)])
}

/// How [`booleans`] joins each pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// The hard Booleans.
    Hard,
    /// Blended by 0.5.
    Blend,
    /// Chamfered by 0.5.
    Chamfer,
}

/// A union, a difference and an intersection, hard, blended by 0.5 or chamfered by 0.5, of
/// each pair.
pub fn booleans(join: Join) -> Result<(), BoxError> {
    let blended = join != Join::Hard;
    let mut graph = Graph::new(Unit::Millimetre);
    let s = settings(H, 3)?;
    for (kind, a, b) in pairs(&mut graph)? {
        let (sa, sb) = (sourced(&graph, a, &s)?, sourced(&graph, b, &s)?);
        let ga = if blended && !graph.is_exact_distance(a) {
            redistance(&graph, a, &s)?.grid
        } else {
            sa.sdf.grid.clone()
        };
        let gb = if blended && !graph.is_exact_distance(b) {
            redistance(&graph, b, &s)?.grid
        } else {
            sb.sdf.grid.clone()
        };
        for operation in
            [BlendOperation::Union, BlendOperation::Difference, BlendOperation::Intersection]
        {
            let node = match (join, operation) {
                (Join::Blend, _) => Node::Blend(Blend::new(operation, a, b, 0.5)),
                (Join::Chamfer, _) => Node::Chamfer(Chamfer::new(operation, a, b, 0.5)),
                (Join::Hard, BlendOperation::Union) => Node::Union(Union::new(vec![a, b])),
                (Join::Hard, BlendOperation::Difference) => Node::Difference(Difference::new(a, b)),
                (Join::Hard, BlendOperation::Intersection) => {
                    Node::Intersection(Intersection::new(a, b))
                }
            };
            let root = graph.add(node)?;
            let name = format!("{kind} {operation:?}, {join:?}");
            check(
                &name,
                &sourced(&graph, root, &s)?,
                2,
                boolean_with(operation, (&sa, &ga), (&sb, &gb)),
            );
        }
    }
    Ok(())
}
