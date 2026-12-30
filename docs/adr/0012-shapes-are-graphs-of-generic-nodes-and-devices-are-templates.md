# ADR-0012: Shapes are graphs of generic nodes, and devices are templates

- **Status**: Amended
- **Date**: 2026-10-20, amended through 2026-12-29

## Context

A node per device part (an impeller node) puts one user's knowledge into the engine and
multiplies nodes with every device.

## Decision

- Every node is generic: scalars, curves, distributions, frames and maps, surfaces, solids,
  patterns, and SDF-only nodes (ARCHITECTURE.md §4.1).
- A device part is a template: a composite node whose subgraph of generic nodes the user's
  procedure builds. stampo provides only defining, expanding and passing parameters to it.
- A generic node is added only when a template cannot express the shape.

## Consequences

Adding a device is adding a template, outside stampo. A device-specific node is a non-goal.

## Amendment (2026-10-21)

The first node needed a representation of nodes and graphs. The human decided:

- The node kinds are one closed `enum Node`, so that adding a kind breaks every `match`
  that does not handle it. Trait objects were rejected: they make canonical serialization
  and determinism harder.
- A graph is an append-only `Vec<Node>` named by `NodeId(u32)`; a node refers only to
  nodes added before it, so a graph is acyclic by construction and walked without
  recursion. A lookup by an unknown id is an error, since `stampo-param` will read
  untrusted input.
- The cylinder lies on the z axis, given by its radius and its range in z, since M0 has no
  frame node. Dimensions are `f64` literals until scalar nodes exist, when they gain
  references to parameters.

## Amendment (2026-10-21, extrusion)

The extrusion needed a profile, and M0's node list holds no curve. The human decided:

- An extrusion holds its profile, a closed polygon in the xy plane, as dimensions are held
  as literals until scalar nodes exist; it refers to a curve node when curves exist. A
  profile node of its own, with a check of operand kinds, and dedicated plane shapes were
  rejected for M0.
- Inside is the even-odd rule. A profile is checked for three vertices or more, finite
  coordinates and no edge of length zero, but not for crossing itself: that check is
  quadratic in the vertices, a way to exhaust an evaluation once graphs are untrusted.

## Amendment (2026-10-24, curves)

Curved blades need curves as nodes, so nodes have kinds. The human decided:

- Each node makes one kind of thing, a solid or a curve for now, and `Graph::add` refuses
  an operand of a kind its node does not take. M0 had held profiles in their nodes to
  avoid this check; ARCHITECTURE.md §4.1's list of kinds cannot be built without it.
- A curve is a plane NURBS. Measured (2026-10-24): a rational quadratic with weights
  1, √2/2, 1 lies on its circle within 2·10⁻¹⁶, the same curve unweighted strays by 6 %;
  STEP's B-reps are NURBS too (M2). Lines, arcs and Béziers are built as NURBS, not kinds
  of their own. Curves are plane until sweeps need them in space.
- Profiles will refer to curve nodes, raising the canonical format's version and changing
  the pinned hashes, by ADR when it is done.

## Amendment (2026-10-24, profiles of curves)

The human decided, and measurement settled the rest:

- A profile is a closed polygon held by its node or a closed curve node it refers to: its
  knots clamped at both ends and its first and last control points equal.
- A curve profile's sign is the side of the point against the pseudo-normal of the
  one-sided tangents at its nearest point, the curve's turn taken from the area of its
  samples. Worked out first: 0 wrong signs in 20 000 points about a square either way round
  and an L; about an acute corner of some 17°, a one-sided tangent gave 1 587 wrong in
  40 000 and the pseudo-normal none. The even-odd rule's since 2026-12-30, below.
- A revolution's curve keeps every control point's ρ above zero, not at zero as a polygon
  may: leaving out the part of a curve on the axis, as a polygon's edges on it are left
  out, has no simple form. A profile that meets the axis is a polygon for now.
- The canonical format's version became 2, which tags a profile as a polygon or a curve;
  version 1 is refused. The impeller's pinned hash changed from 8f49c0c7… to 2b285aaa…, and
  `read_graph`'s seeds were rewritten, one more added with curve profiles.
- Each voxel's nearest point is found once per column of voxels for an extrusion, once per
  (ρ, z) for a revolution, and shared: the test of curve profiles took 8 to 13 s under a
  load of about 18, then 1.0 to 1.3 s.


## Amendment (2026-10-24, laws and the meridional map)

The human decided:

- A law (a distribution) is a node of a kind of its own: a scalar NURBS of its parameter,
  its degree, knots and weights checked as a curve's, by one shared check. It holds no
  curve; what runs it along a curve's parameter is the node that takes both. Its values are
  generic over the scalar, by the de Boor's algorithm curves use, on rows (w·v, 0, w).
- The meridional map is a node of a kind of its own, referring to an open curve in the
  (ρ, z) half-plane, every control point's ρ above zero.
- The map's m′ is integrated by quadrature halved until it settles, so its accuracy is the
  halving's, not the rule's: measured (2026-10-24), a rule of 4 points in place of 8
  still met closed forms within 10⁻¹⁰, and the same rule without halving missed a circle
  meridian near the axis. Against closed forms (a cylinder, a disc, a cone, two circles)
  within 10⁻¹⁰; the line θ = k·m′ meets meridians at atan k within 10⁻⁶ by differences.
- Neither is a solid; evaluated as one, each is refused.

## Amendment (2026-10-24, paths, surfaces and thickening)

The human decided that a blade is built of generic nodes, a template assembling them:
a path, a curve in space, is a plane curve read as (m′, θ) on a meridional map (`OnMap`);
a ruled surface spans two paths; a thickening makes a solid of a surface and a law. Curves
are no longer only plane: paths are the first in space. A node may take operands of
different kinds, so the kind a node takes is given for each operand's place
(`Node::operand_kind(place)`): `OnMap` takes a map, then a curve. Measured (2026-10-24):
a line on a disc's map is a logarithmic spiral, on a cylinder's a helix, points and
derivatives within 10⁻⁹ of their closed forms.

The human then decided, as proposed after the plan, that a ruled surface's nearest point
is found by the nearest s in closed form for each t, since the surface is linear in s, and
t by the search curves use, in place of the planned Gauss–Newton in (s, t); and that the
map keeps m′ at 32 pieces a span, so that an inversion integrates within one piece.
Measured (2026-10-24), in the dev profile: a ruled surface's nearest point took 22 to
74 ms with m′ integrated from each span's start, 8 to 12 ms with the pieces; one inversion
0.41 ms, then 0.08 ms. Against a rectangle's clamped point and a logarithmic spiral sheet's
nearest point found on its closed form, within 10⁻⁹.

Spike S measured a nearest point at some 2 ms in the release profile, too slow for a
thickening's thousands of voxels. The human decided that the inversion m′ ↦ u is
interpolated: solved exactly at 16 Chebyshev nodes of each piece when the map is built,
and between them the Chebyshev interpolant, evaluated by Clenshaw's recurrence. Measured
(2026-10-24), in the dev profile: carried back by the integral, the interpolated parameter
gave its m′ within 4.6·10⁻¹⁴ about a circle near the axis and a weighted quadratic; a
nearest point took 0.18 ms, from 10 ms; building a ruled surface's two maps, 84 ms. Adding them leaves the canonical
  format's version at 2, as adding curves did: no graph written before changes, and the
  impeller's hash stays.
- A curve's derivative is exact: from de Boor's last level but one and the quotient rule,
  one-sided at a knot. Measured (2026-10-24): about a circle, within 8.3·10⁻¹⁶ of the
  derivative worked out from its angle. The signed distance's one-sided tangents, chords
  10⁻⁷ of the parameter either side of the nearest point until then, are now these: two
  mechanisms for one purpose would be one too many (PLANNING.md §2). The search finds a
  corner only within its tolerance, on either side of its knot, so the tangents are taken
  at a knot that close and no farther from the point. Measured (2026-10-24) about corners
  of 4° to 156°: at the parameter found, 4 528 wrong signs in 40 560 points; at the knot,
  none. Requiring the knot to be no farther keeps a point whose nearest lies on an edge
  off the corner: without it, a search of tolerance 10⁻² gave 37 wrong signs about a
  triangle, with it 2, both from the coarse nearest point itself.

## Amendment (2026-10-24, scalars and templates)

The human decided, of three forms proposed:

- Scalars are nodes of a kind of their own: a parameter, named, with its value, and an
  expression in the language of ADR-0027 whose names are its operand parameters'. Every
  number a node holds is a value: a number, or a scalar node it refers to, resolved before
  evaluation. The canonical format's version becomes 3, and pinned hashes change.
- A template is the user's code, a `Template` trait whose procedure builds a subgraph from
  parameters. stampo provides a composite node naming the template and the subgraph's
  root, so that the subgraph is one node from outside, for sources, hashing and
  representability; expanding a template is building it again with other parameters.
- Not taken: templates written as data, numbers in them expressions, expanded into graphs
  of numbers, which would make every node generic over its number; and templates as code
  with no expressions, which would leave no parameters in a graph.

Scalars flowing through the graph is also how sensitivities will (ADR-0015).

Then, as planned and approved: only a node's single numbers are values; lists of numbers
stay numbers, since a template's code computes them from its parameters. A formula's names
are its operands' only, with no name space across the graph. A scalar's value is found
when it is added, and checks apply to values as found. The canonical format's version
became 3; the impeller's pinned hash changed from 2b285aaa… to 494054b4…, and the seeds
were rewritten, one with scalars added. Measured (2026-10-25): a cylinder of radius 2·r,
r = 5, and a pattern of 360/72·n/5 copies, n = 5, froze to the bytes of the same shapes
written with 10 and 5.

The composite node came as planned and approved: a solid, its root a solid, its operands
its parameter nodes then its root, evaluating as its root; overrides by name over declared
defaults. Reporting which composite a source lies in waits until M1's acceptance needs it.
Measured (2026-10-25): a ring of pins expanded with its defaults, and with two overridden,
froze to the bytes of the rings built by hand with those values.

## Amendment (2026-10-25, difference)

For M1's volute casing, a wall, the human decided as planned on a difference node, a solid
less another, its field max(a, −b), the booleans' min / max of ARCHITECTURE.md §5.1. Its
grids are joined as a union's are, by one function for both. Measured (2026-10-25): a box
less a cylinder through it equalled max(box, −cylinder) of their closed forms at every
voxel of a box holding both, where the box's tiles met the cylinder's and were left to
the background, and its sources were the operand deciding each voxel.

## Amendment (2026-10-25, scroll)

For the volute, the human decided as planned on a scroll: a profile turned about z
through an angle, moved and scaled by laws as it turns, a generalized revolution, not a
sweep along any path, which would need frames. Measured (2026-10-25): turned a full turn
unscaled, a square gave its revolution's SDF within 2·10⁻⁶ (not bit for bit, as planned:
the profile is moved to its centre and back, which may round); a unit circle turned three
quarters, growing from radius 1 to 2.5 as its centre moved from ρ = 10 to 12.5, gave the
field of its closed form within 2·10⁻⁶ at every voxel of a box holding the band.

## Amendment (2026-11-02, a profile crossing itself)

A profile was not checked for crossing itself, the check of every pair of edges being
quadratic in the vertices. A sweep of a line across them (Shamos and Hoey), which
`stampino-brep` already ran (ADR-0030), takes O(n log n) steps: 0.027 s and 0.073 s for
100 000 vertices, the most a graph read takes, on a circle and on a zigzag whose every edge
is on the line at once, 0.946 s and 1.49 s for 2²⁰ and 1.6 × 10⁶ on the zigzag (the dev
profile, a quiet machine, `scripts/audit/timed.py`, 2026-11-02). Measured on a copy of the
tree (2026-11-02), a polygon whose edges cross at points evaluated exactly, the even-odd
rule's inside bounded by every edge (a bow and a loop over itself, no voxel off of 16 384);
one with two edges along each other did not, 252 voxels off by up to 1.25, those edges
bounding no inside; and a closed curve crossing itself took the wrong sign, 5 600 and 2 926
voxels off by up to the band's width, its sign taken from its turn. Put to the human, the
human decided (2026-11-02):

1. A polygon crossing itself, at a point or along an edge, is refused when its node is
   added, `GraphError::Crossing` naming the node, the SDF and the B-rep refusing the same
   graphs; a polygon crossing at points, exact before, is refused too.
2. A closed curve crossing itself is refused where its turn is taken
   (`stampino::curve::orientation`, which now takes the node), the sweep run across the
   polygon through the samples that give the turn, `EvalError::Crossing` naming the curve;
   a crossing between two samples may be missed, as in the B-rep (refused when added, by
   Q47's amendment of 2026-12-27).
3. The sweep moves to `stampino-param` as `crosses`, public, for the evaluator to use;
   `stampino-brep`'s `ProfileProblem::Crossing`, reached by no graph now, and its own
   checks leave it (ADR-0030).

## Amendment (2026-11-08, primitives)

M3 asked for a sphere, a box, a torus and a cone built from the nodes there are.

1. **A primitive is a function**, in `stampino_param::primitives`, adding the nodes that
   make it to a graph and giving its root: a box an extrusion, a torus a circle turned, a
   cone a trapezoid or a triangle turned. Neither a kind of node nor a template: a graph
   holding one is read by any stampino that reads its nodes, and nothing new is
   canonicalized, fuzzed or built.
2. **A sphere is left out.** Its profile, a half circle, meets the axis, which a curve's
   may not (its control points' ρ above zero, `Node::check_operands`); a polygon's would
   be faceted. Whether a curve may meet the axis, and how its poles are evaluated and
   built, is ROADMAP.md's Q17, for a spike.

The human accepted this amendment on 2026-11-08.

## Amendment (2026-11-09, Q17: a curve profile meeting the axis)

The owner put Q17 into M3. Its spike (`spikes/q17-pole`) took a profile meeting the axis
as a closed curve, its control points' ρ at least zero, those on the axis one run of spans
along it, as a polygon's may be, and measured a sphere's half circle and a cubic. Today's
distance, to the whole closed curve, takes the run along the axis for a surface: off by up
to 4.213 inside the sphere within a voxel of the axis, its gradient there nearly zero. With
the run left out of the distance it is |p| − 5 to 3.553e-15 in the band, its gradient of
length 1 at each pole. Each span's face, its side on a pole a degenerate edge as a cone's
apex is, passes arris's full check at the exact volume and is read by OpenCASCADE valid;
the side left out fails for a face of one span, and an edge of zero length is refused.

The human decided:

1. **A turned curve may meet the axis** along one run of its spans, its control points'
   ρ at least zero, as a polygon may (`Node::check_operands`, `revolution.rs`'s
   `off_axis`); one touching it at a lone point, or along more than one run, stays refused
   (along more than one, until Q47's amendment of 2026-12-27).
2. **Its field leaves the spans on the axis out of the nearest point's search**, the whole
   curve kept for the sign.
3. **Its B-rep builds each span off the axis**, its sides on a pole degenerate edges, and
   the spans on the axis not at all.
4. **A sphere is `primitives::sphere`**, the half circle and the axis as one curve, built
   the general way, not by arris's `revolve` of an arc.

What it changes in an output: graphs read today keep their bits, since none holds a curve
meeting the axis (verified: the reader refuses one, `Node::check_operands`); Hermite data
of such a curve is not measured, and is measured with the sphere.

Built the same day: the sphere's Hermite data, taken by brodo's reader, had normals within
10⁻⁶ of p / |p|, its poles among them. Searching off the axis only where the whole curve's
nearest point lay on its run left the pole at the curve's seam to the whole curve, whose
pseudo-normal there took the run for a side, 45° off; the human approved that a curve with
a run on the axis is searched off it everywhere, a second search for those curves alone.

## Amendment (2026-11-10, a thickness and a scale above zero)

The review of 2026-11-09 found a thickening's law and a scroll's scale checked only for
finite values. Measured on 2026-11-10, a scroll of a unit circle about ρ 10 to 12.5 scaled
by 0, by −1, or from −1 to 2 put 9216, 11482 and 4032 of a box's 15552 voxels inside,
where 560 lie inside scaled from 1 to 2.5, with no error; a plate thickened by 0 or by −1
was empty, and no value was NaN or infinite. The human decided that every control value of
a thickening's law and of a scroll's scale is above zero, refused otherwise as
`GraphError::InvalidParameter` naming `law` or `scale` with `Requirement::Positive`: with
its weights positive, a law lies within its control values' range, so it is above zero
throughout. A law above zero throughout with a control value that is not, as the quadratic
of 1, −0.1 and 1, is refused too; finding a law's least value, as `stampino-brep`'s
`clear` does for its margin, was not chosen. A thickness of zero is refused like a
negative one. A law on its own keeps any finite values. The B-rep's tests of a scale not
above its margin of 10⁻⁷ mm take a scale falling to 5 × 10⁻⁸ in place of one falling
below zero, which the graph now refuses.

## Amendment (2026-11-12, a run's knots and a point on the axis)

The review of 2026-11-09 found that the search off the axis left out only a span's inside,
not a knot between two spans on the axis nor the seam between them, and that a pole at the
last knot read the run's tangent. Measured on 2026-11-12, on a cylinder of radius 1.5 as a
polyline meeting the axis along two spans and on a sphere of radius 1.5: with the knots
from 0 every voxel and every Hermite normal was exact, the search returning the middle of
its last bracket, never a knot. With the knots shifted by 3 × 10⁵ to 4.5 × 10⁵, which the
graph takes, an ulp of the parameter lies between half the search's tolerance of 10⁻¹⁰
and the whole, the middle rounds onto a knot, and the knot (0, 0) was taken for a point of
the surface: 16 voxels off by up to 0.71, with no error. A pole at the last knot was not
reached: the search within a span on the axis, its inside infinite, narrows toward the
span's start. The measurement found a second defect: with the knots shifted by 2.5 × 10⁵
the search found a lattice point on the axis on the curve exactly, a distance of zero,
which has no sign and was taken for outside, and the Hermite data failed with `NoNormal`.
At 6 × 10⁵ and past, the search does not converge, `EvalError::NotConverged`; a curve not
meeting the axis kept its values at 2.5 × 10⁵ to 4 × 10⁵.

The human decided:

1. **A knot between two spans on the axis**, the seam at the first knot among them, is
   left out of the search as the spans' inside is; a pole stays in. The last knot, not
   reached, is not checked.
2. **A point on the axis that the whole curve passes through is inside**, at its distance
   from the spans off the axis. A rule taking a point on the axis for inside wherever the
   whole curve is nearer than half that distance was measured and not chosen: it moved the
   sphere's poles inside, its crossings 174 to 166.
3. **The search not converging for large knots** is left to the review of the whole.

What it changes in an output: graphs whose knots land the search on no knot keep their
bits (verified: every test and golden image passes unchanged); those that land on one
take the solid's distance where they took a wrong one or failed.

## Amendment (2026-11-13, a path's one-sided derivative)

The review of 2026-11-09 found that a path's derivative took the meridian's tangent from
the side asked for but divided it by dm′/du from the span after. Measured on 2026-11-13,
on a meridian of a cylinder's side, ρ = 2, then a cone whose span is 5 times as fast, and a
line through the corner at t = ½: from before the corner, with m′ rising, the derivative
had the right direction and a fifth of its length; with m′ falling, both sides took the
other span's derivative, its direction wrong too, since the side before t is the side
after m′.

The human decided: the derivative is one-sided in t. Where m′ falls with t, the meridian's
other side is taken. du/dm′ = ρ/|C′| is taken from the same span as the tangent, within the
path; `Meridional::rate` keeps the span after, which its callers, at a span's inside or
start, need.

What it changes in an output: `Path::tangent` at a meridian's corner, from before it or
with m′ falling. A thickening asks a surface's normal only from after t, so its face names
change only where its nearest point lies on a meridian's knot with m′ falling; whether a
device reaches that was not measured (every test and golden image passes unchanged,
verified).

## Amendment (2026-11-22, Q20: the search's tolerance for knots far from zero)

The whole review took up item 3 of the amendment of 2026-11-12 by a spike,
[spikes/q20-curve-knots](../../spikes/q20-curve-knots/REPORT.md). The search's tolerance
in the parameter is absolute, 10⁻¹⁰; past 2¹⁹ an ulp of the parameter is wider, the
golden-section search's bracket cannot narrow to it, and every curve shifted by 6 × 10⁵ and
more was refused, `EvalError::NotConverged`. The rule set before measuring took the
tolerance the larger of 10⁻¹⁰ and two ulps of the parameter if every shift measured, to
10⁷, gave the SDF and Hermite data within the closed form's 2 × 10⁻⁶ and a shift of 0 and
M1's parts kept their bits; it did, the copy's whole test suite passing. The owner decided
on it (2026-11-22): the golden-section search stops within that tolerance. Refusing knots
past 2¹⁸ when the curve is added was the other option, a break for graphs the reader takes
now. As built, the knot taken at a corner keeps the absolute tolerance: the spike's copy
widened it too, but a break putting it back failed no test, the shifted cylinder's normals
held either way, so it was left as it was.

Under it no shift measured, 3 × 10⁵ to 10⁷, lands the search on a knot, so decision 1's
rule, a knot between two spans on the axis left out, is reached by no input found: its
break fails no test and is not run (ADR-0041), and the rule is kept, the owner deciding
(2026-11-22), its test at 3 × 10⁵ holding the voxels still. Decision 2's test, at 2.5 × 10⁵,
below 2¹⁸, fails its break as before.

What it changes in an output: a curve whose knots lie where two ulps pass 10⁻¹⁰, from 2¹⁸
on, changes its SDF within the bound (by up to 3 × 10⁻⁸ at shifts of 3 × 10⁵ and 4.5 × 10⁵),
and one past 2¹⁹ is evaluated where it was refused; knots nearer zero, M1's among them,
keep their bits (verified: every test and golden image passes unchanged).

## Amendment (2026-11-25, a node's role)

The rework's register ([docs/review/rework.md](../review/rework.md), R1) found which kinds
are a shape, a join, a mesh's or no solid decided apart in fourteen places, each a `match`
over every kind, and in disagreement: a pattern, a transform and a composite a union of
one part in the point field and a Boolean in evaluation; `Boolean::of` making every kind
not a difference, an intersection or a blend a union, shapes among them. Two outputs
disagreed, measured on a copy of 92a6227 (2026-11-25): a curve or a parameter as a root had
a `Brepable` representation, `Node::has_brep` being true for them, and `brep` refused it as
not built yet, where evaluation refuses it as no solid; and `FaceNames::names` refused a
TPMS and a shell as no solid, where it gave none for a union and its documentation named
another error.

The owner decided (2026-11-25):

1. What a node does in making a solid is one `match`, `Node::role`, giving a `Role`: a
   `Shape`, a `Placed` node, a `Joined` one, a `Meshed` one, or `Other` with its `Kind`.
   Each of the first four is a closed enum of its kinds with their data, so that a new kind
   still breaks every `match` that does not handle it. `Node::kind` and `Node::has_brep`
   are read from it.
2. A root that makes no solid has no representation: `Graph::representation` refuses it,
   `GraphError::NotASolid` naming what it makes.
3. `FaceNames::names` gives none for a node that is no shape.
4. A node's operands are one list, each operand with the kind it must make, from which
   `Node::operands` and `Graph::add`'s check of kinds are read; `Node::operand_kind`, a
   third statement of each kind's operands by their place, is removed. Of the 68 places
   of the 21 forms of the kinds taking operands, eight assertions in six suites tested a
   wrong kind; a test now gives each place a node of another kind.

What it changes in an output: those two refusals alone; the fourth changes none. Every other output keeps its bits
(verified: the eighteen fixtures' digests of `spikes/q28-point-boxes` and the whole suite,
on 2026-11-25).

## Amendment (2026-12-27, Q47: one profile, one axis rule, one crossing rule)

The rework's register (R3) found a polygon and a curve evaluated apart at each of their
callers, and checked differently: a curve crossing itself was refused only when evaluated,
and a profile meeting the axis along two runs, or at a lone point, was refused as a curve
and taken as a polygon, which the B-rep then refused. A spike,
[spikes/r3-profile](../../spikes/r3-profile/REPORT.md), measured one mechanism by spans for
both (B), one type in front of the two there were (C), and that type with a curve's straight
spans in closed form (D).

By the rule set before measuring, neither B nor C was taken: B changed bits of polygons, M1's
impeller's among them, and both took over a tenth more on a polygon of 4 vertices, up to
1.218 and 1.171 times `HEAD`'s. C's and D's cost lay in telling a polygon from a curve at each
point. D telling them apart once for the shape, by type, kept every polygon's bits in 8 uses
and took at most 1.020 times as long, a curve at most 0.978, polylines of 64 extruded and
turned 0.054 and 0.014; it was made after those results, so the rule did not choose it.

The owner decided (2026-12-27):

1. **One type stands in front of a profile**, told once for a shape: a polygon evaluated as it
   was, its side by the even-odd rule, and a curve by its spans, a straight one in closed form
   and a bent one searched unless its control points' box is farther than the best found. Two
   evaluations remain behind it.
2. **A profile meeting the axis along more than one run is taken in both forms, by its SDF
   alone.** For two runs the SDF was within 2.965e-8 of the closed form; arris refused the
   solid. More than two were not measured.
3. **One touching the axis at a lone point is refused in both forms when added.** Its SDF was
   right too, but the solid touches itself at a point: arris refused it, and its mesh was not
   measured.
4. **A curve crossing itself is refused when added**, as a polygon is, the check on its samples
   moving to `stampo-param`: 0.6850 s at most for some 99 990 spans, under the 1 s allowed.
5. **A curve's sensitivity past a corner is mended with it.** `HEAD` took the corner's
   pseudo-normal for the gradient, -0.707107 where -0.411152 was exact, at 853 of 2799 points
   about extruded polylines. Past a corner the gradient is along the way from it to the point.

The owner took a sixth with the unit's plan: **a point exactly on a curve's corner or knot is
signed as ADR-0044 item 1 has it.** The sum of a corner's two normals tells the side of a
point the corner is nearest to, not where a point on the corner itself moves to, and a bent
span's distance there was the search's, some 1e-10 off zero. On a square of whole numbers the
crossings of `HEAD`'s polyline were 478 against its polygon's 404. A point on a corner is told
by both its sides, and a corner's or knot's distance is taken to it.

What it changes in an output: a curve profile's bits, by up to 5.601e-10 in the value at a
point (69 536 points about 15 curves), and Hermite data where a sample lies on one. M3's
bracket, its values the same, has 90 crossings moved, by up to 4.516e-4, and 132 made or gone:
against the bracket moved 1e-6 along the probe, `HEAD` had 132 crossings one of the two alone
has, the built one none, at voxels of 1 and 0.5. Graphs with a polygon
touching the axis at a lone point, or a curve crossing itself, are no longer read. A
polygon's bits are kept.

Built as R3's unit (2026-12-27): `stampo-param`'s `Curve::crosses_itself` and
`meets_axis_along_spans`, each curve checked for crossing once in a graph; `Node::has_brep`
false for a turned profile of more than one run; `region.rs`'s `Edges` and `Spans`, scrolls,
sweeps and lofts on them. About six uses of three curves with corners, 5 398 points, `HEAD`'s
sensitivity was off by more than 1e-3 at 2 283, by up to 1.996, and the built one's by at
most 2.607e-4, a sweep's or a loft's, against a central difference of 1e-4
(`crates/stampo/tests/corners.rs`). Reading 16 MiB of curves of 256 control points, the most
`read` takes, went from 0.04 s to 0.37 s of degree 1 and 1.16 s of degree 25 (release).

## Amendment (2026-12-28, Q50: a curve's nearest point, none missed)

The rework's R7 asked which of the searches' tolerances depend on the unit of length. A trial
found that nearly settled and a larger fault: a curve's nearest point was searched from 16
samples a span, and one lying between them was missed with no error, the SDF's value wrong.
A spike, [spikes/r7-nearest](../../spikes/r7-nearest/REPORT.md), measured four ways against the
exact distance, worked out in integers: today's (A); the sign of the distance's slope by its
Bernstein coefficients, a span halved until one zero is left (B), which cannot miss but by
rounding; more samples by the degree and the weights (C); and 1024 samples (D).

Of 20 916 points about curves of degrees 1 to 25, weights to 1000 either way, A was past 1e-9
of the curve's size at 958, by up to 7.3e-1, C at 788 and D at 761, each of the two leaving 997
not run; B at none, 2.8e-12 at most. Of 145 920 voxels about closed profiles A had 26 wrong, by
up to 3.1e-2 of the profile's size, B none. On whole solids of degree 12 and 25 A was wrong by
up to 2.8e-1; no sign, crossing or name changed there. On plain cubics, circles, blades and
M1's, M3's and M4's parts B kept the SDF's bits but on sweeps and lofts, there within 6.0e-8.

The rule set before measuring did not choose B by itself. It asked for today's values on plain
cubics within 1e-9, taking them for right, and at 599 of 37 564 points A itself was past that
of the exact distance and B was not. The rest was met: B's error; a limit on its halvings that
is proved; its time, 0.997 of A's at most on single shapes and 0.998 on the parts, against 1.5
and 1.1. The time was met once the prototype was mended: in the first run two lofts took 1.825 and 2.482 times
A's, the prototype working out the coefficients of spans it never searched.
C has no guarantee and took up to 10.963 times as long.

**The owner chose B (2026-12-28)**, for a plane curve, a curve profile and a curve in space
alike. `curve::nearest`, `nearest_3d` and `signed_distance` no longer take a `Search`, having
nothing to set: their samples, steps and tolerance were A's. The Bernstein parts B needs, a
span's coefficients and the product of two polynomials, are `stampo_param::bernstein`'s, moved
from `stampo-brep`'s scroll check, which uses them there. Built as R7's unit: the prototype's
flat stop, which earned nothing, left out; the same 20 916 points asked, none past 1e-9.
Two things found beside it:

- The searches along a path, on a map or a ruled surface, miss too, and there give wrong signs:
  78 of one blade's values at degree 25 with weights to 10 either way, and 172 crossings in one
  alone; one crossing of M1's impeller took another face's name. B does not mend them (Q51).
- Of the tolerances, `foot.rs`'s `ON_FACE` alone changed an output with the unit, turning
  normals of gyroids, offsets, shells, openings and blends by up to 5.4e-1 when lengths were
  scaled by 2^20 or more, or 2^-20 or less; set against the point's own size and the gradient's
  length, 6.0e-8. R7's unit adds a length of the shape's own to the point's size, in place of 1:
  a face through the origin has a foot at 1.4e-45 of it, and the point's size alone gave a
  block's opening no normal. The gradient's length is the last point's, that at a point on a
  face being rounding's: taken there, 29 of 678 normals of a loft's offset turned past 1e-6
  with the unit, by up to 1.0e-1. The B-reps kept their faces from 2^-16 to 2^16 and were refused past that.

Q51, how the searches along a path on a map or a ruled surface are kept from missing, was
measured by a spike, [spikes/q51-along](../../spikes/q51-along/REPORT.md): today's 16 samples a
span (A); a lower bound of the distance over each piece, from the paths' speed and bend by their
control points, pieces that cannot be nearer left out and the others halved (B); and 512 samples
(C). Of 22 176 points A was past 1e-9 of the size at 782, by up to 5.8e-1, C at 674, B at 6, by
up to 2.0e-8. Of 552 448 values of 22 solids A had 621 unlike 1024 samples', 92 of the wrong
sign, and 252 crossings in one alone; B 77, each at a tie or a path's corner, and no sign or
crossing. B took 0.403 of A's time on M1's impeller, 1.003 at most on the other parts and 0.872
on single shapes.

**The rule set before measuring did not take B**: it allowed no point past 1e-9, and none unlike
A where A is right, and B had 6 and 5. The rest was met. All are about a meridian that all but
stands still at its start, where the map's inverse (`Meridional::parameter`) is itself off by up
to 3.1e-6 of the length; with the map cut 16 times as fine, B missed none of 3136 points of that
kind. The owner has yet to choose. B's limit on its pieces and its cells were raised after
trials, and are fitted to the spike's shapes, unconfirmed. By B a blade's end faces are named as
such: today's search stops short of the ends, and crossings there are named the side, or on
M1's impeller a neighbour, 128 of its 17 224.

**The owner chose to mend the map, then to take B (2026-12-29).** The map had two faults,
measured on 184 meridians of degrees 1 to 25, weights to 1000 either way, spans down to a
millionth of the rest, and some all but standing still. Its inverse was an interpolant of a set
degree on pieces of a set width, checked nowhere: about a parameter that all but stands still, u
rises as a root of m′, and on the 78 it took it was off by up to 2.7e-3 of the length. And an interval of its
integral was halved until its halves agreed within 1e-14 of the interval's own value, which
rounding does not allow where that is small or the span narrow: 106 of the 184 were refused as
not converged, a cubic of even weights among them.

Now a piece is halved until its interpolant gives m′ back, midway between the nodes and at its
ends, within 1e-14 of the length and what the parameter's rounding moves; and an interval's
error is set against its piece's m′, or the parameter's rounding in a narrow span. None of the
184 is refused; 5 are off by more than 1e-10, for 21 of 78 before, the worst 1.6e-8, taken for
the parameter's rounding, not shown so of each. A disc's meridian that stands still or all but
does keeps its closed form within 1e-13. M1's impeller, the one part on a map, keeps its SDF's
and Hermite data's bits at voxels of 1 and 0.7. A map takes 4.9 ms to build for 3.8 on a cubic,
in the release profile, and up to 4.8 s at degree 25 with weights to 1000. By B, in a trial on
the mended map, 0 of 36 960 points were past 1e-9, 14 784 of them about shapes the spike did not
hold, the worst 4.5e-13; B's own unit measures it whole.

**The map is read from its own ends (2026-12-30).** A short meridian far from the axis took
seconds, 13.9 for four spans at 10⁵ times its size, and past 10⁶ was refused: a file of some
hundred bytes could take as long as its writer liked. The review's reading found it, and it was
kept private until mended (ADR-0061). Three faults made it: the inverse stopped at a set width,
not a part of the map's length; the points' rounding, a part of their distance from the axis,
kept the integral halving; and each step of the inverse integrated anew. Rounding refused other
meridians near the axis too, 27 of 60 with a span 10⁻⁸ to 10⁻¹⁴ of the parameter wide, and weights far
apart, which run a span beside an end in steps narrower than the rule's points lie apart, could
give a wrong m′ with no error.

Now each half of a span is read in Bernstein form by the distance from its own knot, its points
from the control point nearest to the axis; the integral's intervals are kept and used again;
and an interval beside a knot is kept only where the first control point's term makes half of
the weight, since every other term over it falls towards the knot, so that no step is left
there. On 450 polylines, among them ones 10¹⁵ times their size from the axis, m′ is within
2.5 × 10⁻¹⁵ of the length of the closed form. Of 1800 meridians of degree 1 to 25 and weights to
1000 either way none was refused, and none was past 10⁻⁴ of the length by chords crowding
towards the ends; of 600 with weights 10⁶ to 10¹⁰⁰ either way 27 were refused, and none was
past 3 × 10⁻⁴, the chords' own error at degree 25. The slowest of 1708 took 0.10 s, a curve of 256
control points 2.1 s, and a cubic 1.2 ms for 2.2. What is still refused is a meridian whose
weights lie some 10¹⁵⁰ apart.

**B is the product's search (`along.rs`, 2026-12-29)**, `curve::minimum` and `Search` gone with
A. Of the prototype the parameter's own pace, taken off the bend, was left out: it spared a
sixth of the most pieces halved, 421 673 for 512 310. The slope's narrowing was kept: without it
nine tests fail, a law being read at the parameter found. A sweep's second look at its path's
ends is gone, the search giving an end as itself. The measured rule's third
clause, no point unlike A where A is right, asks what B is to mend: it was read as no point
farther than A's.

Of 18 480 points, 11 088 about shapes the spike did not hold, A was past 1e-9 of the size at 704,
by up to 4.2e-1, 512 samples a span at 610, the product at none, 4.5e-13 at most, and none was
refused. Its bounds held at 6 829 296 points of 426 831 cells. On the spike's 22 solids no sign
and no crossing is unlike 1024 samples'; the 82 values that are lie at ties or at a path's
corner, the point found no farther than the samples' by more than 1e-14. M1's impeller took 0.435
of A's time, the other parts 1.006 at most and single shapes 0.907. M1's SDF changes by 2.4e-7
at most; M3's and M4's parts and the volute keep every bit. Past a blade's ends the end itself
was found at 720 of 720 points, where A found it at none, so that 128 of M1's 17 224 crossings
and 275 of its 35 330 at 0.7 are named by a blade's end, `edge t0` or `edge t1`, no longer by a
side.

**What it refuses.** The pieces halved for one point are 2^23 at most, 15 times the most any
of these points took, 538 779. Where a path runs about the axis at one radius and height, every
point of it is as near to a point of the axis, and a turn takes 262 128 pieces, so that one
winding over itself some 32 times is refused there, `NotConverged`; one rising by 1 a turn, 60
times about, took 664.

## Amendment (2026-12-29, the graph's checks at the ends of a number's range)

Four defects of the checks a graph read passes through, three of them within SECURITY.md's
scope, were found by the review's reading and kept from the public until this mended them:

1. **A curve's sample that is no number ended the program.** The sweep ordered it as equal
   to every point, and the standard library's sort panics on an order that contradicts
   itself: 21 296 of 40 000 random curves with a weight and a point of 10²⁰⁰ did. A control
   point whose product by its weight is not finite is refused as `points`, a law's as
   `values`; a profile whose sample is still no number, its weights so small that they blend
   to zero, is refused as `profile`, each `GraphError::InvalidParameter`, finite required.
2. **A polygon near the largest float took time as the square of its vertices**, its edges'
   turns no numbers and so no two found to meet: 23.9 s for 100 000 vertices; one that
   crosses itself was then accepted.
3. **A polygon that does not cross itself was refused** near 10²⁰⁰, where the sweep's heights
   passed the largest float, and near 10⁻¹⁷⁰, where its turns fell to zero.
4. **A blend or a chamfer over a long chain of transforms or composites walked down it** to
   ask whether its operand is an exact distance: 22.2 s for 49 000 of each, a file of 7.7 MB
   (the release profile). A graph keeps the answer for each node as it is added.

For 2 and 3 the sweep divides the lengths it multiplies by powers of two, which rounds
nothing, rather than refusing points past some size: no limit a user must know is added, and
the answers for the sizes parts have are the same, on 59 995 random polygons, for a fifth more
time. An edge whose one component is past 10³⁰⁰ times its other may still be refused, the
lesser taken for zero.

## Amendment (2026-12-29, a spline's knots are clamped, and what meets at a seam)

The review's reading of `stampo-param` found splines taken whose curve is not what the rest of
stampo reads of them (docs/review/code.md, P1 to P7, P9 and P26). A closed profile's ends, a
sweep's law's at a seam, and a law's domain are all read as those of clamped knots, held one
time more than the degree at each end; a curve or a law of other knots was taken, and
evaluated otherwise than read.

1. **A curve's, a curve in space's and a law's knots are clamped**, and none between is held
   more than the degree times: `GraphError::InvalidParameter`, `Requirement::Clamped`. Refused
   with it are an empty domain, whose spline is no number, an end held once too often, which
   leaves its control point off the curve, and a jump. Reading unclamped knots over their
   domain everywhere was weighed and left: such a spline has the same shape on clamped knots,
   which knot insertion gives, and none of the 635 tests, their golden files among them, holds one.
2. **A span's outline ends at its knot**, not at sixteen of its sixteenths added up, which
   passed it by a rounding and folded the outline back: 2995 of 3186 profiles tried on such
   knots were refused as crossing themselves. A closed curve's last point is not compared with
   its first, each being divided by its own weight.
3. **A scroll whose angles come within `SEAM_ANGLE` of a full turn turns one**, 2π added to an
   angle being rounded: of 1000 starts, 142 were refused as past a full turn, and 132 taken as
   short of one, their field zero at a wall inside and their B-rep refused.

## Amendment (2026-12-29, a refusal says what is wrong)

The review's reading of `stampo-param` found refusals that named another fault than the one
there, and lengths taken that a primitive's documentation said it refuses (docs/review/code.md,
P12, P18 to P20 and P22 to P24).

1. **A primitive refuses a length not finite or not above zero by its name**, before it adds a
   node. A box of a negative x or y was made as the box of its size, and a cone of a negative
   height below z = 0. Taking a length by its size was left: a sign lost on the way to a
   primitive is a mistake the user would not see.
2. **A refusal names the fault itself**: a count of 0.5 is not whole, where it was said not to be
   positive; a curve through points names the first point not finite, where it named point 1
   whichever it was, and says two equal points do not go forward, where it said they were not
   finite; a lattice's law too steep is refused for its slope, and one whose bound's steps alone
   left the range of f64 is taken.
3. **A format's version is read as a u64** (`GraphError::UnsupportedFormat`'s `found`), so that
   one past a u32 is another version and not a file that cannot be read.

## Amendment (2026-12-30, a curve's inside by the even-odd rule, and its way where it stands still)

The review's reading of `stampo` found curves whose inside was taken for their outside
(docs/review/code.md, E1, E4 and E5), and paths refused for control points repeated at their
ends (E3 and P8).

1. **A closed curve's inside is the even-odd rule's**, as a polygon's is, in place of the
   pseudo-normal's side. The two normals at a cusp add to none, and where control points
   repeat at a corner the derivative has no normal: a point 1 above a tip was 1 inside. Against
   the even-odd rule on 20 000 chords, on 150 random curves of degree 2 to 25 of each of five
   kinds, the pseudo-normal was wrong at 16 712 of 143 124 points, 15 639 of them about curves
   of size 0.1 at 10⁸, whose turn it takes, and the ray at none. Taking the ray at such corners
   alone, by a bound on the normals, was left: it would keep two ways of telling one thing, and
   a bound to choose.
2. **It costs** 1 to 2 % of an extruded bent curve's time, 28 % of one of 64 straight spans,
   0.121 s for 0.094, and 14 % of a loft's of two such, 0.222 s for 0.195 (release, the least of
   three runs). A point within 10⁻⁶ of a curve, of degree 25 at most,
   takes 140 µs at most, for 122.
3. **A polygon's turn is by its area about its first vertex**: about the origin the rounding of
   a profile of size 0.1 at 10⁸ outgrew its area, and 41 circles of a hundred ran the wrong way.
4. **Where a curve's derivative is zero at a knot its way is that to the first Bézier point
   apart from its own there**, the derivative's limit: a corner's normals, a sweep's tangent and
   a closed path's seam take it. A path so made was refused, `EvalError::NotFinite`, or with
   uneven weights took a rounding for its tangent, its B-rep's volume 0.02 % off; its B-rep is
   now that of the same line on control points apart, within 10⁻¹².
5. **What it changes in an output**: the values and crossings of 21 of 24 graphs are bit for
   bit the same. In M3's bracket, a closing and an opening of a ring, crossings alone change,
   where a sample lies on the surface: by 3.3 × 10⁻⁷ at most, and seven of the bracket's, at
   a circle's seam, name the edge starting there, as a knot's are to be, not the one ending.

## Amendment (2026-12-30, a curve its parameter resolves, and lengths whose squares are floats)

The review's reading of `stampo` found the nearest point of a curve wrong beside its end (E6),
not the first of equal ones (E7), missed where weights lie far apart (E2), and lost where
squares leave the floats' range (E14); and a law whose knots' range does accepted (E17)
(docs/review/code.md).

1. **A span is left out by a point found, not by its control points' distance.** The bound was
   the distance to the spans' last control points, a rounding nearer than the points the curve
   gives there: 5 × 10⁻⁸ from an end every span was left out and the distance infinite. The
   nearest of the ends is now looked at first, and equal ones go to the lesser parameter.
2. **A profile's and a path's curve is refused where neighbouring parameters lie farther apart
   on it than 2⁻²⁴ of its size**, `Requirement::Resolved`, by the bound
   p·(w_max/w_min)·d/h of a span's speed, d the size of its own control points and h its width.
   Finding the nearest point from a span's own ends, as a map now is, was weighed and left: a
   point is named by its parameter everywhere, in tangents, frames, laws and faces, so that
   finding it alone mends nothing. The limit is half an ulp of the `f32` a distance is held in;
   10⁻¹⁰, tried first, refused knots at 10⁷, which are taken since 2026-11-22. Against the same
   curves with tame weights and knots, of 9000 with weights to 10¹⁸ apart or spans to 10⁻¹⁴ wide
   the 3198 taken were within 2.1 × 10⁻¹⁵ of the size, and the 5802 refused off by as much as 0.9;
   the bound is of the worst place of a span, and some 3600 of the refused were within 10⁻¹⁰
   at the 30 points asked of each. Weights 10⁷ apart in a span are taken.
3. **A derivative by an angle or a quotient is worked out without squares** where they leave the
   floats' range. A shape of each of seven kinds made smaller by 2⁻²⁰ to 2⁻³⁰⁰ has the same field
   and slope bit for bit; its slope was no number from about 10⁻⁹⁰ down.
4. **What is past the range is refused, not scaled**: a coordinate past 10¹⁵⁰ where a nearest
   point is asked for, and a sensitivity that is not finite. A graph so large was refused
   already, by its grid's budget. A shape below about 10⁻¹⁵⁰ is not refused, and its values and
   slopes may be wrong; no voxel is so small (ADR-0016), so that only a point's sensitivity and
   faces reach it.
5. **A law's and a curve's knots whose range is no float are refused**, `Requirement::Finite`:
   every parameter's fraction of the way was zero.
6. **It costs nothing measured**: of 24 graphs' values and crossings all are bit for bit the
   same, and eight extrusions and lofts of curves take the same time within the runs' scatter
   (release, three runs each).
