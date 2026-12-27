# ADR-0020: Hermite data beside the SDF

- **Status**: Amended
- **Date**: 2026-10-22, amended through 2026-12-28

## Context

The owner asked for Hermite data beside the SDF: on the lattice's edges, where the surface
crosses them, with a normal and a group naming the node that makes the surface there.
brodo is making Hermite data a public format with a checking API, apart from `colino`; at the
pinned `rev` its records end at its ADR-0029, so the format is not yet readable here. The
size, about 61 bytes a voxel, is the owner's figure, not measured.

Measured for this record (2026-10-22): evaluation joins unions and pattern copies as grids
(ADR-0016, ADR-0017). A signed distance at any point exists for the shapes rasterized
(cylinder, extrusion, revolution), not for a union or a pattern; ADR-0017 rejected
evaluating beneath a pattern point by point, as a second way of joining (PLANNING.md §2,
item 4). No node turns a shape about any axis but z.

## Decision

The owner's:

- stampo writes brodo's public format and makes none of its own. It reads brodo's documents
  and public API only. This record fixes the design; the implementation waits until brodo
  has accepted and released the format and stampo's pin on brodo is raised.
- The output is optional: `Settings` chooses whether Hermite data is made beside the SDF.
- It is made from the shapes exactly, never through a mesh:
  - Signs at the lattice's vertices, the SDF's samples shifted by −h/2, from φ.
  - Crossings on each edge whose ends differ in sign, found numerically on the edge, φ
    being defined everywhere.
  - Normals at a crossing: the gradient of the term the CSG's min or max chose there, so
    that each side of a corner has its own face's normal.
  - Groups: the node that decides the shape at the point (ARCHITECTURE.md §5.2); a group's name comes from its node.
- Deterministic: the same bytes at any thread count, as the SDF (ADR-0014).
- The unit of length is ADR-0019's.

Open, for the owner to choose (chosen below, 2026-10-22):

**a. A group's grain.** a1. A node. a2. A face of a node: a cylinder's side and two ends, an
extrusion's side per profile edge and two ends, a revolution's surface per profile edge
off the axis; each kind of node then defines how its faces are numbered.

**b. Groups within a template** (ARCHITECTURE.md §4.2). b1. The node the expansion made.
b2. The composite node, as one group. b3. The path, composite then inner node.

**c. Finding a crossing.** c1. Bisection, a count of steps set by the configuration
(CODING.md Rule 16), until the bracket is below the spacing of an f32 at the crossing.
c2. A bracketing method faster than bisection (regula falsi with a correction, or the
like), falling back to bisection, under the same bound and count. The tolerance is the
f32 the format stores, whatever it stores the crossing as.

**d. Pattern copies.** d1. One group for all copies. d2. A group per copy, named by its
node and its angle, as evaluation's instances are (ADR-0017).

**e. How φ is had at any point**, which crossings, normals and groups need.
- e1. A pointwise evaluator of the whole graph beside the grid joins, kept as a second
  mechanism by this record's exception to PLANNING.md §2, item 4.
- e2. Evaluation made pointwise throughout, the grids built from it, the grid joins
  removed: ADR-0016 and ADR-0017 are revised.
- e3. Hermite data made per shape rasterized and joined at unions and patterns, edge by
  edge choosing the operand whose crossing bounds the union; choosing still needs the
  other operands' φ at that point, so it narrows e1 without removing it.

**f. What "consistent with the SDF's signs" means**, signs being taken at vertices and the
SDF at cell centres.
- f1. Both from the same φ, so that they share one zero set: testable exactly.
- f2. A cell whose centre is negative has a negative vertex: false for a shape thinner
  than a cell, so it needs a bound on thickness.
- f3. A definition the owner gives.

**g. Normals.** g1. Each node's gradient written by hand. g2. Forward-mode differentiation
by a dual number implementing `Scalar` (ADR-0015), written in stampo. g3. Finite
differences, their step and error stated. Within one node's corner the gradient is not
unique; under a1 that is left to the node, under a2 each face has its own.

**h. The tests the owner proposed**, and what each needs:
- h1. A cube turned about two axes needs a node turning shapes about any axis, which does
  not exist: such a node made first, or a cube turned about z alone, by extruding a turned
  square, in its place.
- h2. A torus: a revolution's profile is a polygon, so the torus is one of polygonal
  section; its exact reference is the polygon's.
- h3. A comparison with `colino` through STL needs STL output (M1) and `colino` as a
  dev-dependency (CODING.md Rule 20), and ADR-0011's amendment ("stampo does not depend on
  `colino`") to say whether it covers dev-dependencies; or the comparison dropped.
- The others stand: the same bytes at two thread counts, and brodo's format check passing.

**Chosen** by the owner (2026-10-22): a2, a group per face of a node; b3, a group named by
its path, composite then inner node; c1, bisection; d2, a group per pattern copy; e1, a
pointwise evaluator of the whole graph beside the grid joins, an exception to PLANNING.md §2,
item 4, this record states: Hermite data needs φ, its chosen term and its gradient at points
no grid holds; f1, signs and SDF from one φ, sharing its zero set; g2, a dual number
implementing `Scalar`, written in stampo; h1, a cube turned about z alone, by extruding a
turned square; h2, a torus of polygonal section; h3, the comparison with `colino` put off.

## Consequences

Once accepted: `Settings` gains the choice, ARCHITECTURE.md §5 the output, and ROADMAP.md a
milestone item for after brodo's release; option e decides whether ADR-0016 and ADR-0017
change.

## Amendment (2026-10-26, the first unit)

brodo released the format in its v0.4.0, and stampino is pinned at its v0.5.0. The owner
chose to build the output in four units: H1, φ at any point and a dual number; H2, Hermite
data for the cylinder, a polygon's extrusion and revolution, and the joins; H3, curve
profiles; H4, thickenings and scrolls. Until a unit covers a node, Hermite data asked of
it is refused by a typed error naming it (CODING.md Rule 21). H1 made each shape's field one
function that rasterizing and the pointwise evaluator share, so that the exception above
adds a walk and its joins, not a second field per shape; both are built for the tests
until H2 writes the data.

Measured for H2 (2026-10-26), h = 0.25, signs at corners by φ, crossings by bisection
until the bracket is below the f32 spacing of its fraction (at most 75 steps), normals the
dual number's gradient at the bracket's midpoint:

- A cube 4 wide, its faces on lattice planes: 1350 crossings, no NaN or zero gradient,
  worst angle to the face's normal 0.
- The same turned by 0.3 rad about z: 1722 crossings, worst 1.5 × 10⁻⁸ rad.
- A revolution of a 16-gon of radius 1 at ρ = 3: 2536 crossings; 90 at the section's
  vertices, π/16 from either face, within the vertex's normals; 4 reversed, at its inner
  vertex, whose z is 1.2 × 10⁻¹⁶ by the rounding of sin π, the crossings within 2 × 10⁻¹⁶ of
  it.

A polygon's distance is the square root of the least squared distance, so within rounding
of the surface its gradient points where the rounding does. How H2 takes a normal there is
the owner's to decide. The stored signs of tiles and the background matched φ at every
corner of the three; brodo's `Hermite::new` accepted a set on a stampino SDF's topology,
67.3 bytes a leaf voxel, against the 61 the owner estimated.

## Amendment (2026-10-26, the second unit)

The owner's choices for H2:

- A normal is the dual number's gradient; where it is not of unit length within brodo's
  10⁻⁶ or points against the edge's change of sign, the deciding face's own outward
  normal, at a polygon's vertex the sum of its two edges' made a unit; where neither
  points the right way, an error naming the node, the point and the axis. Not taken: a
  polygon's distance made smooth through its surface, which would change ADR-0016's field,
  and differences off the surface, which g3 was.
- A face is a cylinder's `side`, `bottom` or `top`; an extrusion's `side k`, from vertex k,
  or its `bottom` or `top`; a revolution's `edge k`, off the axis; the side where the
  distances in the plane and along z are equal, the first edge where two are as near.
- A group is named by its path, `<template><node>/` for a composite and `copy k of
  <node>/` for a pattern's copy, then `<kind><node>:<face>`, nodes as the graph numbers
  them; a shape reached by several paths takes the first a depth-first walk finds; groups
  are numbered from 1 in the order of their shapes' steps and faces, those crossed only.
- `Settings::with_hermite(max_steps)` asks for the data, 160 steps by default, zero
  refused; the `Sdf` holds it; the user writes it.
- Signs inside where φ < 0; a crossing bisected until its bracket is below an `f32`'s
  spacing at its fraction; made serially.
- TESTING.md T12 is met by reading the set written back through brodo's reader and checking
  its values by `docs/formats.md` §4's definitions; brodo's own reader holds the bytes.

Measured once made (2026-10-26), h = 0.25: the set of every graph the tests make is
accepted by brodo; a cube turned by 0.3 rad crosses within 10⁻⁶ of where its edges leave its
slabs, its normals and groups its faces' away from its edges; a revolved 16-gon crosses its
z edges within 10⁻⁶, the face's own normal taken at its inner vertex; the SDF is the same
bytes with Hermite data asked for and without, and the set's bytes the same at one thread
and four.

## Amendment (2026-10-26, the third unit)

Measured for H3 (2026-10-26), a circle of radius 2 crossed by 30 lattice lines exactly
where they meet it: the direction from the curve's nearest point to the point, which the
dual number through the moving nearest point gives, was a right angle off at every one,
the search finding that point only within its tolerance, up to 1.3 × 10⁻⁹ along the curve,
farther than the crossing lies from the curve; the curve's normal from its tangent there
was within 1.5 × 10⁻⁸ rad. The owner chose that a closed curve's distance takes as its
gradient in the plane the curve's outward normal at its nearest point, the pseudo-normal
made a unit at a corner, joined with the axial term by the dual number; and that a curve
profile's faces are its knot spans of positive length, numbered from 0 in the knots'
order, as a polygon's edges are.

Measured once made (2026-10-26), h = 0.25: an extruded circle crosses its x and y edges
within 10⁻⁶ of where they meet it, its normals radial and its groups its quarters; a
revolved circle, a torus, crosses its z edges within 10⁻⁶ and has the torus's normal at
every crossing; a square as a closed polyline gives the crossings, normals and faces the
same square as a polygon does, anticlockwise and clockwise.

## Amendment (2026-10-27, the fourth unit)

Measured for H4 (2026-10-26), central differences of a thickening's and a scroll's fields
at their crossings, against closed-form references where those are smooth: a plate
thickened evenly erred by 2.7 × 10⁻⁶, 3.0 × 10⁻⁸ and 0 rad at steps of 10⁻², 10⁻³ and 10⁻⁴
of a voxel, a scroll of a growing circle by 1.1 × 10⁻⁴, 1.0 × 10⁻⁵ and 1.0 × 10⁻⁶; at 10⁻⁴
one normal of the plate pointed against its edge's change of sign. No tile's or background's
stored sign differed from φ at a corner, on these and on a blade thickened unevenly. The owner
chose, for these two fields alone, the gradient by the deciding shape's central differences
of 10⁻³ of a voxel, then 10⁻² where that points the wrong way, then `EvalError::NoNormal`: the
exception to g2 that g3 was (until Q49's amendment of 2026-12-28). Not taken: the gradient in closed form, d's by its nearest point
and τ′(t*)/2 ∇t* by that point's implicit derivative, which needs the paths' second
derivatives, left for a user who needs it. A thickening's faces are its surface's two sides,
by S_s × S_t, and its four edges; a scroll's its profile's, as an extrusion's sides, and its
start and end. With every node covered, `EvalError::HermiteUnsupported` and the refusal
before rasterizing were removed; the first SDF-only node, in M3, adds what it needs.

Found once made: a field changing faster than the distance has a gradient longer than 1, so
brodo's tolerance on a normal's length, which the dual number's gradient is held to, refused
every central difference; their direction alone is checked, then made a unit. Measured once
made (2026-10-27): the plate's normals are its grown rectangle's within 10⁻⁴ rad where that is
smooth, and its groups its sides and edges; the scroll's normals its closed form's, its groups
its four sides, its start and its end; the uneven blade's normals depart from the direction to
its surface's nearest point, by the thickness's change.

## Amendment (2026-10-28, a set's metadata of its own)

brodo v0.6.0 refuses Hermite entries whose metadata states the SDF convention,
`HermiteError::ClaimsSdf`, and gives a set made from a mesh metadata of its own, named
`hermite`, without `sdf.version` (its CHANGELOG 0.6.0, Breaking, and `docs/formats.md`
§4.1, read 2026-10-28: **verified**). stampino's documentation told a user to write the set
with the SDF's `meta`, and its test doing so failed on v0.6.0 (measured 2026-10-28). The
owner decided that stampino makes that metadata: `Sdf::hermite_meta`, the SDF's, named
`hermite`, `sdf.version` removed, its lattice, unit and other free pairs the SDF's, so that
the set's grids agree with the SDF's and carry its graph's hash. Not taken: leaving it to
the user, which repeats brodo's rule in every caller. A method derived from `meta`, not a
field, so that the two cannot disagree. Every set the Hermite tests make is now written with
it and found by v0.6.0's reader, which checks a set whole, its fields as many leaves and
tiles as its signs and no node reached twice (§4.2, rules 3 and 11): stampino makes all ten
fields on one topology cloned from the SDF's, and brodo's writer shares no node (its
CHANGELOG 0.6.0), so a break of stampino's code that the reader alone would catch is not
known.

## Amendment (2026-11-07, a TPMS sheet)

The first SDF-only node, the TPMS (ADR-0033), had its Hermite data refused until a unit of
its own. Planned and approved by the human (2026-11-07):

- **φ at any point** is the sheet's as evaluated: the mesh its voxels were valued from is
  kept from evaluation where Hermite data is asked for, and the evaluator takes the larger
  of the solid and the distance to that mesh less T/2, out to the same reach. Every leaf
  voxel's value matched the grid's, bit for bit, for the three surfaces in a cube, a
  pattern of three copies and a union with a cylinder (measured 2026-11-07).
- **A face per side**: `side +` where f ≥ 0, `side −` where f < 0, the kind `tpms`, as a
  thickening's sides are.
- **The normal.** The plan had the surface's own normal, ∇f made a unit, at the mesh's
  point nearest the crossing, turned towards it, within 0.01 rad of the surface's at the
  crossing's foot. That bound was measured against the wrong point: the normal at the
  mesh's nearest point against the normal at that point's own projection onto the surface,
  not at the crossing's foot. Against the crossing's foot, at a voxel of 0.5 mm in a cube of
  10 mm, it was off by 0.0147 rad on average and 0.0517 at worst for the gyroid of period
  10 mm and 1 mm thick, 0.0090 and 0.0512 for Schwarz P, 0.0294 and 0.0655 for the diamond,
  and 0.0086 and 0.0348 for Schwarz P of 20 mm and 4 mm; the direction from the mesh's
  nearest point, the field's own gradient as evaluated, by 0.0727 and 0.2257, 0.0515 and
  0.1721, 0.1133 and 0.2417, and 0.0266 and 0.0783 (measured 2026-11-07). Asked what was
  right, the human chose the sheet's gradient as defined, the distance to the surface less
  T/2: the unit direction to the crossing from the surface's nearest point, found from the
  mesh's nearest point by projecting onto f = 0 along ∇f and moving half the way along it
  towards the point whose normal passes through the crossing, until a move is below 10⁻¹²
  of the period, within 200 moves. The direction from the mesh's nearest point is the
  fallback, as a face's own normal is; then `EvalError::NoNormal`. Not taken: a tolerance
  of 0.08 rad on the normal at the mesh's point, a bound set by the mesh, not by what the
  normal is. The crossings' places stay φ's as evaluated, so that the signs and the SDF
  share one zero set (f1).
- **The check** does not repeat the search: the line back along each normal from its
  crossing meets the surface, found by Newton's method along that line, at a point whose
  own normal is the crossing's within 10⁻⁶ rad. Measured, every crossing the sheet decides
  was checked, none falling back, and the worst was 4.5 × 10⁻⁸ rad, the f32 components'
  rounding (2026-11-07). An angle taken as the arccosine of a dot product read 2.7 × 10⁻⁴
  there, an f32 normal's length differing from 1; the test takes the arctangent of the cross
  and dot products.

## Amendment (2026-11-08, brodo 1.0.0's format)

brodo 1.0.0 holds a set's crossings only on the edges holding one, built leaf by leaf by
`Crossings::builder`, its dense fields and `NO_CROSSING` gone, and writes a set at version
3, a sign grid and one entry of bytes, its keys `brodo.hermite.*`; it reads no earlier
version. What a set holds, its signs, fractions, normals and groups, and the rules a reader
checks are version 1's, renumbered (its CHANGELOG 0.9.0 and 1.0.0, and `docs/formats.md` §4
at v0.7.0 and v1.0.0, compared 2026-11-08: **verified**). The owner decided to raise brodo
to 1.0.0 (2026-11-08). stampino gives each leaf's crossings to the builder in leaf number
order, places ascending on each axis, a leaf with none given none, and makes nothing else
differently. Measured on a copy (2026-11-08): the SDFs, tiles, signs, crossings and group
names of M1's impeller with Hermite data and without, its volute, a gyroid and a Schwarz P
sheet with it, and a cylinder with it, 20268, 798, 450 and 8574 crossings, with their STL
and thin walls, written out as bits before the change and after, are the same bytes, and
the golden images keep their pixels.

## Amendment (2026-11-13, the review's defect #9)

The review of 2026-11-09 found a blend of a thickening or a scroll failing with
`EvalError::NoNormal` at its fillet: the dual number's gradient of such an operand is not
finite, and the fillet had no central differences. Measured (2026-11-13), a hard difference
subtracting a thickening failed the same way at the thickening: the deciding shape's own
differences point out of the shape, against the edge's change of sign. The central
differences are now the whole field φ's, at a numeric shape's crossing and at a fillet whose
gradient is not finite, the steps and the fallback to `EvalError::NoNormal` unchanged; φ
turns them as the tree's joins do. The owner approved the plan (2026-11-13). Measured: a
beam and a thickened plate, joined three ways, have every crossing a normal, within
2.3 × 10⁻⁶ rad of the closed form's; the normals of a plate, a blade, a plate less a box and a
scroll, 4882 crossings, are the same bits as before. Not changed: a tie of a blend's operands
at its radius, where 0 · NaN makes the gradient not finite, falls back to the face's normal
and is not a fillet; no test reaches it.

## Amendment (2026-11-22, Q21: a blend's operands tied at its radius)

The whole review's second listed item, by a spike,
[spikes/q21-blend-tie](../../spikes/q21-blend-tie/REPORT.md), its rule set before measuring:
none reached closes the item; reached with normals within 10⁻⁵ of the closed form's adds a
test; past it, a fix. A copy logging each crossing found the tie reached by an ordinary
input: a beam whose faces lie on lattice planes, blended with a thickened plate found
numerically, puts the beam at the radius exactly on lattice edges, 14 to 160 crossings a
case, each gradient not finite. There the normal written lies up to 5.6 × 10⁻⁴ rad from the
closed form's by steps of 10⁻⁷, which the first run set against the plate's untied
crossings where the closed form is smooth, 4.2 × 10⁻⁵ rad, and read as a fix due. A second
run, logging each normal's path, found that reading wrong: a tied crossing the plate decides
takes the field's central differences, as its untied crossings do, its gradient and face
normal both none, so the 0 · NaN changes nothing; one the beam decides takes the beam's face
normal, within 10⁻⁷ rad; and the plate's untied crossings, by the same measure at every
point, lie up to 3.5 × 10⁻⁴ rad off. No defect of the tie is found; the owner closed the
item (2026-11-22). What remains, as read and not measured, is the central differences'
error, of the order of their step, near a point where the field is once differentiable and
not twice, a fillet's edge or a tie, which goes with the review's item on a thickening's
law.

## Amendment (2026-11-22, Q23: a thickening whose law varies)

The whole review's item on a thickening's law, recorded on 2026-11-13 as 1325 of 17852
crossings with a gradient past 2, its shape not kept, by a spike,
[spikes/q23-thickening-law](../../spikes/q23-thickening-law/REPORT.md), its rule set before
measuring. On hermite.rs's blade, twisted at k 0.3 and 1, its law constant, linear or bent,
at voxels of 0.5 and 0.25, against the field's definition worked out apart from stampino's
search: no voxel missed or of the wrong sign, every crossing on the definition's zero within
5.5 × 10⁻⁸, and no gradient past 2, the record not reproduced. A varying law's normals,
where the definition's field is smooth, lie up to 1.9 × 10⁻⁵ rad from its gradient, a
constant law's within 4.0 × 10⁻⁷ rad: past ten times, so by the rule a fix follows, planned
as a unit of its own, its cause measured first, not read. Measured the same day: the
normal, the field's central differences of 10⁻³ of a voxel, errs more as their step
shrinks, five to seven times at 10⁻⁴, and the nearest point's t*, found by golden-section
search on a squared distance flat at its least, scatters by up to 6.5 × 10⁻⁹ from the
reference's, which times the law's slope over the step accounts for the error: the cause is
t*'s precision.

The owner chose to narrow t* by the squared distance's slope (2026-11-22), the ruled
surface's search alone; a scroll's curve search is left as it was, no test reaching it.
Built, the first prototype halved the error and stopped there: measured again with the
reference narrowed the same way, its own t* having been as imprecise, the worst normals lay
where t* was exact, and the error still grew as the central differences' step shrank. The
cause was the prototype's guard, which kept a narrowed t* only when its squared distance was
no larger: at a flat minimum the rounding refused it about half the time. Kept unless larger
by more than a thousand times a float's precision, the varying laws' normals lie within
8.2 × 10⁻⁷ rad, a constant law's within 4.0 × 10⁻⁷ rad, on every case of Q23, every voxel
checked and crossing as before; the suite passes unchanged.

## Amendment (2026-11-25, Q28: each step's reach)

The point field walked every step for each point, so that each point's work grew with the
shapes' number: a row of 10 000 cubes' named mesh took 1248.848 s, a row of 1000 about
42 s, by Q28's spike ([spikes/q28-point-boxes](../../spikes/q28-point-boxes/REPORT.md)),
placed by a profile. The owner chose its R1 (2026-11-25): each step has a reach, a box
outside which its value is at least the widened band, and a point is taken from the root
down, each step left out whose reach does not hold it, +∞ standing for its value
(ARCHITECTURE.md §5.4). Nested unions are opened into one list, each part once, at most four
times as many parts as steps in all, and a union's parts are found by a box tree of their
reaches. The lists a walk uses are a caller's, one a leaf's run of points, not a thread's.

Within the band a point's value and the step deciding it are every step's, bit for bit,
which the grids and Hermite data take; beyond it the value lies beyond on the same side,
and the step deciding it is the first part's where every part is left out, whose face
`faces_at` names there, the owner choosing it over every step's (2026-11-25). Measured on
2026-11-25 by the spike's program against `HEAD`'s, in turn in one run (`out/acceptance.sh`,
not kept): the eighteen fixtures' Hermite data and named meshes the same bits; a row of
1000 0.835 to 0.849 s against 41.528 to 42.865 s, the same 0.12 GB held; a row of 10 000
9.853 s; M1's impeller's Hermite data a median of 26.383 s of five against 30.013 s. A
graph of 100 000 nodes, a chain of unions, is evaluated and named in 14.340 s against
14.452 s, holding 0.14 GB against 0.12 GB.

## Amendment (2026-12-28, Q49 and Q48: one way to find a crossing's normal)

The rework's register (R6) found a crossing's normal tried four ways in turn: the gradient, the
face's normal, differences of a thousandth of a voxel, then of a hundredth; a shell's inner
normal and a TPMS's fell back to a mesh's direction. A spike,
[spikes/r6-normals](../../spikes/r6-normals/REPORT.md), measured that (A) against the exact
gradient of the deciding term everywhere (B), and against B with one difference kept and no
feet searched (C). Today's were found wrong on ordinary shapes: of M4's housing's 540 fillet
crossings at a voxel of 1, 476 were turned by B, by up to 9.6e-1 rad, and B's lay within 4.1e-8
rad of a reference worked out apart. Whole-number profiles were refused with
`EvalError::NoNormal`: of 200 polygons at a voxel of 0.5, 18 extruded and 66 turned. B refused
none, nor of 200 others.

By the rule set before measuring, B was not chosen, nor C. B failed four of its six
conditions: 6 of 16504 smooth crossings on offsets and shells lay past 1e-6 rad, and 28 at an
edge, where A had 4839 and 125; the SDF's bits changed where a shape is made from its operand's
mesh, which any right normal does; and an offset of a sweep took 2.398 times as long, against
1.1. The rule fell back to B with its feet as they were, at most 1.032 times as long, which left
2573 smooth crossings past 1e-6 rad on 17 shapes where B left 2 and A 3101.

The owner chose B with these figures shown (2026-12-28), accepting its time and the change of
the SDF, to be built as R6's unit, its plan approved first:

1. **A crossing's normal is the exact gradient of the term that decides it**, a thickening's, a
   sweep's, a loft's and a scroll's among them, in place of the differences.
2. **An offset's, a shell's and a sheet's is taken at the crossing's foot** on its operand,
   found by a projected, accelerated search.
3. **Where it points against the edge's change of sign**, the term at either end of the
   crossing's own bracket is taken, the end outside first; failing that, the component along the
   edge is set to zero. This answers Q48.
4. **A foot on an edge of the operand keeps the mesh's direction**, as it was: a search for such
   feet gained little.

Not settled by it: the search's limits on its turns to and fro and on the angle that counts as
one are fitted to the spike's shapes and unconfirmed where smaller; the offsets' few misses, up
to 8.6e-2 rad, were not all traced; and openings and closings were not judged at a voxel of 0.5.

What it changes in an output once built: normals of most shapes with a sweep, a loft, a blade, a
sheet, an offset or a shell, and the SDF's bits of shells, offsets and blends of curved operands
and of M4's housing. One test, `a_scroll_has_its_sides_and_ends`, expects the mean of two faces'
normals at a point on both, where B gives one face's.

### As built (R6)

Built as decided, with three things its prototype showed that the spike had not:

- **Feet through two meshes.** The spike judged no shell of an offset, nor an opening or a
  closing, each a mesh made of a mesh: B found their feet on the first mesh's own values, not
  its solid's surface, and every normal was off, by up to 0.21 rad on a torus. The foot is
  found on the solid through two meshes, and past two is the mesh's direction: each level more
  took about 8 times as long, an offset four deep on a torus 15 s.
- **A blend's redistanced operand** never had its foot sought by B, the step deciding there
  being its solid's: a fillet on a lofted cone lay up to 0.038 rad off its closed form, now
  within 1e-6.
- **A distance's gradient within rounding of its face** may point the wrong way: 2 of the
  crossings of 120 whole-number shapes had their normal reversed by B, on an edge tangent to a
  turned face. The face's own normal is taken where the two disagree. None of 8000 more was
  then refused or wrong where one face passes.

Where a crossing lies off a sheet by its mesh's error and the edge grazes the surface, the
surface's normal points against the edge, which brodo refuses; item 3 takes out its component
along the edge, 3 crossings of a gyroid of period 10.37 being 0.0123 rad off by it.
