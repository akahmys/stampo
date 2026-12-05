//! M8's acceptance: a shape's sensitivity ∂φ/∂p to a parameter p, set against Richardson's
//! extrapolation of differences of the field at p ± δ, δ/2 and δ/4, one-sided towards a
//! larger p at a tie; and a part p reaches that it is not carried through, refused by name
//! (ADR-0055, ARCHITECTURE.md §4.5).

use std::cmp::Ordering;
use std::error::Error;

use stampino::{EvalError, Sensitivity, Settings, sensitivity};
use stampino_param::{
    Blend, BlendOperation, Chamfer, Closing, Curve, Curve3d, Cylinder, Difference, Extrusion,
    Formula, Graph, GraphError, Intersection, Law, LinearPattern, Loft, Node, NodeId, Offset,
    Opening, Parameter, Profile, Ruled, Scroll, Section, Shell, Sweep, Thickening, Tpms, TpmsKind,
    Transform, Union, Unit, Value,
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

/// A scroll, p its end angle, which reaches its field through its search.
fn scroll_to(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let rho = g.add(Node::Law(Law::linear(6.03, 7.07)))?;
    let scale = g.add(Node::Law(Law::linear(1.0, 1.5)))?;
    let profile = Profile::Polygon(square([-0.83, -0.71], 1.62));
    let angles = [Value::Number(0.0), Value::from(p)];
    let s = Scroll::new(profile, [rho, scale], Value::from(-2.03), angles, 1.53);
    Ok((g.add(Node::Scroll(s))?, p))
}

/// A loft, p its middle section's fraction.
fn loft_at(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let [path, _] = blade_paths();
    let path = g.add(Node::Curve3d(path))?;
    let ats = [Value::Number(0.0), Value::from(p), Value::Number(1.0)];
    let sizes = [0.61, 0.83, 0.47];
    let sections = ats
        .into_iter()
        .zip(sizes)
        .map(|(at, s)| Section::new(at, Profile::Polygon(square([-s, -s], 2.0 * s))))
        .collect();
    Ok((g.add(Node::Loft(Loft::new(path, sections, 2.03)))?, p))
}

/// A sweep moved by p.
fn sweep_moved(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let [path, _] = blade_paths();
    let path = g.add(Node::Curve3d(path))?;
    let s =
        g.add(Node::Sweep(Sweep::new(Profile::Polygon(square([-0.5, -0.5], 1.0)), path, 1.53)))?;
    let t = Transform::new(s).moved([Value::from(p), Value::from(0.0), Value::from(0.0)]);
    Ok((g.add(Node::Transform(t))?, p))
}

/// A thickening moved by p.
fn blade_moved(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let b = blade(g, Value::from(1.31))?;
    let t = Transform::new(b).moved([Value::from(p), Value::from(0.0), Value::from(0.0)]);
    Ok((g.add(Node::Transform(t))?, p))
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
    let refused: [(Build, f64, &str); 12] = [
        (scroll_to, 4.31, "scroll"),
        (loft_at, 0.43, "loft"),
        (sweep_moved, 0.13, "sweep"),
        (blade_moved, 0.13, "thickening"),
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
        let found = sensitivity(&g, root, &settings()?, parameter, &[[0.53, 0.29, 2.71]]);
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
    Ok(())
}
