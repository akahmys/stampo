# The code register

The whole review's reading of the code, crate by crate (ROADMAP.md §1, the owner's method of
2026-11-21): each place where the code does otherwise than its documents, its errors or its
own checks say. It is the review's working record, removed when the review closes; what it
finds lands as units of their own, each planned and approved, each defect's test failing
before its fix. Line numbers are those of the commit a part names.

A finding within [SECURITY.md](../../SECURITY.md)'s scope is told to the owner and kept out
of this file until it is mended, the repository being public.

| Mark | A defect of this kind |
| :--- | :--- |
| **D1** | An accepted input gives a wrong answer |
| **D2** | An input ends the program or does not end, or takes time or memory growing faster than it |
| **D3** | A valid input is refused, or an invalid one accepted |
| **D4** | An error says something untrue |
| **D5** | A comment or the API's description disagrees with the code |
| **D6** | Writing or reading makes one shape another, or gives two shapes one hash |

A suspicion is **confirmed** by a test that fails on the code as it is, **denied** by a run
that finds it right, the range run stated, or **undecided**, and then not counted.

## `stampo-param`

Read on 2026-12-29 at e397fa0, its 19 files whole but for their test modules, 6258 lines
with their comments: by the session, which wrote its suspicions down first; then by one
subagent, given those files and `Cargo.toml` alone, without the documents, the tests or the
session's suspicions. Neither found a defect in `bernstein.rs`, `bspline.rs`, `internal.rs`,
`lib.rs`, `represent.rs`, `role.rs`, `template.rs` or `unit.rs`.

### How far the reading can be trusted

Eight defects were put in the subagent's copy, which it was not told, one in each of eight
functions, each first shown by a test to be one; **it found all eight**: a tangent's sign
(D1), the averaging of an interpolation's knots (D1), a graph's shared nodes walked again
and again (D2), a meridian on the axis taken and groups side by side counted as nested
(D3), a decreasing knot's index (D4), a circle's direction in its comment (D5), a chamfer's
two distances written in the other order (D6). It measures the subagent's reading of eight
plain defects, and nothing of the session's, which knew where they were.

Of the first 27 defects below the subagent found 25 and the session 20, 18 of them the same.
P28 to P31, within SECURITY.md's scope or leading to what is, were kept out until they were
mended: the subagent found the first three, the session P31, as it planned their mending, and
P32 and P33, as it planned P9's and P10's, and P34, as it planned P14's.

Three of the eight fail no test of `stampo-param` or `stampo`, whose tests were run with
each: `atan2`'s tangent, the walk of shared nodes, the count of nested groups. Each has one
since 2026-12-29: `tests/tangents.rs`, `tests/scalars.rs` and `tests/expr.rs`.

### Confirmed

By: **S** the session, **A** the subagent. The tests are at the end of this file.

| No. | Kind | Where | What happens | By | Tests |
| :--- | :--- | :--- | :--- | :--- | :--- |
| P1 | D3 | `curve.rs:153` `Curve::outline` | A span's last point is taken at a + 16·((b − a)/16), which can pass b by a rounding, and the outline folds back: a rectangle of degree 1 whose knots are 0.03 and 0.29 is refused as crossing itself. Of the 79 401 pairs of hundredths below 4, 1593 round so, and 2995 of the 3186 profiles tried on them are refused; mended 2026-12-29 (ADR-0012) | S A | `a_rectangle_by_its_knots` |
| P2 | D3 | `curve.rs:172` `crosses_itself` | The outline's ends are compared exactly after each is divided by its own weight: a closed rectangle whose last weight is 3 is refused as crossing itself; mended 2026-12-29 (ADR-0012) | A | `a_seam_of_unlike_weights` |
| P3 | D3 | `curve.rs:423` `check_spline` | A knot vector whose domain, from knot p to knot n + 1, is empty is accepted: degree 1, knots 0, 1, 1, 2. The spline is NaN everywhere; a thickening by such a law is evaluated with no error, its value at a point NaN; mended 2026-12-29 (ADR-0012) | S A | `empty_domain` |
| P4 | D3 | `curve.rs:374` `closed` | A knot inside repeated degree + 1 times makes a profile jump, and it is accepted as closed: a rectangle open over 2 of a side's 3 gives a distance of 1.005 where that side would lie 0.1 away; mended 2026-12-29 (ADR-0012) | S A | `a_jumping_profile` |
| P5 | D3 | `curve.rs:374` `closed` | An end knot held more than degree + 1 times leaves the first control point off the curve, which is open and is accepted as closed; mended 2026-12-29 (ADR-0012) | A | `a_start_held_once_too_often` |
| P6 | D3 | `node.rs:759` `Sweep::check_seam` | A law's first and last values are taken for its ends though its knots need not be clamped: a scale of 1.5 at one end and 3 at the other is accepted on a closed path; mended 2026-12-29 (ADR-0012) | S A | `seam_of_an_unclamped_scale` |
| P7 | D3 | `node.rs:770` `Sweep::check_seam` | A twist whose ends differ by more than the largest float is accepted as whole turns, the comparison being with NaN; mended 2026-12-29 (ADR-0051) | S A | `seam_of_a_huge_twist` |
| P8 | D3 | `node.rs:779` `angle` | A closed path smooth at its seam, its first two control points the same, is refused as not smooth there. An open path so made is taken and then refused when evaluated, `NotFinite`, its tangent zero there: E3, with which it was mended 2026-12-30 (ADR-0012) | A | `a_smooth_seam_of_a_repeated_point` |
| P9 | D3 | `node.rs:629` `Scroll::check` | A full turn from an angle other than 0 is refused where from + 2π less from rounds above 2π: 142 of 1000 starts from 0.01 to 10; mended 2026-12-29 (ADR-0012) | S A | `a_full_turn_from_anywhere` |
| P10 | D3 | `node.rs:911` `Loft::check_operands` | A path is refused as closed only where it is a curve in space: one on a map, closed, is accepted; mended 2026-12-29 (ADR-0051) | A | `a_loft_about_a_closed_path_on_a_map` |
| P11 | D3 | `crossing.rs:191` `turn` | A parallelogram of sides near 10⁻¹⁷⁰ is refused as crossing itself, its areas rounding to zero; mended 2026-12-29 (ADR-0012) | A | `a_small_parallelogram` |
| P12 | D3 | `primitives.rs:18`, `:51`, `:64` | `cuboid` takes a negative x or y and `cone` a negative height, which their Errors say are refused; `torus` takes a negative `minor` as its size, which its Errors do not say; mended 2026-12-29 (ADR-0012) | S A | `cuboid_negative`, `cone_negative_height`, `torus_negative_minor` |
| P13 | D6 | `canonical.rs:739`, `scalar.rs:74` | A parameter of −0 is accepted and written as +0: a radius of `atan2(p, -1) + 4` is 0.858 as made and 7.142 as read back, and both graphs have one hash; mended 2026-12-29 (ADR-0014) | S A | `minus_zero` |
| P14 | D1 | `expr.rs:140` `tangent1`, `graph.rs:128` | `sqrt(k)` at 0, or `asin(k)` at 1, has a tangent of NaN by a parameter k does not depend on, which is then said to reach it: a cylinder of radius `r + sqrt(k)` at k = 0 has a sensitivity of NaN to r; mended 2026-12-29 (ADR-0055) | S A | `sqrt_of_a_constant_zero`, `reach_of_an_unrelated`, `asin_one` |
| P15 | D1 | `expr.rs:184` `tangent2` | `pow(0, n)` by n, and `pow(x, 0)` at 0 by x, have tangents of NaN, both being 0; mended 2026-12-29 (ADR-0055) | S A | `pow_zero_base`, `pow_zero_exponent` |
| P16 | D1 | `expr.rs:170` `tangent2` | A `min` or `max` whose second operand is NaN has the value of the first and the tangent of the second; mended 2026-12-29 (ADR-0055) | S A | `min_with_a_nan` |
| P17 | D1 | `expr.rs:469` `tangent` | A quotient's tangent divides by the divisor squared, which leaves f64's range where the value does not: 0, NaN or infinity for divisors of 10²⁰⁰, 10⁻²⁰⁰ and 10⁻¹⁷⁰; mended 2026-12-29 (ADR-0055) | S A | `small_divisor`, `large_divisor`, `atan2_and_quotient` |
| P18 | D4 | `curve.rs:360` `chord_parameters` | `Curve::through` says two equal points are not finite; it names point 1 where point 3 is NaN, or where point 0 is infinite; mended 2026-12-29 (ADR-0012) | S A | `equal_points`, `nan_point`, `infinite_first` |
| P19 | D4 | `node.rs:1885` `copies` | A count of 0.5 is refused as not positive; mended 2026-12-29 (ADR-0012) | S A | `half_a_copy` |
| P20 | D4 | `law.rs:152`, `node.rs:224` | A lattice's law whose slope is past the largest float, or whose slope's product is though the slope is not, is refused for its weights or its knots, which are in order; mended 2026-12-29 (ADR-0059) | S A | `a_slope_past_the_largest_float`, `a_product_past_the_largest_float` |
| P21 | D4 | `curve.rs:390` `check_spline` | Points and weights finite apart whose products are not are accepted, the curve's points then NaN; as a profile it is refused as crossing itself; mended 2026-12-29 (ADR-0012) | S A | `rows_past_the_largest_float` |
| P22 | D4 | `canonical.rs:110` `read_with` | A format's number past `u32` is called unreadable, not another version; mended 2026-12-29 (ADR-0012) | A | `a_version_past_u32` |
| P23 | D5 | `canonical.rs:67` `ReadLimits` | All limits but the bytes are said to be held before a node is built; a pattern's copies are counted once it and those before it are; mended 2026-12-29 (ADR-0012) | S A | `a_limit_before_any_node` |
| P24 | D5 | `canonical.rs:58` `read` | `UnknownUnit` is not among its Errors; mended 2026-12-29 (ADR-0012) | A | `an_unknown_unit_is_an_error_its_doc_names` |
| P25 | D5 | `graph.rs:96` `Graph::tangents` | `UnknownNode` is not among its Errors; mended 2026-12-29 (ADR-0055) | S | `tangents_by_a_node_not_held` |
| P26 | D5 | `curve.rs:18`, `curve.rs:254`, `law.rs:11` | A parameter is said to run from the first knot to the last; on knots not clamped it runs from knot p to knot n + 1; mended 2026-12-29, such knots refused (ADR-0012) | S A | `first_knot_to_last` |
| P27 | D5 | `node.rs:1558` `check_profile` | It linked to `crate::crosses`, which is not there; mended by the retrospective of 2026-12-29 | S | `cargo doc --document-private-items` warned |
| P28 | D2 | `graph.rs:246` `shells` | Each blend or chamfer walked down its operand's chain of transforms and composites: 22.2 s for a file of 7.7 MB; mended 2026-12-29 (ADR-0012) | A | `blends_over_a_long_chain_are_added_in_time` |
| P29 | D2 | `crossing.rs:35` `crosses` | Near the largest float no two edges were found to meet: every pair was tried, 23.9 s for 100 000 vertices, and a crossing polygon accepted; mended 2026-12-29 (ADR-0012) | A | `a_long_profile_near_the_largest_float_is_checked_in_time` |
| P30 | D3 | `crossing.rs:129` `height` | A triangle near 10²⁰⁰ was refused as crossing itself; mended 2026-12-29 (ADR-0012) | A | `the_sweep_finds_what_every_pair_finds` |
| P31 | D2 | `crossing.rs:32` `crosses` | A profile's curve with a sample that is no number, its points and weights finite, ended the program; mended 2026-12-29 (ADR-0012) | S | `a_profile_s_curve_of_points_not_finite_is_refused` |
| P32 | D1 | `node.rs:629` `Scroll::check` | A full turn from an angle where from + 2π less from rounds below 2π, 132 of 1000, was taken as short of one: a wall of no thickness inside, and a B-rep refused; mended 2026-12-29 (ADR-0012) | S | `a_full_turn_from_any_angle_is_a_revolution` |
| P33 | D1 | `node.rs:739` `Sweep::check_seam` | A sweep along a path on a map whose ends meet in space was taken, its field zero at a wall inside where they meet; mended 2026-12-29 (ADR-0051) | S | `a_path_on_a_map_is_open` |
| P34 | D1 | `stampo`'s `lib.rs:221` `sensitivity` | A parameter by which a shape's number has a derivative that is not finite, a radius of `2 + sqrt(p)` at p = 0, was answered NaN or an infinity, where what cannot be carried through is refused (ADR-0055); mended 2026-12-29 (ADR-0055) | S | `a_formula_infinitely_steep_is_refused_only_by_what_moves` |

### Denied

| Suspicion | By | What the run found |
| :--- | :--- | :--- |
| A profile that is one point is accepted | S | Circles of radius 0 about (5, 0) and the origin, a torus of `minor` 0 and a sphere of radius 0 are each refused |
| The check that a formula's operands share no name grows as their square | S | It is bounded by 1024 operands a formula: the time grows as the input, 0.34 s for 1.75 MB, so some 3.2 s for the 16 MiB read at most (release) |
| A loft's sections turning apart are accepted | S A | The graph takes them; `stampo::evaluate` refuses them, `TurnsApart` |
| A loft of many curves takes time growing as their square | A | 90 000 sections, each its own curve, are added in 1.49 s (release) |
| Two graphs that compare equal have unlike hashes, their formulas spaced apart | A | So they do, as the format says: an expression is written as the text it was read from |

### Left for the parts that build on it

Whether a closed path's twist allows for the turn its frame makes about the loop, which
`stampo`'s first part answers, and whether a TPMS sheet and a lattice, made from grids,
should count among nested shells: both asked by the subagent.

### The confirmed defects' tests

Each fails at e397fa0, put in `crates/stampo-param/tests/`; a defect's own come into the
repository with its fix.

```rust
use stampo_param::internal::{MOST_ROWS, Side, blended};
use stampo_param::*;

fn graph() -> Graph { Graph::new(Unit::Millimetre) }
fn polygon(p: Vec<[f64; 2]>) -> Result<NodeId, GraphError> { graph().add(Node::Extrusion(Extrusion::new(p, 0.0, 1.0))) }
fn hex(v: f64) -> String { format!("{{\"Number\":\"0x{:016x}\"}}", v.to_bits()) }
fn tangent(text: &str, vals: &[(&str, f64, f64)]) -> (f64, f64) {
    Expression::parse(text).unwrap()
        .tangent(|n| vals.iter().find(|v| v.0 == n).map(|v| (v.1, v.2))).unwrap()
}
fn jump() -> Curve {
    // A square's outline of degree 1 whose knot 2 is held twice, two control points there: a jump.
    Curve::new(1, vec![0.0, 0.0, 1.0, 2.0, 2.0, 3.0, 4.0, 4.0],
        vec![[0.0, 0.0], [4.0, 0.0], [4.0, 1.0], [4.0, 3.0], [0.0, 3.0], [0.0, 0.0]], vec![1.0; 6])
}
fn path(g: &mut Graph) -> NodeId {
    g.add(Node::Curve3d(Curve3d::polyline(vec![[0.0; 3], [0.0, 0.0, 9.0]]))).unwrap()
}
fn closed(g: &mut Graph) -> NodeId {
    let p = vec![[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0], [-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [1.0, 0.0, 0.0]];
    g.add(Node::Curve3d(Curve3d::new(3, vec![0.0, 0.0, 0.0, 0.0, 0.3, 0.6, 1.0, 1.0, 1.0, 1.0], p, vec![1.0; 6]))).unwrap()
}
fn square() -> Profile { Profile::Polygon(vec![[0.0, 0.0], [0.1, 0.0], [0.1, 0.1], [0.0, 0.1]]) }
fn extruded(c: Curve) -> Result<NodeId, GraphError> {
    let mut g = graph();
    let c = g.add(Node::Curve(c))?;
    g.add(Node::Extrusion(Extrusion::of(Profile::Curve(c), 0.0, 1.0)))
}
#[test] fn min_with_a_nan() {
    let (v, d) = tangent("min(x, ln(k))", &[("x", 1.0, 1.0), ("k", -1.0, 0.0)]);
    assert_eq!((v, d), (1.0, 1.0));
}
#[test] fn sqrt_of_a_constant_zero() {
    let mut g = graph();
    let k = g.add(Node::Parameter(Parameter::new("k", 0.0))).unwrap();
    let p = g.add(Node::Parameter(Parameter::new("p", 1.0))).unwrap();
    let f = g.add(Node::Formula(Formula::new("f", "sqrt(k) + p", vec![k, p]).unwrap())).unwrap();
    assert_eq!(g.tangents(p).unwrap().of(Value::Scalar(f)), 1.0);
}
#[test] fn reach_of_an_unrelated() {
    let mut g = graph();
    let k = g.add(Node::Parameter(Parameter::new("k", 0.0))).unwrap();
    let p = g.add(Node::Parameter(Parameter::new("p", 1.0))).unwrap();
    let f = g.add(Node::Formula(Formula::new("f", "sqrt(k)", vec![k]).unwrap())).unwrap();
    assert!(!g.tangents(p).unwrap().reaches(f), "reached by a parameter it does not name");
}
#[test] fn pow_zero_base() { assert_eq!(tangent("pow(x, n)", &[("x", 0.0, 0.0), ("n", 2.0, 1.0)]).1, 0.0); }
#[test] fn pow_zero_exponent() { assert_eq!(tangent("pow(x, 0)", &[("x", 0.0, 1.0)]).1, 0.0); }
#[test] fn asin_one() { assert_eq!(tangent("asin(k)", &[("k", 1.0, 0.0)]).1, 0.0); }
#[test] fn small_divisor() {
    let d = tangent("x / k", &[("x", 1e-180, 1.0), ("k", 1e-170, 0.0)]).1;
    assert!((d / 1e170 - 1.0).abs() < 1e-12, "{d}");
}
#[test] fn empty_domain() {
    let c = Curve::new(1, vec![0.0, 1.0, 1.0, 2.0], vec![[0.0, 0.0], [1.0, 0.0]], vec![1.0; 2]);
    let mut d = [[0.0; 3]; MOST_ROWS];
    blended(&c.rows(), 1.0, Side::After, 1, &mut d, |v| v);
    assert!(graph().add(Node::Curve(c)).is_err() || d[1][0].is_finite(), "taken, its point {:?}", d[1]);
}
#[test] fn first_knot_to_last() {
    let c = Curve::new(1, vec![0.0, 1.0, 2.0, 3.0], vec![[0.0, 0.0], [1.0, 0.0]], vec![1.0; 2]);
    let mut d = [[0.0; 3]; MOST_ROWS];
    let (_, u) = blended(&c.rows(), 0.5, Side::After, 1, &mut d, |v| v).unwrap();
    assert!(graph().add(Node::Curve(c)).is_err() || u == 0.5, "0.5 read at {u}");
}
#[test] fn a_jumping_profile() {
    let mut g = graph();
    let c = g.add(Node::Curve(jump())).unwrap();
    assert!(g.add(Node::Extrusion(Extrusion::of(Profile::Curve(c), 0.0, 1.0))).is_err(), "taken with a gap");
}
#[test] fn equal_points() {
    assert_eq!(Curve::through(&[[1.0, 1.0], [1.0, 1.0]]).unwrap_err(), InterpolationError::NotIncreasing { index: 1 });
}
#[test] fn nan_point() {
    let p = [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [3.0, f64::NAN], [4.0, 0.0]];
    assert_eq!(Curve::through(&p).unwrap_err(), InterpolationError::NotFinite { index: 3 });
}
#[test] fn infinite_first() {
    let p = [[f64::INFINITY, 0.0], [1.0, 0.0], [2.0, 0.0]];
    assert_eq!(Curve::through(&p).unwrap_err(), InterpolationError::NotFinite { index: 0 });
}
#[test] fn minus_zero() {
    let mut g = graph();
    let p = g.add(Node::Parameter(Parameter::new("p", -0.0))).unwrap();
    let f = g.add(Node::Formula(Formula::new("f", "atan2(p, -1) + 4", vec![p]).unwrap())).unwrap();
    let c = g.add(Node::Cylinder(Cylinder::new(f, 0.0, 1.0))).unwrap();
    let (h, at) = read(&canonical(&g, c).unwrap()).unwrap();
    let Node::Cylinder(r) = h.get(at).unwrap() else { panic!() };
    assert_eq!(g.number(Value::Scalar(f)).unwrap(), h.number(r.radius()).unwrap(), "radius written, then read");
}
#[test] fn cuboid_negative() { assert!(primitives::cuboid(&mut graph(), [-1.0, 2.0, 3.0]).is_err(), "taken"); }
#[test] fn cone_negative_height() { assert!(primitives::cone(&mut graph(), 2.0, 1.0, -3.0).is_err(), "taken"); }
#[test] fn torus_negative_minor() { assert!(primitives::torus(&mut graph(), 5.0, -1.0).is_err(), "taken"); }
#[test] fn half_a_copy() {
    let mut g = graph();
    let c = g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0))).unwrap();
    let e = g.add(Node::CircularPattern(CircularPattern::of(c, 0.5))).unwrap_err();
    assert!(!e.to_string().contains("must be positive"), "0.5 is positive: {e}");
}
#[test] fn seam_of_an_unclamped_scale() {
    let mut g = graph();
    let at = closed(&mut g);
    // Degree 2 over knots 0 to 5: at 2 it is (v0 + v1) / 2, at 3, (v1 + v2) / 2... its end values differ.
    let law = Law::new(2, vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0], vec![1.0, 2.0, 5.0, 1.0], vec![1.0; 4]);
    let l = g.add(Node::Law(law)).unwrap();
    assert!(g.add(Node::Sweep(Sweep::new(square(), at, 2.0).scaled(l))).is_err(), "taken, 1.5 at one end and 3 at the other");
}
#[test] fn seam_of_a_huge_twist() {
    let mut g = graph();
    let at = closed(&mut g);
    let l = g.add(Node::Law(Law::linear(1.5e308, -1.5e308))).unwrap();
    assert!(g.add(Node::Sweep(Sweep::new(square(), at, 2.0).twisted(l))).is_err(), "taken");
}
#[test] fn a_full_turn_from_anywhere() {
    let mut refused = Vec::new();
    for k in 1..=1000 {
        let from = f64::from(k) * 0.01;
        let mut g = graph();
        let rho = g.add(Node::Law(Law::constant(5.0))).unwrap();
        let one = g.add(Node::Law(Law::constant(1.0))).unwrap();
        let to = from + core::f64::consts::TAU;
        let s = Scroll::new(square(), [rho, one], 0.0, [from.into(), to.into()], 2.0);
        if g.add(Node::Scroll(s)).is_err() { refused.push(from); }
    }
    assert!(refused.is_empty(), "{} of 1000 full turns refused, the first from {:?}", refused.len(), refused.first());
}
#[test] fn a_slope_past_the_largest_float() {
    let mut g = graph();
    let c = g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0))).unwrap();
    let l = g.add(Node::Law(Law::new(1, vec![0.0, 0.0, 1e-10, 1e-10], vec![1.0, 1e300], vec![1.0; 2]))).unwrap();
    let e = g.add(Node::Lattice(Lattice::new(LatticeCell::SimpleCubic, c, l, 1.0))).unwrap_err();
    assert!(!e.to_string().contains("weights all one"), "its weights are one, its knots clamped: {e}");
}
#[test] fn rows_past_the_largest_float() {
    let c = Curve::new(1, vec![0.0, 0.0, 1.0, 1.0], vec![[1e200, 0.0], [2e200, 1.0]], vec![1e200; 2]);
    let p = c.outline().unwrap()[0];
    assert!(graph().add(Node::Curve(c)).is_err() || p[0].is_finite(), "taken, its first point {p:?}");
}
#[test] fn a_rectangle_by_its_knots() {
    let (mut refused, mut tried) = (Vec::new(), 0);
    for i in 1..400 { for j in i + 1..400 {
        let (a, b) = (f64::from(i) / 100.0, f64::from(j) / 100.0);
        if a + (b - a) / 16.0 * 16.0 <= b { continue; }
        tried += 1;
        for points in [vec![[0.0, 0.0], [2.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 0.0]],
                       vec![[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0], [0.0, 0.0]]] {
            let mut g = graph();
            let c = Curve::new(1, vec![0.0, 0.0, a, b, b + 1.0, b + 2.0, b + 2.0], points, vec![1.0; 5]);
            let c = g.add(Node::Curve(c)).unwrap();
            if let Err(e) = g.add(Node::Extrusion(Extrusion::of(Profile::Curve(c), 0.0, 1.0))) { refused.push((a, b, e.to_string())); }
        }
    }}
    assert!(refused.is_empty(), "{} refused of {tried} pairs of knots, first {:?}", refused.len(), refused.first());
}
#[test] fn a_limit_before_any_node() {
    let doc = |r: f64| format!("{{\"format\":4,\"unit\":\"mm\",\"nodes\":[{{\"Cylinder\":{{\"radius\":{},\"z_min\":{},\"z_max\":{}}}}},{{\"CircularPattern\":{{\"operand\":0,\"count\":{}}}}}]}}", hex(r), hex(0.0), hex(1.0), hex(20000.0));
    assert!(matches!(read(doc(1.0).as_bytes()), Err(GraphError::OverLimit { .. })));
    let e = read(doc(-1.0).as_bytes()).unwrap_err();
    assert!(matches!(e, GraphError::OverLimit { .. }), "a node was built first: {e}");
}
#[test] fn tangents_by_a_node_not_held() {
    let mut g = Graph::new(Unit::Millimetre);
    let mut h = Graph::new(Unit::Millimetre);
    h.add(Node::Parameter(Parameter::new("a", 1.0))).unwrap();
    let far = h.add(Node::Parameter(Parameter::new("b", 1.0))).unwrap();
    g.add(Node::Parameter(Parameter::new("a", 1.0))).unwrap();
    let e = g.tangents(far).unwrap_err();
    assert!(matches!(e, GraphError::NotAParameter { .. } | GraphError::Expression { .. }), "an error its doc does not name: {e}");
}
#[test] fn a_start_held_once_too_often() {
    let p = vec![[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0], [0.0, 0.0]];
    let c = Curve::new(1, vec![0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 3.0], p, vec![1.0; 5]);
    let o = c.outline().unwrap();
    assert!(!c.is_closed() || o.first() == o.last(), "closed, from {:?} to {:?}; taken: {}", o.first(), o.last(), extruded(c.clone()).is_ok());
}
#[test] fn a_small_parallelogram() { let s = 1e-170; assert!(polygon(vec![[0.0, 0.0], [4.0 * s, 3.0 * s], [4.0 * s, 4.0 * s], [0.0, s]]).is_ok()); }
#[test] fn a_seam_of_unlike_weights() {
    let p = vec![[0.1, 0.0], [1.0, 0.0], [1.0, 1.0], [0.1, 1.0], [0.1, 0.0]];
    let c = Curve::new(1, vec![0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0], p, vec![1.0, 1.0, 1.0, 1.0, 3.0]);
    let e = extruded(c); assert!(e.is_ok(), "{e:?}");
}
#[test] fn atan2_and_quotient() {
    let t = |s: &str, a: (f64, f64), b: (f64, f64)| Expression::parse(s).unwrap().tangent(|n| Some(if n == "a" { a } else { b })).unwrap();
    assert_eq!(t("a / b", (1e-200, 0.0), (1e-200, 0.0)).1, 0.0);
}
#[test] fn large_divisor() {
    let d = Expression::parse("a / b").unwrap().tangent(|n| Some(if n == "a" { (1.0, 1.0) } else { (1e200, 0.0) })).unwrap().1;
    assert!(d > 0.0, "{d}");
}
#[test] fn a_version_past_u32() {
    let e = read(b"{\"format\":5000000000,\"unit\":\"mm\",\"nodes\":[]}").unwrap_err();
    assert!(matches!(e, GraphError::UnsupportedFormat { .. }), "{e}");
}
#[test] fn a_loft_about_a_closed_path_on_a_map() {
    let mut g = graph();
    let m = g.add(Node::Curve(Curve::polyline(vec![[5.0, 0.0], [5.0, 5.0]]))).unwrap();
    let map = g.add(Node::MeridionalMap(MeridionalMap::new(m))).unwrap();
    let c = g.add(Node::Curve(Curve::circle([0.5, 0.0], 0.2))).unwrap();
    let path = g.add(Node::OnMap(OnMap::new(map, c))).unwrap();
    let q = || Profile::Polygon(vec![[0.0, 0.0], [0.1, 0.0], [0.1, 0.1], [0.0, 0.1]]);
    let l = Loft::new(path, vec![Section::new(0.0, q()), Section::new(1.0, q())], 2.0);
    assert!(g.add(Node::Loft(l)).is_err(), "a closed path taken for open");
}
#[test] fn a_smooth_seam_of_a_repeated_point() {
    let mut g = graph();
    let p = vec![[1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0], [-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
    let c = Curve3d::new(3, vec![0.0, 0.0, 0.0, 0.0, 0.2, 0.4, 0.6, 0.8, 1.0, 1.0, 1.0, 1.0], p, vec![1.0; 8]);
    let c = g.add(Node::Curve3d(c)).unwrap();
    let q = Profile::Polygon(vec![[0.0, 0.0], [0.1, 0.0], [0.1, 0.1], [0.0, 0.1]]);
    let e = g.add(Node::Sweep(Sweep::new(q, c, 2.0))); assert!(e.is_ok(), "{e:?}");
}
#[test] fn a_product_past_the_largest_float() {
    let l = Law::new(2, vec![0.0, 0.0, 0.0, 10.0, 10.0, 10.0], vec![0.1, 1e308, 0.1], vec![1.0; 3]);
    assert!(l.slope_bound().is_some(), "2e307 is a float, refused");
}
#[test] fn an_unknown_unit_is_an_error_its_doc_names() {
    let e = read(b"{\"format\":4,\"unit\":\"ft\",\"nodes\":[]}").unwrap_err();
    assert!(!matches!(e, GraphError::UnknownUnit { .. }), "not in the Errors of `read`: {e}");
}
```

## `stampo`, its shapes' distances

Read on 2026-12-29 at 04c7198, the first of `stampo`'s three parts: `along.rs`, `curve.rs`,
`law.rs`, `map.rs`, `path.rs`, `piece.rs`, `region.rs`, `scroll.rs`, `sdf.rs`, `sens.rs`,
`surface.rs`, `sweep.rs`, `grid/scalar.rs` and `grid/vector.rs`, whole but for their test
modules, 4638 lines with their comments: by the session, which wrote its suspicions down
first; then by one subagent, given the code of `stampo` and `stampo-param` alone, without
the documents, the tests or the session's suspicions. Neither found a defect of its own in
`along.rs`, `scroll.rs`, `surface.rs`, `grid/scalar.rs` or `grid/vector.rs`; `map.rs`'s was
left unsaid until it was mended.

### How far the reading can be trusted

Eight defects were put in the subagent's copy, which it was not told, each first shown to be
one; **it found all eight**. Six give a wrong number, a panic or a refusal, and were put to the
comparison below as well, which found three of them. Three of the eight fail no test of `stampo`:

| Put in | Kind | The subagent | The comparison | `stampo`'s tests |
| :--- | :--- | :--- | :--- | :--- |
| `facing`: the other side of a meridian's corner | D1 | found | not | found |
| `Cell::scaled`: a bend scaled once, not twice | D1 | found | not | **not** |
| `Scrolled::place`: no right angle at most | D1 | found | found | **not** |
| `Swept::to_end`: an end's distance unscaled | D1 | found | found | **not** |
| `outward_normal`: a panic at the first edge | D2 | found | not | found |
| `Piece::new`: degree 25 refused | D3 | found | found | found |
| `Sections::new`: `TurnsApart`'s section one less | D4 | found | not put | found |
| `nearest_edge`: the last on a tie, in its comment | D5 | found | not put | not put |

The three that failed no test fail one since 2026-12-30: `a_path_s_cells_are_its_own_by_any_parameter`,
`the_angle_to_a_scroll_s_end_counts_for_a_right_angle_at_most` and
`beside_a_scaled_end_the_field_is_the_distance_to_its_face`.

Of the nineteen defects below the session found sixteen and the subagent eleven, eight of them
the same.

### Compared with dense points

The distances were compared with ones found another way, a curve's points by its basis
functions taken until neighbours lie within 0.08 at most and the least refined, on random shapes
of degree 1 to 25, some with weights a thousand times apart, repeated control points or
corners; a scroll, a sweep and a loft of circles by their closed form there.

| Compared | Points | Farthest apart |
| :--- | ---: | :--- |
| Plane curves, and curves in space | 11 600 | 1.9 × 10⁻¹², at 10⁴ away |
| Closed curves' signed distance | 13 648 | within 10⁻⁶ but for 3 points, E5 |
| Paths on a map | 1800 | 1.1 × 10⁻⁷, the reference's own error: a sixteenth for steps a quarter as long |
| Ruled surfaces | 1800 | 2.4 × 10⁻¹⁴ |
| Scrolls | 24 000 | 2.3 × 10⁻¹⁴ |
| Sweeps, and lofts | 2880 | 2.5 × 10⁻⁷, the reference's tangents being differences |
| Slopes against the field's differences: sweeps, scrolls, lofts, curves extruded and turned | 4398 | 1.9 × 10⁻⁹ |
| The same, thickenings | 600 | 3.3 × 10⁻¹⁰ on 300 without corners; 2 points wrong with them, E9 |

Slopes on a path on a map were not compared, a sensitivity refusing them.

### Confirmed

By and the tests as above; the tests are at this part's end.

| No. | Kind | Where | What happens | By | Tests |
| :--- | :--- | :--- | :--- | :--- | :--- |
| E1 | D1 | `sdf.rs:168` `turn` | A profile's way round is told by the area about the frame's origin, whose rounding outgrows a small profile far off: of a hundred circles of radius 0.1 about 10⁸, 41 are inside out, the centre 0.1 outside. By `curve::orientation`, a loft's `TurnsApart` rests on it too; mended 2026-12-30 (ADR-0012) | S A | `a_small_profile_far_off` |
| E2 | D1 | `piece.rs:197`, `curve.rs:295` `nearest` | A segment whose weights are 1 and 10⁻¹⁷ is passed between two neighbouring parameters, and the point nearest is found at an end: 5.10 where it is 1 away. The graph takes it. At 10⁻¹⁴ it is 2 × 10⁻⁶ off; mended 2026-12-30 (ADR-0012) | S | `weights_far_apart` |
| E3 | D3 | `sweep.rs:635` `tangent` | P8's cause: a path whose first two control points are the same has a derivative of zero there, no unit tangent is had, and a sweep along it is refused, `NotFinite`; mended 2026-12-30 (ADR-0012) | S | `a_path_starting_on_a_repeated_point` |
| E4 | D1 | `region.rs:280` `Spans::foot` | Beyond the tip of a cusp, at a knot or within a span, the normals either side add to none or one is zero, and every point is taken for inside: 1 above a tip the distance is −1, and a voxel there is solid; mended 2026-12-30 (ADR-0012) | S A | `beyond_a_cusp_at_a_knot`, `beyond_a_cusp_within_a_span` |
| E5 | D1 | `region.rs:443` `Span::of` | Where control points repeat at a corner the derivative, and so the normal, is zero there: with both sides' gone every point the corner is nearest is inside, −2 for 2; with one's, those of a part of its directions, −1 for 1; mended 2026-12-30 (ADR-0012) | S A | `beyond_a_corner_of_repeated_points`, `beyond_a_corner_of_one_repeated_point` |
| E6 | D1 | `piece.rs:330` `Pieces::nearest` | A span's end is worked out a rounding outside its control points' box, and near it each span is left out as farther than that end: 5 × 10⁻⁸ from the end of the segment from 0.3 to 0.9 the distance is infinite, its point the other end. A path's nearest is found so, and a sweep's place; mended 2026-12-30 (ADR-0012) | S A | `beside_a_curve_s_end` |
| E7 | D5 | `piece.rs:330` `Pieces::nearest` | Said to give the first of equal points; a span's last end is looked at before its inside, and wins; mended 2026-12-30 (ADR-0012) | S A | `the_first_of_equal_points` |
| E8 | D1 | `sweep.rs:539` `Swept::foot_s` | At a corner within a path the nearest point stays, and the implicit function's tangent and Newton's step are taken as if it moved: a slope of 0 for 0.958. The Hermite data's normals are these slopes | S | `a_sweep_s_slope_beside_a_path_s_corner` |
| E9 | D1 | `field.rs:56` `Thickened::sens` | The same at a corner of the paths a ruled surface joins: −1.330 for −0.573 | S | `a_thickening_s_slope_beside_a_corner` |
| E10 | D1 | `sweep.rs:493` `Swept::fraction_s`, `:539` | At a closed path's seam a parameter that falls is held at 0, where the path goes on: a twisted ring's slope is 0 for 0.0090 | S | `a_twisted_ring_s_slope_at_its_seam` |
| E11 | D1 | `field.rs:56` `Thickened::sens` | On the surface itself the distance is a root of zero, whose tangent is 0/0: NaN for −0.05 | S | `a_thickening_s_slope_on_its_surface` |
| E12 | D1 | `field.rs:56` `Thickened::sens` | Beside the surface's end the nearest point is held there though it moves inwards, and the law's slope is lost: 0 for −0.05 | S | `a_thickening_s_slope_leaving_its_end` |
| E13 | D1 | `curve.rs:165` `blended_at` | At a law's kink the span after is taken whichever way the parameter moves: −0.2 for 0.2, where a sensitivity is one-sided towards a larger p (ADR-0055) | S | `a_slope_back_from_a_law_s_kink` |
| E14 | D1 | `curve.rs:295` `nearest`, `sdf.rs`, `region.rs`, `sens.rs:27` `atan2` | Squares leave the floats' range: the distance from a circle of radius 10⁻¹⁷⁰ is 0, from one of 10¹⁵⁵ infinite, and a scroll of 10⁻¹⁶² has no slope by its angle; mended 2026-12-30 (ADR-0012): refused past 10¹⁵⁰, and below 10⁻¹⁵⁰ said to be out of range | S A | `a_very_small_shape`, `a_very_large_curve`, `a_turn_of_a_very_small_shape` |
| E15 | D1 | `path.rs:305` `on_map_at` | At the very end of a map's meridian a path going past it is taken as still moving along it: its derivative after has 3 along z, where the point turns about z alone | A | `a_path_leaving_its_map_s_end` |
| E16 | D1 | `sdf.rs:81` `polygon_moving` | Where a loft's section shrinks to a point, a square to itself turned by half a turn, its slope is NaN, `Sens` keeping what `f64`'s `max` drops | A | `a_loft_through_a_point` |
| E17 | D1 | `law.rs:29`, `:69` | A law whose knots lie farther apart than the largest float is accepted, and is its first value throughout; mended 2026-12-30 (ADR-0012) | A | `a_law_over_most_of_the_floats` |
| E18 | D5 | `sweep.rs:569` `Swept::sens` | Said to refuse a path on a map, which it takes: `point.rs` refuses it, before. By reading | S A | none |
| E19 | D4 | `map.rs` `solve`, `fits`, `Meridional::new` | A vulnerability, kept private until mended (ADR-0061): a meridian short beside its distance from the axis takes seconds, 13.9 for four spans at 10⁵ times its size, and past 10⁶ is refused; mended 2026-12-30 (ADR-0012) | S A | `crates/stampo/tests/meridional.rs` |

### Denied

| Suspicion | By | What the run found |
| :--- | :--- | :--- |
| A closed path's twist does not allow for its frame's turn about the loop | A, of `stampo-param` | The frame's turn is undone before the twist: the field of a bar along a closed loop out of the plane jumps by 8 × 10⁻¹⁰ at most across the seam, twisted by 0, 1 or −2 turns, and a twist of 1 radian is refused |
| A path on a map from a meridian's repeated point has no derivative | S | It has: that of the meridian, a rounding off its start |

### Undecided

| Suspicion | By | Why |
| :--- | :--- | :--- |
| A scroll of a full turn whose range falls with p: `sens` takes its ends for apart, and `field` has none | S A | The field jumps there as p leaves its value, so that no derivative is had to compare with |
| `outward_normal` counts an edge on the axis in a vertex's normal, where a curve's does not | S A | It is taken only where a join's own normal fails, and no such crossing was made |
| `frame_at_s` has no way out where the normals carried from two stations are opposite, as `frame_at` has | A | No path was made whose mean is zero |
| A point as near a path's inside as its end is taken as within it, the module's words saying the end | A | The field jumps on either side of the tie, and which is meant is not told |

### Left for the parts that build on it

Whether a TPMS sheet and a lattice, made from grids, should count among nested shells.

### The confirmed defects' tests

Each fails at 04c7198, put in `crates/stampo/tests/`.

```rust
use std::f64::consts::{FRAC_1_SQRT_2, TAU};
use stampo::path::Path;
use stampo::{Settings, curve, sensitivity};
use stampo_param::*;

fn settings() -> Settings { Settings::new(1.0, 3).unwrap() }
fn graph() -> Graph { Graph::new(Unit::Millimetre) }
fn law(g: &mut Graph, v: Vec<f64>) -> NodeId {
    let n = v.len();
    let knots = [0.0].into_iter().chain((0..n).map(|i| i as f64 / (n - 1) as f64)).chain([1.0]).collect();
    g.add(Node::Law(Law::new(1, knots, v, vec![1.0; n]))).unwrap()
}
fn line(g: &mut Graph, p: Vec<[f64; 3]>) -> NodeId { g.add(Node::Curve3d(Curve3d::polyline(p))).unwrap() }
fn extruded(c: Curve) -> (Graph, NodeId) {
    let mut g = graph();
    let c = g.add(Node::Curve(c)).unwrap();
    let k = g.add(Node::Extrusion(Extrusion::of(Profile::Curve(c), -100.0, 100.0))).unwrap();
    (g, k)
}
/// The field at `x`, and its derivative as the shape moves by −p·d, which is the field's along d.
fn along(g: &Graph, k: NodeId, x: [f64; 3], d: [f64; 3]) -> (f64, f64) {
    let mut g = g.clone();
    let p = g.add(Node::Parameter(Parameter::new("p", 0.0))).unwrap();
    let by = [0, 1, 2].map(|i| {
        let f = Formula::new(&format!("f{i}"), &format!("{:?} * p", -d[i]), vec![p]).unwrap();
        Value::Scalar(g.add(Node::Formula(f)).unwrap())
    });
    let m = g.add(Node::Transform(Transform::new(k).moved(by))).unwrap();
    let s = sensitivity(&g, m, &settings(), p, &[x]).unwrap()[0];
    (s.value, s.derivative)
}
fn at(g: &Graph, k: NodeId, x: [f64; 3]) -> f64 { along(g, k, x, [0.0; 3]).0 }
/// Its derivative along d is its forward difference.
fn agrees(g: &Graph, k: NodeId, x: [f64; 3], d: [f64; 3]) {
    let h = 1e-6;
    let on = [0, 1, 2].map(|i| x[i] + h * d[i]);
    let (found, want) = (along(g, k, x, d).1, (at(g, k, on) - at(g, k, x)) / h);
    assert!((found - want).abs() < 1e-3, "{found} along {d:?} at {x:?} instead of {want}");
}
fn thickened(g: &mut Graph, p: Vec<[f64; 2]>) -> NodeId {
    let [a, b] = [0.0, 5.0].map(|z| line(g, p.iter().map(|q| [q[0], q[1], z]).collect()));
    let s = g.add(Node::Ruled(Ruled::new(a, b))).unwrap();
    let l = law(g, vec![1.0, 2.0]);
    g.add(Node::Thickening(Thickening::new(s, l, 1.1))).unwrap()
}

#[test] fn a_small_profile_far_off() {
    let (g, k) = extruded(Curve::circle([1e8, 1e8], 0.1));
    let d = at(&g, k, [1e8, 1e8, 0.0]);
    assert!(d < 0.0, "a circle's own centre is {d} outside it");
}
#[test] fn weights_far_apart() {
    let c = Curve::new(1, vec![0.0, 0.0, 1.0, 1.0], vec![[0.0, 0.0], [10.0, 0.0]], vec![1.0, 1e-17]);
    assert!(graph().add(Node::Curve(c.clone())).is_err() || curve::nearest(&c, [5.0, 1.0]).unwrap().distance < 1.001);
}
#[test] fn a_path_starting_on_a_repeated_point() {
    let mut g = graph();
    let p = vec![[0.0; 3], [0.0; 3], [0.0, 0.0, 5.0], [0.0, 0.0, 10.0]];
    let p = g.add(Node::Curve3d(Curve3d::new(3, vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], p, vec![1.0; 4]))).unwrap();
    let c = g.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0))).unwrap();
    let k = g.add(Node::Sweep(Sweep::new(Profile::Curve(c), p, 1.0))).unwrap();
    let q = g.add(Node::Parameter(Parameter::new("q", 0.0))).unwrap();
    let found = sensitivity(&g, k, &settings(), q, &[[2.0, 0.0, 5.0]]);
    assert!(found.as_ref().is_ok_and(|s| (s[0].value - 1.0).abs() < 1e-9), "{found:?}");
}
#[test] fn beyond_a_cusp_within_a_span() {
    let p = vec![[0.0, 0.0], [10.0, 10.0], [0.0, 10.0], [10.0, 0.0], [8.3, -3.0], [6.7, -6.0], [5.0, -10.0], [3.3, -6.0], [1.7, -3.0], [0.0, 0.0]];
    let knots = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 3.0, 3.0, 3.0, 3.0].to_vec();
    let (g, k) = extruded(Curve::new(3, knots, p, vec![1.0; 10]));
    let d = at(&g, k, [5.0, 8.5, 0.0]);
    assert!((d - 1.0).abs() < 1e-9, "{d}, 1 above the tip");
}
#[test] fn beyond_a_cusp_at_a_knot() {
    let p = vec![[1.0, 0.0], [0.0, 0.0], [0.0, 2.0], [0.0, 0.0], [-1.0, 0.0], [-0.5, -0.5], [0.0, -1.0], [0.5, -0.5], [1.0, 0.0]];
    let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 4.0];
    let (g, k) = extruded(Curve::new(2, knots, p, vec![1.0; 9]));
    let d = at(&g, k, [0.0, 2.5, 0.0]);
    assert!((d - 0.5).abs() < 1e-9, "{d}, 0.5 above the tip");
}
#[test] fn beyond_a_corner_of_repeated_points() {
    let p = vec![[6.0, 0.0], [6.0, 0.0], [-3.0, 5.0], [-3.0, -5.0], [6.0, 0.0], [6.0, 0.0]];
    let (g, k) = extruded(Curve::new(3, vec![0.0, 0.0, 0.0, 0.0, 0.3, 0.7, 1.0, 1.0, 1.0, 1.0], p, vec![1.0; 6]));
    let d = at(&g, k, [8.0, 0.0, 0.0]);
    assert!((d - 2.0).abs() < 1e-9, "{d}, 2 beyond the corner");
}
#[test] fn beyond_a_corner_of_one_repeated_point() {
    let p = vec![[0.0, 0.0], [0.0, 0.0], [8.0, -1.0], [8.0, 9.0], [4.0, 5.0], [1.0, 1.5], [0.0, 0.0]];
    let knots = [[0.0; 7], [1.0; 7]].concat();
    let (g, k) = extruded(Curve::new(6, knots, p, vec![1.0; 7]));
    let (y, x) = (1.36 * std::f64::consts::PI).sin_cos();
    let d = at(&g, k, [x, y, 0.0]);
    assert!((d - 1.0).abs() < 1e-9, "{d}, 1 beyond the corner");
}
#[test] fn beside_a_curve_s_end() {
    let c = Curve::polyline(vec![[0.3, 0.0], [0.9, 0.0]]);
    let d = curve::nearest(&c, [0.9 + 5e-8, 0.0]).unwrap().distance;
    assert!((d - 5e-8).abs() < 1e-14, "{d}, 5e-8 from its last point");
}
#[test] fn the_first_of_equal_points() {
    // x(t) = 3t − 2t², 1 at t = 0.5 and at its end.
    let c = Curve::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], vec![[0.0, 0.0], [1.5, 0.0], [1.0, 0.0]], vec![1.0; 3]);
    assert_eq!(curve::nearest(&c, [1.0, 0.0]).unwrap().u, 0.5);
}
#[test] fn a_sweep_s_slope_beside_a_path_s_corner() {
    let mut g = graph();
    let p = line(&mut g, vec![[0.0; 3], [0.0, 0.0, 10.0], [10.0, 0.0, 10.0]]);
    let c = g.add(Node::Curve(Curve::circle([0.0, 0.0], 2.0))).unwrap();
    let k = g.add(Node::Sweep(Sweep::new(Profile::Curve(c), p, 1.0))).unwrap();
    agrees(&g, k, [-1.0, 0.3, 11.0], [0.0, 0.0, 1.0]);
}
#[test] fn a_thickening_s_slope_beside_a_corner() {
    let mut g = graph();
    let k = thickened(&mut g, vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]);
    agrees(&g, k, [11.0, -0.7, 2.0], [0.0, 1.0, 0.0]);
}
#[test] fn a_twisted_ring_s_slope_at_its_seam() {
    let (w, r) = (FRAC_1_SQRT_2, 10.0);
    let p = vec![[r, 0.0, 0.0], [r, r, 0.0], [0.0, r, 0.0], [-r, r, 0.0], [-r, 0.0, 0.0], [-r, -r, 0.0], [0.0, -r, 0.0], [r, -r, 0.0], [r, 0.0, 0.0]];
    let knots = vec![0.0, 0.0, 0.0, 0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0, 1.0];
    let mut g = graph();
    let p = g.add(Node::Curve3d(Curve3d::new(2, knots, p, vec![1.0, w, 1.0, w, 1.0, w, 1.0, w, 1.0]))).unwrap();
    let t = law(&mut g, vec![0.0, TAU]);
    let bar = Profile::Polygon(vec![[-1.0, -0.5], [1.0, -0.5], [1.0, 0.5], [-1.0, 0.5]]);
    let k = g.add(Node::Sweep(Sweep::new(bar, p, 3.0).twisted(t))).unwrap();
    agrees(&g, k, [11.5, 0.0, 0.7], [0.0, 1.0, 0.0]);
    agrees(&g, k, [11.5, 0.0, 0.7], [0.0, -1.0, 0.0]);
}
#[test] fn a_thickening_s_slope_on_its_surface() {
    let mut g = graph();
    let k = thickened(&mut g, vec![[0.0, 0.0], [10.0, 0.0]]);
    agrees(&g, k, [5.0, 0.0, 2.0], [1.0, 0.0, 0.0]);
}
#[test] fn a_thickening_s_slope_leaving_its_end() {
    let mut g = graph();
    let k = thickened(&mut g, vec![[0.0, 0.0], [10.0, 0.0]]);
    agrees(&g, k, [0.0, 1.0, 2.0], [1.0, 0.0, 0.0]);
}
#[test] fn a_slope_back_from_a_law_s_kink() {
    let mut g = graph();
    let p = line(&mut g, vec![[0.0; 3], [0.0, 0.0, 10.0]]);
    let c = g.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0))).unwrap();
    let s = law(&mut g, vec![1.0, 2.0, 1.0]);
    let k = g.add(Node::Sweep(Sweep::new(Profile::Curve(c), p, 2.0).scaled(s))).unwrap();
    agrees(&g, k, [3.0, 0.0, 5.0], [0.0, 0.0, 1.0]);
    agrees(&g, k, [3.0, 0.0, 5.0], [0.0, 0.0, -1.0]);
}
#[test] fn a_very_small_shape() {
    let d = curve::nearest(&Curve::circle([0.0, 0.0], 1e-170), [3e-170, 0.0]).unwrap().distance;
    assert!((d / 2e-170 - 1.0).abs() < 1e-12, "{d}");
}
#[test] fn a_very_large_curve() {
    let d = curve::nearest(&Curve::circle([0.0, 0.0], 1e155), [3e155, 0.0]).unwrap().distance;
    assert!((d / 2e155 - 1.0).abs() < 1e-12, "{d}");
}
#[test] fn a_turn_of_a_very_small_shape() {
    let mut g = graph();
    let c = g.add(Node::Curve(Curve::circle([0.0, 0.0], 1e-162))).unwrap();
    let (r, s) = (law(&mut g, vec![3e-162, 6e-162]), law(&mut g, vec![1.0, 1.0]));
    let a = g.add(Node::Parameter(Parameter::new("a", 0.0))).unwrap();
    let k = g.add(Node::Scroll(Scroll::new(Profile::Curve(c), [r, s], 0.0, [Value::Scalar(a), Value::Number(3.0)], 1.0))).unwrap();
    let d = sensitivity(&g, k, &settings(), a, &[[0.0, 7e-162, 0.0]]).unwrap()[0].derivative;
    assert!(d.abs() > 1e-163, "{d}");
}
#[test] fn a_path_leaving_its_map_s_end() {
    let m = Curve::polyline(vec![[5.0, 0.0], [5.0, 3.0]]);
    let l = stampo::map::Meridional::new(&m).unwrap().length();
    let on = Curve::polyline(vec![[0.0, 0.0], [l, 1.0], [2.0 * l, 2.0]]);
    let t = Path::new(&m, &on).unwrap().tangent(on.knots()[2], curve::Side::After).unwrap();
    assert!(t[2].abs() < 1e-9, "past the end the point turns about z alone: {t:?}");
}
#[test] fn a_loft_through_a_point() {
    let square = vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let turned = square.iter().map(|[x, y]| [-x, -y]).collect();
    let mut g = graph();
    let p = line(&mut g, vec![[0.0; 3], [0.0, 0.0, 10.0]]);
    let s = vec![Section::new(0.0, Profile::Polygon(square)), Section::new(1.0, Profile::Polygon(turned))];
    let k = g.add(Node::Loft(Loft::new(p, s, 2.0))).unwrap();
    let d = along(&g, k, [3.0, 0.5, 5.0], [1.0, 0.0, 0.0]).1;
    assert!((d - 3.0 / 3.0_f64.hypot(0.5)).abs() < 1e-6, "{d}");
}
#[test] fn a_law_over_most_of_the_floats() {
    let l = Law::new(1, vec![-1e308, -1e308, 1e308, 1e308], vec![1.0, 2.0], vec![1.0; 2]);
    assert!(graph().add(Node::Law(l.clone())).is_err() || (stampo::law::value(&l, 0.0).unwrap() - 1.5).abs() < 1e-12);
}
```
