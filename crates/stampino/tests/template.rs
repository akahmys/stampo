//! Templates (ARCHITECTURE.md §4.2, ADR-0012): a template expanded with its parameters gives
//! the SDF, bit for bit, of the same shape built by hand with their values; the composite
//! node writes and reads back; refusals name what is wrong.
//!
//! The template is a ring of `n` square pins of side `s`, centred at radius `r`, from z = 0
//! to 4: an extrusion of the square [r − s/2, r + s/2] × [−s/2, s/2] in a circular pattern.

use std::error::Error;

use brodo::frozen::freeze;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{
    CircularPattern, Composite, Extrusion, Formula, Graph, GraphError, Kind, Node, NodeId,
    Parameter, Template, Value, canonical, graph_hash, instantiate, read,
};

type BoxError = Box<dyn Error + Send + Sync>;

struct PinRing;

fn square(r: f64, s: f64) -> Vec<[f64; 2]> {
    let h = s / 2.0;
    vec![[r - h, -h], [r + h, -h], [r + h, h], [r - h, h]]
}

impl Template for PinRing {
    fn name(&self) -> &str {
        "pin_ring"
    }

    fn parameters(&self) -> Vec<(String, f64)> {
        vec![("r".to_owned(), 8.0), ("n".to_owned(), 5.0), ("s".to_owned(), 2.0)]
    }

    fn unit(&self) -> Unit {
        Unit::Millimetre
    }

    fn build(&self, graph: &mut Graph, parameters: &[NodeId]) -> Result<NodeId, GraphError> {
        let &[r, n, s] = parameters else { return Err(GraphError::NoNodes) };
        let value = |id| graph.number(Value::Scalar(id));
        let profile = square(value(r)?, value(s)?);
        let pin = graph.add(Node::Extrusion(Extrusion::new(profile, 0.0, 4.0)))?;
        graph.add(Node::CircularPattern(CircularPattern::of(pin, n)))
    }
}

fn by_hand(r: f64, n: u32, s: f64) -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let pin = graph.add(Node::Extrusion(Extrusion::new(square(r, s), 0.0, 4.0)))?;
    let root = graph.add(Node::CircularPattern(CircularPattern::new(pin, n)))?;
    Ok((graph, root))
}

fn expanded(overrides: &[(&str, f64)]) -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = instantiate(&mut graph, &PinRing, overrides)?;
    Ok((graph, root))
}

fn bytes((graph, root): &(Graph, NodeId)) -> Result<Vec<u8>, BoxError> {
    let grid = evaluate(graph, *root, &Settings::new(0.5, 3)?)?.grid;
    Ok(freeze(grid.topology(), grid.field())?.as_bytes().to_vec())
}

#[test]
fn a_template_expanded_is_its_shape_built_by_hand() -> Result<(), BoxError> {
    assert!(bytes(&expanded(&[])?)? == bytes(&by_hand(8.0, 5, 2.0)?)?, "the defaults");
    let other = expanded(&[("n", 7.0), ("r", 10.0)])?;
    assert!(bytes(&other)? == bytes(&by_hand(10.0, 7, 2.0)?)?, "n and r given");
    assert!(bytes(&other)? != bytes(&by_hand(8.0, 5, 2.0)?)?, "the parameters change it");
    Ok(())
}

#[test]
fn a_composite_hashes_by_its_parameters_and_reads_back() -> Result<(), BoxError> {
    let (a, ra) = expanded(&[("s", 1.5)])?;
    let (b, rb) = expanded(&[("s", 1.5)])?;
    let (c, rc) = expanded(&[("s", 1.0)])?;
    assert_eq!(graph_hash(&a, ra)?, graph_hash(&b, rb)?);
    assert_ne!(graph_hash(&a, ra)?, graph_hash(&c, rc)?);
    let written = canonical(&a, ra)?;
    let (again, root) = read(&written)?;
    assert!(canonical(&again, root)? == written);
    let Node::Composite(composite) = again.get(root)? else { return Err("no composite".into()) };
    assert_eq!(composite.template(), "pin_ring");
    assert_eq!(composite.parameters().len(), 3);
    assert!(bytes(&(again.clone(), root))? == bytes(&(a, ra))?);
    Ok(())
}

/// A template in millimetres is refused by a graph in centimetres, naming both units
/// (ADR-0019, amended 2026-11-22), before anything is added.
#[test]
fn a_template_in_another_unit_is_refused() {
    let mut graph = Graph::new(Unit::Centimetre);
    let refused = instantiate(&mut graph, &PinRing, &[]).err();
    let wanted = GraphError::UnitMismatch {
        template: "pin_ring".to_owned(),
        unit: Unit::Millimetre,
        graph: Unit::Centimetre,
    };
    assert_eq!(refused, Some(wanted), "the template's unit");
    assert_eq!(graph.len(), 0, "a node added before the refusal");
}

#[test]
fn refusals_name_what_is_wrong() -> Result<(), BoxError> {
    let unknown = expanded(&[("blades", 3.0)]).err().and_then(|e| e.downcast::<GraphError>().ok());
    assert!(
        matches!(unknown.as_deref(), Some(GraphError::UnknownParameter { template, name }) if template == "pin_ring" && name == "blades"),
        "{unknown:?}"
    );
    let mut graph = Graph::new(Unit::Millimetre);
    let r = graph.add(Node::Parameter(Parameter::new("r", 1.0)))?;
    let d = graph.add(Node::Formula(Formula::new("d", "2 * r", vec![r])?))?;
    let solid = graph.add(Node::Extrusion(Extrusion::new(square(8.0, 2.0), 0.0, 4.0)))?;
    let formula = graph.add(Node::Composite(Composite::new("ring", vec![d, solid])));
    assert!(
        matches!(formula, Err(GraphError::NotAParameter { operand, .. }) if operand == d),
        "{formula:?}"
    );
    let scalar_root = graph.add(Node::Composite(Composite::new("ring", vec![r, d])));
    assert!(
        matches!(
            scalar_root,
            Err(GraphError::WrongKind { expected: Kind::Solid, found: Kind::Scalar, .. })
        ),
        "{scalar_root:?}"
    );
    let named = graph.add(Node::Composite(Composite::new("2ring", vec![r, solid])));
    assert!(matches!(named, Err(GraphError::InvalidName { .. })), "{named:?}");
    graph.add(Node::Composite(Composite::new("ring", vec![r, solid])))?;
    Ok(())
}
