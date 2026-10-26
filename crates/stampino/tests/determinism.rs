//! The same graph and settings give the same bytes, whatever the thread count
//! (ARCHITECTURE.md §7, TESTING.md §1).

use std::error::Error;

use brodo::frozen::freeze;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{CircularPattern, Cylinder, Extrusion, Graph, Node, Revolution, Union};

type BoxError = Box<dyn Error + Send + Sync>;

/// The bytes of the frozen grids of a cylinder, of its union with another, of an extruded
/// L, of five copies of the L's union with the cylinder, and of a revolved ring, evaluated
/// in a pool of `threads` threads.
fn frozen_bytes(threads: usize) -> Result<Vec<Vec<u8>>, BoxError> {
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build()?;
    pool.install(|| -> Result<Vec<Vec<u8>>, BoxError> {
        let mut graph = Graph::new();
        let a = graph.add(Node::Cylinder(Cylinder::new(10.0, -14.0, 14.0)))?;
        let b = graph.add(Node::Cylinder(Cylinder::new(8.0, 0.0, 34.0)))?;
        let union = graph.add(Node::Union(Union::new(vec![a, b])))?;
        let profile =
            vec![[-8.0, -8.0], [10.0, -8.0], [10.0, 2.0], [2.0, 2.0], [2.0, 10.0], [-8.0, 10.0]];
        let l = graph.add(Node::Extrusion(Extrusion::new(profile, 0.0, 12.0)))?;
        let settings = Settings::new(0.5, Settings::DEFAULT_BAND, Unit::Millimetre)?;
        let mut bytes = Vec::new();
        let part = graph.add(Node::Union(Union::new(vec![l, a])))?;
        let pattern = graph.add(Node::CircularPattern(CircularPattern::new(part, 5)))?;
        let ring = vec![[2.0, 0.0], [14.0, 0.0], [14.0, 12.0], [2.0, 12.0]];
        let ring = graph.add(Node::Revolution(Revolution::new(ring)))?;
        for root in [a, union, l, pattern, ring] {
            let grid = evaluate(&graph, root, &settings)?.grid;
            bytes.push(freeze(grid.topology(), grid.field())?.as_bytes().to_vec());
        }
        Ok(bytes)
    })
}

#[test]
fn serial_and_parallel_evaluations_give_the_same_bytes() -> Result<(), BoxError> {
    let serial = frozen_bytes(1)?;
    for threads in [1, 2, 8] {
        for run in 0..2 {
            assert!(frozen_bytes(threads)? == serial, "{threads} threads, run {run}");
        }
    }
    Ok(())
}
