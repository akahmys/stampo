//! Q38: ∂φ/∂p, a shape's sensitivity to a parameter p, by a dual number in p carried
//! through the graph's evaluation (`sensitivity.patch`), set against differences of the
//! field evaluated at p ± δ (spikes/q38-sensitivity/REPORT.md).
//!
//! Modes:
//!
//! - `fixtures`: every fixture, each point's dual derivative against the central difference
//!   at δ and δ/2, or against the one-sided difference towards a larger p at a tie;
//! - `time <n> <plain|sens>`: the field, or the field and its derivative, at `n` points of
//!   one fixture, for `timed.py`.

use std::error::Error;

use stampino::{EvalError, Settings, field_values, sensitivity};
use stampino_param::{
    Blend, BlendOperation, Chamfer, Curve, Cylinder, Difference, Extrusion, Formula, Graph,
    Intersection, Law, LinearPattern, MeridionalMap, Node, NodeId, OnMap, Parameter, Profile,
    Ruled, Shell, Thickening, Transform, Union, Unit, Value,
};

type BoxError = Box<dyn Error>;
type V = [f64; 3];

/// The step of the central difference; the reference's error is its value at δ less its
/// value at δ/2.
const DELTA: f64 = 1e-4;

/// The most error of the reference accepted (the plan, before measuring).
const MOST_REFERENCE_ERROR: f64 = 1e-6;

/// The settings every fixture is evaluated under.
fn settings() -> Result<Settings, EvalError> {
    Settings::new(0.1, 3)
}

/// A fixture: its graph built at a parameter's value, the root and the parameter.
type Build = fn(&mut Graph, f64) -> Result<(NodeId, NodeId), BoxError>;

/// How a fixture's derivative is set against differences.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Smooth at its points: the central difference.
    Smooth,
    /// A tie of terms at its points: the one-sided difference towards a larger p.
    Tie,
    /// Refused, by the kind named.
    Refused(&'static str),
}

struct Fixture {
    name: &'static str,
    /// The property it is chosen to exercise.
    property: &'static str,
    build: Build,
    p: f64,
    points: &'static [V],
    kind: Kind,
}

/// The fixture `name`'s cylinder's side less its end at a point, worked out apart from the
/// code: positive where the side decides, negative where the end does, zero on a tie.
fn gap_of(name: &str) -> Option<fn(V) -> f64> {
    match name {
        "cylinder radius" | "cylinder top" => Some(gap_cylinder),
        "rim tie, radius" | "rim tie, top" => Some(gap_rim),
        "formula radius" => Some(gap_formula),
        "moved" => Some(gap_moved),
        _ => None,
    }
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

fn gap_moved([x, y, z]: V) -> f64 {
    side_less_end([x - 1.03, y + 2.07, z - 0.51], 2.13, 0.31, 4.23)
}

fn square(c: [f64; 2], s: f64) -> Vec<[f64; 2]> {
    let [x, y] = c;
    vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]
}

fn param(g: &mut Graph, p: f64) -> Result<NodeId, BoxError> {
    Ok(g.add(Node::Parameter(Parameter::new("p", p)))?)
}

fn block(g: &mut Graph) -> Result<NodeId, BoxError> {
    Ok(g.add(Node::Extrusion(Extrusion::new(square([0.07, -1.03], 2.43), 1.11, 3.29)))?)
}

fn cylinder(g: &mut Graph) -> Result<NodeId, BoxError> {
    Ok(g.add(Node::Cylinder(Cylinder::new(2.13, 0.31, 4.23)))?)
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

/// A thickening, p its declared Lipschitz constant, which no value takes.
fn thickening(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let line = g.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [1.4, 1.0]])))?;
    let mut paths = Vec::new();
    for z in [-3.03, -0.07] {
        let disc = g.add(Node::Curve(Curve::polyline(vec![[1.53, z], [6.03, z]])))?;
        let map = g.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(g.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = g.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = g.add(Node::Law(Law::linear(0.41, 1.23)))?;
    Ok((g.add(Node::Thickening(Thickening::new(surface, law, p)))?, p))
}

fn shell(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let c = cylinder(g)?;
    Ok((g.add(Node::Shell(Shell::new(c, p)))?, p))
}

/// A blend whose first operand, a union, is no exact distance, so redistanced.
fn blend_redistanced(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let (c, b) = (cylinder(g)?, block(g)?);
    let other = g.add(Node::Cylinder(Cylinder::new(0.71, 0.31, 4.23)))?;
    let other = g.add(Node::Transform(Transform::new(other).moved([-2.47, 0.0, 0.0])))?;
    let u = g.add(Node::Union(Union::new(vec![c, other])))?;
    let b = g.add(Node::Transform(Transform::new(b).moved([1.21, 0.0, 0.0])))?;
    Ok((g.add(Node::Blend(Blend::new(BlendOperation::Union, u, b, p)))?, p))
}

const FIXTURES: &[Fixture] = &[
    Fixture {
        name: "cylinder radius",
        property: "the side decides (side less end > 0)",
        build: cyl_radius,
        p: 2.13,
        points: &[[3.07, 0.41, 2.29], [1.03, 0.57, 2.71], [-0.37, 1.93, 1.17]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "cylinder top",
        property: "the top decides (side less end < 0); point 2 past the rim, outside both",
        build: cyl_top,
        p: 4.23,
        points: &[[0.53, 0.29, 4.71], [0.53, 0.29, 3.97], [2.61, 0.37, 4.57]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "rim tie, radius",
        property: "side and end tied (side less end = 0)",
        build: rim_radius,
        p: 2.0,
        points: &[[1.75, 0.0, 2.75], [1.0, 0.0, 2.0], [0.0, 1.5, 2.5]],
        kind: Kind::Tie,
    },
    Fixture {
        name: "rim tie, top",
        property: "side and end tied (side less end = 0)",
        build: rim_top,
        p: 3.0,
        points: &[[1.75, 0.0, 2.75], [1.0, 0.0, 2.0], [0.0, 1.5, 2.5]],
        kind: Kind::Tie,
    },
    Fixture {
        name: "extrusion top",
        property: "the top decides",
        build: extrusion_top,
        p: 1.43,
        points: &[[1.07, 1.13, 1.71], [1.07, 1.13, 1.17], [2.83, 2.79, 1.61]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "curve extrusion top",
        property: "the top decides, the plane's distance by the curve's nearest point",
        build: curve_top,
        p: 1.43,
        points: &[[0.31, 0.23, 1.71], [0.31, 0.23, 1.17], [1.83, 1.47, 1.61]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "formula radius",
        property: "r = 2p + sin p through a formula",
        build: formula,
        p: 0.71,
        points: &[[3.07, 0.41, 2.29], [1.03, 0.57, 2.71]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "moved",
        property: "p in a translation",
        build: moved,
        p: 1.03,
        points: &[[3.89, -1.71, 2.37], [3.37, -0.71, 2.41], [-0.83, -2.13, 3.11]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "turned",
        property: "p in an angle about (1, 2, 3)",
        build: turned,
        p: 0.7,
        points: &[[0.93, 1.27, 2.71], [2.71, -0.37, 1.93], [-0.41, 0.83, 3.37]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "scaled",
        property: "p in a scale",
        build: scaled,
        p: 1.37,
        points: &[[1.93, 0.41, 2.79], [3.71, -0.37, 3.03], [0.53, -1.81, 4.97]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "nested transforms",
        property: "p in an inner angle and an outer scale, composed",
        build: nested,
        p: 0.7,
        points: &[[1.21, 1.43, 3.71], [3.07, -0.29, 2.61], [0.17, 0.91, 5.03]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "linear pattern",
        property: "p in a pattern's step, copy 2 moved by 2p",
        build: pattern,
        p: 2.61,
        points: &[[6.37, 0.41, 1.29], [5.11, -0.97, 2.71], [1.43, 0.17, 1.07]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "union tie",
        property: "the operands tied (a less b = 0)",
        build: union_tie,
        p: 1.0,
        points: &[[1.5, 0.0, 1.75]],
        kind: Kind::Tie,
    },
    Fixture {
        name: "difference",
        property: "the second operand decides",
        build: difference,
        p: 3.29,
        points: &[[1.29, 0.17, 3.53], [1.29, 0.17, 3.07]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "intersection",
        property: "the first operand decides",
        build: intersection,
        p: 2.13,
        points: &[[1.91, 0.93, 2.17], [2.03, 1.07, 2.71]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "blend radius",
        property: "both operands within r: the rolling ball decides",
        build: blend,
        p: 1.33,
        points: &[[1.07, 2.47, 2.29], [0.97, 2.61, 3.53]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "blend, operand moved",
        property: "both operands within r, the second moved by p",
        build: blend_moved,
        p: 1.21,
        points: &[[1.07, 2.47, 2.29], [0.97, 2.61, 3.53]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "chamfer distance",
        property: "the bevel below both operands decides",
        build: chamfer,
        p: 0.61,
        points: &[[1.9, 1.55, 2.2], [2.3, 1.47, 2.7]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "thickening Lipschitz",
        property: "p in no value: the derivative zero",
        build: thickening,
        p: 1.31,
        points: &[[2.03, 1.27, -1.53], [4.11, 2.07, -2.71]],
        kind: Kind::Smooth,
    },
    Fixture {
        name: "shell thickness",
        property: "valued from a mesh: refused",
        build: shell,
        p: 0.91,
        points: &[[1.53, 0.37, 2.29]],
        kind: Kind::Refused("shell"),
    },
    Fixture {
        name: "blend, redistanced",
        property: "an operand redistanced from a mesh: refused",
        build: blend_redistanced,
        p: 1.33,
        points: &[[1.07, 2.47, 2.29]],
        kind: Kind::Refused("redistanced blend operand"),
    },
];

/// The field of `build` at p, at `points`.
fn values(build: Build, p: f64, points: &[V]) -> Result<Vec<f64>, BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let (root, _) = build(&mut g, p)?;
    Ok(field_values(&g, root, &settings()?, points)?)
}

/// The field of the operands of the root of `build` at p, at `points`, where it has two,
/// and the larger of their gaps to each other: for the joins' properties.
fn operands(build: Build, p: f64, points: &[V]) -> Result<Option<Vec<[f64; 2]>>, BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let (root, _) = build(&mut g, p)?;
    let pair = match g.get(root)? {
        Node::Blend(b) => b.operands(),
        Node::Chamfer(c) => c.operands(),
        Node::Difference(d) => [d.from(), d.minus()],
        Node::Intersection(i) => i.operands(),
        Node::Union(u) if u.operands().len() == 2 => [u.operands()[0], u.operands()[1]],
        _ => return Ok(None),
    };
    let s = settings()?;
    let a = field_values(&g, pair[0], &s, points)?;
    let b = field_values(&g, pair[1], &s, points)?;
    Ok(Some(a.into_iter().zip(b).map(|(a, b)| [a, b]).collect()))
}

fn fixtures() -> Result<(), BoxError> {
    println!("## Fixtures: dual against differences, δ = {DELTA:e}");
    let (mut worst_error, mut worst_reference) = (0.0_f64, 0.0_f64);
    let (mut worst_tie, mut refused_as_named) = (0.0_f64, 0_usize);
    let mut refused_count = 0;
    let (mut worst_extrapolated, mut worst_extrapolated_reference) = (0.0_f64, 0.0_f64);
    for f in FIXTURES {
        println!("### {}: {}", f.name, f.property);
        let mut g = Graph::new(Unit::Millimetre);
        let (root, p) = (f.build)(&mut g, f.p)?;
        g.set_seed(Some(p))?;
        let dual = sensitivity(&g, root, &settings()?, f.points);
        if let Kind::Refused(kind) = f.kind {
            refused_count += 1;
            match dual {
                Err(EvalError::NotDifferentiable { kind: found }) => {
                    println!("refused: {found}");
                    if found == kind {
                        refused_as_named += 1;
                    }
                }
                Err(other) => println!("refused otherwise: {other}"),
                Ok(d) => println!("not refused: {d:?}"),
            }
            continue;
        }
        let dual = dual?;
        let at = values(f.build, f.p, f.points)?;
        if let Some(gap) = gap_of(f.name) {
            for (k, point) in f.points.iter().enumerate() {
                println!("point {k}: side less end {:.3e}", gap(*point));
            }
        }
        if let Some(pairs) = operands(f.build, f.p, f.points)? {
            for (k, [a, b]) in pairs.iter().enumerate() {
                let phi = at[k];
                println!(
                    "point {k}: operands {a:.6} {b:.6}, a less b {:.3e}, phi less the smaller {:.3e}",
                    a - b,
                    phi - a.min(*b),
                );
            }
        }
        let steps = [DELTA, DELTA / 2.0, DELTA / 4.0];
        let mut up = Vec::new();
        let mut down = Vec::new();
        for step in steps {
            up.push(values(f.build, f.p + step, f.points)?);
            down.push(values(f.build, f.p - step, f.points)?);
        }
        for (k, point) in f.points.iter().enumerate() {
            let d = dual[k];
            let a = at[k];
            // The difference at each step: central, or one-sided towards a larger p at a tie.
            let diff = |i: usize| match f.kind {
                Kind::Tie => (up[i][k] - a) / steps[i],
                _ => (up[i][k] - down[i][k]) / (2.0 * steps[i]),
            };
            let (d0, d1, d2) = (diff(0), diff(1), diff(2));
            let reference_error = (d0 - d1).abs();
            let error = (d.d - d1).abs();
            // Richardson's extrapolation: the leading error, δ² central or δ one-sided, removed.
            let (r1, r2) = match f.kind {
                Kind::Tie => (2.0 * d1 - d0, 2.0 * d2 - d1),
                _ => ((4.0 * d1 - d0) / 3.0, (4.0 * d2 - d1) / 3.0),
            };
            let richardson_error = (r1 - r2).abs();
            let richardson = (d.d - r2).abs();
            println!(
                "point {k} {point:?}: phi {:.9} (plain {a:.9}), dual {:.12}, difference {d0:.12} at δ, {d1:.12} at δ/2, reference error {reference_error:.3e}, dual less difference {error:.3e}",
                d.v, d.d,
            );
            println!(
                "point {k}: extrapolated {r2:.12}, its error {richardson_error:.3e}, dual less extrapolated {richardson:.3e}"
            );
            if f.kind == Kind::Tie {
                let backward = (a - down[1][k]) / steps[1];
                println!("point {k}: backward difference {backward:.12}");
                worst_tie = worst_tie.max(error);
            } else {
                worst_error = worst_error.max(error);
                worst_extrapolated = worst_extrapolated.max(richardson);
                worst_extrapolated_reference = worst_extrapolated_reference.max(richardson_error);
            }
            worst_reference = worst_reference.max(reference_error);
        }
    }
    println!("## Totals");
    println!("most dual less central difference, smooth fixtures: {worst_error:.3e}");
    println!("most dual less one-sided difference, tie fixtures: {worst_tie:.3e}");
    println!(
        "most reference error: {worst_reference:.3e} (accepted up to {MOST_REFERENCE_ERROR:e})"
    );
    println!("bound, twice the most smooth error: {:.3e}", 2.0 * worst_error);
    println!(
        "bound above the reference error: {}",
        2.0 * worst_error > worst_reference
    );
    println!("most dual less extrapolated, smooth fixtures: {worst_extrapolated:.3e}");
    println!("most extrapolated reference error: {worst_extrapolated_reference:.3e}");
    println!("refused as named: {refused_as_named} of {refused_count}");
    Ok(())
}

/// The field, or with `sens` its derivative too, at `n` points along a line through the
/// blend of an operand moved by p.
fn time(n: usize, sens: bool) -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let (root, p) = blend_moved(&mut g, 1.21)?;
    g.set_seed(Some(p))?;
    #[expect(clippy::cast_precision_loss, reason = "a count of points")]
    let points: Vec<V> = (0..n)
        .map(|i| {
            let t = i as f64 / n as f64;
            [-2.97 + 7.0 * t, 2.47 - 1.3 * t, 0.13 + 4.3 * t]
        })
        .collect();
    let s = settings()?;
    let sum: f64 = if sens {
        sensitivity(&g, root, &s, &points)?.iter().map(|d| d.d).sum()
    } else {
        field_values(&g, root, &s, &points)?.iter().sum()
    };
    println!("time {n} {}: sum {sum:.6}", if sens { "sens" } else { "plain" });
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("fixtures") => fixtures(),
        Some("time") => {
            let n: usize = args.get(2).ok_or("n")?.parse()?;
            time(n, args.get(3).map(String::as_str) == Some("sens"))
        }
        _ => Err("usage: fixtures | time <n> <plain|sens>".into()),
    }
}
