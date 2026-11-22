//! Q21's second run: by which path each crossing tied or not finite took its normal, the
//! same shapes as `main.rs`'s against the same copy. `instrument.patch` logs a code with
//! each crossing: 1 a shape's gradient, 2 its face's own normal, 3 neither, the field's
//! central differences if it is found numerically, each plus 10 for a shape found
//! numerically; 4 a fillet's, 5 another face of the blend's or a shell's own. Each case
//! prints, for (tied, code), the crossings and the largest angle of their normals from the
//! closed form's gradient by steps of 10⁻⁷ alone, at every point, smooth or not.
//!
//! The shapes are `crates/stampino/tests/hermite_blend.rs`'s: a beam and a thickened plate,
//! found numerically, blended three ways, at several radii and voxels; and two blocks whose
//! faces put an operand at the radius exactly on lattice edges, a tie reached by
//! construction, both in closed form. Each logged crossing tied or not finite is set against
//! the closed form's normal, the blended distances' gradient by central differences.

use std::time::Instant;

use stampino::{Settings, Unit, evaluate, q21_take};
use stampino_param::{
    Blend, BlendOperation, Curve, Extrusion, Graph, Law, MeridionalMap, Node, NodeId, OnMap,
    Ruled, Thickening, Transform,
};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Clone, Copy)]
enum Solid {
    Block([f64; 6]),
    /// hermite_blend.rs's plate: |y| ≤ ½ over x in [1.5, 6] and z in [0, 3], moved.
    Plate([f64; 3]),
}

impl Solid {
    fn distance(self, p: [f64; 3]) -> f64 {
        match self {
            Self::Block([x0, x1, y0, y1, z0, z1]) => {
                let q = [
                    (p[0] - 0.5 * (x0 + x1)).abs() - 0.5 * (x1 - x0),
                    (p[1] - 0.5 * (y0 + y1)).abs() - 0.5 * (y1 - y0),
                    (p[2] - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0),
                ];
                let out = q.iter().map(|v| v.max(0.0).powi(2)).sum::<f64>().sqrt();
                out + q[0].max(q[1]).max(q[2]).min(0.0)
            }
            Self::Plate([x, y, z]) => {
                let (dx, dz) = ((p[0] - x).clamp(1.5, 6.0), (p[2] - z).clamp(0.0, 3.0));
                let q = [p[0] - x - dx, p[1] - y, p[2] - z - dz];
                q.iter().map(|c| c * c).sum::<f64>().sqrt() - 0.5
            }
        }
    }

    fn add(self, graph: &mut Graph) -> Result<NodeId, BoxError> {
        Ok(match self {
            Self::Block([x0, x1, y0, y1, z0, z1]) => {
                let rect = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
                graph.add(Node::Extrusion(Extrusion::new(rect, z0, z1)))?
            }
            Self::Plate(offset) => {
                let ln4 = 4.0_f64.ln();
                let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [ln4, 0.0]])))?;
                let mut paths = Vec::new();
                for z in [0.0, 3.0] {
                    let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
                    let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
                    paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
                }
                let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
                let law = graph.add(Node::Law(Law::constant(1.0)))?;
                let plate = graph.add(Node::Thickening(Thickening::new(surface, law, 1.0)))?;
                graph.add(Node::Transform(Transform::new(plate).moved(offset)))?
            }
        })
    }
}

/// The round union of distances, written apart from the code.
fn round(a: f64, b: f64, r: f64) -> f64 {
    r.max(a.min(b)) - (r - a).max(0.0).hypot((r - b).max(0.0))
}

fn blended(operation: BlendOperation, a: f64, b: f64, r: f64) -> f64 {
    match operation {
        BlendOperation::Union => round(a, b, r),
        BlendOperation::Difference => -round(-a, b, r),
        BlendOperation::Intersection => -round(-a, -b, r),
    }
}

/// The gradient of `f` at `p` by central differences of `step`.
fn gradient(f: &dyn Fn([f64; 3]) -> f64, p: [f64; 3], step: f64) -> [f64; 3] {
    [0, 1, 2].map(|k| {
        let (mut a, mut b) = (p, p);
        a[k] += step;
        b[k] -= step;
        (f(a) - f(b)) / (2.0 * step)
    })
}

fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let length = |v: [f64; 3]| v.iter().map(|c| c * c).sum::<f64>().sqrt();
    (dot / (length(a) * length(b))).clamp(-1.0, 1.0).acos()
}

/// One case: its crossings, and for each (tied, code) of those tied or not finite, how many
/// and the largest angle from the closed form's gradient by steps of 10⁻⁷.
fn case(a: Solid, b: Solid, operation: BlendOperation, r: f64, h: f64) -> Result<String, BoxError> {
    let mut graph = Graph::new();
    let (na, nb) = (a.add(&mut graph)?, b.add(&mut graph)?);
    let root = graph.add(Node::Blend(Blend::new(operation, na, nb, r)))?;
    let settings = Settings::new(h, 3, Unit::Millimetre)?.with_hermite(160)?;
    q21_take();
    if let Err(e) = evaluate(&graph, root, &settings) {
        return Ok(format!("refused: {e}"));
    }
    let log = q21_take();
    let field = |p: [f64; 3]| blended(operation, a.distance(p), b.distance(p), r);
    let mut paths: std::collections::BTreeMap<(bool, u8), (usize, f64)> = Default::default();
    for (p, tie, finite, n, path) in &log {
        if *tie || !finite {
            let e = paths.entry((*tie, *path)).or_default();
            e.0 += 1;
            e.1 = e.1.max(angle(n.map(f64::from), gradient(&field, *p, 1e-7)));
        }
    }
    Ok(format!("{} crossings; (tied, path): count, worst rad {:?}", log.len(), paths))
}

fn main() -> Result<(), BoxError> {
    let plate = Solid::Plate([0.0; 3]);
    let beam = Solid::Block([2.0, 5.5, -2.5, 2.5, -0.5, 3.5]);
    let operations = [BlendOperation::Union, BlendOperation::Difference, BlendOperation::Intersection];
    println!("beam and plate, found numerically");
    for h in [0.25, 0.5] {
        for r in [0.25, 0.5, 0.75, 1.0] {
            for operation in operations {
                let start = Instant::now();
                let found = case(beam, plate, operation, r, h)?;
                let ms = start.elapsed().as_millis();
                println!("  h {h}, r {r}, {operation:?}: {found} ({ms} ms)");
            }
        }
    }
    // Block a's face at x = 0, block b's top at z = 0.1: on a z edge at x = 1, a lattice
    // plane at h = 0.5 and 0.25, a's distance is 1, the radius, exactly, where b crosses.
    println!("two blocks, a tie by construction");
    let a = Solid::Block([-4.0, 0.0, -2.0, 2.0, -2.0, 3.0]);
    let b = Solid::Block([-4.0, 4.0, -2.0, 2.0, -2.0, 0.1]);
    for h in [0.25, 0.5] {
        let start = Instant::now();
        let found = case(a, b, BlendOperation::Union, 1.0, h)?;
        println!("  h {h}, r 1, Union: {found} ({} ms)", start.elapsed().as_millis());
    }
    Ok(())
}
