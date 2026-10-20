//! The same graph and settings give the same bytes, whatever the thread count
//! (ARCHITECTURE.md §7, TESTING.md §1).

use std::error::Error;

use brodo::frozen::freeze;
use stampo::{Settings, evaluate};
use stampo_param::{Cylinder, Graph, Node, Union};

type BoxError = Box<dyn Error + Send + Sync>;

/// The bytes of the frozen grids of a cylinder and of its union with another, evaluated in
/// a pool of `threads` threads.
fn frozen_bytes(threads: usize) -> Result<Vec<Vec<u8>>, BoxError> {
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build()?;
    pool.install(|| -> Result<Vec<Vec<u8>>, BoxError> {
        let mut graph = Graph::new();
        let a = graph.add(Node::Cylinder(Cylinder::new(10.0, -14.0, 14.0)))?;
        let b = graph.add(Node::Cylinder(Cylinder::new(8.0, 0.0, 34.0)))?;
        let union = graph.add(Node::Union(Union::new(vec![a, b])))?;
        let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?;
        let mut bytes = Vec::new();
        for root in [a, union] {
            let grid = evaluate(&graph, root, &settings)?;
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
