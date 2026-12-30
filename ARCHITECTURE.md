# Architecture

The design as it is now. Why each part is this shape is in [docs/adr/](docs/adr/README.md);
a change to it goes through an ADR first (PLANNING.md §2).

## 1. Purpose and scope

stampo is a general-purpose shape engine in pure Rust, a kernel of the kind PicoGK is
(ADR-0011). It evaluates a parametric **shape graph** into an SDF for analysis and into
data for making the part: a mesh, and a B-rep.

- It is a library. Shapes are written in code and looked at in outside tools, through the
  files stampo and brodo write (§5.3); there is no viewer and no editing GUI.
- It knows no device. How a device's shape follows from its specification (an impeller's,
  a pump's) is the user's, written as a template of generic nodes (§4.2).
- It knows nothing of who uses it, and depends on no integration platform. A user who wants
  stampo as the engine of one writes the adapter, on stampo's public API only.

**Not in scope**

| What | Whose |
| :--- | :--- |
| Device-specific design procedures and rules of thumb | the user's |
| A making process's rules and thresholds (a draft angle, a minimum wall, an overhang allowed), and judging whether a shape can be made | the user's: stampo measures the shape's geometry (§5.1, ADR-0011) |
| Importing external meshes, and converting them to SDFs | `colino` (§2, ADR-0011) |
| The sparse volume data structure itself | brodo (§2) |
| Numerical analysis | the user's |
| Device-specific nodes (an "impeller" node) | never: a template instead (§4.2) |
| SDF or mesh back to B-rep | never |
| An editing GUI | never |

## 2. Crates, layers and dependencies

| Crate | Contents | May depend on |
| :--- | :--- | :--- |
| `stampo-param` | Shape graphs: node definitions, canonicalization and serialization, representability flags, templates (§4) | nothing but `serde`, `serde_json`, `sha2` and `thiserror` |
| `stampo` | Evaluating shape graphs: SDFs, Booleans, meshing, geometric measurements for making (§5) | `stampo-param`, `brodo`, `pentola`, `colino`, `rayon` and `thiserror` |
| `stampo-brep` | Shape graph → B-rep → STEP, and STEP → its triangulation grouped by face (§6) | `stampo-param`, `stampo`, whose evaluators give the shapes' points, arris (ADR-0030) and `thiserror`; OpenCASCADE run as a program, not linked |

A crate's public API is what its documentation lists. What a crate above it takes and a user
does not is in its module `internal`, or is a method hidden from the documentation
(`Node::role`, `Curve::rows`, `nearest_by`), and may change in any version (ADR-0062).
`brodo` and `arris` are given again by `stampo` and `stampo-brep`, since their types are in
what those return.

The dependency order between crates is CODING.md Rule 11, listed in
`scripts/audit/project.py`.

**The one other project of the owner's that the repository names** (AGENTS.md S2) is
brodo, a dependency from crates.io as [CODING.md](CODING.md) Rule 13 has it, its release
recorded in ROADMAP.md §1, with its crates and tools:

| From brodo | Used for |
| :--- | :--- |
| `brodo` | the sparse volume: `Topology`, `Field`, `Grid`; `GridView` and its file format; cross-section PNG output, in tests only: stampo's build leaves brodo's default features (PNG, VTK) out |
| `pentola` | Booleans, blends and chamfers of grids, closed voids, mass properties, Dual Contouring's mesh and its area, the grids of offsets and shells, and the search for a mesh's nearest point (§5.1, ADR-0060, ADR-0048, ADR-0047, ADR-0049) |
| `colino` | importing external meshes and converting them to SDFs (the user's, not stampo's); in stampo's build for the mesh `pentola`'s search is made over, its mesh readers left out |

## 3. Repository layout

```
./
├── AGENTS.md, ARCHITECTURE.md, ROADMAP.md, CHANGELOG.md, README.md, PROVENANCE.md,
│   SECURITY.md
├── PLANNING.md, CODING.md, TESTING.md, AUDITING.md
├── LICENSE-MIT, LICENSE-APACHE
├── Cargo.toml, Cargo.lock, rust-toolchain.toml, clippy.toml, rustfmt.toml,
│   deny.toml, .betterleaks.toml
├── .claude/settings.json        # Claude Code: the guard hooks
├── .agents/hooks.json           # Antigravity: the guard hooks
├── docs/adr/                    # decision records
├── scripts/audit/               # the audit, and project.py, its settings
├── scripts/hooks/               # git, Claude Code and Antigravity hooks
├── crates/                      # every workspace member but xtask
│   └── */tests/golden/          # accepted cross-section images (TESTING.md §1)
├── xtask/                       # project tooling, when there is any
├── spikes/                      # throwaway prototypes, never in the build
├── fuzz/                        # cargo-fuzz targets, outside the workspace (ADR-0006)
├── target/, out/                # build and run output, git-ignored
```

## 4. Shape graphs (`stampo-param`)

### 4.1 Nodes

A shape is a declarative graph of nodes, all of them generic (ADR-0012).

| Kind | Examples |
| :--- | :--- |
| Scalars and parameters | design variables, constants, expressions in a small language: arithmetic and basic functions (ADR-0027) |
| Curves | B-splines, Béziers, arcs, polylines |
| Distributions (laws) | a value along a curve's parameter: thickness, angle |
| Frames and maps | cylindrical coordinates, the conformal map from meridional coordinates (m', θ) to 3D, curves carried by it into space |
| Surfaces | the ruled surface between two paths |
| Solids | cylinders, thickening a surface, solids of revolution, extrusions, scrolls (a plane profile swept about z), sweeps (a plane profile along a path), lofts (plane sections blended along a path), CSG, transforms |
| Patterns | circular (blade count), linear |
| SDF-only | TPMS, beam lattices, blends, chamfers, shells |

The kinds not built yet are ROADMAP.md §2's.

What a node does in making a solid is decided once, by `Node::role`: a shape (a cylinder,
an extrusion, a revolution, a thickening, a scroll), its parts placed and united (a union,
the two patterns, a transform, a composite), two parts joined by an operation (a
difference, an intersection, a blend, a chamfer), a solid made from its operand's grid and mesh (a
TPMS, a shell; a beam lattice, from its operand's grid alone), or no solid, with what it makes instead. Every walk of a graph's solids,
evaluation's and the B-rep's, takes its cases from it, and `Node::kind` and
`Node::has_brep` are read from it (ADR-0012).

The node kinds are one closed `enum Node`, so that a new kind breaks every `match` that
does not handle it (CODING.md Rule 7). A `Graph` holds its nodes in one `Vec`, appended
only, each named by a `NodeId(u32)`, its place in that `Vec`; a node refers only to nodes
added before it. A graph is so acyclic by construction, and the order of its ids is a
topological order, walked without recursion (CODING.md Rule 15). A node is checked when it
is added, and a lookup by an id the graph does not hold is an error, not an index
(ADR-0012).

Each node makes one kind of thing (`Kind`): a solid, with a signed distance, a plane
curve, a law, a map, a path (a curve in space), or a surface; `Graph::add` refuses an operand of a kind its node does not take
(`GraphError::WrongKind`). A curve (`Curve`) is a plane NURBS, and a curve in space (`Curve3d`, producing `Kind::Path`, ADR-0050) is a 3D NURBS: a degree, knots, control points and their
weights, checked when added (degree from 1 to 25, as many knots as points and degree plus
one, knots finite and never decreasing over a domain of some length, held one time more than
the degree at each end and no more than the degree between (`Requirement::Clamped`), so that a
spline runs from its first control point to its last and does not jump, weights finite and
positive). Weights make conics exact; `Curve::circle`, `Curve::polyline` and `Curve3d::polyline` build the
usual ones, and `Curve::through` and `Curve3d::through` the cubic through points at their chord lengths,
summed and divided by their total (ADR-0037, ADR-0050). A law is a scalar NURBS of its parameter, checked as a curve is, its values
in place of points; `Law::linear` and `Law::constant` build the usual ones, on 0 to 1,
`Law::through` the cubic through values at their abscissae, on the first to the last (ADR-0037), and
`stampo::law::value` evaluates one by the same de Boor's algorithm.
`stampo_param::Interpolation` is the cubic B-spline through points at given parameters,
from 2 to 256 of them (`MAX_POINTS`), each above the one before, of degree n − 1 below
four, its knots their averages, its system solved by Gauss–Jordan elimination with partial
pivoting, recorded once and replayed on each set of points (ADR-0037). A meridional map
(`MeridionalMap`) refers to a curve in the (ρ, z) half-plane, its meridian, every control
point's ρ above zero (`GraphError::InvalidParameter` otherwise), and maps (m′, θ) to the
meridian's point at m′ turned by θ about z, where dm′ = dm/ρ from the meridian's start: it
keeps angles, since ds² = dm² + ρ²dθ² = ρ²(dm′² + dθ²). `stampo::map::Meridional` reads
each span in Bernstein form, each half of it by the parameter's distance from its own knot,
its points taken from the control point nearest to the axis, so that neither distance from the
axis nor weights far apart cost it digits. It integrates m′ over each half cut into 16 pieces,
by Gauss–Legendre quadrature of 8 points, each interval halved until its halves agree with it
within 10⁻¹⁴ of its piece's m′ or what the rates' rounding moves it, and, beside a knot, until
the first control point's term makes half of the weight there, past which no step of the curve
lies nearer to the knot; 1024 intervals at most a piece, `EvalError::NotConverged` past them.
It keeps those intervals, over any part of which the rule holds, and m′ at their ends. It
inverts m′ by Newton's method kept in a bracket at each one's 16 Chebyshev nodes, once, and
between them by the Chebyshev interpolant through them, an interval halved where that gives m′
back off by more than 10⁻¹⁴ of the whole, the parameter's rounding and the integral's own, into
256 at most, `EvalError::NotConverged` past them. A path
(`OnMap` or `Curve3d`) is a curve in space: `OnMap` takes a map, then a plane curve it reads as (m′, θ), and carries the curve into
space; `Curve3d` is a 3D NURBS directly in space (ADR-0050). `stampo::path::Path` gives either's points, its point nearest a given one (a `Curve3d`'s as `curve::nearest` finds a plane curve's; an `OnMap`'s, no polynomial's quotient, by `along`'s bounds, below), whether it closes (a `Curve3d` whose ends meet; an `OnMap` never) and one-sided derivative: for `OnMap`, by the chain rule through
du/dm′ = ρ/|C′|, from the meridian's span on that side of t, the
other where m′ falls with t; for `Curve3d`, by `stampo::curve::point_3d` and `tangent_3d` (de Boor's algorithm on 4D homogeneous points, with `nearest_3d` finding its nearest point as `nearest` does). A ruled surface (`Ruled`) spans two paths,
(1 − s)·A(t) + s·B(t) with s and t in [0, 1]; `stampo::surface::Ruled` finds its point
nearest p by the nearest s in closed form for each t, the foot on the segment from A(t) to
B(t), and t by `along`, which leaves none out. Each path's parameter is cut into cells, on
which the control points of its homogeneous form and of its differences, and on a map the
radius and the curvature of the meridian it runs over, bound its speed and its second
derivative, a cell being halved until it turns by no more than half its speed; two paths'
cells are laid over one another, the greater bounds kept. Between two parameters the squared
distance is then no less than the speed allows, nor than its chord less what the second
derivative allows, across a meridian's corner by the speed alone: a piece that holds nothing
nearer than the nearest found, by more than 10⁻¹⁰ of the size and the rounding, is left out,
any other halved, `EvalError::NotConverged` past 2²³ pieces for one point. Each nearer point
found is narrowed to where the squared distance's slope by t, 2 (S − p)·S_t, turns from
falling to rising, by the secant kept in its bracket: values alone place t only within about
the square root of a float's precision, which a law read at t* would turn into noise
(ADR-0020). An end of the parameter that is the nearest is given as itself. A thickening (`Thickening`) takes a surface, then a law, and a
Lipschitz constant L ≥ 1: its field is φ = d − τ(t*)/2, d the distance to the surface and
t* its nearest point's t, so the solid is τ thick about the surface, its edges rounded by
a ball; every control value of the law is above zero, so τ is (ADR-0012); its box is the hull of its two paths' boxes (the solid of revolution of its meridian's control points for `OnMap`, and the control points' box for `Curve3d`), grown by half
the law's largest control value. A curve, a law, a map, a path or a surface is evaluated as part of a solid, never as one
(`EvalError::NotASolid`); `stampo::curve::point` evaluates a curve by de Boor's algorithm
on homogeneous points, and
`stampo::curve::nearest` finds its point nearest a given one, none missed (ADR-0012): on a
knot span the curve is A/w, and the squared distance's slope has the sign of
G = A·H − p·(wH), H = A′w − Aw′, a polynomial of three times the degree. The changes of sign
of its Bernstein coefficients, each past its rounding, are no fewer than its zeros: with none
the span's nearest point is an end, with one it is that zero, by Newton's method kept in a
bracket, and with more the span is halved, to a rounding of its width at most. A span whose
control points' box lies farther than a point already found, the nearest of the spans' ends
the first, is left out, and of points as near the first is given. A coordinate past 10¹⁵⁰, whose
square may be no float, is refused, `EvalError::NotFinite`; a length below 10⁻¹⁵⁰ may be taken
for zero. A profile's curve, one in space and one on a map are taken only where the curve goes
no farther than 2⁻²⁴ of its size, half an ulp of the grid's `f32`, between two neighbouring
values of its parameter, by a bound of each span's speed (`Requirement::Resolved`), since
points, tangents and frames are all had by it; a meridian is read from its spans' own ends and
needs no such check.
`stampo::curve::tangent` gives its derivative by its parameter, one-sided (`Side::Before`
or `Side::After`, which differ at a corner), from the last level but one of de Boor's
blends of the homogeneous curve and the quotient rule.

A node's single numbers (a cylinder's radius and range in z, an extrusion's range in z, a
pattern's count, a thickening's Lipschitz constant) are values (`Value`): a number, or a
scalar node added before, which `Node::operands` lists after its other operands. A scalar
is a parameter (`Parameter`, a name and its value) or a formula (`Formula`, a name and an
expression of ADR-0027 whose names are its operand scalars', at most 1024 of them, as
many as its tokens, ADR-0024); names are a letter or `_`
then letters, digits and `_`, at most 64 bytes, never `pi` or a function's. The graph finds
a scalar's value when it is added, and a node's checks apply to its values as found, so
that a refusal names the node using the value (`Graph::number`, `Graph::copies`). Lists of
numbers (profiles, control points, knots, weights, a law's values) stay numbers: a
template, being code, computes them from its parameters. The cylinder lies on the z axis,
given by its radius and its range in z; placing a node anywhere else is a frame's work,
when frames exist.

An extrusion's and a revolution's profile (`Profile`) is a closed polygon held by the node,
or a closed curve node it refers to: its knots clamped at both ends, its first and last
control points equal (`GraphError::OpenProfile` otherwise). Its region in the plane is one
type in front of two evaluations (`region.rs`, ADR-0012), told apart once for a shape:

- A polygon's is by its edges: inside by the even-odd rule, the distance to the nearest edge
  (ADR-0016).
- A curve's is by its knot spans of positive length: a straight one's distance in closed
  form, as an edge's; a bent one's by the search on it, unless its control points' box is
  farther than the nearest found. Its sign is the even-odd rule's, as an edge's
  is: a ray from the point along the first axis is crossed by a bent span as its ends tell
  where a part of it lies on one side of the point, the rest halved in Bernstein form until it
  does, so that a corner, a cusp and control points repeated are no cases of their own. A point
  on a corner itself is told by both its sides (ADR-0044), each side's normal by the way to the
  first control point apart from the corner where the derivative is zero there; past a cusp
  the gradient is along the way from it. The curve's turn is the sign of the
  area its samples enclose. A distance searched for is found once per column of voxels for an
  extrusion, once per (ρ, z) for a revolution, and shared.

A profile crossing itself, two of its edges meeting other than at the vertex two neighbours
share, is refused when its node is added, found by sweeping a line across its edges (Shamos
and Hoey; ADR-0012): a polygon's by `GraphError::Crossing`, a curve's across the polygon
through its samples, sixteen parts a span, by `GraphError::CurveCrossing`, which may miss a
crossing between two samples; a curve is checked once in a graph. The sweep takes finite
points of any size, no step of it passing the largest float; a curve one of whose samples is
no number, its weights blending to zero, is refused before it by
`GraphError::InvalidParameter`. Where a curve crosses
itself what it runs round twice is outside, and a polygon's edges along each other bound no
part, both by the even-odd rule.

A turned profile meets the axis only along runs of its edges, or of its spans, a span's
control points all on the axis, a span off it meeting the axis at most at its end where a
run leaves: one touching it at a lone point, whose solid touches itself there, is refused
(`GraphError::VertexOnAxis`, `GraphError::ProfileOnAxis`, the latter for a curve all on it
too). No distance is taken to a run, which sweeps nothing, and the normal where one leaves
is the other side's own. A profile of more than one run has an SDF alone (§4.3). A revolution
holds its profile in the (ρ, z) half-plane, every vertex's ρ at least zero, and turns it a
full turn about z; its distance is the profile's in the half-plane through the point, which
holds the solid's nearest point, taken to every edge but those on the axis, which lie
inside the solid. The cylinder is the extrusion of a disc, and both share one form: the signed distance in the plane and the
axial excess joined by max where both are negative, and by length elsewhere.

A node's operands are nodes added before it, listed by `Node::operands`. A union takes two
operands or more; one id may appear more than once. A difference (`Difference`) takes a
solid and a solid taken out of it, its field the larger of the first's and the negation of
the second's. An intersection (`Intersection`) takes two solids, its field the larger of
theirs. A transform (`Transform`) takes one solid and places it: scaled about the origin
by a positive factor, mirrored in a plane through the origin if it has one, turned about an
axis through the origin by an angle, and moved, in that order, p ↦ t + R · M · (s · p),
each value a number or a scalar; its field is s · φ(G⁻¹p). A scroll (`Scroll`) turns a closed profile, a polygon or a closed curve in a
local plane, about z from one angle to another, at most a full turn, which it turns where
they come within `SEAM_ANGLE` of one, placing it at the
angle's fraction t at (ρc(t), zc) scaled by s(t), ρc and s laws, every control value of
s above zero, so s is (ADR-0012): within the turn its field
is the profile's distance there joined, as an extrusion's, with the excess over the ends
(−ρ·sin of the angle to the nearer, at most a right angle), and past it the nearer end's
profile at the point turned into its half-plane. It declares a Lipschitz constant, as a
thickening does (ADR-0028); that its profile keeps off the axis is not checked. A sweep
(`Sweep`) carries a closed profile, a polygon or a closed curve, along a path, at the path's
parameter's fraction t scaled by s(t) and turned by τ(t) about the tangent, s and τ optional
laws (1 and 0 without), every control value of s above zero (ADR-0051). Its frame is the
path's rotation-minimizing frame by double reflection on 64 stations evenly along the
parameter, between two stations the mean of the normals carried from each; on a closed
path, a `Curve3d` whose ends meet, its holonomy Δθ is undone by turning the frame at t by
−Δθ·t, and the path must meet in one direction, s be the same at both ends and τ change by
whole turns, each within `SEAM_ANGLE` (10⁻⁹ radians) or exactly for s's control values. A
path on a map (`OnMap`) is taken as open, and refused, of a sweep and of a loft, where its ends
meet in space. Its
field at p is s(t) times the profile's distance at p's offset in the normal plane at the
path's nearest point (`Path::nearest`), turned back and scaled down; on an open path it is
joined, as an extrusion's, with the excess over the ends: past an end, where that end is as
near as the point found, the distance beyond its plane, and within, less the distance to
the nearer end face, the profile at its end in its plane. Its box is its path's grown by the
largest scale times the profile's farthest point. It declares a Lipschitz constant (ADR-0028);
that it keeps clear of itself is not checked. `stampo::internal::sweep::Swept` gives its plane at
each fraction of the way and its breaks, which its B-rep is built from (§6). A loft
(`Loft`) takes an open path, a `Curve3d` whose ends do not meet or an `OnMap`, two
sections or more, each a closed profile at a fraction of the path's parameter, the first
at 0, the last at 1 and the fractions rising, and a Lipschitz constant (ADR-0052). Its
sections correspond control point by control point: a polygon is read as a curve of degree
1 on `Curve::polyline`'s knots, its first vertex repeated last, wherever a section is a
curve, and every section has the first's degree, knots, bit for bit, and count of control
points, else the graph refuses it; one turning the other way from the first is refused
when evaluated (`EvalError::TurnsApart`). Its profile at t blends the two sections about t
linearly in t, their homogeneous control coordinates (w·x, w·y, w), a section itself at its
fraction; where every section is a polygon its vertices blend and its distance is the
polygon's. Its frame and field are the sweep's, unscaled and untwisted, the profile at the
point's fraction taking the profile's place and each end face its end section; its box is
its path's grown by the farthest control point of any section, a blend of two lying within
their control points' blends. It declares a Lipschitz constant (ADR-0028); that it keeps
clear of itself is not checked. `stampo::internal::sweep::Swept::section` gives its section at
each fraction of the way, which its B-rep is built from (§6). A circular pattern takes one operand
and a count of copies, one or more, copy k turned about z by 2πk/count, anticlockwise seen
from +z. A linear pattern (`LinearPattern`) takes one operand, a step, a vector of a length
above zero, and a count of copies, one or more, copy k moved by k times the step; a grid is
a linear pattern of a linear pattern. A reader holds either pattern's count to
`ReadLimits::pattern_copies`. A box, a sphere, a torus and a cone (or a frustum) are
functions of `stampo_param::primitives` adding the nodes that make them, an extrusion or a
revolution, no kind of node of their own, and refusing a length not above zero before any is
added; a sphere's profile is its half circle closed down
the axis, one curve (ADR-0012). A TPMS (`Tpms`) is a sheet of the gyroid, Schwarz P or the diamond (`TpmsKind`), of
a period and a thickness, finite and positive, its lattice on the origin, cut by a solid it
takes: its field the larger of the solid's and the sheet's (§5.1). It is SDF-only (§4.3);
its Hermite data is made as every shape's (§5.4). A beam lattice (`Lattice`) is the
struts of simple cubic or body-centred cells (`LatticeCell`) of a size, finite and positive,
their corners on its multiples, each strut a capsule whose radius is a law (§4.1's `Law`,
positive, its weights all one) read at the point's z, cut by a solid it takes: its field
the larger of the solid's and the struts' least (§5.1, ADR-0059). It is SDF-only; it makes
no Hermite data, face names or sensitivities, nor a solid made from its Hermite data, a
shell among them, each refused before a grid is made (`EvalError::LatticePoint`).

Evaluation walks with a stack the instances the root reaches, once: the instances and
their parts, `Walked`, are what the budget, the band, the grid, the meshes kept, the field
at a point and the faces' names all read, so that a part's place is the same part to each.
What a node's parts are and where, `Placements::parts` alone says, to this walk and to a
B-rep's (§6). An instance is a node placed at
G · Rz(α): an angle α about z, and a general part G, a similarity, none where no transform
is reached, so that such an instance is placed as by α alone, bit for bit (ADR-0017). A
turn's sine and cosine are `stampo::internal::sin_cos`'s: 0 and ±1 exactly where its angle is the
`f64` nearest a multiple of a quarter turn (ADR-0044 item 5). A
pattern's copies are its operand at their angles added to α; a union's operands take its
place; a transform's operand is placed at G · Rz(α) · T, its angle zero, and a linear
pattern's copy k as by a transform moving it k times the step, the product, not a sum of
steps, which rounds. Each G is kept once in a table, `stampo::internal::Placements`, an instance
keyed by its node, α's bits and G's row, at most 2²⁰ rows (`EvalError::TooManyPlacements`,
naming the transform or the linear pattern). A beam lattice placed anywhere but at the root's
place, by a transform or a pattern's copy, is refused (`EvalError::PlacedLattice`). The walk
takes a pattern's copies one at a time, stopping as soon as they pass the budget (§7), and
evaluates the instances in the order of their ids, each before every one that uses it; a
shape is rasterized placed, its box the box of its corners placed, grown by the band. A
TPMS's sheet is placed as a shape is: its field taken at the point mapped back, its
thickness times G's scale. An instance's grid is moved to its last user and copied for the
others.

### 4.2 Templates

A device part (an impeller) is a template: a composite node whose subgraph is built from
generic nodes, and which behaves as one node from outside. The procedure that builds the
subgraph from parameters is the user's, code implementing the `Template` trait; stampo
provides the mechanism only: the composite node, naming the template and its subgraph's
root, building the subgraph again with other parameters, and passing parameters in as
scalar nodes, to which every number a node holds may refer (ADR-0012).

A `Template` declares its parameters, names and defaults, and builds its subgraph from
their nodes, returning its root, a solid. `stampo_param::instantiate` adds the parameters,
each its default or an override given by name (`GraphError::UnknownParameter` for a name
not declared), builds the subgraph, and adds the `Composite` node: the template's name, its
parameter nodes (parameters only, `GraphError::NotAParameter` otherwise) and the root,
last. A composite is a solid that evaluates as its root at its angle. It is written with
its subgraph expanded, so a graph read needs no template's code. Which composite a
face lies in, its name's path tells (§5.4). A new device is a new template; a
new generic node is added only when a template cannot express the shape.

### 4.3 Representability

Every node implements both SDF evaluation and B-rep evaluation, or carries a flag saying it
cannot (TPMS and the other SDF-only nodes): `Node::has_brep`, false for a TPMS, a beam lattice (ADR-0059), a blend (ADR-0035), a chamfer (ADR-0054), a shell (ADR-0036), and an offset, opening or closing (ADR-0032, ADR-0045), and for a revolution whose profile meets the axis along more than one run (ADR-0012). The flag
propagates through the graph, and a graph containing an SDF-only node is a different type,
"SDF only: no B-rep, no STEP", which `stampo-brep` does not accept (ADR-0013):
`Graph::representation(root)` refuses a root that makes no solid (`GraphError::NotASolid`),
walks the nodes the root reaches and gives a
`Representation`, a `Brepable` if none lacks a B-rep, else an `SdfOnly` naming the first
found; only it makes either, and `stampo_brep::brep` takes a `Brepable`, so passing an
`SdfOnly` does not compile, which a `compile_fail` doctest beside its compiling twin shows. The type says how a shape is represented, not
how it is made: whether a shape can be cast, printed or machined is the user's judgement,
from what stampo measures (§5.1), whichever type it has.

### 4.4 Canonical form and hashing

A graph is canonicalized, then serialized with a fixed notation for floating-point numbers,
so that its hash is stable (ADR-0014). The serialized graph is input stampo did not write
(CODING.md Rule 3, TESTING.md T6).

- Only the nodes the root reaches are written, numbered afresh in the order a depth-first
  walk finishes them, operands in their order, so the root is last. Nodes alike in kind,
  parameters and canonical operands are written once. A union's operands keep their order.
- A float is written as the hex of its bits, −0 as +0, which gives the same SDF, a parameter of −0
  being taken as +0 when it is made, since a formula tells them apart.
- The format is JSON carrying its version, `stampo_param::FORMAT`, 4 since a graph
  carries its unit of length (`Graph::new(unit)`, `Unit`: µm, mm, cm, m, in, a closed set,
  ADR-0019), written after the version as its symbol; another version is refused, read
  before anything else, and an unknown unit by `GraphError::UnknownUnit`. A template
  declares its unit, and `instantiate` refuses one not the graph's
  (`GraphError::UnitMismatch`). A value is written `{"Number": bits}` or
  `{"Scalar": number}`, a formula's expression as the text it was read from. The hash is the SHA-256
  of the serialization.
- `stampo_param::read` reads the format, untrusted: another version, an unknown field or
  kind, or a float not written as 0x and sixteen lower-case hex digits is refused by name,
  and every node is checked as `Graph::add` checks it. A serialization need not be
  canonical to be read; written again, it is.
- Reading is bounded by `ReadLimits` (`read` takes the default: 16 MiB, 100 000 nodes,
  100 000 entries a list of numbers, a profile's vertices or a curve's or a law's knots,
  points, weights or values, 10 000 copies a pattern, 256 control points a curve, its
  nearest point searched over all its spans; `read_with` takes the caller's): the
  bytes are refused before they are parsed, a pattern's copies once its count, which a scalar
  before it may give, is found, and the rest before a node is built, each by
  `GraphError::OverLimit` naming the limit.

### 4.5 Differentiability

Evaluators are generic over the scalar type (`T: Scalar`, stampo's own trait, holding only
the operations evaluators use); the dual number they are given takes ∂/∂x, ∂/∂y and ∂/∂z,
and the slopes along the probe's two directions, turned into each placed shape's frame and
passed to its field, by which it compares on a tie of values (ADR-0044 items 2, 3 and 9).

The shape sensitivity ∂φ/∂p to a parameter node p is taken at points by `sensitivity`
(§7, ADR-0055): `Graph::tangents` gives each scalar node's tangent by p, a formula's by its
expression differentiated, an operand with no tangent adding none however steep a function is
there, and whether p reaches each node; the evaluator carries each
tangent beside its value in the dual number `Sens`, through shapes' constants, transforms,
a linear pattern's step, a join's lengths, a scroll's angles and centre's z, a loft's
sections' fractions, and a moved field found numerically, a search's foot polished by one
Newton step and carrying its implicit tangent, a profile's distance past a corner changing
along the way from it, a tie taken one-sided towards a larger p. A
part p reaches or moves that it is not carried through is refused by
`EvalError::NotDifferentiable`, naming the node: a part valued from a mesh, a blend's or a
chamfer's redistanced operand, a path on a meridional map, a foot whose condition's
derivative by its parameter is zero, or a scalar a shape takes a number from whose tangent is
not finite. One p reaches by none of them takes its value with a
tangent of zero. A point with a coordinate not finite is refused by
`EvalError::PointNotFinite`, naming its place, before anything is evaluated, by
`sensitivity` and `faces_at` alike, and a sensitivity that is not finite by
`EvalError::NotFinite`. Both evaluate the root's grid only where a part valued
from a mesh is reached, to keep its mesh; the pointwise field never reads the grid.

### 4.6 Scripts

A graph holds no script; whether and when an embedded one arrives is Q5 (ROADMAP.md §4).

## 5. Evaluation (`stampo`)

The grid operations, what works on brodo's grids, Hermite data and meshes alone (Booleans,
offsets and shells, meshing and its repair, the measurements, binary STL, and the scalar
and vector arithmetic they share), sit in the module `grid`, which names nothing of the
crate outside it and no crate but brodo and `thiserror`, so that it can move to brodo as
it is (CODING.md Rule 23, ADR-0053). It takes the settings as a `Lattice` (the voxel size,
the band's half-width, the budget of regions), returns errors of its own that `EvalError`
takes variant for variant, and a blend's operation as its own. What takes a graph, the
settings or an `Sdf` stays outside it and calls it; the public API is the same either way.

### 5.1 Operations

| Operation | Method |
| :--- | :--- |
| Voxels | an f32 narrow-band SDF written to brodo's SDF convention, version 2 (its `docs/formats.md` §5, ADR-0016): the band ±`band` voxels (3 by default), with tiles; the transform takes voxel `i` to its corner, i·h, and it is sampled at its centre, the image of i + ½, (i + ½)·h in world coordinates; values are world distances clamped to ±`band`·h, a shape's value not finite at a voxel refused (`EvalError::NotFinite`, ADR-0016), and a voxel below 2⁻¹²⁶, the least normal `f32` (`EvalError::VoxelTooSmall`), inside tiles −`band`·h, the background +`band`·h; the free pair `brodo.sdf.version` = `2` names the convention |
| Narrow band | each leaf-sized region is classified by the distance φ(c) at its centre c and the distance R from c to its farthest sample: φ(c) ≤ −(band·h + R) is a tile inside, φ(c) ≥ band·h + R the background, anything else a leaf. It holds for any φ that changes no faster than the distance (a true SDF) (ADR-0016); a thickening's φ, which may change up to its declared Lipschitz constant L times as fast, is classified with L·R in place of R (ADR-0028) |
| Booleans | `pentola::csg`'s, on `pentola::sdf::Sdf`, which holds a grid and its metadata from join to join (ADR-0060): min / max per leaf; the operation consumes its first operand and joins the other's leaves and tiles into it. A union makes a leaf where the first holds the background, splits its tile where the other has a leaf, and makes a tile where it holds the background. A difference, max(a, −b), leaves the first's background as it is, splits its tile where the other has a leaf, and leaves to the background a tile of it where the other has a tile (split, then the leaf removed). An intersection, max(a, b), leaves to the background a leaf or a tile of the first where the other holds the background, every value being clamped to the background's, splits its tile where the other has a leaf, and keeps it where the other has a tile. Evaluation's operands hold leaves and leaf-sized tiles only. A blend (`Blend`) is a union, a difference or an intersection joined by the rolling ball of a radius r, finite and positive: the union max(r, min(a, b)) − \|(max(r − a, 0), max(r − b, 0))\|, the difference and the intersection of negated values the same, each computed in f64 from the operands' `f32` and clamped to the band; its topology is its hard Boolean's. Each operand whose subgraph is structurally a single exact-distance primitive (`Cylinder`, `Extrusion` or `Revolution`, wrapped only in `Transform` or `Composite`; `Graph::is_exact_distance`) supplies its analytic φ directly; every other operand is redistanced via its Hermite-QEF surface (`d_QEF`, ADR-0045) at the widened band before the join. A blend with at least one redistanced operand counts (+1) with `Shell`, `Offset`, `Opening` and `Closing` against `Shell::MOST_NESTED` (16). It differs from the hard Boolean only where both operands lie within r, so clamping commutes with it at any band of at least r: a graph holding blends is evaluated at a band of max(band, ⌈r·s/h⌉ for each blend placed at scale s), counted against the budget, and narrowed to the band at the root, every value clamped and a leaf holding no voxel within it made a tile or left to the background. No region is classified by a blend's value at its centre, so no Lipschitz constant is declared for it (ADR-0035). A blend has no B-rep (§4.3); its Hermite data is §5.4's. A chamfer (`Chamfer`) is joined so too, by a bevel in the rolling ball's place, its distances c1 and c2 finite and positive, `Chamfer::new` setting both to c: the union min(a, b, β), β = (c1·a + c2·b − c1·c2) / √(c1² + c2²), zero on the first's face at c1 from the second's and on the second's at c2 from the first's; its operands are redistanced and counted as a blend's, and its band is ⌈k·s/h⌉ for its reach k = c1·c2 / (c1 + c2 − √(c1² + c2²)), (1 + 1/√2)·c when symmetric, where its bevel meets the smaller operand along their diagonal (ADR-0054) |
| Shells | a shell (`Shell`) hollows a solid to a closed wall of a thickness t, finite and positive, scaled with its placement: its value is max(d, −d − t), d the signed Euclidean distance to the solid's Hermite-QEF Dual Contouring surface (`qef::dc_mesh` built from the operand's `Hermite` data, signed by the solid's φ), with φ kept only in the inner layer within a thousandth of t of the solid's surface so a sub-voxel wall does not jump to the inner surface (Q26). The wall is t thick across union seams, blends and thickenings, within `f32` rounding on resolved axis-aligned polyhedral edges and O(h²) on smooth curved surfaces. Its grid is `pentola::offset::shell_from`'s (ADR-0060): the regions within t and the band of the solid's leaves are made leaves, its tiles farther in are the cavity, and a leaf holding no voxel within the band is made a tile or left to the background. Its inner surface's regions are counted against the budget as the box of the shapes the solid reaches; it has no openings and no B-rep (§4.3), and its Hermite data is §5.4's (ADR-0036, ADR-0045). At most `Shell::MOST_NESTED`, 16, shells lie along one path through a graph, an operand reached twice counted once; `Graph::add`, and so `read`, refuses a node past it as `GraphError::NestedShells` (ADR-0024, amended 2026-11-18) |
| Offset and smoothing | `Offset`, `Opening` and `Closing` are `SdfOnly` graph nodes (`Role::Meshed`, scaled with their placement): `Offset(S, r)` evaluates `d_QEF(S) − r` clamped to the band, where `d_QEF(S)` is the signed Euclidean distance to the operand's Hermite-QEF Dual Contouring surface (`qef::dc_mesh`, signed by the operand's φ), with `r` finite (positive outwards, negative inwards, zero redistanced). `Opening(S, r)` (`−r` then `+r`) and `Closing(S, r)` (`+r` then `−r`), with `r` finite and positive, compose two offsets and rebuild Hermite-QEF on the intermediate result. Every leaf-sized region within `|r|` and the band of a leaf is activated outwards or split inwards, then pruned to tiles and background, by `pentola::offset::offset_from` (ADR-0060); regions are counted against `max_regions` before allocation, and `Offset` (+1), `Opening` (+2) and `Closing` (+2) count with `Shell` against `Shell::MOST_NESTED` (16). Hermite data is §5.4's, enabling nested offsets, openings, closings and shells. Evaluation and the hard Booleans redistance nothing (ADR-0032, ADR-0045) |
| Redistancing | `redistance(graph, root, settings)`: evaluates `root` with Hermite data, takes pentola's sharp-feature-preserving Dual Contouring (QEF) triangle mesh of `Sdf::hermite`, unrepaired (`qef::dc_mesh`, ADR-0060; 3×3 Jacobi eigendecomposition about each cell's mass point, eigenvalue threshold 10⁻², relaxed up to half a voxel past `[0, 1]³` when RMS residual is at most 10⁻³), and sets every leaf voxel to the distance to that mesh signed by φ, clamped and pruned to the band, as `pentola::offset::offset_from` offsets by zero (ADR-0045, ADR-0060). Error is bounded by `h`: `f32` rounding on resolved axis-aligned flat edges, O(h²) on smooth curved surfaces, and O(h) on rotated sub-cell corners and sub-voxel features |
| TPMS | rasterized into the narrow band; a TPMS sheet of thickness T is the distance to the `surface_nets` mesh of its field's zero set, less T/2 (ADR-0033): the field scaled by k√3 is rasterized with a leaf at every leaf-sized region of the box of its solid's regions grown by the band, T/2 and a leaf, meshed, and the sheet valued by the mesh's distance at each of the solid's leaves and tiles, then taken as the larger with the solid's; the box is counted against the budget before anything is allocated, from the boxes of the shapes the solid reaches |
| Beam lattice | rasterized at its solid's leaf-sized regions alone (ADR-0059): each region lists once the struts of the cells meeting the box of a reach about its centre, the band, 4√3 voxels scaled by the Lipschitz constant (1 and the law's slope bound, `Law::slope_bound`) and the largest radius, kept within the reach; a region whose centre lies past the band and 3.5√3 voxels so scaled is a tile, the rest leaves valued at each voxel by the least of the list's capsules, less the radius at its z, or the reach where the list is empty, clamped to the band; then taken as the larger with the solid's. Its regions, its solid's and a region for every 32 struts its lists may hold are counted against the budget before any list is made |
| Parametric surface → SDF | the closest point found numerically, then the thickness distribution applied |
| SDF → mesh | Surface Nets (`surface_nets`): a vertex in each cell of eight voxel centres where φ changes sign, the mean of its edges' linear crossings; a quad of the four cells around each edge where φ changes sign, counter-clockwise seen from outside; only cells whose lowest corner is in a leaf are looked at, since φ keeps its sign over any cell a tile or the background touches. Dual Contouring with a QEF (`dual_contouring`), `pentola::contour`'s with its repair (ADR-0060): takes `Sdf::hermite` (refusing `None` with `EvalError::NoHermite`), solves each dual cell's 3×3 QEF about its crossings' mass point, splits each quad along the diagonal with better normal alignment, and runs up to 8 passes of local self-intersection and degeneracy repair damping only incident vertices toward their cell mass point (ADR-0049). Surface nets makes each leaf's quads and vertices in parallel and joins them in leaf order, a vertex numbered when first met (ADR-0014); Dual Contouring is serial |
| Mesh output | binary STL (`write_stl`), meshed from the SDF: a fixed header not beginning `solid`, unit normals, coordinates in the graph's unit, which STL does not carry. A mesh named by faces (`named_mesh`) is `surface_nets`'s, both triangles of a quad named by the face deciding the crossing on its edge, between voxel centres, found and named as §5.4's Hermite data's groups are; each face's mesh is written as an STL of its own (ADR-0038) |
| Measurements for making | stampo measures the shape's geometry and holds no making process's rule or threshold; the user judges from the measurements (ADR-0011, amended). Walls thinner than a thickness the user gives (`thin_walls(graph, root, settings, min_thickness)`): an inside voxel whose Euclidean depth `d_QEF(S)` (distance to the solid's Hermite-QEF surface `qef::dc_mesh`) is at least that of its 26 neighbours, on the medial axis, and shallower than half the minimum is on a wall too thin. Inside tiles within `min_thickness / 2 + 2h` of leaves, found by walking the tiles outwards from the leaves, are split on demand (bounded by `settings.max_regions()`), so `min_thickness` is not capped at twice the band and union seams are not falsely reported. A medial voxel is shallower than the wall's half thickness by its distance from the medial surface, so a wall thicker than the minimum by less than twice that distance may be reported (0.28 of a voxel on M1's impeller, ADR-0025, ADR-0045). Wall thickness field (`thickness_field(graph, root, settings)` → `ThicknessField { grid, meta }`): splits every inside tile into leaves (bounded by `settings.max_regions()` before allocation), evaluates `d_QEF(S)` and the unit normal n = (p − q)/d to the nearest point q at every inside voxel, takes a medial ball at each inside voxel m deepest among its 26 neighbours or with an inside neighbour m′ whose normal faces its own (n · n′ < −0.5), its radius corrected across over those neighbours, r* = max(d, (d + d′ + (m′ − m) · n)/2), its centre m + (r* − d) n, and assigns every inside voxel `p` the diameter `2r*` of the largest ball with |p − c| ≤ r* + h (at least `2 · d_QEF(p)`), with `0` outside, removing `thin_walls`'s `2 × band` cap and union-seam bias. On Q43b's slabs, tube, disc on a hub and M1's casing, from 3 voxels across, it lies within 10 % of the wall at every voxel across; where faces are not parallel it reads long, 6.7571e-2 on the casing at h 0.5 (`spikes/q43b-thickness-medial`, 2026-12-17, ADR-0025, ADR-0045). Closed voids (`closed_voids(&sdf)`): labels all air regions (`φ ≥ 0`, including tiles and unallocated background) under 6-connectivity via `pentola::analysis::label` and returns every component that does not reach the unbounded exterior, each with its voxel count (counting enclosed unallocated `LEAF_EDGE³` background blocks inside its bounding box), approximate volume `voxels · h³` (±½h on the boundary), world-space bounding box and an interior representative point; features thinner than `h` are not resolved at that voxel size (ADR-0048). The slope of faces (`facets(&sdf)`, `area_between(&facets, d, from, to)`): each Hermite crossing a `Facet`, its place, its normal as Hermite data holds it, the field's gradient there, and the area of its quad in `qef::dc_mesh`, its two triangles', so that the facets' areas sum to `surface_area`'s; an SDF without Hermite data is refused (`EvalError::NoHermite`). `area_between` sums serially the area of the facets whose normal makes an angle θ in [from, to) with a direction d, θ = atan2(\|n × d\|, n · d) in [0, π], a direction not finite or of no length and an angle not finite refused (`EvalError::InvalidSetting`). Allowing 1°, the area by angle lies within 2.06·10⁻² of the area at a voxel of 1/50 of the largest dimension on Q40's torus and 7.1·10⁻³ on its other references (`spikes/q40-slope`, 2026-12-12, ADR-0056); a crossing off a sharp edge takes one face's normal, and one on it, where the edge lies on a lattice plane, their bisector: on M1's casing at h 1, allowing 1°, the area by angle from z lies within 1.1641·10⁻² of the area on the lattice and 1.5304·10⁻³ off it (`spikes/q44-m1-slope-visibility`, 2026-12-19, ADR-0056, Q45). Whether faces are seen from a direction (`Visibility::new(&sdf)`, `seen(d)`): the facets, as `facets` gives them, and the triangles of the `qef::dc_mesh` they are read off, facet k's quad triangles 2k and 2k + 1, in a bounding-volume hierarchy split at the median of the triangles' centroids along each box's longest side, four triangles to a leaf, built once for every direction asked; a facet is seen when its normal has n · d > 0 and the ray from its point along d meets no triangle but its own quad's two, hits nearer than 10⁻⁹ of the mesh's largest extent not counted (Möller–Trumbore), serially in the facets' order; an SDF without Hermite data is refused (`EvalError::NoHermite`), a direction not finite or of no length (`EvalError::InvalidSetting`). Its error is one-sided: on Q14's fixtures no hidden facet is read seen, and at most 2·10⁻³ of the area is read hidden that is seen at 1/50 and 1/100, at shadows' edges, along rays that leave the surface slowly, and where the mesh lies above a facet's point within a voxel (`spikes/q14-visibility`, 2026-12-17, ADR-0057). The measurements not built yet are ROADMAP.md §2's |
| Mass properties | `mass_properties(&sdf)`: the volume, the centroid and the inertia tensor about it, at unit density, each voxel counting clamp(½ − φ/h, 0, 1) of its cube and an inside tile its whole, summed by `pentola::mass` without Hermite data (ADR-0060), serially in the grid's order in voxel coordinates about the first leaf's origin and carried to the world by the SDF's transform; a grid holding nothing inside is refused (`EvalError::NoVolume`). Their error falls as h² and is set by sharp edges and curvature: in volume about 0.27·h² per unit length of sharp edge and 0.07·h²·A/R for curved faces of area A and radius R, a plate of side L and thickness t about 2·h²/(t·L); in inertia about two and a half times the volume's relative error; in the centroid under a tenth of it (`spikes/q22-mass`, 2026-11-29). `mass::estimated(graph, root, settings)` gives them with an estimate of each one's error, `ESTIMATE_FACTOR`, 5.5, times the larger spread from the same at 2h and from the solid moved by half a voxel along each axis, the lattice's place setting the error along it (`spikes/q22d-estimate`); a wall thinner than 2h is lost alike at each, and the estimate can fall under the error there (ADR-0047). A union's seams leave the volume within these bounds, the weight reading φ within half a voxel of the boundary alone. `surface_area(&sdf)`: the solid's surface area in the SDF's unit squared, summed serially by `pentola::mass` over the triangles of its Hermite-QEF Dual Contouring mesh, `qef::dc_mesh`'s (ADR-0045, ADR-0060); refuses an SDF without Hermite data (`EvalError::NoHermite`) and one whose Hermite data holds no crossing (`EvalError::NoVolume`). At a voxel of 1/50 of the largest dimension, relative error is within 1 % across Q22's eight non-plate references (worst 2.32·10⁻³ on a torus, O(h²) on smooth curved surfaces, 1.08·10⁻¹³ on an axis-aligned box, 3.49·10⁻⁴ on a turned box) and within 1 % on thin plates from t/h = 2 (`spikes/q22b-area`, 2026-11-30, ADR-0047) |

### 5.2 Which shape decides a point

The pointwise field finds, at any point, the shape that decides the solid there, and names
its face by its path from the root (§5.4). A user picks a surface in 3D and finds the node
that made it: `faces_at` names the face at points, `named_mesh` a mesh's, and Hermite data
each crossing's.

- A union is decided by the operand whose value is strictly smaller, a difference by its
  second where its negated value is strictly larger, an intersection by the strictly larger;
  on a tie of values, by their slopes along the probe (§4.5), and on a tie of those, by the
  earlier operand (`tests/named.rs`).
- A blend and a chamfer are decided by their own term where it is neither operand's value,
  else as their hard Boolean is; a shell by itself past half its thickness, else by its
  solid.
- No grid holds it: the SDF's is the only one an evaluation makes (ADR-0060).

### 5.3 Viewing

stampo shows nothing (ADR-0031). A grid is looked at through brodo's outputs, a slice as
PNG or VTK at the release ROADMAP.md §1 records, which the user calls with brodo's features; a part
through its STL (§5.1) or STEP (§6).

### 5.4 Hermite data

When the settings ask (`Settings::with_hermite`, its bisection's most steps, 160 by
default), evaluation makes Hermite data beside the SDF, on its topology, in brodo's public
format, `brodo::hermite::Hermite`, in the `Sdf`'s `hermite`; stampo makes no format of its
own, and a user writes it by `Hermite::entries` with `Sdf::hermite_meta` and brodo's cache
file (ADR-0020), at its version 3. That metadata is the SDF's, named `hermite`, without
`brodo.sdf.version`, which brodo refuses on a set's entries: the same lattice, unit and free pairs otherwise. It is made
from the shapes exactly, for every shape and join.

- φ at any point comes from a pointwise evaluator of the whole graph, beside the grid joins
  of §5.1: an exception, for Hermite data alone, that ADR-0020 states. Each shape's field is
  one function, which rasterizing and the evaluator share; the evaluator walks the
  instances as evaluation does and joins their fields as `csg` joins grids, so that each
  shape's value, ±ε where it is exactly zero by its slope along the probe, ε `f32`'s least
  positive value, clamped to the band and rounded to `f32`, a value rounding to zero
  keeping its sign as ±ε (ADR-0044 item 1), gives the SDF's value at a voxel's
  centre, bit for bit. A point is taken from the root down, each step left out whose reach
  does not hold it, a box outside which its value is at least the widened band: a shape's
  box as it is rasterized, a union's the hull of its parts', an intersection's their meet,
  a difference's its first operand's, a shell's its solid's. Nested unions are opened into
  one list, each part once, at most four times as many parts as steps in all, and a
  union's parts found by a tree of their reaches. Within the band the value and the step
  deciding it are every step's, bit for bit; beyond, the value lies beyond on the same
  side (`reach.rs`, ADR-0020). A TPMS's sheet is valued from its mid-surface's mesh, which
  evaluation keeps where Hermite data is asked for, its search through cubes of half the
  sheet's reach; the evaluator takes the larger of the solid and that same distance less
  T/2. A shell's solid's mesh is kept so too, and the evaluator takes its wall from it as
  §5.1 has it.
- Point v lies at the corner of voxel v, v·h. A leaf point is inside where φ < 0 there; a
  tile's sign is its value's, the background's outside.
- On each edge a leaf point owns whose ends' signs differ, the crossing is found by
  bisection until its bracket is below the spacing of an `f32` at its fraction, past the
  steps `EvalError::NotConverged`; its fraction is the bracket's middle, and its normal
  and group are taken there, but where the term deciding there is flat along the edge, φ
  zero on a face of its own inside the solid, at the bracket's outside end (ADR-0044
  item 4).
- The normal is the gradient of the term the joins chose, by a dual number implementing
  `Scalar`; on a tie of values, the term whose slope along the probe decides, so the
  one-sided gradient there (ADR-0044 item 2). Where a distance's is not of unit length within
  brodo's 10⁻⁶, or points into its face, as within rounding of a polygon's surface, it is the
  deciding face's own outward normal, at a polygon's vertex the sum of its two edges' made a
  unit. Where the normal points against the edge's change of sign by no more than an `f32`'s
  rounding, its component along the edge is taken out; by more, the term deciding at either
  end of the crossing's bracket gives it, the outside end's first; failing both, the
  component is taken out, `EvalError::NoNormal` only where nothing is then left (ADR-0020).
  A closed curve's distance
  takes as its gradient in the plane a straight span's own derivative, and on a bent one the
  curve's outward normal at its nearest point, the pseudo-normal made a unit at a corner:
  the derivative through the moving nearest point, which the search finds only within its
  tolerance, points nowhere at a crossing. A
  thickening's, a sweep's, a loft's and a scroll's fields, changing faster than the distance,
  have their exact gradient by three passes of `Sens`, one an axis; their length is not 1,
  so only their direction is checked. A TPMS sheet's gradient is the sheet's as defined, the distance
  to the surface f = 0 less T/2: the unit direction to the crossing from the surface's
  nearest point, found from the mesh's nearest point by projecting onto f = 0 and moving
  along it. A shell's outer surface, where d ≥ −t/2, is its solid's, value, gradient and
  group; and within a thousandth of t inside the solid's surface the
  shell is the solid, so that a wall about a voxel thick, whose mesh lies past t/2 from the
  surface, does not jump there (ADR-0036). Its inner
  surface's normal points into the cavity, taking −∇φ(s) at the point's foot s on the
  solid's surface, found from the mesh's nearest point by the one foot search a TPMS
  sheet's gradient takes too: Newton's steps on the solid's own φ and gradient, and half
  moves along it sped by Anderson's acceleration, until the way to the point lies along the
  normal, within 60 moves; the direction from the mesh's nearest point where it does not
  settle, as at an edge, or where the solid's gradient is none. An offset's, an opening's
  and a closing's take ∇φ(s) likewise, and a blend's or a chamfer's redistanced operand,
  through two meshes, one made of the other; past two, the mesh's direction (ADR-0020).
- The group is the deciding face, named by the path to its shape and the face: a
  composite as its template and node, a pattern's copy, circular or linear, as `copy k of`
  its node, a
  transform as `moved by` its node, the path at most `MAX_PATH`, 1024 bytes, refused past
  it by `EvalError::PathTooLong` as the instances are walked (ADR-0043), then the shape's
  kind and node, and the face: a cylinder's `side`, `bottom` or `top`, whichever of
  the distances in the plane and along z is the larger, the side on a tie; an extrusion's
  `side k`, its profile's nearest edge from vertex k, or its `bottom` or `top`; a
  revolution's `edge k`, its nearest edge off the axis; a closed curve's edges are its knot
  spans of positive length, numbered from 0 in the knots' order; a thickening's are its
  surface's two sides, `side +` along S_s × S_t and `side −`, or, where its nearest point
  is on the surface's edge, `edge s0`, `edge s1`, `edge t0` or `edge t1`; a scroll's, a
  sweep's and a loft's are its profile's as an extrusion's sides, a loft's its sections'
  edges or spans, and `start` and `end` where an end's excess is the larger, their kinds
  `scroll`, `sweep` and `loft`; a TPMS sheet's are `side +` where f ≥ 0 and `side −`, its kind `tpms`. Where
  both of a blend's round union's operands lie within its radius, its rolling ball decides
  the crossing: its group is the blend's own, `blend<node>:fillet` after its path, and its
  normal the blend's gradient, which is a unit only where the operands' gradients are at
  right angles, made one, its direction alone checked, with no face to fall back to
  (ADR-0035, amended); elsewhere a blend decides as its hard Boolean does. Where a
  chamfer's bevel lies below both of its union's operands, the bevel decides the crossing,
  its group `chamfer<node>:bevel` after its path and its normal the chamfer's gradient made
  one; elsewhere it decides as its hard Boolean does (ADR-0054). A shell's inner
  surface's crossings, where d < −t/2, are in a group of its own, `shell<node>:inner`
  after its path (ADR-0036, amended). An offset's, opening's or closing's crossings are in a
  group of its own, `<kind><node>:surface` after its path, with outward normal `±(p − q)`
  from the QEF mesh's nearest point `q` (ADR-0032, ADR-0045). A shape
  reached by several paths
  takes the first a depth-first walk finds, operands in order; the walk keeps one path, cut
  back and extended as it goes, and a copy for each shape alone. Groups are numbered from 1
  in the order of their shapes' steps, then of their faces, those crossed only.
- The set is made serially, so the same at any thread count; brodo checks it whole, and a
  refusal is `EvalError::HermiteRefused`.

## 6. B-rep and STEP (`stampo-brep`)

A B-rep is built with arris (a pure-Rust CAD kernel) and written as STEP by it (ADR-0030).
Each solid is assembled from its vertices, its edges with their curves and its faces with
their surfaces, each use of an edge with its pcurve, and passes arris's fast check, or is
refused by `BrepError::Kernel`; arris's full check runs in tests. A shape whose faces are
exact takes arris's surfaces: a polygon's extrusion and revolution are arris's sweeps, their
faces planes, cylinders and cones, a full turn one face with its seam; a curve's are a
NURBS face for each knot span swept or turned. Any other's faces are B-spline surfaces
fitted through points of the shape computed from its parametric definition, by
`stampo_param::Interpolation` at uniform parameters, and no fitted face has a flat corner, which folds its
triangulation. Each edge of a NURBS face is one of its surface's boundary rows, so that its
pcurve is exact, a line in (u, v); an edge on a plane is drawn there by its control points
projected on it, and the plane's face, its edges and their vertices take a tolerance of
twice the farthest of them from it. Faces' names and the header's `FILE_NAME` are written into the text
after arris, which writes them empty, each in the part of the text it belongs to, the header
or the data section, encoded as ISO 10303-21 asks: an apostrophe and a reverse solidus
doubled, a control character as `\X\`, and any other past ASCII as an `\X4\` run (ADR-0030). Parts are written as solids apart, with no union,
which a CAD reading them joins, unless the B-rep is fused (below).

`stampo_brep::brep(&shape)`, `shape` a `Brepable` (§4.3), gives a `Brep`: its solids in millimetres, the
graph's lengths in its unit converted, and its faces' names, each the name of the SDF's face
it is built from, `{path}{kind}{node}:{face}`, as Hermite data and a named mesh give it
(§5.4, `stampo::FaceNames`, ADR-0038): each shape numbers its faces as it builds them by
the SDF's numbers, a profile wound the other way, a revolution's faces by the edge arris
records each was turned from, a scroll's, a sweep's and a loft's pieces and a thickening's patches sharing their
face's number, and the instance's path is the one the SDF's walk finds, looked up by the
node and its placement's value. A thickening's 42 faces carry four names: its sheets and
its ends' half-cylinders its sides + and −, its tubes and its corners its edges s0 and s1,
the SDF's nearest point never at t = 0 or 1. Its solids are the shape instances the root reaches, as evaluation takes them
(§4.1), a difference or an intersection one: a union's operands and a composite's root at its place, a pattern's copies of its
operand at theirs, a transform's operand moved, a linear pattern's copies each moved, the
rows of their general parts taken in the operands' and the copies' order, each
distinct instance once, ordered by node, then by angle, then by general part, at most 1024 of them, counted
before any is built (`BrepError::TooMany`, naming the pattern whose copies pass it), a
pattern's copies walked one at a time, so that the walk holds what the graph does, not the
copies. Its
faces are fitted through at most 2²⁰ points, each node's once, counted before any is built
too (`BrepError::TooManyPoints`, naming the node whose points pass it), and it has at most
2¹⁶ faces, each instance's, counted from each shape's profile and turn before any is built
(`BrepError::TooManyFaces`, naming the shape whose faces pass it); an interpolation's
matrix depends on its parameters alone, so its elimination is recorded once for each
number of points and replayed on each set of them, the same bits as eliminating with them. A
node's solid is built once and each copy turned from it, its points, its curves' and
surfaces' points and frames mapped by the angle's sine and cosine, `stampo::internal::sin_cos`'s;
the angles are `stampo::internal::copy_angle`'s, so that they are the SDF's bit for bit. A copy placed by a transform is built at its general part's scale, the scale taken
into the lengths it is built with as the unit is, turned by its angle, and moved by the
rest of G, `stampo::internal::Affine`, composed as evaluation composes it: where G's orthogonal
part reverses, arris's `mirror` in the plane z = 0, then its `transform` by the turn left
and the translation, each moving the body whole, its k-th face made from the body's k-th,
so that names carry over (ADR-0030). A transform within a difference's or an
intersection's operands is refused by `BrepError::Unsupported`. `Brep::step` writes its STEP text, the
same bytes for the same graph: the header's `FILE_NAME` names the file by the graph hash,
its time stamp fixed at 1970-01-01T00:00:00. A thickening of a ruled surface is built, its
zero set as 42 bicubic patches, each fitted through at most 29 × 33 of its points, each
corner's quarter sphere as six. A cylinder is its circle swept up by its height, three
faces: the bottom, the side, the top. A profile is a polygon or a closed curve, the curve's
NURBS set in space and cut at its knots into a piece for each knot span of positive length,
as the SDF numbers its faces, a curve of one span one closed edge. An extrusion is its
profile, anticlockwise at its lower end, swept up: the bottom, a side for each edge, the
top. A revolution is its profile turned a full turn, a face for each edge off the axis, a
polygon's run of edges along the axis turned to nothing; a curve's is wound anticlockwise
in (ρ, z), so that its faces point out, a face for each span off the axis, its side on a
pole a degenerate edge as a cone's apex is, its run of spans along the axis turned to
nothing (ADR-0012). A scroll, its profile
clockwise in (ρ, z), is turned from its first
angle to its last: its sides are fitted through points of its definition (§4.1), a face
for each edge or knot span and each piece of the turn between t = 0, 1 and its laws'
knots inside, where a law may bend, a point at least every π/64 of turn and five along a
piece, each edge made once from where it lies; its ends are planes attached to the sides'
edges there. Its faces are the sides, numbered as the SDF's, each's pieces in turn, then
the start and the end. A full turn has no ends if they meet
within 10⁻⁹ mm, its last sides sharing its first's edges. A sweep, its profile
anticlockwise in (u, v), is carried along its path in the frame its field takes
(`stampo::internal::sweep::Swept::station`, §4.1), so that the B-rep and the SDF share one frame:
its sides are fitted as a scroll's are, a face for each edge or knot span and each piece of
the path between its own and its laws' knots (`Swept::breaks`), a point at least every π/64
of the tangent's turn and the twist's together, summed at 33 points of the piece, at least
five and at most 129 along it; its ends are planes normal to the path's tangent there, and
a closed path has none, its last sides sharing its first's edges where they meet within
10⁻⁹ mm and `SEAM_ANGLE` times their distance from the path, which the graph lets through,
and refused as a seam otherwise. A loft is built as a sweep is, its profile at each point
along it its section there as its field blends it (`Swept::section`, §4.1), a polygon's
edges or a curve's spans, wound by the way its sections turn; its pieces break at its
sections' fractions too, and take at least 17 points along each (ADR-0052). Each is wound so, whichever way its profile runs, a polygon by the sign
of its area and a curve by the SDF's turn (§4.1), because a solid wound the other way is
closed too, turned inside out. A profile crossing itself is refused before (§4.1). A
revolution leaving the axis by an edge not perpendicular to it is a cone with its apex on
the axis, which arris writes as a vertex with a degenerate edge, an edge of no curve, in
its face's loop, a solid's edges carrying it so through its copies (ADR-0030). A revolution
meeting the axis along more than one run has no B-rep by its graph's type (§4.3). Refused by
`BrepError::Profile`, naming the node
and what its profile does, are a scroll coming within 10⁻⁷ mm of the axis, or scaled
by a value not above it, anywhere in its turn, and a full turn whose ends do not meet. On
each piece of the turn ρ at the profile's least u, a quotient of polynomials, is put in
Bernstein form and halved until its coefficients show it clear or an end of a half does
not; one halved 52 times and still not shown clear is refused. A curve's least u is bound
the same way, within 10⁻¹². A difference is one solid, its first operand less its second,
each a shape, a difference or an intersection, any other operand refused by
`BrepError::Unsupported` naming the difference: each operand is built apart and checked
fast, and arris cuts them. Each face keeps the name of the shape's face it is a piece of,
found by its id where the cut left the face whole and by the cut's provenance where it
made a piece, so that pieces of one face share its name. An intersection is one solid
too, what its two operands have in common, each a shape, a difference or an intersection,
made by arris's `common` as a difference is by its cut and its faces named the same way;
operands with nothing in common, apart or touching on a face alone, are refused by arris,
`BrepError::Kernel` naming the intersection (ADR-0030). The shapes a B-rep's differences
are cut from have at most 200 faces between them, each difference's once however often it
is copied, counted before any is built (`BrepError::TooManyToCut`, naming the difference
that passes it), a cut's time growing near the square of its faces and each difference cut
on its own (ADR-0030, ADR-0024); those its intersections are made from, and its
differences with an intersection among them, have at most 52 between them, counted apart
in the same way, `common` taking some thirty times a cut's time (ADR-0030). Their own faces
are counted against the B-rep's 2¹⁶ once they are made. Any other
node it reaches is refused by
`BrepError::Unsupported`, naming it, until it is built (ROADMAP.md §2).

`Brep::fused` gives a B-rep's solids fused into one by arris's `ops::fuse_many`: every
solid the root reaches, a union's operands, a pattern's copies, a difference's solid, each
face named as a difference's are, after the face it is a piece of, so that pieces of one
face share its name. Solids that do not meet are the one solid's lumps, written as solids
apart; a B-rep of one solid is given as it is. A fusion's time grows near the square of its
faces, as a cut's, the two being one decomposition in arris, so a B-rep is fused with at
most 300 faces, counted before any is fused (`BrepError::TooManyToFuse`, naming the root),
apart from those its differences and intersections are made from (ADR-0030); arris's refusal of a fusion,
as of solids crossing one another along faces of fitted surfaces, is `BrepError::Kernel`
naming the root, and the B-rep is still written apart by `Brep::step`. A union is not a
difference's operand.

`Brep::mass_properties` and `Brep::surface_area` integrate volume, centroid, inertia tensor
about the centroid and surface area over the B-rep's faces in millimetres by arris's
`ops::measure::mass_properties` (ADR-0047): a B-rep of more than one solid is fused first so
overlapping operands are not double-counted, and any separate bodies are combined by the
parallel-axis theorem; a B-rep with no positive volume is refused by
`BrepError::Eval(EvalError::NoVolume)`.

`stampo-brep` also reads STEP, and is the only crate that reads or writes it (ADR-0018).
`stampo_brep::read(path, unit, deflection)` runs OpenCASCADE's DRAWEXE, which the user
installs, found on the `PATH` or named by `Reader::with_program`, as a child process in a
scratch directory of its own, on a copy of the file, so that no path reaches its Tcl
(ADR-0030); without it, reading is refused by `ReadError::NoProgram`. DRAWEXE triangulates
the shape to the deflection and writes each face as a binary STL, and, where every face
has a label in its document, each face's name; the reader takes the faces in that order.
A file read gives a `Triangulation`, no B-rep: its points, `f32` as the STL holds them,
joined by their bits and converted from the millimetre OpenCASCADE reads into to the unit
the caller states (ADR-0019), its triangles, a triangle with two corners at one point left
out, the face each came from, and the faces' names, `Names::Named` or, where some face has
no label, `Names::Unnamed`. The reader refuses, by `ReadError`, a file past
`ReadLimits::DEFAULT` (64 MiB, 2¹⁶ faces, 2²² triangles, 300 seconds of DRAWEXE),
DRAWEXE's output without its result line (it exits with 0 when it reads nothing), an STL
whose length is not its count's or with a coordinate not finite, and triangles whose every
directed edge does not meet its reverse exactly once. Triangulating is what costs, and the
file sets its size against the deflection, so DRAWEXE's script refuses before it a
deflection under a hundred-thousandth of the shape's bounding box's diagonal
(`ReadError::TooFine`) and faces past the limit, and after it triangles past the limit,
before any face is written; DRAWEXE is stopped past its seconds, and no file it writes is
read past what the limits let through. What DRAWEXE gives back is taken by `stampo_brep::take`,
public so that it is fuzzed apart from the program. Turning the mesh into an SDF
is `colino`'s, on the user's side. A B-rep read is not a node of a graph. A file is
untrusted input: `stampo-brep` joins `UNTRUSTED_INPUT`, and what it cannot read is refused
by a structured `ReadError`: the limit passed, DRAWEXE's last line when it read no shape,
the face by its number and what is wrong with its triangles, or the directed edges left
unmatched. Booleans of B-reps, and
writing a B-rep read back with generated shapes, are not in it.

## 7. Interface to users

| | |
| :--- | :--- |
| **Input** | a shape graph (`stampo-param`'s types, or their serialization), carrying its unit of length (a closed set of units, ADR-0019), and evaluation settings: voxel size, in the graph's unit, band width, which outputs |
| **Output** | the SDF (a brodo `Grid` with its `GridMeta`, in the graph's unit, or a `GridView` file), Hermite data when the settings ask for it (§5.4), a mesh (STL), the measurements for making (§5.1), the field and its sensitivity to a parameter at points (`sensitivity(&graph, root, &settings, parameter, &points)`, §4.5), STEP (`stampo-brep`) |
| **Determinism** | the same graph and settings give bit-identical output, in parallel as well (ADR-0014, CODING.md Rule 22), so a user can cache and reproduce results |
| **Graph hash** | a function giving the stable hash of the canonical serialization (§4.4) |
| **The call** | `evaluate(&graph, root, &settings)` gives an `Sdf`: the `Grid<f32>`, and its `GridMeta`, named `sdf`, in the graph's unit and the settings' voxel size, voxel `i` mapped to its corner as brodo's SDF convention has it, its free pairs `brodo.sdf.version`, `stampo.graph_hash` and `stampo.format`. `Settings::new(voxel_size, band)` takes both; `with_max_regions` sets the budget of leaf-sized regions all the shapes may consider together (2²² by default, at most 2³² − 1, the most leaves brodo numbers in a grid, so that no grid within it outgrows brodo's numbering), which `evaluate` counts from each shape instance's turned box, once per path from the root to it, a union's repeated operand being one, before allocating anything, refusing past it by `EvalError::OverBudget` naming the node; it counts apart, against the same budget, the regions the joins go over, a node of k ≥ 2 parts going over the regions below it ⌈log₂ k⌉ times once per path, those regions at most its box's, refusing past it by `EvalError::JoinsOverBudget` naming the node (ADR-0024); since patterns nest and multiply instances, each costing at least a region, enumerating the instances stops as soon as they pass the budget. `with_hermite` asks for Hermite data beside the SDF (§5.4). `stampo` re-exports brodo, so that a user names brodo's types at the revision stampo is built with |
| **Errors** | a failure to build a shape is a structured error naming the node that caused it; brodo's refusals while a grid is built are stampo's own invariants broken, which no input reaches, and name no node (ADR-0024); so are `EvalError::SdfRefused` while evaluating, `HermiteRefused` and arris's fast check refusing a solid stampo assembled, each variant's documentation naming what keeps input from it (ADR-0043). `NoNormal` is reached by no input known, and not shown unreachable |

## 8. What the tests show

The tiers and rules are TESTING.md's; these are the properties they establish.

| Property | Shown by |
| :--- | :--- |
| SDF | \|∇φ\| ≈ 1 within the band, and φ = 0 where the analytic shape's surface is: sphere, cylinder, torus |
| Booleans | agreement at every voxel with the smaller or the larger of the operands' distances, each worked out by its closed form (`tests/union.rs`, `tests/difference.rs`, `tests/intersection.rs`, TESTING.md T8); a blend's with the rolling ball's join of them (`tests/blend.rs`); a chamfer's with the bevel's join of them, its Hermite data's with its sign, fraction, normal and group, and its mesh's bevel edges kept by `dual_contouring` (`tests/chamfer.rs`); a shell's with the exact wall, max(e, −e − t) (`tests/shell.rs`) |
| Determinism | the same graph gives the same bytes; canonicalization and the hash are stable |
| Ties on the lattice | each sample's sign, the SDF's and Hermite data's, the solid's at the sample moved along the probe, decided exactly, and each plane crossing's normal its face's, on six fixtures of shared faces, a shared edge, a flush cut, coplanar faces, copies a quarter turn apart and a cylinder on a box, their faces on the lattice's corners and centres (`tests/ties.rs`, ADR-0044) |
| Cross-sections | golden images of representative shapes (an example impeller), which the agent also reads and inspects |
| Measurements for making | a shape with a known thin wall is reported where the wall is thinner than the thickness given |
| Mass properties | volume, centroid and inertia within 0.5 %, 0.5 % of the size and 1 % at a voxel of 1/50 against closed forms by the parallel-axis theorem: a cylinder, a sphere, a torus, a hollow cylinder, a cylinder on a box, an L of two boxes, a box along the axes and turned; M1 at a millimetre against arris's integral over its fused B-rep; the estimate at least the error on each, on plates of half a voxel to eight, on a box whose faces lie on the lattice and on a sphere at 1/25, where Q22d found the estimate hardest (`tests/mass.rs`, ADR-0047) |
| Representability | a graph with an SDF-only node is refused by `stampo-brep` at compile time |
| Beam lattices | at every voxel of a cube's regions, off the lattice, five laws on both cells, the larger of the cube's value and every strut's capsule bit for bit; the same cut by a blade and by a shell; a law's slope bound above its slope sampled every 1e-3 and within twice it; a placed lattice, its points and a weighted law refused; its regions and lists counted (`tests/lattice.rs`, `tests/operand_kinds.rs`, `tests/budget.rs`, ADR-0059) |
| Sensitivity | ∂φ/∂p within 1e-10 of Richardson's extrapolation of differences of the field at p ± δ, δ/2, δ/4 (δ = 1e-4), one-sided towards a larger p at a tie, on 22 fixtures of shapes' constants, transforms, a pattern, joins and parts p does not reach, and within 1e-9 on 15 fixtures through a nearest point's search (scrolls, lofts, moved sweeps and thickenings, and an unreached map path); each part not carried through refused by name (`tests/sensitivity.rs`, ADR-0055) |
