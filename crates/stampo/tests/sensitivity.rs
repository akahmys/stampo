//! M8's acceptance: a shape's sensitivity ∂φ/∂p to a parameter p, set against Richardson's
//! extrapolation of differences of the field at p ± δ, δ/2 and δ/4, one-sided towards a
//! larger p at a tie; and a part p reaches that it is not carried through, refused by name,
//! as a point with a coordinate not finite is by its place (ADR-0055, ARCHITECTURE.md §4.5).

use std::cmp::Ordering;
use std::error::Error;

use stampo::curve::{self, Side};
use stampo::internal::sdf;
use stampo::internal::sweep::{Blended, Swept};
use stampo::internal::vector::{dot, length, sub};
use stampo::internal::{orientation, signed_distance};
use stampo::law;
use stampo::path::Path;
use stampo::surface::Ruled as RuledSurface;
use stampo::{EvalError, Sensitivity, Settings, sensitivity};
use stampo_param::{
    Blend, BlendOperation, Chamfer, Closing, Curve, Curve3d, Cylinder, Difference, Extrusion,
    Formula, Graph, GraphError, Intersection, Law, LinearPattern, Loft, MeridionalMap, Node,
    NodeId, Offset, OnMap, Opening, Parameter, Profile, Ruled, Scroll, Section, Shell, Sweep,
    Thickening, Tpms, TpmsKind, Transform, Union, Unit, Value,
};

type BoxError = Box<dyn Error + Send + Sync>;
type V = [f64; 3];

/// The largest step of the differences; the others are its half and its quarter.
const DELTA: f64 = 1e-4;

/// The most a sensitivity may differ from the extrapolated differences: above the most
/// error of the extrapolation on these fixtures, 2.146e-11, and the most the sensitivity
/// differed, 2.143e-11, both measured by M8's plan (2026-12-05). A derivative dropped is
/// off by itself, 2.087e-2 or more wherever it is not zero, the smallest the fixtures hold.
const BOUND: f64 = 1e-10;

/// The most error of the extrapolation accepted: its value from δ and δ/2 less its value
/// from δ/2 and δ/4.
const MOST_REFERENCE_ERROR: f64 = 1e-10;

/// The settings every fixture is evaluated under.
fn settings() -> Result<Settings, BoxError> {
    Ok(Settings::new(0.25, 3)?)
}

/// A fixture's graph built at a parameter's value: its root and the parameter.
type Build = fn(&mut Graph, f64) -> Result<(NodeId, NodeId), BoxError>;

/// What a fixture is chosen to exercise, asserted of its points before its derivative is
/// compared (TESTING.md T9).
#[derive(Clone, Copy)]
enum Property {
    /// A cylinder's side less its end, worked out apart from the code, against zero: greater
    /// where the side decides, less where the end does, equal on a tie.
    Gap(fn(V) -> f64, Ordering),
    /// The root's two operands' values, as [`Pair`] says.
    Operands(Pair),
    /// No point property: the parameter moves the whole part.
    Moved,
}

/// What a fixture's two operands are at its points.
#[derive(Clone, Copy)]
enum Pair {
    /// The root's value is the first's.
    First,
    /// The root's value is the second's negated (a difference's second deciding).
    SecondNegated,
    /// Both within `r` of the smaller, a blend's rolling ball or a chamfer's bevel deciding.
    Within(f64),
    /// Their values equal.
    Tied,
}

/// How a fixture's derivative is set against differences.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Smooth at its points: central differences.
    Smooth,
    /// Two terms tied at its points: differences towards a larger p.
    Tie,
}

struct Fixture {
    name: &'static str,
    build: Build,
    p: f64,
    points: &'static [V],
    property: Property,
    kind: Kind,
}

fn param(g: &mut Graph, p: f64) -> Result<NodeId, BoxError> {
    Ok(g.add(Node::Parameter(Parameter::new("p", p)))?)
}

fn square(c: [f64; 2], s: f64) -> Vec<[f64; 2]> {
    let [x, y] = c;
    vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]
}

fn block(g: &mut Graph) -> Result<NodeId, BoxError> {
    Ok(g.add(Node::Extrusion(Extrusion::new(square([0.07, -1.03], 2.43), 1.11, 3.29)))?)
}

fn cylinder(g: &mut Graph) -> Result<NodeId, BoxError> {
    Ok(g.add(Node::Cylinder(Cylinder::new(2.13, 0.31, 4.23)))?)
}

/// The side's distance less the end's for the cylinder of `r` from `lo` to `hi` on the z
/// axis, at `p`.
fn side_less_end([x, y, z]: V, r: f64, lo: f64, hi: f64) -> f64 {
    (x.hypot(y) - r) - (lo - z).max(z - hi)
}

fn gap_cylinder(p: V) -> f64 {
    side_less_end(p, 2.13, 0.31, 4.23)
}

fn gap_rim(p: V) -> f64 {
    side_less_end(p, 2.0, 0.5, 3.0)
}

fn gap_formula(p: V) -> f64 {
    side_less_end(p, 2.0 * 0.71 + 0.71_f64.sin(), 0.31, 4.23)
}

fn gap_extrusion([x, y, z]: V) -> f64 {
    let side = (0.13 - x).max(x - 2.54).max((0.17 - y).max(y - 2.58));
    side - (0.21 - z).max(z - 1.43)
}

fn gap_curve([x, y, z]: V) -> f64 {
    let side = (x - 0.13).hypot(y - 0.17) - 1.97;
    side - (0.21 - z).max(z - 1.43)
}

fn cyl_radius(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    Ok((g.add(Node::Cylinder(Cylinder::new(p, 0.31, 4.23)))?, p))
}

fn cyl_top(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    Ok((g.add(Node::Cylinder(Cylinder::new(2.13, 0.31, p)))?, p))
}

fn rim_radius(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    Ok((g.add(Node::Cylinder(Cylinder::new(p, 0.5, 3.0)))?, p))
}

fn rim_top(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    Ok((g.add(Node::Cylinder(Cylinder::new(2.0, 0.5, p)))?, p))
}

fn extrusion_top(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let profile = square([0.13, 0.17], 2.41);
    Ok((g.add(Node::Extrusion(Extrusion::new(profile, 0.21, p)))?, p))
}

fn curve_top(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let circle = g.add(Node::Curve(Curve::circle([0.13, 0.17], 1.97)))?;
    Ok((g.add(Node::Extrusion(Extrusion::of(Profile::Curve(circle), 0.21, p)))?, p))
}

fn formula(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let r = g.add(Node::Formula(Formula::new("r", "2*p + sin(p)", vec![p])?))?;
    Ok((g.add(Node::Cylinder(Cylinder::new(r, 0.31, 4.23)))?, p))
}

fn moved(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let c = cylinder(g)?;
    let t = Transform::new(c).moved([Value::from(p), Value::from(-2.07), Value::from(0.51)]);
    Ok((g.add(Node::Transform(t))?, p))
}

fn turned(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let b = block(g)?;
    Ok((g.add(Node::Transform(Transform::new(b).turned([1.0, 2.0, 3.0], p)))?, p))
}

fn mirrored(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let b = block(g)?;
    let normal = [Value::from(p), Value::from(0.37), Value::from(1.0)];
    Ok((g.add(Node::Transform(Transform::new(b).mirrored(normal)))?, p))
}

fn scaled(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let b = block(g)?;
    Ok((g.add(Node::Transform(Transform::new(b).scaled(p)))?, p))
}

/// Two transforms nested, p in the inner's angle and, by a formula, the outer's scale.
fn nested(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let s = g.add(Node::Formula(Formula::new("s", "1 + p/2", vec![p])?))?;
    let b = block(g)?;
    let inner = Transform::new(b).turned([1.0, 2.0, 3.0], p).moved([0.31, -0.23, 0.17]);
    let inner = g.add(Node::Transform(inner.scaled(1.37)))?;
    let outer = Transform::new(inner).turned([0.0, 1.0, 1.0], 0.41).moved([0.29, 0.19, 0.13]);
    Ok((g.add(Node::Transform(outer.scaled(s)))?, p))
}

fn pattern(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let c = g.add(Node::Cylinder(Cylinder::new(0.93, 0.31, 2.23)))?;
    let step = [Value::from(p), Value::from(0.13), Value::from(0.0)];
    Ok((g.add(Node::LinearPattern(LinearPattern::new(c, step, 3.0)))?, p))
}

/// Two cylinders of radius 1 at x = 0 and x = 3, p the first's radius.
fn union_tie(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let a = g.add(Node::Cylinder(Cylinder::new(p, 0.5, 3.0)))?;
    let b = g.add(Node::Cylinder(Cylinder::new(1.0, 0.5, 3.0)))?;
    let b = g.add(Node::Transform(Transform::new(b).moved([3.0, 0.0, 0.0])))?;
    Ok((g.add(Node::Union(Union::new(vec![a, b])))?, p))
}

fn difference(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let c = cylinder(g)?;
    let b = g.add(Node::Extrusion(Extrusion::new(square([0.07, -1.03], 2.43), 1.11, p)))?;
    Ok((g.add(Node::Difference(Difference::new(c, b)))?, p))
}

fn intersection(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let c = g.add(Node::Cylinder(Cylinder::new(p, 0.31, 4.23)))?;
    let b = block(g)?;
    Ok((g.add(Node::Intersection(Intersection::new(c, b)))?, p))
}

fn blend(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let (c, b) = (cylinder(g)?, block(g)?);
    let b = g.add(Node::Transform(Transform::new(b).moved([1.21, 0.0, 0.0])))?;
    Ok((g.add(Node::Blend(Blend::new(BlendOperation::Union, c, b, p)))?, p))
}

fn blend_moved(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let (c, b) = (cylinder(g)?, block(g)?);
    let t = Transform::new(b).moved([Value::from(p), Value::from(0.0), Value::from(0.0)]);
    let b = g.add(Node::Transform(t))?;
    Ok((g.add(Node::Blend(Blend::new(BlendOperation::Union, c, b, 1.33)))?, p))
}

fn chamfer(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let (c, b) = (cylinder(g)?, block(g)?);
    let b = g.add(Node::Transform(Transform::new(b).moved([1.21, 0.0, 0.0])))?;
    Ok((g.add(Node::Chamfer(Chamfer::new(BlendOperation::Union, c, b, p)))?, p))
}

/// A union whose first operand is no exact distance, so redistanced for a blend.
fn redistanced_union(g: &mut Graph, x: Value) -> Result<NodeId, BoxError> {
    let c = cylinder(g)?;
    let other = g.add(Node::Cylinder(Cylinder::new(0.71, 0.31, 4.23)))?;
    let moved = Transform::new(other).moved([x, Value::from(0.0), Value::from(0.0)]);
    let other = g.add(Node::Transform(moved))?;
    Ok(g.add(Node::Union(Union::new(vec![c, other])))?)
}

/// A blend of a redistanced operand, p its radius alone.
fn blend_redistanced(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let u = redistanced_union(g, Value::from(-2.47))?;
    let b = block(g)?;
    let b = g.add(Node::Transform(Transform::new(b).moved([1.21, 0.0, 0.0])))?;
    Ok((g.add(Node::Blend(Blend::new(BlendOperation::Union, u, b, p)))?, p))
}

/// Two cubics in space, a ruled surface between them.
fn blade_paths() -> [Curve3d; 2] {
    let a = vec![[1.53, 0.03, 0.07], [3.03, 1.07, 0.31], [4.51, 1.43, 0.53], [6.03, 2.07, 0.61]];
    let b = a.iter().map(|[x, y, z]| [x + 0.11, y - 0.23, z + 3.07]).collect();
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    [Curve3d::new(3, knots.clone(), a, vec![1.0; 4]), Curve3d::new(3, knots, b, vec![1.0; 4])]
}

/// A thickening of a ruled surface, its Lipschitz constant `lipschitz`.
fn blade(g: &mut Graph, lipschitz: Value) -> Result<NodeId, BoxError> {
    let [a, b] = blade_paths();
    let (a, b) = (g.add(Node::Curve3d(a))?, g.add(Node::Curve3d(b))?);
    let surface = g.add(Node::Ruled(Ruled::new(a, b)))?;
    let law = g.add(Node::Law(Law::linear(0.41, 1.23)))?;
    Ok(g.add(Node::Thickening(Thickening::new(surface, law, lipschitz)))?)
}

/// A thickening, p its declared Lipschitz constant, which its field does not take.
fn blade_lipschitz(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    Ok((blade(g, Value::from(p))?, p))
}

/// A shell p does not reach, unioned with a cylinder whose radius is p.
fn shell_beside(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let c = cylinder(g)?;
    let s = g.add(Node::Shell(Shell::new(c, 0.37)))?;
    let other = g.add(Node::Cylinder(Cylinder::new(p, 0.31, 4.23)))?;
    let other = g.add(Node::Transform(Transform::new(other).moved([4.71, 0.0, 0.0])))?;
    Ok((g.add(Node::Union(Union::new(vec![s, other])))?, p))
}

/// The fixtures: Q38's, a mirror's, a blend's redistanced operand, and a shell the parameter
/// does not reach.
const FIXTURES: &[Fixture] = &[
    Fixture {
        name: "cylinder radius",
        build: cyl_radius,
        p: 2.13,
        points: &[[3.07, 0.41, 2.29], [1.03, 0.57, 2.71], [-0.37, 1.93, 1.17]],
        property: Property::Gap(gap_cylinder, Ordering::Greater),
        kind: Kind::Smooth,
    },
    Fixture {
        name: "cylinder top",
        build: cyl_top,
        p: 4.23,
        points: &[[0.53, 0.29, 4.71], [0.53, 0.29, 3.97]],
        property: Property::Gap(gap_cylinder, Ordering::Less),
        kind: Kind::Smooth,
    },
    Fixture {
        name: "rim tie, radius",
        build: rim_radius,
        p: 2.0,
        points: &[[1.75, 0.0, 2.75], [1.0, 0.0, 2.0], [0.0, 1.5, 2.5]],
        property: Property::Gap(gap_rim, Ordering::Equal),
        kind: Kind::Tie,
    },
    Fixture {
        name: "rim tie, top",
        build: rim_top,
        p: 3.0,
        points: &[[1.75, 0.0, 2.75], [1.0, 0.0, 2.0], [0.0, 1.5, 2.5]],
        property: Property::Gap(gap_rim, Ordering::Equal),
        kind: Kind::Tie,
    },
    Fixture {
        name: "extrusion top",
        build: extrusion_top,
        p: 1.43,
        points: &[[1.07, 1.13, 1.71], [1.07, 1.13, 1.17]],
        property: Property::Gap(gap_extrusion, Ordering::Less),
        kind: Kind::Smooth,
    },
    Fixture {
        name: "curve extrusion top",
        build: curve_top,
        p: 1.43,
        points: &[[0.31, 0.23, 1.71], [0.31, 0.23, 1.17]],
        property: Property::Gap(gap_curve, Ordering::Less),
        kind: Kind::Smooth,
    },
    Fixture {
        name: "formula radius",
        build: formula,
        p: 0.71,
        points: &[[3.07, 0.41, 2.29], [1.03, 0.57, 2.71]],
        property: Property::Gap(gap_formula, Ordering::Greater),
        kind: Kind::Smooth,
    },
    Fixture {
        name: "moved",
        build: moved,
        p: 1.03,
        points: &[[3.89, -1.71, 2.37], [3.37, -0.71, 2.41], [-0.83, -2.13, 3.11]],
        property: Property::Moved,
        kind: Kind::Smooth,
    },
    Fixture {
        name: "turned",
        build: turned,
        p: 0.7,
        points: &[[0.93, 1.27, 2.71], [2.71, -0.37, 1.93], [-0.41, 0.83, 3.37]],
        property: Property::Moved,
        kind: Kind::Smooth,
    },
    Fixture {
        name: "mirrored",
        build: mirrored,
        p: 0.43,
        points: &[[0.93, 1.27, -2.71], [2.71, -0.37, -1.93]],
        property: Property::Moved,
        kind: Kind::Smooth,
    },
    Fixture {
        name: "scaled",
        build: scaled,
        p: 1.37,
        points: &[[1.93, 0.41, 2.79], [3.71, -0.37, 3.03], [0.53, -1.81, 4.97]],
        property: Property::Moved,
        kind: Kind::Smooth,
    },
    Fixture {
        name: "nested transforms",
        build: nested,
        p: 0.7,
        points: &[[1.21, 1.43, 3.71], [3.07, -0.29, 2.61], [0.17, 0.91, 5.03]],
        property: Property::Moved,
        kind: Kind::Smooth,
    },
    Fixture {
        name: "linear pattern",
        build: pattern,
        p: 2.61,
        points: &[[6.37, 0.41, 1.29], [5.11, -0.97, 2.71], [1.43, 0.17, 1.07]],
        property: Property::Moved,
        kind: Kind::Smooth,
    },
    Fixture {
        name: "union tie",
        build: union_tie,
        p: 1.0,
        points: &[[1.5, 0.0, 1.75]],
        property: Property::Operands(Pair::Tied),
        kind: Kind::Tie,
    },
    Fixture {
        name: "difference",
        build: difference,
        p: 3.29,
        points: &[[1.29, 0.17, 3.53], [1.29, 0.17, 3.07]],
        property: Property::Operands(Pair::SecondNegated),
        kind: Kind::Smooth,
    },
    Fixture {
        name: "intersection",
        build: intersection,
        p: 2.13,
        points: &[[1.91, 0.93, 2.17], [2.03, 1.07, 2.71]],
        property: Property::Operands(Pair::First),
        kind: Kind::Smooth,
    },
    Fixture {
        name: "blend radius",
        build: blend,
        p: 1.33,
        points: &[[1.07, 2.47, 2.29], [0.97, 2.61, 3.53]],
        property: Property::Operands(Pair::Within(1.33)),
        kind: Kind::Smooth,
    },
    Fixture {
        name: "blend, operand moved",
        build: blend_moved,
        p: 1.21,
        points: &[[1.07, 2.47, 2.29], [0.97, 2.61, 3.53]],
        property: Property::Operands(Pair::Within(1.33)),
        kind: Kind::Smooth,
    },
    Fixture {
        name: "chamfer distance",
        build: chamfer,
        p: 0.61,
        points: &[[1.9, 1.55, 2.2], [2.3, 1.47, 2.7]],
        property: Property::Operands(Pair::Within(0.61)),
        kind: Kind::Smooth,
    },
    Fixture {
        name: "blend, redistanced, radius",
        build: blend_redistanced,
        p: 1.33,
        points: &[[1.07, 2.47, 2.29], [0.97, 2.61, 3.53]],
        property: Property::Operands(Pair::Within(1.33)),
        kind: Kind::Smooth,
    },
    Fixture {
        name: "thickening Lipschitz",
        build: blade_lipschitz,
        p: 1.31,
        points: &[[3.03, 0.71, 1.53], [4.51, 1.21, 2.07]],
        property: Property::Moved,
        kind: Kind::Smooth,
    },
    Fixture {
        name: "shell not reached",
        build: shell_beside,
        p: 1.13,
        points: &[[4.71, 1.07, 2.29], [2.31, 0.11, 2.29]],
        property: Property::Moved,
        kind: Kind::Smooth,
    },
];

/// The field of `build` at `p`, and its sensitivity, at `points`.
fn evaluated(build: Build, p: f64, points: &[V]) -> Result<Vec<Sensitivity>, BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let (root, parameter) = build(&mut g, p)?;
    Ok(sensitivity(&g, root, &settings()?, parameter, points)?)
}

/// The field of `build`'s root's two operands at `p`, at `points`.
fn operands(build: Build, p: f64, points: &[V]) -> Result<Vec<[f64; 2]>, BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let (root, parameter) = build(&mut g, p)?;
    let operands = g.get(root)?.operands();
    let (Some(a), Some(b)) = (operands.first(), operands.get(1)) else {
        return Err("no two operands".into());
    };
    let pair = [*a, *b];
    let s = settings()?;
    let [a, b] = pair.map(|operand| sensitivity(&g, operand, &s, parameter, points));
    Ok(a?.iter().zip(b?).map(|(a, b)| [a.value, b.value]).collect())
}

/// Asserts `f`'s property at its points, `at` the field there.
fn assert_property(f: &Fixture, at: &[Sensitivity]) -> Result<(), BoxError> {
    match f.property {
        Property::Gap(gap, sign) => {
            for point in f.points {
                let g = gap(*point);
                let holds = g.partial_cmp(&0.0) == Some(sign);
                assert!(holds, "{}: side less end {g:e} at {point:?}, not {sign:?}", f.name);
            }
        }
        Property::Operands(pair) => {
            for (k, [a, b]) in operands(f.build, f.p, f.points)?.into_iter().enumerate() {
                let phi = at[k].value;
                let same = |x: f64, y: f64| x.to_bits() == y.to_bits();
                let holds = match pair {
                    Pair::First => same(phi, a) && a > b,
                    Pair::SecondNegated => same(phi, -b) && -b > a,
                    Pair::Within(r) => (a - b).abs() < r && phi < a.min(b),
                    Pair::Tied => same(a, b),
                };
                assert!(holds, "{}: operands {a} and {b}, the field {phi}, at {k}", f.name);
            }
        }
        Property::Moved => {}
    }
    Ok(())
}

/// A fixture's point: the dual's derivative, the extrapolated differences, the
/// extrapolation's error, and the difference towards a smaller p.
struct Row {
    dual: f64,
    reference: f64,
    error: f64,
    backward: f64,
}

/// `f`'s rows, each point's.
fn rows(f: &Fixture) -> Result<Vec<Row>, BoxError> {
    let at = evaluated(f.build, f.p, f.points)?;
    assert_property(f, &at)?;
    let steps = [DELTA, DELTA / 2.0, DELTA / 4.0];
    let (mut up, mut down) = (Vec::new(), Vec::new());
    for step in steps {
        up.push(evaluated(f.build, f.p + step, f.points)?);
        down.push(evaluated(f.build, f.p - step, f.points)?);
    }
    let mut out = Vec::new();
    for (k, here) in at.iter().enumerate() {
        let a = here.value;
        let diff = |i: usize| match f.kind {
            Kind::Tie => (up[i][k].value - a) / steps[i],
            Kind::Smooth => (up[i][k].value - down[i][k].value) / (2.0 * steps[i]),
        };
        let (d0, d1, d2) = (diff(0), diff(1), diff(2));
        // The leading error removed: δ² for a central difference, δ for a one-sided one.
        let (r1, r2) = match f.kind {
            Kind::Tie => (2.0 * d1 - d0, 2.0 * d2 - d1),
            Kind::Smooth => ((4.0 * d1 - d0) / 3.0, (4.0 * d2 - d1) / 3.0),
        };
        let backward = (a - down[1][k].value) / steps[1];
        out.push(Row { dual: here.derivative, reference: r2, error: (r1 - r2).abs(), backward });
    }
    Ok(out)
}

#[test]
fn a_sensitivity_lies_within_its_bound_of_the_extrapolated_differences() -> Result<(), BoxError> {
    for f in FIXTURES {
        for (k, row) in rows(f)?.iter().enumerate() {
            let name = f.name;
            assert!(
                row.error <= MOST_REFERENCE_ERROR,
                "{name}, point {k}: reference {}",
                row.error
            );
            let off = (row.dual - row.reference).abs();
            assert!(off <= BOUND, "{name}, point {k}: dual {} against {}", row.dual, row.reference);
            if f.kind == Kind::Tie {
                // The tie's other side: the difference towards a smaller p is another slope.
                let other = (row.dual - row.backward).abs();
                assert!(other > 1e3 * BOUND, "{name}, point {k}: no tie, {other:e}");
            }
        }
    }
    Ok(())
}

/// A thickening on a meridional map, moved by p: refused as `path on a map`.
fn map_blade_moved(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let meridian = g.add(Node::Curve(Curve::new(
        1,
        vec![0.0, 0.0, 1.0, 1.0],
        vec![[2.0, 0.0], [2.0, 4.0]],
        vec![1.0, 1.0],
    )))?;
    let map = g.add(Node::MeridionalMap(MeridionalMap::new(meridian)))?;
    let c0 = g.add(Node::Curve(Curve::new(
        1,
        vec![0.0, 0.0, 1.0, 1.0],
        vec![[0.0, 0.0], [1.0, 0.5]],
        vec![1.0, 1.0],
    )))?;
    let c1 = g.add(Node::Curve(Curve::new(
        1,
        vec![0.0, 0.0, 1.0, 1.0],
        vec![[0.0, 0.2], [1.0, 0.7]],
        vec![1.0, 1.0],
    )))?;
    let a = g.add(Node::OnMap(OnMap::new(map, c0)))?;
    let b = g.add(Node::OnMap(OnMap::new(map, c1)))?;
    let surf = g.add(Node::Ruled(Ruled::new(a, b)))?;
    let law = g.add(Node::Law(Law::linear(0.3, 0.3)))?;
    let t = g.add(Node::Thickening(Thickening::new(surf, law, 1.5)))?;
    let moved = Transform::new(t).moved([Value::from(p), Value::from(0.0), Value::from(0.0)]);
    Ok((g.add(Node::Transform(moved))?, p))
}

/// A sweep on a meridional map, moved by p: refused as `path on a map`.
fn map_sweep_moved(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let meridian = g.add(Node::Curve(Curve::new(
        1,
        vec![0.0, 0.0, 1.0, 1.0],
        vec![[3.0, 0.0], [3.0, 4.0]],
        vec![1.0, 1.0],
    )))?;
    let map = g.add(Node::MeridionalMap(MeridionalMap::new(meridian)))?;
    let c = g.add(Node::Curve(Curve::new(
        1,
        vec![0.0, 0.0, 1.0, 1.0],
        vec![[0.0, 0.0], [1.0, 0.5]],
        vec![1.0, 1.0],
    )))?;
    let path = g.add(Node::OnMap(OnMap::new(map, c)))?;
    let s =
        g.add(Node::Sweep(Sweep::new(Profile::Polygon(square([-0.4, -0.4], 0.8)), path, 1.5)))?;
    let moved = Transform::new(s).moved([Value::from(p), Value::from(0.0), Value::from(0.0)]);
    Ok((g.add(Node::Transform(moved))?, p))
}

/// A loft on a meridional map, p its middle section's fraction: refused as `path on a map`.
fn map_loft_at(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let meridian = g.add(Node::Curve(Curve::new(
        1,
        vec![0.0, 0.0, 1.0, 1.0],
        vec![[3.0, 0.0], [3.0, 4.0]],
        vec![1.0, 1.0],
    )))?;
    let map = g.add(Node::MeridionalMap(MeridionalMap::new(meridian)))?;
    let c = g.add(Node::Curve(Curve::new(
        1,
        vec![0.0, 0.0, 1.0, 1.0],
        vec![[0.0, 0.0], [1.0, 0.5]],
        vec![1.0, 1.0],
    )))?;
    let path = g.add(Node::OnMap(OnMap::new(map, c)))?;
    let ats = [Value::Number(0.0), Value::from(p), Value::Number(1.0)];
    let sizes = [0.4, 0.6, 0.3];
    let sections = ats
        .into_iter()
        .zip(sizes)
        .map(|(at, s)| Section::new(at, Profile::Polygon(square([-s, -s], 2.0 * s))))
        .collect();
    Ok((g.add(Node::Loft(Loft::new(path, sections, 1.5)))?, p))
}

fn shell_thickness(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let c = cylinder(g)?;
    Ok((g.add(Node::Shell(Shell::new(c, p)))?, p))
}

/// A shell of a cylinder whose radius is p: reached through its operand.
fn shell_operand(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let c = g.add(Node::Cylinder(Cylinder::new(p, 0.31, 4.23)))?;
    Ok((g.add(Node::Shell(Shell::new(c, 0.37)))?, p))
}

/// A shell p does not reach, moved by p.
fn shell_moved(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let c = cylinder(g)?;
    let s = g.add(Node::Shell(Shell::new(c, 0.37)))?;
    let t = Transform::new(s).moved([Value::from(p), Value::from(0.0), Value::from(0.0)]);
    Ok((g.add(Node::Transform(t))?, p))
}

fn offset_distance(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let c = cylinder(g)?;
    Ok((g.add(Node::Offset(Offset::new(c, p)))?, p))
}

fn opening_radius(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let c = cylinder(g)?;
    Ok((g.add(Node::Opening(Opening::new(c, p)))?, p))
}

fn closing_radius(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let c = cylinder(g)?;
    Ok((g.add(Node::Closing(Closing::new(c, p)))?, p))
}

fn tpms_period(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let c = cylinder(g)?;
    Ok((g.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, c, p, 0.3)))?, p))
}

/// A blend whose redistanced operand p moves.
fn blend_redistanced_moved(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let u = redistanced_union(g, Value::from(p))?;
    let b = block(g)?;
    let b = g.add(Node::Transform(Transform::new(b).moved([1.21, 0.0, 0.0])))?;
    Ok((g.add(Node::Blend(Blend::new(BlendOperation::Union, u, b, 1.33)))?, p))
}

#[test]
fn a_part_the_parameter_reaches_and_is_not_carried_through_is_refused() -> Result<(), BoxError> {
    let refused: [(Build, f64, &str); 11] = [
        (map_blade_moved, 0.13, "path on a map"),
        (map_sweep_moved, 0.13, "path on a map"),
        (map_loft_at, 0.43, "path on a map"),
        (shell_thickness, 0.37, "shell"),
        (shell_operand, 2.13, "shell"),
        (shell_moved, 0.13, "shell"),
        (offset_distance, 0.37, "offset"),
        (opening_radius, 0.37, "opening"),
        (closing_radius, 0.37, "closing"),
        (tpms_period, 1.7, "tpms"),
        (blend_redistanced_moved, -2.47, "redistanced blend operand"),
    ];
    for (build, p, kind) in refused {
        let mut g = Graph::new(Unit::Millimetre);
        let (root, parameter) = build(&mut g, p)?;
        let found = sensitivity(&g, root, &settings()?, parameter, &[]);
        let named = matches!(
            found,
            Err(EvalError::NotDifferentiable { kind: k, .. }) if k == kind
        );
        assert!(named, "{kind}: {found:?}");
    }
    let mut g = Graph::new(Unit::Millimetre);
    let c = cylinder(&mut g)?;
    let found = sensitivity(&g, c, &settings()?, c, &[[0.53, 0.29, 2.71]]);
    let named = matches!(
        found,
        Err(EvalError::Graph(GraphError::NotAParameter { node, operand })) if node == c && operand == c
    );
    assert!(named, "no parameter: {found:?}");
    let mut g = Graph::new(Unit::Millimetre);
    let (root, parameter) = moved(&mut g, 0.13)?;
    for axis in 0..3 {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut point = [0.53, 0.29, 2.71];
            point[axis] = bad;
            let found = sensitivity(&g, root, &settings()?, parameter, &[[1e308, 0.0, 0.0], point]);
            let named = matches!(found, Err(EvalError::PointNotFinite { index: 1 }));
            assert!(named, "point not finite, {point:?}: {found:?}");
        }
    }
    Ok(())
}

/// The most a searched sensitivity may differ from the extrapolated differences: above the
/// most error of the extrapolation on these fixtures, 1.751e-10, and the most the sensitivity
/// differed, 4.378e-10, both measured by M8 unit 2's plan (2026-12-07). A derivative dropped
/// is off by itself, 7.902e-3 or more wherever it is not zero, the smallest these fixtures
/// hold.
const SEARCH_BOUND: f64 = 1e-9;

/// The most error of the searched fixtures' extrapolation accepted: above the most measured
/// (1.751e-10) and below [`SEARCH_BOUND`].
const MOST_SEARCH_REFERENCE_ERROR: f64 = 5e-10;

/// `(ρ, θ, z)` to `(x, y, z)`.
/// A cylinder whose radius is `text` of p and k.
fn formula_radius(text: &str, p: f64, k: f64) -> Result<Vec<Sensitivity>, BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let p = param(&mut g, p)?;
    let k = g.add(Node::Parameter(Parameter::new("k", k)))?;
    let r = g.add(Node::Formula(Formula::new("r", text, vec![p, k])?))?;
    let root = g.add(Node::Cylinder(Cylinder::new(r, 0.0, 4.0)))?;
    Ok(sensitivity(&g, root, &settings()?, p, &[[3.0, 0.0, 2.0]])?)
}

/// A radius p moves and k does not has p's derivative alone, however steep the radius is by
/// k; one infinitely steep by p itself is refused, its scalar named, and not where a minimum
/// takes another.
#[test]
fn a_formula_infinitely_steep_is_refused_only_by_what_moves() -> Result<(), BoxError> {
    let got = formula_radius("p + sqrt(k)", 2.0, 0.0)?;
    assert!((got[0].derivative + 1.0).abs() < 1e-12, "{}", got[0].derivative);
    let got = formula_radius("min(2 + sqrt(p), 1 + k + p)", 0.0, 0.0)?;
    assert!((got[0].derivative + 1.0).abs() < 1e-12, "{}", got[0].derivative);
    for text in ["2 + sqrt(p) + k", "2 + sqrt(p) * sqrt(p) + k", "2 - sqrt(p) + k"] {
        let error = formula_radius(text, 0.0, 0.0).err().ok_or("taken")?.to_string();
        assert!(error.contains("node #2: no sensitivity through a scalar"), "{text}: {error}");
    }
    Ok(())
}

fn cyl(rho: f64, theta: f64, z: f64) -> V {
    let (s, c) = theta.sin_cos();
    [rho * c, rho * s, z]
}

fn rotate_z([x, y, z]: V, a: f64) -> V {
    let (s, c) = a.sin_cos();
    [c * x - s * y, s * x + c * y, z]
}

fn rotate_x([x, y, z]: V, a: f64) -> V {
    let (s, c) = a.sin_cos();
    [x, c * y - s * z, s * y + c * z]
}

fn scroll_square() -> Vec<[f64; 2]> {
    vec![[-0.83, -0.71], [0.79, -0.71], [0.79, 0.87], [-0.83, 0.87]]
}

fn scroll_node(
    g: &mut Graph,
    curve: bool,
    centre_z: Value,
    from: Value,
    to: Value,
) -> Result<NodeId, BoxError> {
    let profile = if curve {
        Profile::Curve(g.add(Node::Curve(Curve::circle([1.03, 0.51], 1.97)))?)
    } else {
        Profile::Polygon(scroll_square())
    };
    let rho = g.add(Node::Law(Law::linear(6.03, 7.07)))?;
    let scale = g.add(Node::Law(Law::linear(1.0, 1.5)))?;
    Ok(g.add(Node::Scroll(Scroll::new(profile, [rho, scale], centre_z, [from, to], 1.53)))?)
}

fn scroll_from(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let to = g.add(Node::Parameter(Parameter::new("to", 4.31)))?;
    Ok((scroll_node(g, false, Value::from(-2.03), Value::from(p), Value::from(to))?, p))
}

fn scroll_to_curve(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    Ok((scroll_node(g, true, Value::from(-2.03), Value::Number(0.0), Value::from(p))?, p))
}

fn scroll_z(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    Ok((scroll_node(g, true, Value::from(p), Value::Number(0.0), Value::Number(4.0))?, p))
}

fn scroll_full(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let tau = Value::Number(core::f64::consts::TAU);
    Ok((scroll_node(g, false, Value::from(p), Value::Number(0.0), tau)?, p))
}

fn scroll_mid_tie(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let rho = g.add(Node::Law(Law::linear(1.0, 1.0)))?;
    let scale = g.add(Node::Law(Law::linear(1.0, 1.0)))?;
    let sq = vec![[-0.4, -0.4], [0.4, -0.4], [0.4, 0.4], [-0.4, 0.4]];
    let s = Scroll::new(
        Profile::Polygon(sq),
        [rho, scale],
        0.0,
        [Value::Number(-0.3), Value::from(p)],
        1.5,
    );
    Ok((g.add(Node::Scroll(s))?, p))
}

fn scroll_end_tie(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    Ok((scroll_node(g, false, Value::from(-2.03), Value::Number(-0.6), Value::from(p))?, p))
}

fn scroll_turned(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let s = scroll_node(g, true, Value::from(-2.03), Value::Number(0.0), Value::Number(4.0))?;
    Ok((g.add(Node::Transform(Transform::new(s).turned([1.0, 0.0, 0.0], p)))?, p))
}

fn bent() -> Curve3d {
    Curve3d::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        vec![[5.03, -6.07, -3.03], [5.97, 1.03, -0.97], [-1.03, 5.03, 2.03]],
        vec![1.0, 0.83, 1.0],
    )
}

fn bent_loft(g: &mut Graph, at: Value) -> Result<NodeId, BoxError> {
    let path = g.add(Node::Curve3d(bent()))?;
    let squares = [
        [[-0.61, -0.53], [0.67, -0.53], [0.67, 0.59], [-0.61, 0.59]],
        [[-0.29, -1.43], [1.41, -0.31], [0.33, 1.37], [-1.39, 0.27]],
        [[-0.43, -0.41], [0.47, -0.41], [0.47, 0.39], [-0.43, 0.39]],
    ];
    let ats = [Value::Number(0.0), at, Value::Number(1.0)];
    let sections = ats
        .into_iter()
        .zip(squares)
        .map(|(at, s)| Section::new(at, Profile::Polygon(s.to_vec())))
        .collect();
    Ok(g.add(Node::Loft(Loft::new(path, sections, 2.03)))?)
}

fn loft_polygon(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    Ok((bent_loft(g, Value::from(p))?, p))
}

fn loft_turned(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let l = bent_loft(g, Value::Number(0.37))?;
    Ok((g.add(Node::Transform(Transform::new(l).turned([0.0, 0.0, 1.0], p)))?, p))
}

fn arc() -> Curve3d {
    Curve3d::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        vec![[6.0, 0.0, 1.0], [6.0, 6.0, 1.0], [0.0, 6.0, 1.0]],
        vec![1.0, core::f64::consts::FRAC_1_SQRT_2, 1.0],
    )
}

fn loft_curve(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let path = g.add(Node::Curve3d(arc()))?;
    let circles = [([0.3, 0.1], 0.9), ([0.5, 0.0], 1.4), ([0.2, 0.3], 1.1)];
    let ats = [Value::Number(0.0), Value::from(p), Value::Number(1.0)];
    let mut sections = Vec::new();
    for (at, (c, r)) in ats.into_iter().zip(circles) {
        let curve = g.add(Node::Curve(Curve::circle(c, r)))?;
        sections.push(Section::new(at, Profile::Curve(curve)));
    }
    Ok((g.add(Node::Loft(Loft::new(path, sections, 1.5)))?, p))
}

fn sweep_path() -> Curve3d {
    Curve3d::new(
        3,
        vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        vec![[-6.03, -5.07, -2.03], [-2.03, -5.07, 0.97], [1.97, -1.03, 0.97], [4.97, 2.03, -1.03]],
        vec![1.0; 4],
    )
}

fn bent_sweep(g: &mut Graph) -> Result<NodeId, BoxError> {
    let path = g.add(Node::Curve3d(sweep_path()))?;
    let scale = g.add(Node::Law(Law::linear(1.0, 0.61)))?;
    let twist = g.add(Node::Law(Law::linear(0.0, 1.57)))?;
    let s = Sweep::new(Profile::Polygon(scroll_square()), path, 1.53).scaled(scale).twisted(twist);
    Ok(g.add(Node::Sweep(s))?)
}

fn sweep_moved_bent(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let s = bent_sweep(g)?;
    let t = Transform::new(s).moved([Value::from(p), Value::from(0.13), Value::from(-0.07)]);
    Ok((g.add(Node::Transform(t))?, p))
}

fn knotted() -> Curve3d {
    Curve3d::new(
        3,
        vec![0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0],
        vec![
            [0.03, 0.07, 0.0],
            [2.03, 0.97, 0.51],
            [4.03, -1.03, 1.49],
            [6.03, 1.07, 2.03],
            [8.03, 0.03, 2.51],
        ],
        vec![1.0; 5],
    )
}

fn sweep_scaled_knot(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let path = g.add(Node::Curve3d(knotted()))?;
    let circle = g.add(Node::Curve(Curve::circle([0.11, -0.07], 0.83)))?;
    let s = g.add(Node::Sweep(Sweep::new(Profile::Curve(circle), path, 1.53)))?;
    Ok((g.add(Node::Transform(Transform::new(s).scaled(p)))?, p))
}

fn straight() -> Curve3d {
    Curve3d::polyline(vec![[0.03, -0.05, 0.0], [0.03, -0.05, 4.03]])
}

fn sweep_turned_straight(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let path = g.add(Node::Curve3d(straight()))?;
    let circle = g.add(Node::Curve(Curve::circle([0.21, 0.13], 1.07)))?;
    let s = g.add(Node::Sweep(Sweep::new(Profile::Curve(circle), path, 1.0)))?;
    Ok((g.add(Node::Transform(Transform::new(s).turned([0.0, 0.0, 1.0], p)))?, p))
}

/// A point `offset` off `curve` at `u` along a unit vector perpendicular to its tangent.
fn off(curve: &Curve3d, u: f64, offset: f64) -> Result<V, BoxError> {
    let at: V = curve::point_3d(curve, u)?;
    let t: V = curve::tangent_3d(curve, u, Side::After)?;
    let n = [t[1], -t[0], 0.0];
    let l = length(n);
    Ok([0, 1, 2].map(|i| at[i] + offset * n[i] / l))
}

/// A point offset by `shift` from `curve` at `u`.
fn on(curve: &Curve3d, u: f64, shift: V) -> Result<V, BoxError> {
    let at: V = curve::point_3d(curve, u)?;
    Ok([0, 1, 2].map(|i| at[i] + shift[i]))
}

/// Refines a path's nearest parameter `u` by bisection on `g(u) = (P(u) − p)·P′(u) = 0`,
/// independent of `Sens`.
fn refine_path_foot(path: &Path<'_>, p: V, u: f64) -> Result<f64, BoxError> {
    let [first, last] = path.domain();
    let g = |t: f64| -> Result<f64, BoxError> {
        let side = if t >= last { Side::Before } else { Side::After };
        Ok(dot(sub(path.point(t)?, p), path.tangent(t, side)?))
    };
    let mut lo = (u - 1e-6).max(first);
    let mut hi = (u + 1e-6).min(last);
    let (glo, ghi) = (g(lo)?, g(hi)?);
    if glo * ghi > 0.0 {
        return Ok(u);
    }
    let mut g_lo = glo;
    for _ in 0..64 {
        let mid = 0.5 * (lo + hi);
        if hi - lo <= 2.0 * f64::EPSILON * mid.abs().max(1.0) {
            return Ok(mid);
        }
        let g_mid = g(mid)?;
        if g_mid == 0.0 {
            return Ok(mid);
        }
        if (g_lo < 0.0) == (g_mid < 0.0) {
            lo = mid;
            g_lo = g_mid;
        } else {
            hi = mid;
        }
    }
    Ok(0.5 * (lo + hi))
}

/// Profile signed distance for [`refined_swept_value`].
fn refined_profile_dist(
    g: &Graph,
    profile: Option<&Profile>,
    swept: &Swept<'_>,
    q: [f64; 2],
    f: f64,
) -> Result<f64, BoxError> {
    match profile {
        Some(Profile::Polygon(poly)) => Ok(sdf::polygon(q, poly)),
        Some(Profile::Curve(cid)) => {
            let Node::Curve(c) = g.get(*cid)? else { return Err("expected curve".into()) };
            Ok(signed_distance(c, q, orientation(c)?)?)
        }
        None => match swept.section(f) {
            Some((Blended::Polygon(poly), _)) => Ok(sdf::polygon(q, &poly)),
            Some((Blended::Curve(c), ccw)) => {
                Ok(signed_distance(&c, q, if ccw { 1.0 } else { -1.0 })?)
            }
            None => Err("expected loft section".into()),
        },
    }
}

/// Independent reference value of a `Sweep` or `Loft` at `local`, with its path's foot
/// refined to convergence by bisection on `g(u) = 0`.
fn refined_swept_value(g: &Graph, node: NodeId, local: V) -> Result<f64, BoxError> {
    let (swept, path_id, profile) = if let Node::Sweep(s) = g.get(node)? {
        (Swept::new(g, s)?, s.path(), Some(s.profile()))
    } else if let Node::Loft(l) = g.get(node)? {
        (Swept::loft(g, l)?, l.path(), None)
    } else {
        return Err("expected sweep or loft".into());
    };
    let path = Path::of(g, path_id)?;
    let mut near = path.nearest(local)?;
    let [first, last] = path.domain();
    for end in [first, last] {
        let d = length(sub(local, path.point(end)?));
        if d <= near.distance {
            near.t = end;
            near.distance = d;
        }
    }
    let u = if swept.is_closed() || (first < near.t && near.t < last) {
        refine_path_foot(&path, local, near.t)?
    } else {
        near.t
    };
    let frac =
        |t: f64| if last > first { ((t - first) / (last - first)).clamp(0.0, 1.0) } else { 0.0 };
    let st = swept.station(frac(u))?;
    let diff = sub(local, st.origin);
    let along = dot(diff, st.tangent);
    let q = [dot(diff, st.u) / st.scale, dot(diff, st.v) / st.scale];
    let to_end = |end: f64| -> Result<f64, BoxError> {
        let f = frac(end);
        let es = swept.station(f)?;
        let ed = sub(local, es.origin);
        let eq = [dot(ed, es.u) / es.scale, dot(ed, es.v) / es.scale];
        let across = es.scale * refined_profile_dist(g, profile, &swept, eq, f)?;
        Ok(dot(ed, es.tangent).hypot(across.max(0.0)))
    };
    let excess = if swept.is_closed() {
        f64::NEG_INFINITY
    } else if near.t <= first && along < 0.0 {
        -along
    } else if near.t >= last && along > 0.0 {
        along
    } else {
        -to_end(first)?.min(to_end(last)?)
    };
    let d = st.scale * refined_profile_dist(g, profile, &swept, q, frac(u))?;
    Ok(d.max(excess).min(0.0) + d.max(0.0).hypot(excess.max(0.0)))
}

/// Independent reference value of a `Thickening` at `local`, by the surface's own nearest point.
fn refined_thickening_value(g: &Graph, node: NodeId, local: V) -> Result<f64, BoxError> {
    let Node::Thickening(t) = g.get(node)? else { return Err("expected thickening".into()) };
    let surf = RuledSurface::of(g, t.surface())?;
    let mut near = surf.nearest(local)?;
    for end in [0.0, 1.0] {
        let a = surf.point(0.0, end)?;
        let b = surf.point(1.0, end)?;
        let d = sub(b, a);
        let l2 = dot(d, d);
        let s = if l2 > 0.0 { (dot(sub(local, a), d) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let pt = [0, 1, 2].map(|i| a[i] + s * d[i]);
        let dist = length(sub(local, pt));
        if dist <= near.distance {
            near.t = end;
            near.distance = dist;
        }
    }
    let Node::Law(l) = g.get(t.law())? else { return Err("expected law".into()) };
    Ok(near.distance - 0.5 * law::value(l, near.t)?)
}

/// How a searched fixture's reference values are obtained at `p`.
#[derive(Clone, Copy)]
enum RefMode {
    /// Via `sensitivity(...).value` (point does not move relative to a path/surface search).
    Field,
    /// Unmoved `Sweep` or `Loft`, its path's foot refined by bisection.
    RefinedSwept,
    /// Moved `Sweep` or `Loft`: `scale(p)` and `inv(point, p)`.
    MovedSwept(fn(f64) -> f64, fn(V, f64) -> V),
    /// Moved `Thickening`: `scale(p)` and `inv(point, p)`.
    MovedThickening(fn(f64) -> f64, fn(V, f64) -> V),
}

struct SearchedFixture {
    name: &'static str,
    build: Build,
    p: f64,
    points: fn() -> Result<Vec<V>, BoxError>,
    kind: Kind,
    ref_mode: RefMode,
}

/// A thickening moved by p.
fn blade_moved(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let b = blade(g, Value::from(1.31))?;
    let t = Transform::new(b).moved([Value::from(p), Value::from(0.0), Value::from(0.0)]);
    Ok((g.add(Node::Transform(t))?, p))
}

/// A thickening on a meridional map p does not reach, unioned with a cylinder whose radius
/// is p: not refused, taking a zero tangent on the blade's side (ADR-0055).
fn map_blade_beside(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let meridian = g.add(Node::Curve(Curve::new(
        1,
        vec![0.0, 0.0, 1.0, 1.0],
        vec![[2.0, 0.0], [2.0, 4.0]],
        vec![1.0, 1.0],
    )))?;
    let map = g.add(Node::MeridionalMap(MeridionalMap::new(meridian)))?;
    let c0 = g.add(Node::Curve(Curve::new(
        1,
        vec![0.0, 0.0, 1.0, 1.0],
        vec![[0.0, 0.0], [1.0, 0.5]],
        vec![1.0, 1.0],
    )))?;
    let c1 = g.add(Node::Curve(Curve::new(
        1,
        vec![0.0, 0.0, 1.0, 1.0],
        vec![[0.0, 0.2], [1.0, 0.7]],
        vec![1.0, 1.0],
    )))?;
    let a = g.add(Node::OnMap(OnMap::new(map, c0)))?;
    let b = g.add(Node::OnMap(OnMap::new(map, c1)))?;
    let surf = g.add(Node::Ruled(Ruled::new(a, b)))?;
    let law = g.add(Node::Law(Law::linear(0.3, 0.3)))?;
    let blade = g.add(Node::Thickening(Thickening::new(surf, law, 1.5)))?;
    let cyl = g.add(Node::Cylinder(Cylinder::new(p, 0.31, 4.23)))?;
    let cyl = g.add(Node::Transform(Transform::new(cyl).moved([8.0, 0.0, 0.0])))?;
    Ok((g.add(Node::Union(Union::new(vec![blade, cyl])))?, p))
}

/// Settings for the larger searched fixtures (~15 mm across, no meshed nodes).
fn search_settings() -> Result<Settings, BoxError> {
    Ok(Settings::new(1.0, 3)?)
}

fn evaluated_searched(build: Build, p: f64, points: &[V]) -> Result<Vec<Sensitivity>, BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let (root, parameter) = build(&mut g, p)?;
    Ok(sensitivity(&g, root, &search_settings()?, parameter, points)?)
}

fn ref_values(f: &SearchedFixture, p: f64, points: &[V]) -> Result<Vec<f64>, BoxError> {
    match f.ref_mode {
        RefMode::Field => {
            Ok(evaluated_searched(f.build, p, points)?.into_iter().map(|s| s.value).collect())
        }
        RefMode::RefinedSwept => {
            let mut g = Graph::new(Unit::Millimetre);
            let (root, _) = (f.build)(&mut g, p)?;
            points.iter().map(|pt| refined_swept_value(&g, root, *pt)).collect()
        }
        RefMode::MovedSwept(scale, inv) => {
            let mut g = Graph::new(Unit::Millimetre);
            let (root, _) = (f.build)(&mut g, p)?;
            let child = *g.get(root)?.operands().first().ok_or("missing transform child")?;
            let s = scale(p);
            points.iter().map(|pt| Ok(s * refined_swept_value(&g, child, inv(*pt, p))?)).collect()
        }
        RefMode::MovedThickening(scale, inv) => {
            let mut g = Graph::new(Unit::Millimetre);
            let (root, _) = (f.build)(&mut g, p)?;
            let child = *g.get(root)?.operands().first().ok_or("missing transform child")?;
            let s = scale(p);
            points
                .iter()
                .map(|pt| Ok(s * refined_thickening_value(&g, child, inv(*pt, p))?))
                .collect()
        }
    }
}

/// Asserts that each point of a scroll fixture lies within or outside `[from, to]` as
/// expected by `within` (TESTING.md T9).
fn assert_scroll_regime(
    name: &str,
    from: f64,
    to: f64,
    f: &SearchedFixture,
    within: &[bool],
) -> Result<(), BoxError> {
    let range = to - from;
    for (k, (&[x, y, _], &want)) in (f.points)()?.iter().zip(within).enumerate() {
        let alpha = (y.atan2(x) - from).rem_euclid(core::f64::consts::TAU);
        let inside = range >= core::f64::consts::TAU || alpha <= range;
        assert_eq!(inside, want, "{name}, point {k}: alpha={alpha}, range={range}");
    }
    Ok(())
}

/// The 15 searched/moved-numeric fixtures (ADR-0055, Q38b).
const SEARCHED_FIXTURES: &[SearchedFixture] = &[
    SearchedFixture {
        name: "scroll, from",
        build: scroll_from,
        p: 0.31,
        points: || {
            Ok(vec![
                cyl(8.13, 2.03, -1.37),
                cyl(9.71, 2.61, -2.53),
                cyl(8.61, 4.63, -1.47),
                cyl(7.37, 0.11, -1.63),
            ])
        },
        kind: Kind::Smooth,
        ref_mode: RefMode::Field,
    },
    SearchedFixture {
        name: "scroll, to",
        build: scroll_to_curve,
        p: 4.0,
        points: || {
            Ok(vec![
                cyl(8.13, 1.71, -1.37),
                cyl(10.37, 3.23, -0.93),
                cyl(8.61, 4.27, -1.47),
                cyl(7.37, -0.19, -1.63),
            ])
        },
        kind: Kind::Smooth,
        ref_mode: RefMode::Field,
    },
    SearchedFixture {
        name: "scroll, centre z",
        build: scroll_z,
        p: -2.03,
        points: || {
            Ok(vec![cyl(8.13, 1.71, -1.37), cyl(10.37, 3.23, -0.93), cyl(8.61, 4.27, -1.47)])
        },
        kind: Kind::Smooth,
        ref_mode: RefMode::Field,
    },
    SearchedFixture {
        name: "scroll, full turn",
        build: scroll_full,
        p: -2.03,
        points: || Ok(vec![cyl(7.93, 1.03, -1.51), cyl(9.41, 3.07, -1.13), cyl(8.83, 5.51, -2.71)]),
        kind: Kind::Smooth,
        ref_mode: RefMode::Field,
    },
    SearchedFixture {
        name: "scroll tie, nearer end",
        build: scroll_mid_tie,
        p: 0.3,
        points: || Ok(vec![[1.0, 0.0, 0.0], [1.0, 0.0, 0.07]]),
        kind: Kind::Tie,
        ref_mode: RefMode::Field,
    },
    SearchedFixture {
        name: "scroll tie, range's end",
        build: scroll_end_tie,
        p: 0.0,
        points: || Ok(vec![[10.13, 0.0, -1.03], [9.71, 0.0, -3.47]]),
        kind: Kind::Tie,
        ref_mode: RefMode::Field,
    },
    SearchedFixture {
        name: "scroll turned",
        build: scroll_turned,
        p: 0.29,
        points: || {
            let m = |v: V| rotate_x(v, 0.29);
            Ok(vec![
                m(cyl(8.13, 1.71, -1.37)),
                m(cyl(10.37, 3.23, -0.93)),
                m(cyl(8.61, 4.27, -1.47)),
            ])
        },
        kind: Kind::Smooth,
        ref_mode: RefMode::Field,
    },
    SearchedFixture {
        name: "loft, polygon sections",
        build: loft_polygon,
        p: 0.37,
        points: || {
            let c = bent();
            Ok(vec![
                off(&c, 0.21, 0.31)?,
                off(&c, 0.29, -0.97)?,
                off(&c, 0.61, 0.43)?,
                off(&c, 0.83, 0.27)?,
                on(&c, 1.0, [-0.51, 0.31, 0.43])?,
            ])
        },
        kind: Kind::Smooth,
        ref_mode: RefMode::RefinedSwept,
    },
    SearchedFixture {
        name: "loft, curve sections",
        build: loft_curve,
        p: 0.43,
        points: || {
            let c = arc();
            Ok(vec![
                on(&c, 0.17, [0.61, 0.23, 0.53])?,
                on(&c, 0.31, [-0.43, 0.29, -1.21])?,
                on(&c, 0.67, [0.23, 1.07, 0.47])?,
                on(&c, 0.89, [0.13, -0.31, 0.41])?,
            ])
        },
        kind: Kind::Smooth,
        ref_mode: RefMode::RefinedSwept,
    },
    SearchedFixture {
        name: "sweep moved",
        build: sweep_moved_bent,
        p: 0.41,
        points: || {
            let c = sweep_path();
            let m = |[x, y, z]: V| [x + 0.41, y + 0.13, z - 0.07];
            Ok(vec![
                m(off(&c, 0.23, 0.37)?),
                m(off(&c, 0.57, -0.53)?),
                m(on(&c, 0.81, [0.21, 0.33, -0.27])?),
                m(on(&c, 0.0, [-0.61, 0.13, -0.47])?),
            ])
        },
        kind: Kind::Smooth,
        ref_mode: RefMode::MovedSwept(|_| 1.0, |[x, y, z], p| [x - p, y - 0.13, z + 0.07]),
    },
    SearchedFixture {
        name: "sweep scaled, a knot",
        build: sweep_scaled_knot,
        p: 1.13,
        points: || {
            let c = knotted();
            let m = |[x, y, z]: V| [1.13 * x, 1.13 * y, 1.13 * z];
            Ok(vec![
                m(off(&c, 0.5, 0.47)?),
                m(off(&c, 0.27, -0.61)?),
                m(off(&c, 0.73, 0.97)?),
                m(off(&c, 0.5 - 2e-15, 0.47)?),
                m(off(&c, 0.5 + 1e-14, 0.47)?),
            ])
        },
        kind: Kind::Smooth,
        ref_mode: RefMode::MovedSwept(|p| p, |[x, y, z], p| [x / p, y / p, z / p]),
    },
    SearchedFixture {
        name: "sweep turned, straight",
        build: sweep_turned_straight,
        p: 0.53,
        points: || {
            let c = straight();
            let m = |v: V| rotate_z(v, 0.53);
            Ok(vec![m(on(&c, 0.31, [0.97, 0.41, 0.0])?), m(on(&c, 0.77, [-0.37, 1.03, 0.0])?)])
        },
        kind: Kind::Smooth,
        ref_mode: RefMode::MovedSwept(|_| 1.0, |v, p| rotate_z(v, -p)),
    },
    SearchedFixture {
        name: "loft turned",
        build: loft_turned,
        p: 0.41,
        points: || {
            let c = bent();
            let m = |v: V| rotate_z(v, 0.41);
            Ok(vec![m(off(&c, 0.21, 0.31)?), m(off(&c, 0.61, 0.43)?), m(off(&c, 0.83, 0.27)?)])
        },
        kind: Kind::Smooth,
        ref_mode: RefMode::MovedSwept(|_| 1.0, |v, p| rotate_z(v, -p)),
    },
    SearchedFixture {
        name: "thickening moved",
        build: blade_moved,
        p: 0.37,
        points: || {
            Ok(vec![[3.53, 0.97, 1.83], [5.11, 1.21, 2.71], [4.43, 1.37, 4.37], [6.91, 2.41, 1.63]])
        },
        kind: Kind::Smooth,
        ref_mode: RefMode::MovedThickening(|_| 1.0, |[x, y, z], p| [x - p, y, z]),
    },
    SearchedFixture {
        name: "thickening on a map not reached",
        build: map_blade_beside,
        p: 1.13,
        points: || Ok(vec![[2.0, 0.3, 1.0], [9.5, 0.0, 2.0]]),
        kind: Kind::Smooth,
        ref_mode: RefMode::Field,
    },
];

/// Checks one searched fixture against 3-step Richardson extrapolation.
fn check_searched_fixture(f: &SearchedFixture) -> Result<(), BoxError> {
    let steps = [2.0 * DELTA, DELTA, DELTA / 2.0, DELTA / 4.0];
    let points = (f.points)()?;
    let at = evaluated_searched(f.build, f.p, &points)?;
    let base_ref = ref_values(f, f.p, &points)?;
    let (mut up, mut down) = (Vec::new(), Vec::new());
    for step in steps {
        up.push(ref_values(f, f.p + step, &points)?);
        down.push(ref_values(f, f.p - step, &points)?);
    }
    for (k, here) in at.iter().enumerate() {
        let a = base_ref[k];
        assert!(
            (here.value - a).abs() <= 1e-8,
            "{}, point {k}: ref value {a} vs field {}",
            f.name,
            here.value
        );
        let diff = |i: usize| match f.kind {
            Kind::Tie => (up[i][k] - a) / steps[i],
            Kind::Smooth => (up[i][k] - down[i][k]) / (2.0 * steps[i]),
        };
        let (d0, d1, d2, d3) = (diff(0), diff(1), diff(2), diff(3));
        let extrap = |a: f64, b: f64, c: f64| match f.kind {
            Kind::Tie => (4.0 * (2.0 * c - b) - (2.0 * b - a)) / 3.0,
            Kind::Smooth => (16.0 * (4.0 * c - b) - (4.0 * b - a)) / 45.0,
        };
        let (r_coarse, r_fine) = (extrap(d0, d1, d2), extrap(d1, d2, d3));
        let err = (r_coarse - r_fine).abs();
        let off = (here.derivative - r_fine).abs();
        assert!(err <= MOST_SEARCH_REFERENCE_ERROR, "{}, point {k}: ref err {err:e}", f.name);
        assert!(
            off <= SEARCH_BOUND,
            "{}, point {k}: dual {} against {r_fine} (off {off:e})",
            f.name,
            here.derivative
        );
        if f.kind == Kind::Tie {
            let backward = (a - down[2][k]) / steps[2];
            let other = (here.derivative - backward).abs();
            assert!(other > 1e3 * SEARCH_BOUND, "{}, point {k}: no tie, {other:e}", f.name);
        }
    }
    Ok(())
}

/// A cylinder put at one place twice, by p and by a number, is two parts, their tangents
/// apart, which moves the places of the parts walked after them (ADR-0055). An offset's and a
/// sheet's meshes are still found: at a point nearer each of two of them the field is the one
/// with the cylinder put there once, to the bit. The meshes kept by another walk than the
/// field's, the offsets were refused by `UnknownNode` and the sheets were their bodies.
#[test]
fn a_mesh_is_found_beside_parts_alike_but_for_their_tangents() -> Result<(), BoxError> {
    let settings = Settings::new(0.25, 3)?;
    for sheet in [false, true] {
        let mut g = Graph::new(Unit::Millimetre);
        let body = cylinder(&mut g)?;
        let made = if sheet {
            g.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, body, 2.0, 0.5)))?
        } else {
            g.add(Node::Offset(Offset::new(body, 0.3)))?
        };
        let right = g.add(Node::Transform(Transform::new(made).moved([6.0, 0.0, 0.0])))?;
        let left = g.add(Node::Transform(Transform::new(made).moved([-6.5, 0.0, 0.0])))?;
        let rod = g.add(Node::Cylinder(Cylinder::new(0.5, 0.0, 1.0)))?;
        let p = param(&mut g, 1.0)?;
        let y = [Value::from(0.0), Value::from(p), Value::from(0.0)];
        let by_p = g.add(Node::Transform(Transform::new(rod).moved(y)))?;
        let still = g.add(Node::Transform(Transform::new(rod).moved([0.0, 1.0, 0.0])))?;
        let points = [[5.6, 0.7, 2.1], [6.9, -0.4, 1.2], [-6.1, 0.3, 2.6], [-7.2, 0.9, 1.7]];
        let once = g.add(Node::Union(Union::new(vec![right, left, by_p])))?;
        let twice = g.add(Node::Union(Union::new(vec![right, left, by_p, still])))?;
        let once = sensitivity(&g, once, &settings, p, &points)?;
        let twice = sensitivity(&g, twice, &settings, p, &points)?;
        for (a, b) in once.iter().zip(&twice) {
            assert_eq!(a.value.to_bits(), b.value.to_bits(), "sheet {sheet}: {a:?}, {b:?}");
            assert_eq!(b.derivative.to_bits(), 0.0_f64.to_bits(), "sheet {sheet}: {b:?}");
        }
    }
    Ok(())
}

#[test]
fn a_searched_sensitivity_lies_within_its_bound_of_the_extrapolated_differences()
-> Result<(), BoxError> {
    assert_scroll_regime(
        "scroll, from",
        0.31,
        4.31,
        &SEARCHED_FIXTURES[0],
        &[true, true, false, false],
    )?;
    assert_scroll_regime(
        "scroll, to",
        0.0,
        4.0,
        &SEARCHED_FIXTURES[1],
        &[true, true, false, false],
    )?;
    assert_scroll_regime(
        "scroll, full turn",
        0.0,
        core::f64::consts::TAU,
        &SEARCHED_FIXTURES[3],
        &[true; 3],
    )?;
    assert!(
        ((0.0_f64.atan2(1.0) - (-0.3)).rem_euclid(core::f64::consts::TAU) - 0.3).abs() < 1e-15,
        "scroll tie, nearer end: alpha must equal half the range"
    );
    assert!(
        ((0.0_f64.atan2(10.13) - (-0.6)).rem_euclid(core::f64::consts::TAU) - 0.6).abs() < 1e-15,
        "scroll tie, range's end: alpha must equal the range"
    );
    for f in SEARCHED_FIXTURES {
        check_searched_fixture(f)?;
    }
    Ok(())
}
