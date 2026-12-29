//! Scalar nodes and values (ADR-0012): a value comes to its scalar's, checked where it is
//! used; a formula's names are its operands'; refusals name the node; written and read.

use stampo_param::Unit;
use std::error::Error;

use stampo_param::{
    CircularPattern, Cylinder, ExprErrorKind, Formula, Graph, GraphError, Kind, LinearPattern,
    MAX_OPERANDS, Node, Parameter, Requirement, Tpms, TpmsKind, Union, Value, canonical, read,
};

type BoxError = Box<dyn Error + Send + Sync>;

/// `Node::operands` lists a node's scalars after its other operands, each in its order
/// (ARCHITECTURE.md §4.1): a TPMS's body, then its period's and its thickness's scalars.
#[test]
fn a_node_s_scalars_come_after_its_other_operands() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let period = graph.add(Node::Parameter(Parameter::new("period", 10.0)))?;
    let thickness = graph.add(Node::Parameter(Parameter::new("thickness", 1.0)))?;
    let body = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
    let sheet = Tpms::new(TpmsKind::Gyroid, body, Value::Scalar(period), Value::Scalar(thickness));
    let sheet = Node::Tpms(sheet);
    // Read before the node is added: adding checks each operand's kind by its place.
    assert_eq!(sheet.operands(), vec![body, period, thickness], "the body, then the scalars");
    graph.add(sheet)?;
    Ok(())
}

#[test]
fn a_formula_comes_to_its_expression_of_its_operands() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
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
    let mut graph = Graph::new(Unit::Millimetre);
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

/// A formula takes as many operands as its expression has tokens, and refuses one more
/// before their names are compared pairwise (TESTING.md T10): 99 999 of them took 9.8 s to
/// read (2026-10-26).
/// A count below one is refused as not positive only where it is not: a half is no whole number.
#[test]
fn a_count_is_refused_for_what_it_is_not() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let c = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    let counts = [
        (0.5, Requirement::Whole),
        (1.5, Requirement::Whole),
        (4_294_967_296.0, Requirement::Whole),
        (0.0, Requirement::Positive),
        (-0.5, Requirement::Positive),
        (f64::NAN, Requirement::Finite),
    ];
    for (count, wanted) in counts {
        let nodes = [
            Node::CircularPattern(CircularPattern::of(c, count)),
            Node::LinearPattern(LinearPattern::new(c, [2.0, 0.0, 0.0], count)),
        ];
        for node in nodes {
            let refused = graph.add(node);
            let named = matches!(&refused, Err(GraphError::InvalidParameter {
                parameter: "count", requirement, ..
            }) if *requirement == wanted);
            assert!(named, "{count} copies: {refused:?}");
        }
    }
    Ok(())
}

/// A graph's nodes are each walked once when it is written, however many share them: 64 unions,
/// each of the one before it twice, have 2⁶⁴ paths, and are written well within 10 seconds, in
/// a thread of their own, which a walk of every path would leave running.
#[test]
fn a_shared_node_is_walked_once() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let mut root = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    for _ in 0..64 {
        root = graph.add(Node::Union(Union::new(vec![root, root])))?;
    }
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || send.send(canonical(&graph, root)));
    let written = receive.recv_timeout(std::time::Duration::from_secs(10));
    let (back, _) = read(&written.map_err(|_| "walked again and again")??)?;
    assert_eq!(back.len(), 65);
    Ok(())
}

/// A parameter of −0 is 0, as it is written: a formula that tells the two apart, `atan2(p, -1)`
/// being −π at the one and π at the other, comes to the same value made and read back.
#[test]
fn a_parameter_of_minus_zero_is_zero() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let p = graph.add(Node::Parameter(Parameter::new("p", -0.0)))?;
    let f = graph.add(Node::Formula(Formula::new("f", "atan2(p, -1)", vec![p])?))?;
    let made = graph.number(Value::Scalar(f))?;
    assert!((made - std::f64::consts::PI).abs() < 1e-15, "{made}");
    let (back, root) = read(&canonical(&graph, f)?)?;
    let found = back.number(Value::Scalar(root))?;
    assert_eq!(found.to_bits(), made.to_bits(), "{found} read back, {made} made");
    Ok(())
}

#[test]
fn a_formula_takes_at_most_its_tokens_in_operands() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let mut operands = Vec::new();
    for k in 0..=MAX_OPERANDS {
        operands.push(graph.add(Node::Parameter(Parameter::new(&format!("a{k}"), 1.0)))?);
    }
    let most = operands.iter().skip(1).copied().collect();
    let one_more = operands;
    let at = graph.len();
    let refused = graph.add(Node::Formula(Formula::new("f", "a0", one_more)?));
    assert!(
        matches!(&refused, Err(GraphError::TooManyOperands { node, count, most }) if node.to_string() == format!("#{at}") && *count == MAX_OPERANDS + 1 && *most == MAX_OPERANDS),
        "{refused:?}"
    );
    let taken = graph.add(Node::Formula(Formula::new("f", "a1", most)?))?;
    assert_eq!(graph.number(Value::Scalar(taken))?.to_bits(), 1.0_f64.to_bits());
    Ok(())
}

#[test]
fn scalars_are_written_and_read_back() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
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
