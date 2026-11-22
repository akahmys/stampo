//! Shapes whose numbers are scalars (ADR-0012) give the SDF, bit for bit, of the same
//! shapes with the numbers written out: 2·5 and 360/72·5/5 are exact in f64, the radius 10
//! and the count 5.

use std::error::Error;

use brodo::frozen::freeze;
use brodo::grid::Grid;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{
    CircularPattern, Cylinder, Extrusion, Formula, Graph, Node, NodeId, Parameter,
};

type BoxError = Box<dyn Error + Send + Sync>;

fn bytes(graph: &Graph, root: NodeId) -> Result<Vec<u8>, BoxError> {
    let grid: Grid<f32> = evaluate(graph, root, &Settings::new(0.5, 3)?)?.grid;
    Ok(freeze(grid.topology(), grid.field())?.as_bytes().to_vec())
}

#[test]
fn a_cylinder_of_a_formula_is_the_cylinder_of_its_value() -> Result<(), BoxError> {
    let mut written = Graph::new(Unit::Millimetre);
    let plain = written.add(Node::Cylinder(Cylinder::new(10.0, -2.0, 6.0)))?;
    let mut scalar = Graph::new(Unit::Millimetre);
    let r = scalar.add(Node::Parameter(Parameter::new("r", 5.0)))?;
    let top = scalar.add(Node::Parameter(Parameter::new("top", 6.0)))?;
    let d = scalar.add(Node::Formula(Formula::new("radius", "2 * r", vec![r])?))?;
    let root = scalar.add(Node::Cylinder(Cylinder::new(d, -2.0, top)))?;
    assert!(bytes(&written, plain)? == bytes(&scalar, root)?);
    Ok(())
}

#[test]
fn a_pattern_of_a_counted_parameter_is_the_pattern_of_its_count() -> Result<(), BoxError> {
    let profile = vec![[4.0, 1.0], [12.0, 1.0], [12.0, 3.0], [4.0, 3.0]];
    let mut written = Graph::new(Unit::Millimetre);
    let blade = written.add(Node::Extrusion(Extrusion::new(profile.clone(), 0.0, 10.0)))?;
    let plain = written.add(Node::CircularPattern(CircularPattern::new(blade, 5)))?;
    let mut scalar = Graph::new(Unit::Millimetre);
    let n = scalar.add(Node::Parameter(Parameter::new("n", 5.0)))?;
    let count = scalar.add(Node::Formula(Formula::new("count", "360 / 72 * n / 5", vec![n])?))?;
    let h = scalar.add(Node::Parameter(Parameter::new("h", 10.0)))?;
    let blade = scalar.add(Node::Extrusion(Extrusion::new(profile, 0.0, h)))?;
    let root = scalar.add(Node::CircularPattern(CircularPattern::of(blade, count)))?;
    assert!(bytes(&written, plain)? == bytes(&scalar, root)?);
    Ok(())
}
