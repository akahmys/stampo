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
| P8 | D3 | `node.rs:779` `angle` | A closed path smooth at its seam, its first two control points the same, is refused as not smooth there. An open path so made is taken and then refused when evaluated, `NotFinite`, its tangent zero there: left for the reading of `stampo`, which is to take the tangent's limit | A | `a_smooth_seam_of_a_repeated_point` |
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

Whether a closed path's twist allows for the turn its frame makes about the loop, and
whether a TPMS sheet and a lattice, made from grids, should count among nested shells: both
asked by the subagent, and for the reading of `stampo` to answer.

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
