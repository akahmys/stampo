//! Q38b: ∂φ/∂p carried through a nearest point's search by a dual number in p
//! (`search.patch` on Q38's `sensitivity.patch`): a scroll's angles and centre z, a loft's
//! sections' fractions, and a field found numerically moved by p, set against Richardson's
//! extrapolation of differences of the field (spikes/q38b-search/REPORT.md).
//!
//! Modes:
//!
//! - `fixtures`: every fixture, each point's dual derivative against the reference, its
//!   property's figure, and the totals by kind;
//! - `time <n> <plain|sens|polished>`: the field, or the field and its derivative with the
//!   foot as found or polished, at `n` points of the moved sweep, for `timed.py`.

use std::error::Error;

use stampino::curve::{self, Search, Side};
use stampino::path::Path;
use stampino::surface::Ruled as RuledSurface;
use stampino::{EvalError, Settings, field_values, sensitivity};
use stampino_param::{
    Curve, Curve3d, Graph, Law, Loft, MeridionalMap, Node, NodeId, OnMap, Parameter, Profile,
    Ruled, Scroll, Section, Sweep, Thickening, Transform, Unit, Value,
};

type BoxError = Box<dyn Error>;
type V = [f64; 3];

/// The first step of the differences; Richardson's extrapolation takes δ, δ/2 and δ/4, and
/// its error is set by the same extrapolation from 2δ, δ and δ/2.
const DELTA: f64 = 1e-4;

/// The search's tolerances the reference is taken at, the second the reference, the two
/// agreeing within its error.
const TOLERANCES: [f64; 2] = [1e-13, 1e-14];

/// The most error of the reference accepted (the plan, before measuring).
const MOST_REFERENCE_ERROR: f64 = 1e-9;

/// The most |dual − reference| for a kind to be carried (the plan, before measuring).
const MOST_ERROR: f64 = 1e-8;

fn settings() -> Result<Settings, EvalError> {
    Settings::new(0.1, 3)
}

/// A fixture's graph at a parameter's value: the root and the parameter.
type Build = fn(&mut Graph, f64) -> Result<(NodeId, NodeId), BoxError>;

/// A moved fixture's shape before p moves it.
type Base = fn(&mut Graph) -> Result<NodeId, BoxError>;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Smooth at its points: the central difference.
    Smooth,
    /// A tie at its points: the one-sided difference towards a larger p.
    Tie,
    /// Refused, by the kind named.
    Refused(&'static str),
}

/// What the fixture's property figure is worked out from.
#[derive(Clone, Copy)]
enum Show {
    /// A scroll's angle past its start and its range, from `from` and `to` at p.
    Scroll(fn(f64) -> [f64; 2]),
    /// A path's nearest point's fraction at the point moved back by `back` at p, the path
    /// and, for a loft, its sections' fractions at p.
    Path(fn() -> Curve3d, fn(V, f64) -> V, fn(f64) -> Vec<f64>),
    /// The base shape (`base`) and a surface's nearest (s, t), at the point moved back.
    Surface(fn(V, f64) -> V),
    None,
}

struct Fixture {
    name: &'static str,
    /// The group whose rule decides: scroll, loft or moved.
    group: &'static str,
    property: &'static str,
    build: Build,
    /// The shape before p moves it, for a moved field: the check of `back`.
    base: Option<Base>,
    p: f64,
    points: fn() -> Vec<V>,
    kind: Kind,
    show: Show,
}

fn param(g: &mut Graph, p: f64) -> Result<NodeId, BoxError> {
    Ok(g.add(Node::Parameter(Parameter::new("p", p)))?)
}

/// (ρ, θ, z) to (x, y, z).
fn cyl(rho: f64, theta: f64, z: f64) -> V {
    let (s, c) = theta.sin_cos();
    [rho * c, rho * s, z]
}

fn square() -> Vec<[f64; 2]> {
    vec![[-0.83, -0.71], [0.79, -0.71], [0.79, 0.87], [-0.83, 0.87]]
}

/// A scroll as the product's tests make one, its numbers given.
fn scroll(
    g: &mut Graph,
    curve: bool,
    centre_z: Value,
    from: Value,
    to: Value,
) -> Result<NodeId, BoxError> {
    let profile = if curve {
        Profile::Curve(g.add(Node::Curve(Curve::circle([1.03, 0.51], 1.97)))?)
    } else {
        Profile::Polygon(square())
    };
    let rho = g.add(Node::Law(Law::linear(6.03, 7.07)))?;
    let scale = g.add(Node::Law(Law::linear(1.0, 1.5)))?;
    Ok(g.add(Node::Scroll(Scroll::new(profile, [rho, scale], centre_z, [from, to], 1.53)))?)
}

fn scroll_from(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let to = g.add(Node::Parameter(Parameter::new("to", 4.31)))?;
    Ok((scroll(g, false, Value::from(-2.03), Value::from(p), Value::from(to))?, p))
}

fn scroll_to(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    Ok((scroll(g, true, Value::from(-2.03), Value::Number(0.0), Value::from(p))?, p))
}

fn scroll_z(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    Ok((scroll(g, true, Value::from(p), Value::Number(0.0), Value::Number(4.0))?, p))
}

/// A full turn, from 0 to 2π, which the graph holds the most: p in its centre's z.
fn scroll_full(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let tau = Value::Number(core::f64::consts::TAU);
    Ok((scroll(g, false, Value::from(p), Value::Number(0.0), tau)?, p))
}

/// A small scroll whose end faces decide at its centre: ρc 1, scale 1, the square of
/// half-side 0.4 about its centre, from −0.3 to p.
fn small_scroll(g: &mut Graph, from: f64, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let rho = g.add(Node::Law(Law::linear(1.0, 1.0)))?;
    let scale = g.add(Node::Law(Law::linear(1.0, 1.0)))?;
    let square = vec![[-0.4, -0.4], [0.4, -0.4], [0.4, 0.4], [-0.4, 0.4]];
    let s = Scroll::new(
        Profile::Polygon(square),
        [rho, scale],
        0.0,
        [Value::Number(from), Value::from(p)],
        1.5,
    );
    Ok((g.add(Node::Scroll(s))?, p))
}

/// The ends tied: the point at θ = 0, half way from −0.3 to 0.3.
fn scroll_mid_tie(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    small_scroll(g, -0.3, p)
}

/// A scroll with laws that vary, from −0.6 to p = 0, the point at θ = 0 its range's end.
fn scroll_end_tie(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    Ok((scroll(g, false, Value::from(-2.03), Value::Number(-0.6), Value::from(p))?, p))
}

/// The product's tests' bent loft's path.
fn bent() -> Curve3d {
    Curve3d::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        vec![[5.03, -6.07, -3.03], [5.97, 1.03, -0.97], [-1.03, 5.03, 2.03]],
        vec![1.0, 0.83, 1.0],
    )
}

/// The product's tests' bent loft through three squares, the middle one's fraction `at`.
fn bent_loft(g: &mut Graph, at: Value) -> Result<NodeId, BoxError> {
    let path = g.add(Node::Curve3d(bent()))?;
    let squares = [
        [[-0.61, -0.53], [0.67, -0.53], [0.67, 0.59], [-0.61, 0.59]],
        [[-0.29, -1.43], [1.41, -0.31], [0.33, 1.37], [-1.39, 0.27]],
        [[-0.43, -0.41], [0.47, -0.41], [0.47, 0.39], [-0.43, 0.39]],
    ];
    let ats = [Value::Number(0.0), at, Value::Number(1.0)];
    let sections: Vec<Section> = ats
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

/// A quarter circle of radius 6 at z = 1, rational.
fn arc() -> Curve3d {
    Curve3d::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        vec![[6.0, 0.0, 1.0], [6.0, 6.0, 1.0], [0.0, 6.0, 1.0]],
        vec![1.0, core::f64::consts::FRAC_1_SQRT_2, 1.0],
    )
}

/// A loft along the arc through three circles, rational, the middle one's fraction p.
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

/// The product's tests' bent sweep's path, scaled and twisted.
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
    let s = Sweep::new(Profile::Polygon(square()), path, 1.53).scaled(scale).twisted(twist);
    Ok(g.add(Node::Sweep(s))?)
}

fn moved_sweep(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let s = bent_sweep(g)?;
    let t = Transform::new(s).moved([Value::from(p), Value::from(0.13), Value::from(-0.07)]);
    Ok((g.add(Node::Transform(t))?, p))
}

/// A cubic path with a knot inside, at 0.5, smooth there.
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

fn knotted_sweep(g: &mut Graph) -> Result<NodeId, BoxError> {
    let path = g.add(Node::Curve3d(knotted()))?;
    let circle = g.add(Node::Curve(Curve::circle([0.11, -0.07], 0.83)))?;
    Ok(g.add(Node::Sweep(Sweep::new(Profile::Curve(circle), path, 1.53)))?)
}

fn scaled_sweep(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let s = knotted_sweep(g)?;
    Ok((g.add(Node::Transform(Transform::new(s).scaled(p)))?, p))
}

fn straight() -> Curve3d {
    Curve3d::polyline(vec![[0.03, -0.05, 0.0], [0.03, -0.05, 4.03]])
}

fn straight_sweep(g: &mut Graph) -> Result<NodeId, BoxError> {
    let path = g.add(Node::Curve3d(straight()))?;
    let circle = g.add(Node::Curve(Curve::circle([0.21, 0.13], 1.07)))?;
    Ok(g.add(Node::Sweep(Sweep::new(Profile::Curve(circle), path, 1.0)))?)
}

fn turned_straight_sweep(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let s = straight_sweep(g)?;
    Ok((g.add(Node::Transform(Transform::new(s).turned([0.0, 0.0, 1.0], p)))?, p))
}

fn base_scroll(g: &mut Graph) -> Result<NodeId, BoxError> {
    scroll(g, true, Value::from(-2.03), Value::Number(0.0), Value::Number(4.0))
}

fn turned_scroll(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let s = base_scroll(g)?;
    Ok((g.add(Node::Transform(Transform::new(s).turned([1.0, 0.0, 0.0], p)))?, p))
}

fn base_loft(g: &mut Graph) -> Result<NodeId, BoxError> {
    bent_loft(g, Value::Number(0.37))
}

fn turned_loft(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let l = base_loft(g)?;
    Ok((g.add(Node::Transform(Transform::new(l).turned([0.0, 0.0, 1.0], p)))?, p))
}

fn blade_paths() -> [Curve3d; 2] {
    let a = vec![[1.53, 0.03, 0.07], [3.03, 1.07, 0.31], [4.51, 1.43, 0.53], [6.03, 2.07, 0.61]];
    let b = a.iter().map(|[x, y, z]| [x + 0.11, y - 0.23, z + 3.07]).collect();
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    [Curve3d::new(3, knots.clone(), a, vec![1.0; 4]), Curve3d::new(3, knots, b, vec![1.0; 4])]
}

/// A thickening of the ruled surface between two cubics in space.
fn blade(g: &mut Graph) -> Result<NodeId, BoxError> {
    let [a, b] = blade_paths();
    let (a, b) = (g.add(Node::Curve3d(a))?, g.add(Node::Curve3d(b))?);
    let surface = g.add(Node::Ruled(Ruled::new(a, b)))?;
    let law = g.add(Node::Law(Law::linear(0.41, 1.23)))?;
    Ok(g.add(Node::Thickening(Thickening::new(surface, law, 1.31)))?)
}

fn moved_blade(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
    let p = param(g, p)?;
    let b = blade(g)?;
    let t = Transform::new(b).moved([Value::from(p), Value::from(0.0), Value::from(0.0)]);
    Ok((g.add(Node::Transform(t))?, p))
}

/// Q38's thickening on a map, moved by p.
fn moved_map_blade(g: &mut Graph, p: f64) -> Result<(NodeId, NodeId), BoxError> {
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
    let b = g.add(Node::Thickening(Thickening::new(surface, law, 1.31)))?;
    let t = Transform::new(b).moved([Value::from(p), Value::from(0.0), Value::from(0.0)]);
    Ok((g.add(Node::Transform(t))?, p))
}

/// A path's point at `u` offset by `by`.
fn on(curve: &Curve3d, u: f64, by: V) -> V {
    let [x, y, z]: V = curve::point_3d(curve, u).unwrap_or([f64::NAN; 3]);
    [x + by[0], y + by[1], z + by[2]]
}

/// A path's point at `u` offset by `size` along a normal to its tangent there.
fn off(curve: &Curve3d, u: f64, size: f64) -> V {
    let [tx, ty, tz]: V = curve::tangent_3d(curve, u, Side::After).unwrap_or([f64::NAN; 3]);
    let [a, b, c] = [ty, -tx, 0.0];
    let n = (a * a + b * b + c * c).sqrt();
    let _ = tz;
    on(curve, u, [size * a / n, size * b / n, size * c / n])
}

fn rotate_z([x, y, z]: V, angle: f64) -> V {
    let (s, c) = angle.sin_cos();
    [c * x - s * y, s * x + c * y, z]
}

fn rotate_x([x, y, z]: V, angle: f64) -> V {
    let (s, c) = angle.sin_cos();
    [x, c * y - s * z, s * y + c * z]
}

fn no_sections(_: f64) -> Vec<f64> {
    Vec::new()
}

fn fixtures_list() -> Vec<Fixture> {
    vec![
        Fixture {
            name: "scroll, from",
            group: "scroll",
            property: "p in the start angle, a polygon; points within, past the end, before the start",
            build: scroll_from,
            base: None,
            p: 0.31,
            points: || {
                vec![
                    cyl(7.93, 2.03, -1.51),
                    cyl(9.47, 2.61, -1.13),
                    cyl(7.41, 4.63, -1.93),
                    cyl(7.23, 0.11, -2.21),
                ]
            },
            kind: Kind::Smooth,
            show: Show::Scroll(|p| [p, 4.31]),
        },
        Fixture {
            name: "scroll, to",
            group: "scroll",
            property: "p in the end angle, a curve; points within, past the end, before the start",
            build: scroll_to,
            base: None,
            p: 4.0,
            points: || {
                vec![
                    cyl(8.13, 1.71, -1.37),
                    cyl(10.37, 3.23, -0.93),
                    cyl(8.61, 4.27, -1.47),
                    cyl(7.37, -0.19, -1.63),
                ]
            },
            kind: Kind::Smooth,
            show: Show::Scroll(|p| [0.0, p]),
        },
        Fixture {
            name: "scroll, centre z",
            group: "scroll",
            property: "p in the centre's z, a curve",
            build: scroll_z,
            base: None,
            p: -2.03,
            points: || {
                vec![cyl(8.13, 1.71, -1.37), cyl(10.37, 3.23, -0.93), cyl(8.61, 4.27, -1.47)]
            },
            kind: Kind::Smooth,
            show: Show::Scroll(|_| [0.0, 4.0]),
        },
        Fixture {
            name: "scroll, full turn",
            group: "scroll",
            property: "a full turn, no ends, a polygon: p in the centre's z",
            build: scroll_full,
            base: None,
            p: -2.03,
            points: || vec![cyl(7.93, 1.03, -1.51), cyl(9.41, 3.07, -1.13), cyl(8.83, 5.51, -2.71)],
            kind: Kind::Smooth,
            show: Show::Scroll(|_| [0.0, core::f64::consts::TAU]),
        },
        Fixture {
            name: "scroll tie, nearer end",
            group: "scroll",
            property: "the point half way, its two ends tied, an end's excess deciding",
            build: scroll_mid_tie,
            base: None,
            p: 0.3,
            points: || vec![[1.0, 0.0, 0.0], [1.0, 0.0, 0.07]],
            kind: Kind::Tie,
            show: Show::Scroll(|p| [-0.3, p]),
        },
        Fixture {
            name: "scroll tie, range's end",
            group: "scroll",
            property: "the point at the range's end, outside the profile, the laws varying",
            build: scroll_end_tie,
            base: None,
            p: 0.0,
            points: || vec![[10.13, 0.0, -1.03], [9.71, 0.0, -3.47]],
            kind: Kind::Tie,
            show: Show::Scroll(|p| [-0.6, p]),
        },
        Fixture {
            name: "loft, polygon sections",
            group: "loft",
            property: "p in the middle square's fraction; points before and after it, one past the end",
            build: loft_polygon,
            base: None,
            p: 0.37,
            points: || {
                let c = bent();
                vec![
                    off(&c, 0.21, 0.31),
                    off(&c, 0.29, -0.97),
                    off(&c, 0.61, 0.43),
                    off(&c, 0.83, 0.27),
                    on(&c, 1.0, [-0.51, 0.31, 0.43]),
                ]
            },
            kind: Kind::Smooth,
            show: Show::Path(bent, |x, _| x, |p| vec![0.0, p, 1.0]),
        },
        Fixture {
            name: "loft, curve sections",
            group: "loft",
            property: "p in the middle circle's fraction, rational; points before and after it",
            build: loft_curve,
            base: None,
            p: 0.43,
            points: || {
                let c = arc();
                vec![
                    on(&c, 0.17, [0.61, 0.23, 0.53]),
                    on(&c, 0.31, [-0.43, 0.29, -1.21]),
                    on(&c, 0.67, [0.23, 1.07, 0.47]),
                    on(&c, 0.89, [0.13, -0.31, 0.41]),
                ]
            },
            kind: Kind::Smooth,
            show: Show::Path(arc, |x, _| x, |p| vec![0.0, p, 1.0]),
        },
        Fixture {
            name: "sweep moved",
            group: "moved",
            property: "the bent sweep, scaled and twisted, moved by (p, 0.13, -0.07); one point past its start",
            build: moved_sweep,
            base: Some(bent_sweep),
            p: 0.41,
            points: || {
                let c = sweep_path();
                let m = |[x, y, z]: V| [x + 0.41, y + 0.13, z - 0.07];
                vec![
                    m(off(&c, 0.23, 0.37)),
                    m(off(&c, 0.57, -0.53)),
                    m(on(&c, 0.81, [0.21, 0.33, -0.27])),
                    m(on(&c, 0.0, [-0.61, 0.13, -0.47])),
                ]
            },
            kind: Kind::Smooth,
            show: Show::Path(sweep_path, |[x, y, z], p| [x - p, y - 0.13, z + 0.07], no_sections),
        },
        Fixture {
            name: "sweep scaled, a knot",
            group: "moved",
            property: "a curve swept along a cubic with a knot at 0.5, scaled by p; one point's foot at the knot",
            build: scaled_sweep,
            base: Some(knotted_sweep),
            p: 1.13,
            points: || {
                let c = knotted();
                let m = |[x, y, z]: V| [1.13 * x, 1.13 * y, 1.13 * z];
                vec![m(off(&c, 0.5, 0.47)), m(off(&c, 0.27, -0.61)), m(off(&c, 0.73, 0.97))]
            },
            kind: Kind::Smooth,
            show: Show::Path(knotted, |[x, y, z], p| [x / p, y / p, z / p], no_sections),
        },
        Fixture {
            name: "sweep turned, straight",
            group: "moved",
            property: "a curve swept along a line, turned by p about z",
            build: turned_straight_sweep,
            base: Some(straight_sweep),
            p: 0.53,
            points: || {
                let c = straight();
                let m = |v: V| rotate_z(v, 0.53);
                vec![m(on(&c, 0.31, [0.97, 0.41, 0.0])), m(on(&c, 0.77, [-0.37, 1.03, 0.0]))]
            },
            kind: Kind::Smooth,
            show: Show::Path(straight, |v, p| rotate_z(v, -p), no_sections),
        },
        Fixture {
            name: "scroll turned",
            group: "moved",
            property: "the curve scroll turned by p about x",
            build: turned_scroll,
            base: Some(base_scroll),
            p: 0.29,
            points: || {
                let m = |v: V| rotate_x(v, 0.29);
                vec![
                    m(cyl(8.13, 1.71, -1.37)),
                    m(cyl(10.37, 3.23, -0.93)),
                    m(cyl(8.61, 4.27, -1.47)),
                ]
            },
            kind: Kind::Smooth,
            show: Show::None,
        },
        Fixture {
            name: "loft turned",
            group: "moved",
            property: "the bent loft turned by p about z",
            build: turned_loft,
            base: Some(base_loft),
            p: 0.41,
            points: || {
                let c = bent();
                let m = |v: V| rotate_z(v, 0.41);
                vec![m(off(&c, 0.21, 0.31)), m(off(&c, 0.61, 0.43)), m(off(&c, 0.83, 0.27))]
            },
            kind: Kind::Smooth,
            show: Show::Path(bent, |v, p| rotate_z(v, -p), |_| vec![0.0, 0.37, 1.0]),
        },
        Fixture {
            name: "thickening moved",
            group: "moved",
            property: "a thickening between two cubics moved by p in x; points within, past s = 1, past t = 1",
            build: moved_blade,
            base: Some(blade),
            p: 0.37,
            points: || {
                vec![[3.53, 0.97, 1.83], [5.11, 1.21, 2.71], [4.43, 1.37, 4.37], [6.91, 2.41, 1.63]]
            },
            kind: Kind::Smooth,
            show: Show::Surface(|[x, y, z], p| [x - p, y, z]),
        },
        Fixture {
            name: "thickening on a map moved",
            group: "moved",
            property: "a path on a map: refused",
            build: moved_map_blade,
            base: None,
            p: 0.37,
            points: || vec![[2.03, 1.27, -1.53]],
            kind: Kind::Refused("path on a map"),
            show: Show::None,
        },
    ]
}

/// Whether the reference is taken with the field's own feet, unmended, to show why it is
/// mended.
static UNMENDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The field of `build` at p, at `points`, at the search's tolerance `tolerance`: 0 the
/// product's field; past 0 the reference's, its feet on a path refined by Newton steps too
/// unless `UNMENDED` is set.
fn values(build: Build, p: f64, points: &[V], tolerance: f64) -> Result<Vec<f64>, BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let (root, _) = build(&mut g, p)?;
    curve::set_tolerance(tolerance);
    let unmended = UNMENDED.load(std::sync::atomic::Ordering::Relaxed);
    curve::set_refine(tolerance > 0.0 && !unmended);
    let out = field_values(&g, root, &settings()?, points);
    curve::set_tolerance(0.0);
    curve::set_refine(false);
    Ok(out?)
}

/// Richardson's extrapolation at `point`'s index `k`, at the steps `h`, h/2, h/4, at the
/// tolerance: central, or one-sided towards a larger p at a tie.
fn extrapolated(f: &Fixture, points: &[V], h: f64, tolerance: f64) -> Result<Vec<f64>, BoxError> {
    let at = values(f.build, f.p, points, tolerance)?;
    let mut diffs = Vec::new();
    for step in [h, h / 2.0, h / 4.0] {
        let up = values(f.build, f.p + step, points, tolerance)?;
        let d: Vec<f64> = if f.kind == Kind::Tie {
            up.iter().zip(&at).map(|(u, a)| (u - a) / step).collect()
        } else {
            let down = values(f.build, f.p - step, points, tolerance)?;
            up.iter().zip(&down).map(|(u, d)| (u - d) / (2.0 * step)).collect()
        };
        diffs.push(d);
    }
    Ok((0..points.len())
        .map(|k| {
            let d = |i: usize| diffs[i][k];
            if f.kind == Kind::Tie {
                // Two levels: the first-order and second-order terms removed.
                let (r1, r2) = (2.0 * d(1) - d(0), 2.0 * d(2) - d(1));
                (4.0 * r2 - r1) / 3.0
            } else {
                let (r1, r2) = ((4.0 * d(1) - d(0)) / 3.0, (4.0 * d(2) - d(1)) / 3.0);
                (16.0 * r2 - r1) / 15.0
            }
        })
        .collect())
}

/// The fixture's property figure at each point.
fn show(f: &Fixture, points: &[V]) -> Result<(), BoxError> {
    if let Some(base) = f.base {
        // The point moved back by the fixture's inverse, valued on the shape p does not move,
        // against the moved shape's field: the inverse is the transform's.
        let mut g = Graph::new(Unit::Millimetre);
        let root = base(&mut g)?;
        let back: Vec<V> = match f.show {
            Show::Path(_, back, _) | Show::Surface(back) => {
                points.iter().map(|x| back(*x, f.p)).collect()
            }
            Show::Scroll(_) | Show::None => points.iter().map(|x| rotate_x(*x, -f.p)).collect(),
        };
        let a = field_values(&g, root, &settings()?, &back)?;
        let b = values(f.build, f.p, points, 0.0)?;
        // A scale scales the field's value too.
        let factor = if f.name == "sweep scaled, a knot" { f.p } else { 1.0 };
        let most = a.iter().zip(&b).map(|(a, b)| (factor * a - b).abs()).fold(0.0, f64::max);
        println!("moved back and valued on the base shape, against the moved: most {most:.3e}");
    }
    match f.show {
        Show::Scroll(ends) => {
            let [from, to] = ends(f.p);
            let range = to - from;
            for (k, [x, y, _]) in points.iter().enumerate() {
                let alpha = (y.atan2(*x) - from).rem_euclid(core::f64::consts::TAU);
                let region = if range >= core::f64::consts::TAU {
                    "a full turn".to_string()
                } else if alpha <= range {
                    format!("within, alpha less range less alpha {:.3e}", alpha - (range - alpha))
                } else if alpha - range <= core::f64::consts::TAU - alpha {
                    "past the end".to_string()
                } else {
                    "before the start".to_string()
                };
                println!(
                    "point {k}: alpha {alpha:.6}, range {range:.6}, alpha less range {:.3e}: {region}",
                    alpha - range
                );
            }
        }
        Show::Path(curve, back, sections) => {
            let c = curve();
            let path = Path::from_curve3d(&c);
            for (k, x) in points.iter().enumerate() {
                let near = path.nearest(back(*x, f.p), &Search::DEFAULT)?;
                println!(
                    "point {k}: the path's nearest fraction {:.6}, its distance {:.4}, sections at {:?}",
                    near.t,
                    near.distance,
                    sections(f.p)
                );
            }
        }
        Show::Surface(back) => {
            let [a, b] = blade_paths();
            let mut g = Graph::new(Unit::Millimetre);
            let (a, b) = (g.add(Node::Curve3d(a))?, g.add(Node::Curve3d(b))?);
            let s = g.add(Node::Ruled(Ruled::new(a, b)))?;
            let surface = RuledSurface::of(&g, s)?;
            for (k, x) in points.iter().enumerate() {
                let near = surface.nearest(back(*x, f.p), &Search::DEFAULT)?;
                println!("point {k}: the surface's nearest (s, t) ({:.6}, {:.6})", near.s, near.t);
            }
        }
        Show::None => {}
    }
    Ok(())
}

/// The worst figures of a group.
#[derive(Default, Clone, Copy)]
struct Worst {
    smooth: f64,
    tie: f64,
    reference: f64,
    points: usize,
}

fn fixtures() -> Result<(), BoxError> {
    println!(
        "## Fixtures: dual against Richardson's extrapolation from δ = {DELTA:e}, δ/2, δ/4, at the search's tolerance {:e}",
        TOLERANCES[1]
    );
    let groups = ["scroll", "loft", "moved"];
    // By mode: the foot as found, and polished by a Newton step.
    let mut worst = [[Worst::default(); 3]; 2];
    let (mut refused, mut refused_as_named, mut value_gap) = (0, 0, [0.0_f64; 2]);
    let mut unmended = [0.0_f64; 3];
    for f in fixtures_list() {
        println!("### {}: {}", f.name, f.property);
        let points = (f.points)();
        let mut g = Graph::new(Unit::Millimetre);
        let (root, p) = (f.build)(&mut g, f.p)?;
        g.set_seed(Some(p))?;
        let dual = sensitivity(&g, root, &settings()?, &points);
        curve::set_polish(true);
        let polished = sensitivity(&g, root, &settings()?, &points);
        curve::set_polish(false);
        if let Kind::Refused(kind) = f.kind {
            refused += 1;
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
        let duals = [dual?, polished?];
        show(&f, &points)?;
        let plain = values(f.build, f.p, &points, 0.0)?;
        let r = extrapolated(&f, &points, DELTA, TOLERANCES[1])?;
        let r_coarse = extrapolated(&f, &points, 2.0 * DELTA, TOLERANCES[1])?;
        let r_tolerance = extrapolated(&f, &points, DELTA, TOLERANCES[0])?;
        // The reference unmended, the field's own feet: its error by the steps alone.
        UNMENDED.store(true, std::sync::atomic::Ordering::Relaxed);
        let own = extrapolated(&f, &points, DELTA, TOLERANCES[1])?;
        let own_coarse = extrapolated(&f, &points, 2.0 * DELTA, TOLERANCES[1])?;
        UNMENDED.store(false, std::sync::atomic::Ordering::Relaxed);
        let w = groups.iter().position(|g| *g == f.group).ok_or("group")?;
        for (k, point) in points.iter().enumerate() {
            let own_error = (own[k] - own_coarse[k]).abs();
            unmended[w] = unmended[w].max(own_error);
            println!(
                "point {k}: the reference by the field's own feet, its error by the steps {own_error:.3e}"
            );
            let reference_error = (r[k] - r_coarse[k]).abs().max((r[k] - r_tolerance[k]).abs());
            let [found, polished] = [duals[0][k], duals[1][k]];
            println!(
                "point {k} {point:?}: phi {:.9}, reference {:.12}, its error {reference_error:.3e} (steps {:.3e}, tolerances {:.3e})",
                plain[k],
                r[k],
                (r[k] - r_coarse[k]).abs(),
                (r[k] - r_tolerance[k]).abs(),
            );
            println!(
                "point {k}: dual as found {:.12}, less reference {:.3e}; polished {:.12}, less reference {:.3e}",
                found.d,
                (found.d - r[k]).abs(),
                polished.d,
                (polished.d - r[k]).abs(),
            );
            if f.kind == Kind::Tie {
                // The one-sided difference towards a smaller p, which the dual is not to match.
                let at = values(f.build, f.p, &[*point], TOLERANCES[1])?;
                let down = values(f.build, f.p - DELTA / 4.0, &[*point], TOLERANCES[1])?;
                println!(
                    "point {k}: backward difference {:.12}",
                    (at[0] - down[0]) / (DELTA / 4.0)
                );
            }
            for (mode, d) in [found, polished].into_iter().enumerate() {
                let error = (d.d - r[k]).abs();
                value_gap[mode] = value_gap[mode].max((d.v - plain[k]).abs());
                let slot = &mut worst[mode][w];
                if f.kind == Kind::Tie {
                    slot.tie = slot.tie.max(error);
                } else {
                    slot.smooth = slot.smooth.max(error);
                }
                slot.reference = slot.reference.max(reference_error);
                slot.points += 1;
            }
        }
    }
    println!("## Totals");
    for (mode, name) in ["as found", "polished"].iter().enumerate() {
        println!("### the foot {name}");
        for (group, w) in groups.iter().zip(worst[mode]) {
            println!(
                "{group}: {} points, most dual less reference {:.3e} smooth, {:.3e} at a tie; most reference error {:.3e}; carried: {}",
                w.points,
                w.smooth,
                w.tie,
                w.reference,
                w.smooth.max(w.tie) <= MOST_ERROR && w.reference <= MOST_REFERENCE_ERROR
            );
        }
        println!("most |dual's value less the field's|: {:.3e}", value_gap[mode]);
    }
    println!(
        "rule: dual within {MOST_ERROR:e} of the reference, the reference's error within {MOST_REFERENCE_ERROR:e}"
    );
    for (group, e) in groups.iter().zip(unmended) {
        println!("{group}: most error of the reference by the field's own feet, unmended: {e:.3e}");
    }
    println!("refused as named: {refused_as_named} of {refused}");
    Ok(())
}

/// The field (`plain`), or the field and its derivative, the foot as found (`sens`) or
/// polished (`polished`), at `n` points along a line by the moved sweep.
fn time(n: usize, mode: &str) -> Result<(), BoxError> {
    let sens = mode != "plain";
    curve::set_polish(mode == "polished");
    let mut g = Graph::new(Unit::Millimetre);
    let (root, p) = moved_sweep(&mut g, 0.41)?;
    g.set_seed(Some(p))?;
    #[expect(clippy::cast_precision_loss, reason = "a count of points")]
    let points: Vec<V> = (0..n)
        .map(|i| {
            let t = i as f64 / n as f64;
            [-5.63 + 10.0 * t, -4.97 + 7.0 * t, -1.21 + 2.0 * t]
        })
        .collect();
    let s = settings()?;
    let sum: f64 = if sens {
        sensitivity(&g, root, &s, &points)?.iter().map(|d| d.d).sum()
    } else {
        field_values(&g, root, &s, &points)?.iter().sum()
    };
    println!("time {n} {mode}: sum {sum:.6}");
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("fixtures") => fixtures(),
        Some("time") => {
            let n: usize = args.get(2).ok_or("n")?.parse()?;
            match args.get(3).map(String::as_str) {
                Some(mode @ ("plain" | "sens" | "polished")) => time(n, mode),
                _ => Err("mode: plain | sens | polished".into()),
            }
        }
        _ => Err("usage: fixtures | time <n> <plain|sens|polished>".into()),
    }
}
