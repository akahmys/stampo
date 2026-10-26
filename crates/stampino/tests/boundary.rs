//! Findings of the input boundary review (TESTING.md T10), each a test that failed before
//! its fix.
//!
//! Patterns nest, so a graph's instances are the product of its patterns' counts: three
//! patterns of 1000 copies, each within `ReadLimits`, make 10⁹. Enumerating them before the
//! budget is checked exhausts time and memory; they must be refused as soon as their count
//! passes it. The evaluation runs in a thread, so that a defect fails the test by its
//! deadline rather than hanging it; this file holds no other test, so the process ends
//! with the failure.

use std::error::Error;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use stampino::{EvalError, Settings, Unit, evaluate};
use stampino_param::{CircularPattern, Cylinder, Graph, Node};

type BoxError = Box<dyn Error + Send + Sync>;

/// Refusing takes no time to speak of; enumerating 10⁹ instances takes far longer.
const DEADLINE: Duration = Duration::from_secs(1);

#[test]
fn nested_patterns_past_the_budget_are_refused_at_once() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let mut node = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    for _ in 0..3 {
        node = graph.add(Node::CircularPattern(CircularPattern::new(node, 1000)))?;
    }
    let settings = Settings::new(0.5, 3, Unit::Millimetre)?.with_max_regions(1000)?;
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let refused =
            matches!(evaluate(&graph, node, &settings), Err(EvalError::OverBudget { .. }));
        let _sent = send.send(refused);
    });
    match receive.recv_timeout(DEADLINE) {
        Ok(refused) => assert!(refused, "refused by the budget"),
        Err(_) => panic!("not refused within {DEADLINE:?}"),
    }
    Ok(())
}
