//! B-rep of a thickened ruled surface between two `Curve3d` paths (ADR-0050).

use stampino_brep::brep;
use stampino_param::{Curve3d, Graph, Law, Node, Representation, Ruled, Thickening, Unit};

type BoxError = Box<dyn std::error::Error>;

#[test]
fn thickening_of_curve3d_ruled_surface_builds_valid_brep() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let p0 = g.add(Node::Curve3d(Curve3d::polyline(vec![[1.0, 1.0, 2.0], [5.0, 1.0, 2.0]])))?;
    let p1 = g.add(Node::Curve3d(Curve3d::polyline(vec![[1.0, 4.0, 2.0], [5.0, 4.0, 2.0]])))?;
    let surf = g.add(Node::Ruled(Ruled::new(p0, p1)))?;
    let law = g.add(Node::Law(Law::constant(1.0)))?;
    let solid = g.add(Node::Thickening(Thickening::new(surf, law, 1.0)))?;

    let Representation::Brep(shape) = g.representation(solid)? else {
        return Err("Curve3d thickening must be Brepable".into());
    };
    let b = brep(&shape)?;
    let step = b.step()?;
    assert!(step.contains("MANIFOLD_SOLID_BREP"), "STEP must contain a manifold solid");
    assert!(
        step.contains("thickening#4:side +"),
        "STEP must carry named faces for Curve3d thickening"
    );
    Ok(())
}
