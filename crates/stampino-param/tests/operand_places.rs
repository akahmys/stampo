//! Each operand of each node kind must make the kind its node takes there (ADR-0012):
//! every place of every kind given a node of another kind is refused as
//! [`GraphError::WrongKind`], naming that operand and the kind the place takes, against a
//! table of the places written from each node's documentation (TESTING.md T8). Every value
//! is a scalar node, so that each value is an operand.

use std::error::Error;

use stampino_param::{
    Blend, BlendOperation, Chamfer, CircularPattern, Closing, Composite, Curve, Cylinder,
    Difference, Extrusion, Formula, Graph, GraphError, Intersection, Kind, Law, LinearPattern,
    MeridionalMap, Node, NodeId, Offset, OnMap, Opening, Parameter, Profile, Revolution, Ruled,
    Scroll, Shell, Thickening, Tpms, TpmsKind, Transform, Union, Unit,
};

type BoxError = Box<dyn Error + Send + Sync>;

/// A kind's name, the kinds of its operands in their order, and the node made of operands.
type Place = (&'static str, Vec<Kind>, fn(&[NodeId; MOST]) -> Node);

/// The most operands a kind takes here, a transform's.
const MOST: usize = 12;

const SQUARE: [[f64; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

/// The kinds to the patterns, each with all its values scalars and a curve profile where
/// it may have one, and the polygon form apart.
fn first_places() -> Vec<Place> {
    use Kind::{Curve as C, Scalar as S, Solid as D};
    vec![
        ("cylinder", vec![S, S, S], |i| Node::Cylinder(Cylinder::new(i[0], i[1], i[2]))),
        ("union", vec![D, D], |i| Node::Union(Union::new(vec![i[0], i[1]]))),
        ("extrusion of a curve", vec![C, S, S], |i| {
            Node::Extrusion(Extrusion::of(Profile::Curve(i[0]), i[1], i[2]))
        }),
        ("extrusion of a polygon", vec![S, S], |i| {
            Node::Extrusion(Extrusion::new(SQUARE.to_vec(), i[0], i[1]))
        }),
        ("revolution of a curve", vec![C], |i| {
            Node::Revolution(Revolution::of(Profile::Curve(i[0])))
        }),
        ("circular pattern", vec![D, S], |i| {
            Node::CircularPattern(CircularPattern::of(i[0], i[1]))
        }),
        ("linear pattern", vec![D, S, S, S, S], |i| {
            let step = [i[1], i[2], i[3]];
            Node::LinearPattern(LinearPattern::new(i[0], step, i[4]))
        }),
    ]
}

/// The kinds after the patterns.
fn later_places() -> Vec<Place> {
    use Kind::{Curve as C, Law as L, Map as M, Path as P, Scalar as S, Solid as D, Surface};
    vec![
        ("meridional map", vec![C], |i| Node::MeridionalMap(MeridionalMap::new(i[0]))),
        ("on a map", vec![M, C], |i| Node::OnMap(OnMap::new(i[0], i[1]))),
        ("ruled", vec![P, P], |i| Node::Ruled(Ruled::new(i[0], i[1]))),
        ("thickening", vec![Surface, L, S], |i| {
            Node::Thickening(Thickening::new(i[0], i[1], i[2]))
        }),
        ("formula", vec![S, S], |i| {
            let formula = Formula::new("f", "a + b", vec![i[0], i[1]]);
            Node::Formula(formula.unwrap_or_else(|e| panic!("{e:?}")))
        }),
        ("composite", vec![S, S, D], |i| {
            Node::Composite(Composite::new("t", vec![i[0], i[1], i[2]]))
        }),
        ("difference", vec![D, D], |i| Node::Difference(Difference::new(i[0], i[1]))),
        ("intersection", vec![D, D], |i| Node::Intersection(Intersection::new(i[0], i[1]))),
        // Its values in its order: the scale, the mirror's normal, the axis, the angle and the
        // translation.
        ("transform", vec![D, S, S, S, S, S, S, S, S, S, S, S], |i| {
            let moved = Transform::new(i[0])
                .scaled(i[1])
                .mirrored([i[2], i[3], i[4]])
                .turned([i[5], i[6], i[7]], i[8])
                .moved([i[9], i[10], i[11]]);
            Node::Transform(moved)
        }),
        ("scroll of a curve", vec![C, L, L, S, S, S, S], |i| {
            let (from, to) = (i[4].into(), i[5].into());
            let laws = [i[1], i[2]];
            let profile = Profile::Curve(i[0]);
            Node::Scroll(Scroll::new(profile, laws, i[3], [from, to], i[6]))
        }),
        ("scroll of a polygon", vec![L, L, S, S, S, S], |i| {
            let (from, to) = (i[3].into(), i[4].into());
            let profile = Profile::Polygon(SQUARE.to_vec());
            Node::Scroll(Scroll::new(profile, [i[0], i[1]], i[2], [from, to], i[5]))
        }),
        ("TPMS", vec![D, S, S], |i| Node::Tpms(Tpms::new(TpmsKind::Gyroid, i[0], i[1], i[2]))),
        ("blend", vec![D, D, S], |i| {
            Node::Blend(Blend::new(BlendOperation::Union, i[0], i[1], i[2]))
        }),
        ("chamfer", vec![D, D, S, S], |i| {
            Node::Chamfer(Chamfer::asymmetric(BlendOperation::Union, [i[0], i[1]], [i[2], i[3]]))
        }),
        ("shell", vec![D, S], |i| Node::Shell(Shell::new(i[0], i[1]))),
        ("offset", vec![D, S], |i| Node::Offset(Offset::new(i[0], i[1]))),
        ("opening", vec![D, S], |i| Node::Opening(Opening::new(i[0], i[1]))),
        ("closing", vec![D, S], |i| Node::Closing(Closing::new(i[0], i[1]))),
    ]
}

/// Every kind taking operands, every place of each.
fn places() -> Vec<Place> {
    let mut out = first_places();
    out.extend(later_places());
    out
}

/// A node of each kind an operand may make, by its kind.
fn makers(graph: &mut Graph) -> Result<Vec<(Kind, NodeId)>, BoxError> {
    let scalar = graph.add(Node::Parameter(Parameter::new("a", 1.0)))?;
    let solid = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)))?;
    let law = graph.add(Node::Law(Law::constant(1.0)))?;
    let low = graph.add(Node::Curve(Curve::polyline(vec![[1.0, 0.0], [2.0, 0.0]])))?;
    let high = graph.add(Node::Curve(Curve::polyline(vec![[1.0, 1.0], [2.0, 1.0]])))?;
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [0.5, 0.2]])))?;
    let map = graph.add(Node::MeridionalMap(MeridionalMap::new(low)))?;
    let path = graph.add(Node::OnMap(OnMap::new(map, line)))?;
    let above = graph.add(Node::MeridionalMap(MeridionalMap::new(high)))?;
    let other = graph.add(Node::OnMap(OnMap::new(above, line)))?;
    let surface = graph.add(Node::Ruled(Ruled::new(path, other)))?;
    Ok(vec![
        (Kind::Scalar, scalar),
        (Kind::Solid, solid),
        (Kind::Curve, circle),
        (Kind::Law, law),
        (Kind::Map, map),
        (Kind::Path, path),
        (Kind::Surface, surface),
    ])
}

#[test]
fn every_operand_place_takes_its_kind() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let makers = makers(&mut graph)?;
    let of = |kind: Kind| makers.iter().find(|(k, _)| *k == kind).map(|(_, id)| *id);
    let mut checked = 0;
    for (name, kinds, node) in places() {
        let right: Vec<NodeId> =
            kinds.iter().map(|k| of(*k).ok_or("no maker")).collect::<Result<_, _>>()?;
        let padded = |ids: &[NodeId]| -> Result<[NodeId; MOST], BoxError> {
            let first = *ids.first().ok_or("no operand")?;
            let mut out = [first; MOST];
            out.iter_mut().zip(ids).for_each(|(o, id)| *o = *id);
            Ok(out)
        };
        assert_eq!(node(&padded(&right)?).operands(), right, "{name}: its operands, as built");
        for (place, expected) in kinds.iter().enumerate() {
            let wrong_kind = if *expected == Kind::Scalar { Kind::Solid } else { Kind::Scalar };
            let wrong = of(wrong_kind).ok_or("no maker")?;
            let mut ids = right.clone();
            if let Some(id) = ids.get_mut(place) {
                *id = wrong;
            }
            let got = match graph.add(node(&padded(&ids)?)) {
                Err(GraphError::WrongKind { operand, expected, found, .. }) => {
                    Ok((operand, expected, found))
                }
                other => Err(other),
            };
            let want = Ok((wrong, *expected, wrong_kind));
            assert_eq!(got, want, "{name}: operand {place}");
            checked += 1;
        }
    }
    assert_eq!(checked, 78, "the places checked");
    Ok(())
}
