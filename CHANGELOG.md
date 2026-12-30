# Changelog

Each change that breaks a user of stampo, newest first, under the version that carries it
or under Unreleased until a version does (TESTING.md V2). The versions and the milestones
they closed are listed in [ROADMAP.md](ROADMAP.md) §5.

## Unreleased

Refused by a graph, where a wrong distance was given before (ADR-0012): a profile's curve, a
curve in space and a curve on a map whose neighbouring parameters lie farther apart on it than
2⁻²⁴ of its size, as with weights some 10⁷ to 10⁹ apart in a span or a span 10⁻⁹ of the knots wide,
`GraphError::InvalidParameter` with the new `Requirement::Resolved`; and a curve or a law whose
knots' range is past the largest float, with `Requirement::Finite`. `Settings::new` refuses a
voxel below 2⁻¹²⁶ with the new `EvalError::VoxelTooSmall`, `sensitivity` a value or a derivative
that is not finite with `EvalError::NotFinite`, and `curve::nearest`, `curve::nearest_3d`,
`Path::nearest` and `surface::Ruled::nearest` a coordinate past 10¹⁵⁰ with it. The point nearest
one beside a curve's end is that end, where it could be the other at an infinite distance, and
of equal points the first is given. The sensitivity of a shape down to some 10⁻¹³⁰ in size is
its own, where it was refused or no number from some 10⁻⁹⁰.

A closed curve's inside is told by the even-odd rule, as a polygon's is (ADR-0012): the points
past a cusp, past a corner whose control points repeat, and about a profile small beside its
distance from the origin, which were given the wrong sign, are given the right one. A path whose
first or last control points repeat is swept, where it was refused with `EvalError::NotFinite`,
and such a closed path is taken where its legs apart meet smoothly, where it was refused with
`GraphError::InvalidParameter`.

A vulnerability is mended: a graph of a few hundred bytes, a path on the map of a meridian short
beside its distance from the axis, took seconds to evaluate, and more by each such map
(ADR-0012). Such a map is now built in milliseconds. A map whose meridian's weights lie some
10¹⁵⁰ apart is refused with `EvalError::NotConverged` where its m′ could be wrong before;
the other maps' m′ and the points on them change in their last digits, and many refused before,
with a narrow span or far from the axis, are taken.

`primitives::cuboid`, `sphere`, `torus` and `cone` refuse a length not finite or not above zero
with `GraphError::InvalidParameter`, naming it (`size`, `radius`, `major`, `minor`, `height`),
before they add a node: a negative side of a box, height of a cone or `minor` of a torus was
taken (ADR-0012). `GraphError::UnsupportedFormat`'s `found` is a `u64`, where it was a `u32`.
A count of copies between 0 and 1 is refused as `Requirement::Whole`, not `Positive`, and
`Curve::through` and `Curve3d::through` name the first point not finite, and refuse equal points
as `InterpolationError::NotIncreasing`, not `NotFinite`.

`sensitivity` refuses, with `EvalError::NotDifferentiable` naming the scalar, a parameter by
which a number a shape takes has a derivative that is not finite, such as `sqrt(p)` at 0, where
it answered NaN or an infinity (ADR-0055). A formula's derivative is no longer NaN for an operand
the parameter does not reach, for `pow` at a base or an exponent of 0, or for a divisor far from
1 in size, nor that of the wrong operand of a `min` or `max` of which one is no number. A
parameter of −0 is taken as 0, as it is written: a formula that tells the two apart, by `atan2`
or a division, may come to another value (ADR-0014).

A graph no longer takes a curve or a law whose knots are not clamped, held one time more than
the degree at each end and no more than the degree between: `GraphError::InvalidParameter`,
`Requirement::Clamped`, a new variant an exhaustive match must take (ADR-0012). Such a spline
has the same shape on clamped knots, which knot insertion gives. Nor does it take a sweep or a
loft along a path on a map whose ends meet in space, `Requirement::Open` (ADR-0051), whose field
had a wall inside there. A profile is no longer refused as crossing itself for the rounding of
its knots or of its ends' weights, nor a scroll of a full turn for the angle it starts from; one
whose rounded angles came out short of a full turn is now whole.

Reading a graph no longer ends the program, nor takes time out of proportion, on some
numbers near the ends of a float's range or on a blend over a long chain of transforms
(ADR-0012). A curve or a law whose control point's product by its weight is not finite is
refused with `GraphError::InvalidParameter`, naming `points` or `values`, where it was taken
and gave points that are no numbers; so is a profile, naming `profile`, whose curve has such a
point still. A polygon near 10²⁰⁰ or 10⁻¹⁷⁰ is no longer refused as crossing itself.

What only `stampo-brep` and stampo's tests took is no longer the crates' public API
(ADR-0062). It is in `stampo::internal` and `stampo_param::internal`, which are hidden from
the documentation and may change in any version with no line here. No output changes.

- Of `stampo`: `Affine`, `Placements`, `FaceNames`, `copy_angle`, `sin_cos`, the modules
  `sdf`, `sweep` and `vector`, and `curve`'s `orientation` and `signed_distance`. `Search` is
  gone, no search along a curve or a path having a setting.
  `MAX_PLACEMENTS`, `sdf::cylinder` and `sdf::extruded` are gone,
  `EvalError::TooManyPlacements` giving the limit.
- Of `stampo_param`: `crosses` is gone, `Graph::add` refusing a profile that crosses itself;
  `Role`, `Shape`, `Placed`, `Joined`, `Meshed` and `Node::role`, `Interpolation` and
  `interpolate::degree`. `MAX_POINTS` stays at the root alone.
- `stampo::curve`'s `point`, `point_3d`, `tangent` and `tangent_3d` and `law::value` give
  `f64`, where they gave any `Scalar`, a trait no longer public with `scalar::Sens`: a
  call's `::<f64>` is dropped, and an `f32` is rounded from the `f64`.
- `path::Path::nearest` and `surface::Ruled::nearest` take the point alone.

stampo is built on brodo 3.1.1, raised from 1.4.0: a user naming brodo's types with
stampo's (`Sdf`'s `Grid` and `GridMeta`, a `Hermite` set, an error's source) depends on
`brodo = "3.1"` too, whose own breaks its CHANGELOG lists. `EvalError::Analysis` holds
`pentola::error::AnalysisError`, where it held `brodo::error::AnalysisError` (ADR-0060). No
bit of a grid or of Hermite data changes.

The source-node field is gone (ADR-0060): `stampo::evaluate_with_sources`, `Source`,
`Sourced`, the module `stampo::source` and `EvalError::SourcesApart`. The shape deciding a
point is named by `faces_at`, a mesh's faces by `named_mesh`, a crossing's by Hermite data's
groups, each by the path from the root, so a pattern's copies apart; where that shape is
placed, as `Sourced::placement_at` gave it, is no longer given.

Booleans, blends, chamfers, closed voids and mass properties are pentola's (ADR-0060).
`EvalError` has a new variant, `SdfRefused`, and no longer `UnsupportedTile`;
`mass_properties` and `closed_voids` refuse with it an `Sdf` whose metadata was replaced by
one not marked as brodo's SDF convention or not of one voxel size along each axis, and with
`NotFinite` one holding a value not finite. An inertia tensor may change in its last bits;
no bit of a grid or of Hermite data does.

Dual Contouring's mesh and the surface's area are pentola's (ADR-0060). `dual_contouring`'s
vertices, `surface_area`, `facets`, thicknesses, and the grids and Hermite data of offsets,
openings, closings, shells and blends of what is not a plain shape may change in their last
bits, and a few of `dual_contouring`'s quads are split on their other diagonal, so that an
STL of it changes. `surface_area` refuses an `Sdf` changed since it was evaluated as
`mass_properties` does.

Offsets, openings, closings, shells, redistancing and the search for a mesh's nearest point
are pentola's (ADR-0060). A normal of Hermite data, a thickness or a TPMS's sheet may change
in its last bits; where two triangles are as near, a normal, and a thickness taken by it,
may take the other's. The regions `EvalError::OffsetOverBudget` counts may differ.

A crossing's normal is the exact gradient of the surface it lies on, where it was found by
central differences or from a mesh (ADR-0020), which changes an output: the Hermite normals
of thickenings, scrolls, sweeps, lofts, sheets, offsets, openings, closings, shells and
blends of these, a normal of a fillet having lain up to 0.96 rad off. The SDF, and so its
crossings and meshes, changes where a shape is made of such an operand's mesh: a shell,
an offset, an opening, a closing or a blend of a curved solid. Shapes refused with
`EvalError::NoNormal`, whole-number profiles among them, now have Hermite data. An offset
or an opening of a sweep or a loft takes longer.

A TPMS placed by a transform is evaluated, its period and thickness scaled with it, where it
was refused: `EvalError::TransformedSheet` is gone (ADR-0017). A shape turned by a circular pattern has a smaller box, so its
grid may hold fewer leaves of the background's value alone, and its regions count for less
against the budget; no other bit of a grid or of Hermite data changes, and a sensitivity
through a transform may in its last bits.

A graph's instances are walked once (ADR-0017). A B-rep's solids of one shape at one angle, placed by transforms or
linear patterns under a union, are in the order of the union's operands, where they were in
the reverse, so that a STEP file of such a part lists them, and `Brep::face_names` names
them, in another order; their faces and names are the same. Where a graph puts a
part at one place twice, by the parameter and by a number, `sensitivity` answers with a shell
or an offset beside it, which it refused with `GraphError::UnknownNode`, and
with a TPMS beside it, whose value was its body's.

A curve's nearest point is found with none missed (ADR-0012), where one lying between 16
samples of a span was, with no error, at high degrees and uneven weights: the SDF of a curve
profile, a sweep, a loft or a curve in space was wrong there. `stampo::curve::nearest`
and `nearest_3d` no longer take a `Search`, and never give
`EvalError::NotConverged`. The SDF and Hermite data of any shape of a curve may change in
their last bits, and where a point is as near to two places the other may be taken. The
normals of a gyroid, an offset, a shell, an opening or a blend no longer turn with the unit
of length.

So is the point nearest along a path on a map or a ruled surface (ADR-0012), whose SDF was
wrong, its sign among it, where a nearest point lay between samples: a thickening's, and a
sweep's or a loft's along a path on a map. `Path::nearest` and `Ruled::nearest` give an end of
the parameter as itself where it is the nearest, so that crossings and points past a blade's
end are named by its end, `edge t0` or `edge t1`, where they were named a side, and so are 8 of
the 42 faces of a blade's B-rep, in `Brep::face_names` and STEP; and `EvalError::NotConverged` where more than 2²³ pieces may hold the nearest point. A meridian
that all but stands still somewhere is followed, where its points were off by up to 2.7e-3 of
its length, or it was refused with `EvalError::NotConverged`. Values and normals of such shapes
may change in their last bits, and where a point is as near to two places the other may be
taken.

An offset or a closing whose curved face passes through lattice points, as a cylinder of
radius 5 offset by 1 at a voxel of 0.2, is given its Hermite data, where it was refused with
`EvalError::NoNormal` (ADR-0032).

A profile is checked as one thing, a polygon or a curve (ADR-0012). A graph holding one of
these two is no longer read, nor its node added:

- a revolution whose polygon touches the axis at a lone vertex, `GraphError::VertexOnAxis`,
  which only `stampo-brep` refused;
- a profile whose curve crosses itself, `GraphError::CurveCrossing`, which was refused when
  evaluated by `EvalError::Crossing`, now gone.

A revolution's curve may meet the axis along more than one run of its spans, as a polygon
may: `GraphError::ProfileOnAxis` is now for a lone point or a curve all on the axis, and an
earlier stampo reads no such graph. Such a revolution, of either form, has an SDF alone:
`Graph::representation` gives `SdfOnly`, where a polygon's gave a `Brepable` that
`stampo_brep::brep` refused.

A curve profile's distance is taken by its spans, straight ones in closed form. Its values
change by up to 5.7e-10 as measured, and where a sample lies on a corner or a knot of it,
Hermite crossings may be made or gone, the sample now signed as a polygon's is (ADR-0044); a
polygon's bits are kept. A sensitivity past a corner of a curve profile, which was wrong
there, is the distance's.

`stampo::sdf::extrusion` and `sdf::revolution` are gone. `stampo_param::Curve::meets_axis_in_one_run` is `meets_axis_along_spans`, and
`Node::has_brep` is no longer public, `Graph::representation` telling it.

## 0.11.0 (2026-12-23)

A beam lattice is new (ADR-0059), and an exhaustive match must take its variants:
`stampo_param::Node::Lattice`, `Meshed::Lattice` and `Requirement::BoundedSlope`, and
`stampo::EvalError::PlacedLattice` and `LatticePoint`. Nothing made before changes.

`stampo_param::Law::new` is no longer a `const fn`: a law finds its largest value, its sign
and its slope's bound as it is made (`largest` and `is_positive` are new; ADR-0043).

## 0.10.0 (2026-12-20)

The slope of a solid's faces and whether they are seen from a direction are new, adding
without breaking: `stampo::facets`, `area_between` and `Facet` (ADR-0056), and
`stampo::Visibility` (ADR-0057).

`stampo::thickness_field` gives other values (ADR-0025): a voxel at a wall's face, which
no medial ball covered and which read about nothing, reads the wall's thickness, and a
wall's middle reads its thickness rather than up to a voxel less. On the shapes measured,
3 voxels across or more, it reads within 10 % of a wall's thickness, over rather than
under.

## 0.9.0 (2026-12-12)

The project is renamed stampo (ADR-0029), as it was named until 0.2.0: the crates
`stampino`, `stampino-param` and `stampino-brep` are `stampo`, `stampo-param` and
`stampo-brep`, their paths `stampo::`, `stampo_param::` and `stampo_brep::`, and an SDF's
free pairs `stampino.format` and `stampino.graph_hash` are `stampo.format` and
`stampo.graph_hash`. Entries below name the crates by the new name.

A shape's sensitivity to a parameter is new (ADR-0055): `stampo::sensitivity` and
`Sensitivity`, with `Graph::tangents` and `Tangents` in `stampo-param`. `EvalError` has a
new variant, `NotDifferentiable`, which `sensitivity` returns for a part the parameter
reaches and is not carried through: a `match` on `EvalError` without a wildcard arm must
handle it.

`stampo::sensitivity` and `stampo::faces_at` refuse a point with a coordinate that is
not finite, which they answered before, with `EvalError::PointNotFinite`, a new variant
naming the point by its place: a `match` on `EvalError` without a wildcard arm must handle
it.

## 0.8.0 (2026-12-04)

A chamfer is new (ADR-0054): `Node::Chamfer` and `Joined::Chamfer`, with `Chamfer` in
`stampo-param`. A `match` on `Node` or `Joined` without a wildcard arm must handle the new
variant.

A loft is new (ADR-0052): `Node::Loft` and `Shape::Loft`, with `Loft`, `Section` and
`MIN_LOFT_SECTIONS` in `stampo-param`. A `match` on `Node` or `Shape` without a wildcard
arm must handle the new variant, as must one on `GraphError`, which has
`TooFewSections`, on `Requirement`, which has `FromZeroToOne`, `Corresponding` and `Open`,
and on `EvalError`, which has `TurnsApart`.

A sweep is new (ADR-0051): `Node::Sweep` and `Shape::Sweep`, with `Sweep` in
`stampo-param`. A `match` on `Node` or `Shape` without a wildcard arm must handle the new
variant, as must one on `Requirement`, which has `MeetsSmoothly`, `SameAtBothEnds` and
`WholeTurns`.

A curve in space is new (ADR-0050): `Node::Curve3d`, with `Curve3d` in `stampo-param`. A
`match` on `Node` without a wildcard arm must handle the new variant.

`stampo::thin_walls` now takes `(graph, root, settings, min_thickness)` instead of
`(&Sdf, min_thickness)` and measures Euclidean depth `d_QEF(S)` from the solid's
Hermite-QEF surface, eliminating union-seam false positives and the twice-the-band cap
(ADR-0025, ADR-0045). `EvalError::ThicknessPastBand` is removed; a `match` on `EvalError`
naming it must remove that arm.

`stampo::{offset, opening, closing}` and the public `stampo::offset` module are removed
and replaced by `SdfOnly` graph nodes `Node::Offset`, `Node::Opening` and `Node::Closing` in
`stampo-param` (`Role::Meshed`), evaluated via the operand's Hermite-QEF surface
(`d_QEF(S) − r`, ADR-0032, ADR-0045). A `match` on `Node` or `Meshed` without a wildcard arm
must handle the three new variants. `Graph::shells` counts `Offset` (+1), `Opening` (+2) and
`Closing` (+2) with `Shell` against `Shell::MOST_NESTED` (16).

`EvalError` has a new variant, `NoVolume`, which `mass_properties` returns for a solid
holding nothing inside (ADR-0047): a `match` on `EvalError` without a wildcard arm must
take it. `stampo::mass`, `mass_properties` and `MassProperties` are new.

A crossing whose term at the middle of its bracket is flat along its edge, as on two
blocks' shared face inside their union, takes its normal and group at the bracket's
outside end (ADR-0044 item 4): its Hermite normal and group and a named mesh's face there
are the side's, where they were the shared face's. Every other output keeps its bits.

A shape's value exactly zero at a sample is ±ε, `f32`'s least positive value, signed by
its slope along a fixed direction, and a value rounding to zero in `f32` keeps its sign so
(ADR-0044 item 1): the SDF, its mesh, a named mesh's faces and Hermite data change where a
face meets a sample, there signed as the solid lies. A turn whose angle is the `f64`
nearest a multiple of a quarter turn has its sine and cosine 0 and ±1 exactly, in the SDF
and the B-rep alike (item 5), where they were rounded: a copy or a transform turned so
changes in its last bits. `stampo::sin_cos` is new, giving that turn.

Where a sample's value ties between a node's terms, the face named and the normal are the
term's whose slope along a fixed direction decides (ADR-0044 item 2), where they were the
first term's: a named mesh's faces and Hermite data change there. Hermite data refused as
`EvalError::NoNormal` at such a tie is given; its sign is wrong where the SDF's is, until a
sample's sign is decided too (ADR-0044 item 1). Every other output keeps its bits.

A curve's and a law's points cost less to evaluate, every output keeping its bits: no
allocation in de Boor's algorithm, and no error made where none is returned. Hermite data
of a revolved shape's ruled surfaces is the most helped: M1's impeller's at a voxel of
1 mm took 14.4 to 14.8 s in the release profile and takes 12.6 to 12.9 s.

A curve or a law of a degree above `MAX_DEGREE`, which no graph takes, is refused by
`curve::point`, `curve::tangent` and `law::value` as `EvalError::InvalidCurve`, where it
was evaluated. Every other output keeps its bits.

A reader's limit on a list's length is named for what it bounds: `ReadLimits::profile_vertices`
is `ReadLimits::list_entries` and `Limit::ProfileVertices` is `Limit::ListEntries`, holding
a profile's vertices and a curve's or a law's knots, points, weights and values to 100 000
as before. A transform's value not finite is refused naming its part, `scale`, `mirror`,
`axis`, `angle` or `translation`, where every one was named `transform`; and within its
axis, its mirror's normal or its translation, a component naming an unknown scalar is
reported before an earlier component not finite, as a linear pattern's step already was.
Every other refusal is the same.

A node's operands are one list, each with the kind it must make (ADR-0012, amended
2026-11-25): `Node::operand_kind` is removed. `Node::operands` keeps its order, and
`Graph::add` refuses the same operands as before.

What a node does in making a solid is decided once, `Node::role` (ADR-0012, amended
2026-11-25), which changes two outputs. `Graph::representation` refuses a root that makes
no solid, a curve or a parameter among them, as `GraphError::NotASolid`, a new variant,
where it gave a `Brepable` that `brep` refused as `BrepError::Unsupported`.
`FaceNames::names` gives none for a node that is no shape, where it refused a TPMS and a
shell as `EvalError::NotASolid`. Every other output keeps its bits.

The point field leaves out each step whose reach does not hold the point (ADR-0020, amended
2026-11-25), which changes an output: `faces_at` at a point beyond the widened band, where
every part of a union is left out, names the union's first part's face, not the nearest
shape's; two cubes 5.8 and 8.6 mm from a point named the nearer, now the first. Within the
band every output keeps its bits: Hermite data, named meshes and `faces_at` on a mesh.

A crossing's normal for a field found numerically holds each shell in its region at the
crossing (ADR-0036, rewritten 2026-11-23), which changes an output: the Hermite normals of
a shell's outer surface over a thickening or a scroll, which lay up to 0.936 rad off the
solid's, are now the solid's own, bit for bit (`spikes/q25-shell-normal`). Shells over
closed-form and mesh-valued solids, and every graph without a shell, keep their bits.

A shell is its solid within a thousandth of its thickness inside the solid's surface
(ADR-0036, rewritten 2026-11-23), which changes an output: a wall's value within that
layer, 34 voxels among six shells by up to 4.8 × 10⁻⁴ (`spikes/q26-sheet-shell-normal`);
and the Hermite data of a wall about a voxel thick, whose mesh lies more than half its
thickness from the surface, where a sheet's shell was refused as `EvalError::NoNormal` and
outer normals lay off: it is now made, those normals the solid's own.

A thickening's B-rep fits its faces through 29 points across, not 17 (ADR-0030, amended
2026-11-22), which changes an output: every blade's faces move, a skewed blade's onto its
zero set within 10⁻⁴ where they lay up to 5.69 × 10⁻⁴ off, and its STEP bytes change, M1's
impeller's text 1.8 times as large (spikes/quarter-points).

The search along a curve stops within two ulps of the parameter where those are wider than
its tolerance of 10⁻¹⁰ (ADR-0012, amended 2026-11-22), which changes an output:

- A curve whose knots lie at 2¹⁸ and past, where two ulps pass the tolerance, changes its
  SDF within the bound its tests hold (by up to 3 × 10⁻⁸ at shifts of 3 × 10⁵ and 4.5 × 10⁵,
  spikes/q20-curve-knots); one past 2¹⁹ is evaluated where it was refused with
  `EvalError::NotConverged`. Knots nearer zero keep their bits.

A ruled surface's nearest point is narrowed by its squared distance's slope (ADR-0020,
amended 2026-11-22), which changes an output: the Hermite normals of a thickening whose law
varies, by up to 1.2 × 10⁻⁵ rad, now within 10⁻⁶ rad of its field's gradient; the golden
images keep their pixels, and the tests holding a thickening's values within their bounds
pass unchanged.

A graph carries its unit of length (ADR-0019, amended 2026-11-22), which breaks a user:

- `Graph::new` takes a `Unit`, and `Graph` has no `Default`; `Unit` is
  `stampo_param::Unit`, re-exported as `stampo::Unit`, the module `stampo::unit`
  gone, and it gains `Unit::ALL` and `Unit::from_symbol`.
- `Settings::new(voxel_size, band)` and `stampo_brep::brep(&shape)` take no unit, and
  `Settings::unit` is gone: the voxel size is in the graph's unit, and the SDF's `GridMeta`,
  STL and STEP are written from it. Reading STEP still takes the unit its caller asks.
- `Template` has the method `unit`, and `instantiate` refuses a template whose unit is not
  the graph's by `GraphError::UnitMismatch`; a serialization naming a unit not in the set
  is refused by `GraphError::UnknownUnit`: a `match` naming every error needs arms for
  them.
- The canonical format is version 4, writing the unit after the version, `"unit":"mm"`;
  every graph hash changes, and a serialization of version 3 is refused as
  `UnsupportedFormat`. To keep one, insert `"unit":"<symbol>"` after its version, written
  as 4, the symbol the unit its numbers were evaluated in (`um`, `mm`, `cm`, `m`, `in`).

## 0.7.0 (2026-11-21)

M4b names a B-rep's faces as the SDF names them (ADR-0038), which breaks a user:

- `Brep::face_names` and the STEP's `ADVANCED_FACE` names are the SDF's face names,
  `{path}{kind}{node}:{face}` as Hermite data's groups are, in place of
  `n<node>/c<j>/f<k>`: `cylinder#0:side`, `copy 1 of #2/extrusion#0:side 3`. Pieces of one
  face share its name, so a name no longer picks one face: a thickening's 42 faces carry
  four, a scroll's pieces between its laws' knots their side's. A name may hold a space,
  `#`, `/` and `−`, written as an `\X4\` run.
- An instance's path from the root, which every name of its faces carries, is at most
  `stampo::MAX_PATH`, 1024 bytes: Hermite data, a named mesh, `faces_at`,
  `FaceNames` and `brep` refuse a deeper graph by the new `EvalError::PathTooLong`, where
  they named it before; an exhaustive match on `EvalError` must take the new variant. The
  SDF alone, which names nothing, is made as before (ADR-0043).

## 0.6.0 (2026-11-19)

Nothing breaks a user: M4a adds `Curve::through`, `Law::through`, `Interpolation`,
`InterpolationError` and `MAX_POINTS` (ADR-0037), and changes no output.

## 0.5.0 (2026-11-19)

M4 adds the blend (ADR-0035) and the shell (ADR-0036), which break a user:

- `stampo_param::Node` has the variants `Blend` and `Shell`, and `stampo_param` the
  type `BlendOperation`: a `match` naming every kind of node needs an arm for each. A graph
  holding one is not read by an earlier stampo, which refuses its kind by name; the
  format stays 3.
- `stampo_param::GraphError` has the variant `NestedShells`, for a node past 16 shells
  along one path, `Shell::MOST_NESTED`: a `match` naming every error needs an arm for it
  (ADR-0024, amended 2026-11-18).
- A blend's Hermite data names its rolling ball's crossings in a group of the blend's own,
  `blend<node>:fillet` after its path, and a shell's its inner surface's,
  `shell<node>:inner`: group names no earlier stampo gave.

M4's review of the input boundary (ADR-0024, amended 2026-11-17) breaks a user too:

- `stampo::EvalError` has the variant `JoinsOverBudget`, for an evaluation whose joins
  would go over more regions than the budget allows: a `match` naming every error needs an
  arm for it. Such a graph evaluated before, a chain of 10 000 unions of shapes side by side
  in 42 s holding 1.77 GB; it is now refused before anything is allocated.

The review's defect #2 (ADR-0012 and ADR-0016, amended 2026-11-10) breaks a user too:

- A thickening whose law, or a scroll whose scale, has a control value not above zero is
  refused as `GraphError::InvalidParameter` naming `law` or `scale`, with
  `Requirement::Positive`, by `Graph::add` and `read`: such a graph was read before.
- `stampo::EvalError` has the variant `NotFinite`, for a shape's value at a voxel not
  finite: a `match` naming every error needs an arm for it.

The review's defect #1 (ADR-0012, amended 2026-11-12) changes an output: a revolution of a
curve meeting the axis whose knots land the search on a knot of the run, or on a lattice
point on the axis, takes the solid's distance where it took a wrong one or failed with
`EvalError::NoNormal`.

The review's defect #4 (ADR-0012, amended 2026-11-13) changes an output:
`stampo::path::Path::tangent` at a corner of the meridian, from before it or where m′
falls with t, gives the derivative from that side, where it gave a wrong length or the
other span's.

The review's defect #9 (ADR-0020, amended 2026-11-13) changes an output: a blend with a
thickening or a scroll as an operand, and a difference subtracting one, have Hermite data
where they failed with `EvalError::NoNormal`; a numeric shape's normal is the whole field's
central differences, the same bits where nothing joins it.

The review's defect #3 (ADR-0030, amended 2026-11-15) changes an output: a thickening's
B-rep turns its half-tubes in the plane normal to their edge and its ends' half-cylinders in
the plane normal to the ruling. A blade whose ruling leans on S_t, skewed, has its faces
moved by up to 0.37 onto its zero set; one that is not, M1's among them, keeps its shape,
its STEP bytes changed by the rounding of the new frame.

## 0.4.0 (2026-11-09)

brodo is raised from v0.7.0 to 1.0.0, from crates.io (`brodo = "1"`), its release recorded
in ROADMAP.md §1. Every change below breaks a user.

- stampo's public types hold brodo 1's: `Sdf`'s `grid` and `meta`, its `hermite`, and
  the errors `EvalError` carries. A program using stampo builds against brodo 1 too.
- An SDF's metadata states brodo's SDF convention at version 2, `brodo.sdf.version` = `2`,
  in place of `sdf.version` = `1`; the values, the lattice and the transform are the same
  (brodo's `docs/formats.md` §5).
- Hermite data is brodo's version 3: written by `Hermite::entries`, a sign grid and one
  entry of crossings held only on the edges holding one, keys under `brodo.hermite.`, in
  place of version 1's ten grids. `Sdf::hermite_meta` leaves out `brodo.sdf.version`. Its
  crossings are read by `Hermite::crossings` and `HermiteView::crossing`.
- Files written with an earlier stampo, by brodo v0.7.0 or earlier, are not read by brodo
  1: the frozen layout and the cache file at version 1, Hermite data at version 1, and an
  SDF holding `sdf.version`. Such a file is converted by brodo 0.9.0, then by brodo 1.0.0,
  as brodo's CHANGELOG 1.0.0 states.
- `EvalError::HermiteRefused`'s `axis` stays the index 0 to 2 of x to z, taken from brodo's
  `tree::Axis`.

M3 adds the intersection (ADR-0030), the transform and the linear pattern (ADR-0017), which
break a user too:

- `stampo_param::Node` has the variants `Intersection`, `Transform` and
  `LinearPattern`: a `match` naming every kind of node needs an arm for each. A graph holding one is not read by an earlier
  stampo, which refuses its kind by name; the format stays 3.
- `stampo::EvalError` has the variants `TooManyPlacements` and `TransformedSheet`: a
  `match` naming every error needs an arm for each.
- A curve of more than 256 control points is refused by `read` as
  `GraphError::OverLimit` of the new `Limit::CurvePoints` (ADR-0024, M3's review), where
  100 000 were read before; `ReadLimits` has the field `curve_points`, so a `ReadLimits`
  written out whole needs it.
- A revolution's curve may meet the axis along one run of its spans (ADR-0012, amended
  2026-11-09), as `primitives::sphere`'s does: a graph holding one is not read by an
  earlier stampo. `stampo_param::GraphError` has the variant `ProfileOnAxis`, for a curve
  meeting the axis otherwise, a lone point among them, refused before as
  `InvalidParameter { parameter: "profile", requirement: Positive }`; a control point's ρ
  below zero is refused as `InvalidParameter` with `requirement: NonNegative`.
