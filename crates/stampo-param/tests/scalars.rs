//! Scalar nodes and values (ADR-0012): a value comes to its scalar's, checked where it is
//! used; a formula's names are its operands'; refusals name the node; written and read.

use std::error::Error;

use stampo_param::{
    CircularPattern, Cylinder, ExprErrorKind, Formula, Graph, GraphError, Kind, Node, Parameter,
    Requirement, Value, canonical, read,
};

type BoxError = Box<dyn Error + Send + Sync>;

#[test]
fn a_formula_comes_to_its_expression_of_its_operands() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let r = graph.add(Node::Parameter(Parameter::new("r", 5.0)))?;
    let n = graph.add(Node::Parameter(Parameter::new("n", 7.0)))?;
    let d = graph.add(Node::Formula(Formula::new("d", "2 * r + n / 7", vec![r, n])?))?;
    let e = graph.add(Node::Formula(Formula::new("e", "pow(d, 2)", vec![d])?))?;
    assert_eq!(graph.number(Value::Scalar(d))?.to_bits(), 11.0_f64.to_bits());
    assert_eq!(graph.number(Value::Scalar(e))?.to_bits(), 121.0_f64.to_bits());
    assert_eq!(graph.number(Value::Number(0.5))?.to_bits(), 0.5_f64.to_bits());
    Ok(())
}

#[test]
fn each_refusal_names_the_node_and_what_is_wrong() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let r = graph.add(Node::Parameter(Parameter::new("r", -1.0)))?;
    let other_r = graph.add(Node::Parameter(Parameter::new("r", 2.0)))?;
    let half = graph.add(Node::Parameter(Parameter::new("half", 2.5)))?;
    let at = |graph: &Graph| graph.len();
    let unknown = graph.add(Node::Formula(Formula::new("d", "2 * k", vec![r])?));
    assert!(
        matches!(&unknown, Err(GraphError::Expression { error, .. }) if error.kind == ExprErrorKind::UnknownName("k".to_owned())),
        "{unknown:?}"
    );
    let twice = graph.add(Node::Formula(Formula::new("d", "r", vec![r, other_r])?));
    assert!(
        matches!(&twice, Err(GraphError::DuplicateName { name, .. }) if name == "r"),
        "{twice:?}"
    );
    let negative = graph.add(Node::Cylinder(Cylinder::new(r, 0.0, 1.0)));
    let place = at(&graph);
    assert!(
        matches!(negative, Err(GraphError::InvalidParameter { node, parameter: "radius", requirement: Requirement::Positive }) if node.to_string() == format!("#{place}")),
        "{negative:?}"
    );
    let solid = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    let fractional = graph.add(Node::CircularPattern(CircularPattern::of(solid, half)));
    assert!(
        matches!(
            fractional,
            Err(GraphError::InvalidParameter {
                parameter: "count",
                requirement: Requirement::Whole,
                ..
            })
        ),
        "{fractional:?}"
    );
    let not_scalar = graph.add(Node::Cylinder(Cylinder::new(solid, 0.0, 1.0)));
    assert!(
        matches!(
            not_scalar,
            Err(GraphError::WrongKind { expected: Kind::Scalar, found: Kind::Solid, .. })
        ),
        "{not_scalar:?}"
    );
    for name in ["2x", "sin", "pi", "a-b", "", &"x".repeat(65)] {
        let refused = graph.add(Node::Parameter(Parameter::new(name, 1.0)));
        assert!(matches!(refused, Err(GraphError::InvalidName { .. })), "{name:?}: {refused:?}");
    }
    Ok(())
}

#[test]
fn scalars_are_written_and_read_back() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let r = graph.add(Node::Parameter(Parameter::new("r", 5.0)))?;
    let d = graph.add(Node::Formula(Formula::new("d", " 2*r ", vec![r])?))?;
    let n = graph.add(Node::Parameter(Parameter::new("n", 3.0)))?;
    let solid = graph.add(Node::Cylinder(Cylinder::new(d, -1.0, 1.0)))?;
    let root = graph.add(Node::CircularPattern(CircularPattern::of(solid, n)))?;
    let bytes = canonical(&graph, root)?;
    let (again, again_root) = read(&bytes)?;
    assert!(canonical(&again, again_root)? == bytes);
    let Node::CircularPattern(pattern) = again.get(again_root)? else {
        return Err("no pattern".into());
    };
    assert_eq!(again.copies(again_root, pattern.count())?, 3);
    let text = String::from_utf8(bytes)?;
    assert!(text.contains(r#""text":" 2*r ""#), "{text}");
    Ok(())
}
