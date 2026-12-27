# ADR-0030: B-reps are written by arris, and STEP is read by OpenCASCADE

- **Status**: Amended
- **Date**: 2026-10-27

## Context

Q2 asked how the B-rep is built and STEP written and read (ROADMAP.md §3): truck if its
spikes passed, otherwise an external process exchanging files, reading as well as writing.
Two spikes measured it, against truck's released crates (truck-modeling 0.6.0,
truck-stepio 0.3.0, truck-topology 0.6.0, truck-meshalgo 0.4.0, all Apache-2.0, published
2024-09-20) and OpenCASCADE 7.9.3 (LGPL-2.1), run as a program, its source never read
(AGENTS.md S1).

Writing (`spikes/q2-truck-write/REPORT.md`, 2026-10-27), verified there:

- A thickened blade is 42 bicubic patches fitted through its zero set, within 3.3 × 10⁻⁶
  of it at 33 × 65 points; truck's solid is valid and its triangulation closed. truck fits
  nothing through points: the spike's own fit is 111 lines.
- OpenCASCADE reads truck's STEP as valid solids, the plate's volume 19.9142 against the
  known 19.914 085, and finds a face missing or turned over. An impeller is written as
  eight solids apart, which OpenCASCADE fuses into one valid solid; truck's own union,
  truck-shapeops, brings C back through `vtk`.
- truck writes every face's name empty, `FILE_NAME`'s author and organization as lists of
  lists, no curve of an edge on its surface, and the millimetre alone. Names written into
  the text after truck survive OpenCASCADE's reading.
- truck's tree adds 45 crates to stampino's 35 and compiles no C; it links CoreFoundation
  on macOS through chrono; the project's cargo deny fails its advisories on two
  unmaintained crates under truck's base, `cgmath` (RUSTSEC-2026-0196) and
  `proc-macro-error` (RUSTSEC-2024-0370).

Reading (`spikes/q2-truck-read/REPORT.md`, 2026-10-27), verified there: of 19 files, 16
written by OpenCASCADE, truck reads 10 as it should. It refuses every face with a seam, a
cylinder, a cone, a torus, a loft, a round hole (`Two same vertices cannot construct an
edge`); it reads no unit and no placement; it drops faces' names. Of 1000 broken files it
panics in 52, drops faces without an error in 75, and names no entity in 806 errors.
OpenCASCADE reads all 19 as valid, in millimetres.

Measured for this record (2026-10-27): OpenCASCADE's DRAWEXE, from a Tcl script, writes
each face of a file read as its own triangulation; joined, they are closed and oriented
for the cylinder, the torus, the round hole and the named box, which truck refused or read
without names, each face's name read from the document's labels, the inch file's in
millimetres. Whether the labels' order is the faces' order was not checked.

## Decision

The owner's:

1. **Writing is truck's.** `stampino-brep` builds the B-rep with truck and writes it with
   truck-stepio: surfaces fitted through points by its own interpolation, faces' names and
   the header's `FILE_NAME` written into the text after truck, parts written as solids
   apart, no union.
2. **Reading is OpenCASCADE's, as an external process.** `stampino-brep` runs OpenCASCADE's
   DRAWEXE with its own Tcl as a child process, exchanging files: each face's triangles
   and name come back and become ADR-0018's mesh. What the program cannot read, or a file
   it gives back that the reader cannot take, is refused by a structured error; the
   reader checks the faces, the closure and the size it gets. ADR-0018 moves reading with
   writing only when writing moves; reading alone moves here, both kernels still in
   `stampino-brep` alone.
3. **truck's exceptions are allowed.** The two unmaintained crates under truck's base join
   `deny.toml`'s advisories as exceptions, with their reason, and CoreFoundation, linked on
   macOS, is ADR-0005's exception. Being a rule change, it lands whole with the unit that
   adds truck to the workspace, its check shown to fire then (AGENTS.md, "Changing the
   rules"); until then nothing in the workspace needs it.
4. **OpenCASCADE is the user's to install.** stampino neither ships nor links it; reading
   without it is refused by a structured error naming what is missing. `stampino-brep`
   joins `UNTRUSTED_INPUT`: what it reads from the child's files is fuzzed (TESTING.md
   T6). Only macOS with Homebrew's 7.9.3 is measured; other systems and versions are not.

## Consequences

- ARCHITECTURE.md §6 states truck for writing and OpenCASCADE for reading; ADR-0018's
  decision that a file read gives a B-rep holds for truck's B-rep built from what
  OpenCASCADE gives back, or is revisited by the plan of `stampino-brep`'s reading.
- A user who reads STEP installs a 166 MB program under LGPL-2.1; one who only writes does
  not.
- truck has had no release since 2024-09-20 though its repository moves (its last commit
  2026-10-26): a fix stampino needs in truck waits for a release, or is worked round.
- An external program's output varies with the user's installation; the reader's checks
  of faces, closure and size are what stand against that.

## Amendment (2026-10-27, writing's first unit)

The plan of `stampino-brep`'s writing found that the points a face is fitted through come
from `stampino`'s evaluators (`stampino::surface::Ruled`, `stampino::law::value`), which
ARCHITECTURE.md §2 did not let `stampino-brep` depend on; the writing spike used them. The
human decided (2026-10-27):

1. `stampino-brep` depends on `stampino`, after it in `LAYERS`, rather than the evaluators
   moving into `stampino-param`; brodo comes with it.
2. The first unit builds a thickening of a ruled surface; every other root is refused by a
   structured error naming it, until a unit builds it: the pattern and the union as solids
   apart, the composite, the cylinder, the extrusion and the revolution, the scroll. A
   difference needs a Boolean, which the design does not hold yet, and is put to the owner
   when it comes.
3. The caller states the graph's unit, and lengths are converted to the millimetre, the one
   truck writes.
4. The header's time stamp is fixed, so that the same graph gives the same bytes
   (ADR-0014); `FILE_NAME` names the file by the graph hash. truck's own default stamps the
   time of writing, to the microsecond.
5. A face is named `n<node>/f<k>`, the node its solid was built from and its place in the
   shell.
6. ISO 10303-21's published editions are sold; its third edition's working draft,
   ISO TC 184/SC4/WG11 N304 of 2015-07-30, is public (steptools.com, read 2026-10-27), and
   TESTING.md T12's test reads the text by that draft's syntax: its first and last tokens,
   its header's three records in order, each instance named once and each reference
   defined. Its geometry is read by OpenCASCADE, in a test ignored where DRAWEXE is not
   installed.

Measured (2026-10-27): with truck-stepio's default features off, writing compiles and its
text is the same bytes in three processes once the time stamp is fixed; a blade's faces
lie within 6.1 × 10⁻⁵ of its zero set; the plate's volume by the divergence theorem 19.914 220
against 19.914 085 exactly, and OpenCASCADE 7.9.3 reads it as one valid solid of 42 faces,
19.9142, every face's name kept.

## Amendment (2026-10-28, patterns and unions)

The plan of writing's second unit, the circular pattern and the union as solids apart,
found that copies of one node share its faces' names, and that a pattern's copies may be
many. The human decided (2026-10-28):

1. `stampino-brep` walks the union and the pattern itself, refusing by name any other node
   it reaches; the copies' angles are those of `stampino::copy_angle`, made public, so
   that they are the SDF's bit for bit.
2. Each distinct instance, a node at an angle, is one solid, however often it is reached,
   ordered by node and then by angle, as evaluation orders them.
3. A face is named `n<node>/c<j>/f<k>`, j the solid's place among the node's copies in
   that order; decision 5 above is so amended, a lone solid's faces now `n<node>/c0/f<k>`.
   ADR-0038 replaced both on 2026-11-20 by the name of the SDF's face each face is built
   from.
4. A B-rep is built of at most 1024 solids, counted before any is built, past which it is
   refused by `BrepError::TooMany` naming the pattern whose copies pass the limit.
5. A node's solid is fitted once, and each copy is it turned: truck's
   `builder::transformed`, by the matrix of the angle's sine and cosine.

Measured (2026-10-28): a blade's solid is built in 38 ms at opt-level 1 and turned in
0.1 ms, each turned vertex exactly the blade's turned by the angle; its STEP text is
478 583 bytes, so that 1024 come to about 490 MB; in a text of three copies each of the 126
names is on the face it names, by the first control point of its surface; OpenCASCADE
7.9.3 reads them as three valid solids of 126 faces with no free edge, 61.9118, three
times 20.6373, every name kept.

## Amendment (2026-10-28, composites)

The plan of writing's third unit, the composite, written as its root at its angle, asked
whether a face's name says which composite it lies in: as a path, the Hermite groups'
`<template><node>/copy k of <node>/`, written on each solid, or not at all. The human
decided (2026-10-28) that it does not: a face's node and copy name it already, a path is
the first of several a shape may be reached by, and a voxel's source does not name its
composite either (ARCHITECTURE.md §4.2).

## Amendment (2026-10-28, exact faces)

The plan of writing's fourth unit asked whether the cylinder, the extrusion and the
revolution are fitted through points, as a blade is, or built exact by truck's sweeps:
`rsweep` turning a point or a profile a full turn about z, in three thirds,
`try_attach_plane`, and `tsweep` (truck-modeling 0.6.0, `src/builder.rs`, read in its
source). The human decided (2026-10-28):

1. A node whose surfaces truck's sweeps make exactly is built by them, its faces planes,
   rational B-spline surfaces and surfaces of revolution; decision 1 above, surfaces
   fitted through points, holds for the others, a thickening among them.
2. The unit is split in three: the cylinder; a polygon's extrusion and revolution; curve
   profiles.

Measured (2026-10-28, a probe on a copy of the workspace, 1.18 s, 0.20 GB): a cylinder of
radius 1.6 from z = −1 to 4, its rim swept a full turn and its disc swept up, is five
faces, the bottom disc, the side in three thirds, the top disc; its triangulation is
closed, its points within 6.7 × 10⁻¹⁶ of the radius, its signed volume +40.095 against
πr²h = 40.212; OpenCASCADE 7.9.3 reads it as valid, 40.2124. Swept down, it is turned
inside out, closed all the same, its signed volume negative, and OpenCASCADE reads it as
valid with a positive volume: the sweep's direction, not a check downstream, keeps its
faces pointing out. A polygon's extrusion and a revolution clear of the axis are exact as
well, turned inside out by a profile wound the other way; a revolution touching the axis,
by `builder::cone`, leaves 14 directed edges repeated in its triangulation, and
OpenCASCADE reads 16 962.5 against 16 964.6: not explained, left to its unit.

## Amendment (2026-10-28, a polygon's profile)

A probe for the second part (2026-10-28, a copy of the workspace, 25 s with its compile,
0.57 GB) explained the revolution's deficit. truck has no edge from a vertex to itself
(truck-topology 0.6.0, `Edge::try_new`, `Error::SameVertex`), so a face that meets the axis
at a point, a disc's third or a cone's side, is written with a point for its edge there;
OpenCASCADE 7.9.3 reads each such face about 3 × 10⁻⁴ short in area (a disc's third of
radius 1, 1.04688 against π/3; a cone's side 1.48052 against 1.48096), and every one of the
14 repeated edges lay at such a point. Faces clear of the axis read exact. The profile
turned without its run along the axis and the two edges from it, and the two circles left
open closed by planes, has a closed triangulation and reads exact (the hub 16 964.6; a
cylinder of radius and height 1, 3.14159). Only an edge from the axis perpendicular to it
can be closed so. A profile wound anticlockwise in (ρ, z) gives a revolution turned inside
out, as one wound clockwise gives an extrusion so.

The human decided (2026-10-28):

1. A revolution leaving the axis at a cone's apex, by an edge not perpendicular to it, is
   refused with an error naming the node, not written with OpenCASCADE's deficit; so is one
   meeting the axis at a lone vertex or along more than one run of edges. A cone with an
   apex is left open.
2. A polygon crossing itself is refused by `stampino-brep`, its edges tried in pairs: the
   evaluator's even-odd rule fills it, but no face bounds what it fills.

Each profile is wound by the sign of its area, whichever way it runs.

## Amendment (2026-10-28, curve profiles)

A probe for the third part (2026-10-28, a copy of the workspace, 26 s with its compile,
0.59 GB) set a closed curve's NURBS in space, cut at its knots, a curve of one span in two
halves, since truck has no edge from a vertex to itself, and extruded and turned it by
truck's sweeps. Each solid's triangulation was closed and OpenCASCADE 7.9.3 read it as valid
and exact: a circle of radius 1 extruded by 1, six faces, 3.14159; the circle about
(ρ, z) = (3, 0) turned, a torus of twelve faces, 59.2176; a cubic closed curve of area 2.6,
by Green's theorem, extruded by 2, 5.2; a cubic loop of one span, 1.35. A curve wound the
other way turned each inside out, as a polygon does. The pair check of decision 2 above
took 0.72 s at 20 000 vertices (release build), growing as their square, about 18 s at the
100 000 a graph read takes, and hours at a curve's 16 samples a span.

The human decided (2026-10-28) that a profile crossing itself is found by sweeping a line
across its edges (Shamos and Hoey), in place of every pair of edges tried, a curve's
across the polygon through the samples that give the SDF its turn: a crossing between two
samples may be missed. 100 000 vertices are checked in 15 ms (2026-10-28).

## Amendment (2026-10-29, scrolls)

A scroll's profile turns while its centre and its scale change with the angle, which no
sweep of truck's makes exactly, so its sides are fitted, as decision 1 above has it. W5's
probes (2026-10-28, a copy of the workspace) measured M1's outer scroll's side, a 24-gon's
edge from ρ 46 to 54 scaled 7 to 12 turned 1.9π, fitted through points along the turn
against its definition: 3.6 × 10⁻² mm at 17 points, 2.26 × 10⁻³ at 33, 1.42 × 10⁻⁴ at 65,
8.9 × 10⁻⁶ at 129, a circle's span the same at 9 points across or 17. truck's
`builder::try_attach_plane` finds its plane from the edges' control points (truck-modeling
0.6.0, `src/builder.rs` and `src/geom_impls.rs`, read in its source), which a scroll's end's
fitted edges keep in the end's half-plane.

The human decided (2026-10-29):

1. A point at least every π/64 of turn along a piece, and five: M1's at 123 points,
   1.07 × 10⁻⁵ mm from its zero set (measured 2026-10-29).
2. A full turn whose ends meet within 10⁻⁹ mm is closed on itself, without ends; one whose
   ends do not meet is refused.
3. A point the faces are fitted through on the axis or past it is refused, as is a scale
   not above zero there; both may miss one between the points.
4. The turn is cut at each knot inside its laws' domains, where a law may bend.
5. A B-rep's faces are fitted through at most 2²⁰ points, counted before any is built.
6. A difference, M1's volute, needs a Boolean of B-reps: an open question, Q7, answered by
   a spike.

Built (2026-10-29), two things the plan did not hold, put to the human before the commit:
a full turn is cut at its half too, truck having no edge from a vertex to itself
(`Error::SameVertex`, met building one piece); and the interpolation's Gauss–Jordan
elimination, the same matrix for each number of points, is recorded once for each number
and replayed on each set of points, the same operations in the same order, so the same
bits (a blade's STEP the same bytes; a test against eliminating each time). A scroll at the
limit, a 4096-gon turned 126.5π/64 through 2²⁰ points, took 7.9 s in the dev profile
eliminating each time, and 0.58 s replaying. OpenCASCADE 7.9.3 reads M1's outer scroll as
one valid solid of 26 faces, 86761.4 against Pappus's 86761.45 (2026-10-29).

## Amendment (2026-10-30, reading's first unit)

Measured for the plan of `stampino-brep`'s reading (2026-10-30, OpenCASCADE 7.9.3): DRAWEXE
writes each face of a file read as a binary STL (`writestl`), and each face's name from its
label (`XGetShape`, `GetName`) where the document has a label for every face; of the
reading spike's 16 files and three stampino wrote, every triangulation, joined by its
points' bits, is closed and oriented, a sphere's once two triangles with two corners at
one point are left out, the assembly placed, the inch and metre files in millimetres.
Matching each face to its label by comparing shapes took 66 s for 6144 faces; taking the
faces from the labels, 1.8 s and 0.64 GB. DRAWEXE exits with 0 when it reads nothing. The
human decided (2026-10-30): a file read gives a triangulation and no B-rep, revising
ADR-0018's first decision; the exchange is a binary STL a face, its points `f32`, about
7.6 × 10⁻⁶ mm at 100 mm; the faces are named from the labels where every face has one, and
otherwise none is; the reader's limits are 64 MiB, 2¹⁶ faces and 2²² triangles; DRAWEXE is
found on the `PATH`, or named by the caller. `stampino-brep` joins `UNTRUSTED_INPUT` with
its fuzz target, in the unit after. Its tests: refusals before or without the program in
the gate; a cylinder, M1's outer scroll and a pattern of prisms read back named and
closed, the cylinder's and the prisms' volumes against the exact ones, and a shell with
a face taken out refused,
ignored without DRAWEXE (0.62 s, 0.06 GB). Eleven breaks, each failing where its spec says.

## Amendment (2026-10-31, arris writes)

W6, M1's volute, is a difference of B-reps, which truck-shapeops 0.4.0 does not build
(Q7, `spikes/q7-truck-boolean`). arris 0.9.1 (MIT OR Apache-2.0, its provenance accepted
by the human, ADR-0007) cuts the volute from the STEP stampino writes, valid to
OpenCASCADE and the same bytes in two processes, after reading M1's outer scroll in 6.3 s
(`spikes/q7-arris/REPORT.md`). Two spikes asked whether arris could build stampino-brep's
B-reps instead. Rebuilt from truck's geometry, every kind of solid W1 to W5 build is valid
to OpenCASCADE, of truck's volume, every one of its 247 faces where its name says, and the
same bytes in two processes; its pcurves fitted by `pcurve_on` took 6 to 9 s a blade or
scroll (`spikes/q8-arris-write/REPORT.md`). Built as a native writer would, each edge of a
fitted face given its exact pcurve, a line along its surface's boundary iso-line, arris
builds a blade in 0.006 s and the scroll in 0.005 s with its fast check, truck 0.018 s and
0.002 s; its full check took 108 s and 287 s, timed on a quiet machine
(`spikes/q8-arris-native/REPORT.md`).

Measured for this record (2026-10-31, `cargo deny check` on a copy of the tree with arris
0.9.1, default features off, added to `stampino-brep` beside truck): it passes, the crate's
normal dependencies 122 against 96, with one more duplicate warned of, `approx`.

The human decided (2026-10-31) that `stampino-brep` builds its B-reps and writes their
STEP with arris, in place of truck, as the native spike built them; decision 1 above is so
revised, and reading stays OpenCASCADE's, decision 2. Asked how, the human decided
(2026-10-31):

1. **In stages.** The first unit writes with arris and builds a thickening, the pattern and
   the union in it; every shape not yet moved is built by truck and its solid rebuilt in
   arris from truck's geometry, as the first Q8 spike rebuilt it, until a unit moves it.
   truck leaves the workspace in the last unit, its `deny.toml` exceptions with it, a rule
   change of its own; the difference comes after.
2. **Analytic surfaces where a shape is exact.** A cylinder, an extrusion's and a
   revolution's faces take arris's planes, cylinders, cones and tori, a face with a seam
   where arris has one, so that their faces and the `f<k>` that number them change;
   whether a cone's apex can then be written, refused today, is measured by that unit's
   probe before it is decided.
3. **The fast check in every write, the full check in tests.** Each solid is checked at
   `Level::Fast` when it is built; `Level::Full` runs in the gate's tests on shapes it
   checks within their time, and on blades and scrolls in tests ignored by default, run by
   hand, as the DRAWEXE tests are.

## Amendment (2026-10-31, W6's first unit)

The plan of the first unit asked how stampino-brep's API gives arris's solids and how a
pattern's copies are turned. The human decided (2026-10-31) that `Brep` gives arris's model
and bodies, arris re-exported in place of truck, and that each copy is the node's solid
with its points, its curves' and surfaces' points and frames mapped by the angle's sine and
cosine, as truck's copies were, rather than moved by arris's `transform`, whose quaternion
put a blade's vertices 1.8 × 10⁻¹⁵ off (measured 2026-10-31).

Building it, two things the staging of decision 1 above did not foresee were measured
(2026-10-31, the dev profile): `pcurve_on` took about 19 ms an edge's use on truck's
surfaces of revolution rebuilt as rational NURBS, so that a revolution at the limit of
2¹⁶ faces would take over an hour; and on a scroll of a 4096-gon, at the limit of points,
the ends' edges, fitted through points of their planes, lay 10⁻⁷ off them, which
`pcurve_on` refuses. Put to the human, the human decided (2026-10-31) that the first unit
builds the shapes whose faces are exact in arris too, decision 2 above with it, and that
only the scroll is rebuilt from truck's solid; a cone's apex stays refused until its probe.

Built (2026-10-31): a polygon's extrusion and revolution are arris's sweeps, a cylinder a
circle's extrusion; a curve's extrusion and revolution are NURBS faces, a span's each,
built by stampino-brep; a blade's patches and a scroll's sides are NURBS faces whose edges
are their boundary rows, with exact pcurves; a plane's edges are drawn by their control
points projected, the face, its edges and their vertices at twice the farthest of them from
the plane. A cylinder is three faces, a revolution a face for each edge off the axis (M1's
hub five, a torus four), a curve of one span one closed edge. Every solid passes the fast
check; the full check passes an L's extrusion, a cylinder, a ring, M1's hub, a circle's and
a cubic loop's extrusions in the gate; a torus, a blade and M1's outer scroll, past the
gate's time, were checked by hand, the three in 465 s and 0.17 GB in the dev profile
(2026-10-31). TESTING.md T1 lets a test be ignored only for what the repository lacks, not
for its time, so decision 3 above could not hold as stated; put to the human, the human
decided (2026-11-01) that the full check of a solid past the gate's time is run by hand in
the unit that changes how it is built, and its result recorded here. OpenCASCADE 7.9.3 reads each shape of its tests as valid, of its volume, every
face named.

Measured at the limits (2026-10-31, the dev profile, a quiet machine): 2¹⁶ faces of an
extrusion are built and written in 5.3 s, 1.75 GB; 1024 blades are built in 3.0 s and
written in 1556 s, 2.69 GB, arris's writer integrating each solid's volume to sort its
shells, about 1.4 s a blade, in a release build too. Put to the human, the human decided
(2026-11-01) that the unit closes with these costs recorded, and that what writing costs,
a writer of stampino's own or lower limits, is decided after it.

## Amendment (2026-11-01, the scroll in arris)

The scroll is built in arris: each side's piece is a patch fitted through its points, its
edges its boundary rows, and each end a plane on the sides' edges there, as the Q8 native
spike built it; `convert.rs`, which rebuilt truck's solid, and `fit.rs`'s truck edges and
faces went with it. Measured at the limits before the plan (2026-11-01, the dev profile,
`scripts/audit/timed.py`): a scroll of 2²⁰ points, 4098 faces, is built and checked fast in
0.80 s and written in 100 s, 1.06 GB, the load rising to 9.42 by its end; one of 65 474
faces in 4.65 s and 555 s, 1.52 GB; 1024 copies of M1's outer scroll are built in 2.28 s,
0.44 GB, one written in 0.53 s. The writing is arris's, the cost the amendment before this
one left open. M1's outer scroll passes the full check in 303 s, 23 MB.

A full turn was cut at its half, and a curve of one span into two halves, truck having no
edge from a vertex to itself. With the cuts dropped, a probe built every test's scroll
closed, the full turn's four faces in place of eight, and OpenCASCADE read each valid.
Put to the human, the human decided (2026-11-01) that both cuts are dropped, as extrusions
and revolutions dropped theirs: a full turn is a piece for each of its laws' spans, a curve
of one span one closed edge, and the sides' `f<k>` change with them. Checked by hand
(2026-11-01, the dev profile): a circle's full turn passes the full check in 150 s, its
report leaving one pair of faces, f0 against f1, undecided, and a cubic loop of one span
turned half a turn in 0.20 s; the load rose to 9.47 by the end. `BrepError::Topology`,
which no solid gives now, stays until truck is taken out.

## Amendment (2026-11-01, truck taken out)

truck left the workspace, as decision 1 of the amendment of 2026-10-31 staged it:
truck-modeling, truck-stepio and truck-meshalgo, `BrepError::Topology`, which no solid gave
any more, and `deny.toml`'s two exceptions for truck's base (ADR-0005, amended). The human
approved it (2026-11-01). `docs/tools/truck.md` stays, the record of the spikes that still
build with truck. `fuzz/accepted/Cargo.lock`, which no build in the gate refreshes, was
found without arris since the first unit, and was refreshed with it.

## Amendment (2026-11-01, the difference)

A difference is built as one solid: its operands, each a shape or a difference, built
apart and cut by arris's `ops::cut`, each face named after the operand's face it is a piece
of, by its id where the cut left it whole and by the cut's provenance where it is a piece.
Measured before the plan (2026-11-01, the dev profile, `scripts/audit/timed.py`): M1's
volute, the outer scroll less the passage, then less the room, is cut in 19.9 s and 3.6 s;
two scrolls of a 12-gon, 26 faces, are cut in 7.6 s, of a 24-gon, 50, in 20.8 s, of a
48-gon, 98, in 65 s, of a 96-gon, 194, in 235 s, the time near the square of the faces.
Put to the human, the human decided (2026-11-01) that the gate tests small differences and
the volute, past the 10 s a test binary may take, is run by hand; that the shapes a
difference is cut from have at most 200 faces between them, counted before any is built
(`BrepError::TooManyToCut`); and that a difference is a single solid, a union or a pattern
as its operand refused. Checked by hand (2026-11-01, the dev profile,
`scripts/audit/timed.py`): the volute is built in 23.6 s, 50 faces each named, of volume
40 209.39, passes the full check in 570 s, 95 MB, and is written in 1.0 s; OpenCASCADE
reads it valid, one solid of 50 faces with no free wire, of volume 40 209.4, 50 names.

## Amendment (2026-11-02, the fusion)

A B-rep's solids may be fused into one by arris's `ops::fuse_many`, so that a part reaches a
CAD as one solid. Measured before the plan (2026-11-02, the dev profile,
`scripts/audit/timed.py`, docs/tools/arris.md): M1's impeller, its hub and 7 blades, 299
faces, is fused in 20.0 s into one solid of 187 faces, each named, which OpenCASCADE reads
valid, of the volume of its own `bfuse` of the solids apart, 20 448.5; 28 blades, 1181 faces,
in 463 s; two scrolls one inside the other, 300 faces, in 592 s and 24 MB, as long as their
cut, a fusion and a cut being one decomposition in arris. At the limits of a B-rep, 2¹⁶
faces or 1024 solids, the time near the square of the faces gives days, extrapolated, not
run. arris refuses 56 blades crossing one another and two scrolls crossing each other, which
are written apart today. Put to the human, the human decided (2026-11-02):

1. A fusion is asked for by `Brep::fused`; `brep` and its output are unchanged, so that a
   B-rep arris cannot fuse is still written apart.
2. A B-rep is fused with at most 300 faces, counted before any is fused, past which it is
   refused by `BrepError::TooManyToFuse` naming the root, a limit of its own apart from the
   200 faces of its differences, which M1's impeller's 299 would pass.
3. Each face is named as a difference's: after the face it is a piece of, by its id where the
   fusion left it whole and by the provenance where it is a piece, the two sharing one
   function.
4. Every solid the root reaches is fused: a union's operands, a pattern's copies, a
   difference's solid. Solids that do not meet are the one solid's lumps, which arris writes
   as solids apart.

M1's impeller fused, past the 10 s a test binary may take, is run by hand. Checked by hand
(2026-11-02, the dev profile, `scripts/audit/timed.py`): fused, written and read back by
OpenCASCADE as one solid of 187 faces with the names written, of the volume of `bfuse` of
the 8 solids written apart within 0.5 %, in 50.2 s and 0.29 GB.

## Amendment (2026-11-02, crossing refused before)

A profile crossing itself is refused before a B-rep is built: a polygon when its node is
added and a curve where its turn is taken, by the sweep this record's curve profiles
amendment chose, moved to `stampino-param` (ADR-0012, amended the same day, which the human
decided). `ProfileProblem::Crossing` and `stampino-brep`'s own sweep and samples leave; a
curve crossing itself reaches the B-rep as `BrepError::Eval(EvalError::Crossing)`, naming
the curve, its scroll's and its extrusion's alike.

Since R3's unit a curve crossing itself is refused when added too, so that none reaches the
B-rep, and a turned profile touching the axis at a lone point likewise; one meeting it along
more than one run is an `SdfOnly`, which `brep` does not take (ADR-0012, amended 2026-12-27).

## Amendment (2026-11-04, the axis over the whole turn)

Decision 3 of the scrolls amendment checked the axis and the scale only at the points a
scroll's faces are fitted through, and a scroll reaching the axis or scaled to −0.5 between
two of them was built (measured 2026-11-04 on a copy of the workspace, both at t = 3/8 of a
turn of π/32 whose points are at quarters). On a piece of the turn, between its laws'
knots, both laws are polynomials over their weights, so ρ = ρc + s·u at the profile's least
u is a quotient of polynomials; in Bernstein form a polynomial lies between its least and
largest coefficients (Farouki and Rajan, "Algorithms for polynomials in Bernstein form",
1988, not read here), so the least numerator over
the largest denominator bounds it. Checking ρc and s apart would refuse ρc from 50 to 100
scaled 1 to 2 at u = −40, clear by 10 everywhere. With no margin, the spike showed a scroll
touching the axis at t = 3/10 clear by rounding, and the check built shows one 5 × 10⁻⁸ mm
off it clear (a T3 break). Measured (2026-11-04, dev profile): 21 839 pieces,
two laws of degree 25 at 2¹⁶ faces with a triangle, checked in 1.45 s, 48 MB, the scroll
itself built in 12.1 s, 0.55 GB. The human decided (2026-11-04):

1. A scroll is built only where ρ and the scale are shown more than 10⁻⁷ mm, arris's
   default length tolerance (arris-math 0.9.1, `Precision::DEFAULT`), over its whole turn;
   a piece is halved until its coefficients show it or an end of a half does not, and one
   halved 52 times and still not shown is refused.
2. A curve's least u is bound by halving its spans the same way, within 10⁻¹² of it, not by
   its control points, which would refuse a curve whose controls reach where it does not.
3. The checks at the fitted points leave, one mechanism for one purpose (PLANNING.md §4).

Built (2026-11-04), one thing the plan did not hold: the plan took a piece's polynomial
from arris's `NurbsCurve::segment`, which refuses knots arris does not take, an inner knot
repeated past the degree among them, while a law's knots need only not decrease
(`stampino-param`); the coefficients are each the blossom of the span's controls at the
piece's ends (Ramshaw, "Blossoms are polar forms", 1989, not read here), de Boor's algorithm with an argument for each
level, the project's own.

## Amendment (2026-11-04, a pattern's copies one at a time)

Decision 4 of the patterns and unions amendment, at most 1024 solids, was held by two
checks: a pattern's count against the limit, before its copies were listed on the walk's
stack, and the count of solids found. They refuse the same graphs naming the same pattern,
so no test told them apart. Measured (2026-11-04, a copy of the workspace, dev profile):
without the first, a pattern of 10⁸ copies held 2.40 GB before the second refused it, in
0.19 s, against 83 µs with it; with it, 99 998 nested patterns of 1024, within a graph
read's limits (100 000 nodes, 10 000 copies a pattern), held 2.48 GB, each level's copies
listed at once. The human decided (2026-11-04): a pattern's copies are walked one at a
time, the walk keeping for each pattern its next copy, and the pattern's own check leaves,
the count of solids the one check of the limit. Walked so, the nested patterns are refused
in 9 ms holding 23 MB, and a pattern of 2³² − 1 copies in 0.15 ms holding 2.7 MB (the same
day).

## Amendment (2026-11-04, the cone's apex measured in arris)

Decision 1 of 2026-10-28 refused a revolution leaving the axis at a cone's apex, from
OpenCASCADE's reading of truck's apex, a face 3 × 10⁻⁴ short in area; since arris writes,
the apex stayed refused until measured. The apex spike (`spikes/apex-arris/REPORT.md`,
2026-11-04) turned three such polygons, a cone, a double cone and a cone under a cylinder,
and a quarter circle's fan to its apex at the limit of 2¹⁶ faces, by `arris::ops::revolve`
as `revolution.rs` turns a polygon. Each passed arris's check at `Level::Full`; OpenCASCADE
7.9.3 read each written file as one valid solid with no free boundary and no face turned,
its volume and each face's area, the apex's among them, as by hand to the six figures it
prints; arris writes the apex as a vertex where the seam ends. At the limit the fan took
1.11 s to turn and 141 s in all with the full check, as its control flat at the top did.
Whether the refusal is lifted is put to the human; until then it stands.

The human decided (2026-11-04) that the refusal is lifted and `ProfileProblem::Apex`
removed. Lifting it, the cone was refused all the same, "a degenerate edge": arris puts in
the apex's face's loop an edge of no curve (`EdgeGeometry::Degenerate`), which its STEP
writer leaves out, and stampino-brep's solid held apart from the model, from which each
copy is turned and assembled, gave every edge a curve. The spike had written arris's body
as it was, not along that path (PLANNING.md §3). Put to the human, the human decided the
same day that the solid's edges carry a degenerate edge as arris does, its curve absent,
turned as nothing and assembled as `EdgeGeometry::Degenerate`. Its tests: a cone and a
double cone each way round built, passing the full check, of their volume; a pattern's
three copies of the cone passing it; the cone's two faces counted as built; and
OpenCASCADE reading the cone as one valid solid of 1047.2, 1000π/3 to six figures, run by
hand. The apex refused again, and the degenerate edge refused by the solid, each failed the
cone's test.

## Amendment (2026-11-08, Q11: the intersection and placement)

M3 asked whether arris intersects and places stampino's solids (ROADMAP.md Q11). Q11's spike
(`spikes/q11-arris-common/REPORT.md`, 2026-11-08) built each kind of solid with
stampino-brep's own `brep` and, in the dev profile against arris 0.9.1, moved it by
`ops::transform` and `ops::mirror` and intersected pairs by `ops::common`, OpenCASCADE 7.9.3
reading every file written.

1. **Placement is arris's.** A translation, a turn about a slanted axis and a mirror in a
   slanted plane each gave, for every kind of solid, a solid OpenCASCADE read as valid with
   no free boundary, leaving nothing either way in `bcut` against the same solid moved by
   OpenCASCADE's own command (verified, the report); each result's k-th face is made from
   the solid's k-th alone, so that a face's name carries over by its place. A B-rep's
   transform node is built by them. arris has no scaling (verified, arris-math 0.9.1's
   `isometry.rs`): how a uniform scale reaches a B-rep is the transform node's unit to
   plan, not decided here.
2. **The intersection is arris's `common`, refusals reported as a cut's are.** It gave
   results valid to OpenCASCADE and of its `bcommon`'s volume for planes, cylinders and a
   torus, three of them of the exact volume to six figures, and for a blade of 42 fitted
   faces against a cylinder, every face named after an operand's (verified, the report). It
   refused M1's outer scroll against a cylinder through it and a blade against itself
   turned, a section's turning point it could not resolve, as `fuse_many` refuses crossing
   solids; those are reported as `BrepError::Kernel` naming the node, the SDF unaffected
   (ADR-0013). Solids apart are refused as `Boolean(Empty)` and solids sharing only a face
   as `Input(ZeroThickness)`: what a B-rep of an empty intersection is, is the
   intersection's unit to plan.
3. **Not measured**, and so not relied on: other crossings of a scroll or a thickening,
   more than two operands, a difference as an operand, and a release build.

The human accepted this amendment on 2026-11-08.

## Amendment (2026-11-08, the intersection)

M3's intersection was built on the first amendment of this date: `Intersection`, two
operands, its field the larger of theirs, and in a B-rep one solid made by arris's
`common`, as a difference is by its cut.

1. **Two operands**, as arris's `common` takes and as a difference has; more than two was
   not measured (the amendment above, 3).
2. **What has nothing in common is refused.** Solids apart, or touching on a face alone,
   are refused by arris, `BrepError::Kernel` naming the intersection, as other refusals
   are; the SDF of the same graph is evaluated, empty where it is (ADR-0013).
3. **An intersection's shapes have at most 52 faces between them**, and a difference's
   with an intersection among it, counted apart from the 200 differences alone are cut
   from: `common` of two scrolls of a 24-gon, 52 faces, took 688.79 s and 15 MB in the dev
   profile (`scripts/audit/timed.py`, 2026-11-08), some thirty times their cut's 21 s; the
   200 a cut is held to would have let one run for hours. A blade against a cylinder, 45
   faces, is within it.

The human accepted this amendment on 2026-11-08.

## Amendment (2026-11-08, the transform)

A transform's B-rep (ADR-0017, amended 2026-11-08) is placed as Q11's answer has it.

1. **A scale is taken into the lengths a solid is built with**, as the unit is, exact and
   naming its faces as before; arris has none. A copy is built again for each scale.
2. **The rest of G is arris's**: where its orthogonal part reverses, `mirror` in the plane
   z = 0, the turn left being G's with its third column negated; then `transform` by that
   turn, a quaternion from its matrix (nalgebra's `from_rotation_matrix`, verified in its
   source, 0.35.0), and the translation in millimetres. Each moves the body whole, its
   k-th face the body's k-th (the first amendment of this date), so names carry over.
3. **A transform within a difference's or an intersection's operands is refused**
   (`BrepError::Unsupported`): an operand's placement before the Boolean was not built.

The human accepted this amendment on 2026-11-08.

## Amendment (2026-11-14, strings and sections)

The review of 2026-11-09, its defect #5, found that the names stampino writes into arris's
text were quoted with only an apostrophe doubled, and that the faces' empty names were
searched for in the whole text, its header named first. Measured on a copy of the code at
`eca82c7`: a name holding a reverse solidus was refused by arris's Part 21 parser, one
holding a line break read back without it, by that parser and by OpenCASCADE, and a file's
name holding `ADVANCED_FACE(''` failed with `BrepError::Text`. No name reached either: the
file's name is the graph hash in hex and a face's `n<node>/c<j>/f<k>`, digits, so the bytes
written for every graph are unchanged. ADR-0038's names, which hold spaces, `#`, `/` and
`−`, the last as an `\X4\` run, were read back whole by OpenCASCADE on 2026-11-20
(`crates/stampino-brep/tests/occt.rs`).

1. **A name is encoded as ISO 10303-21 asks** (third edition, N304, 2015-07-30, read on
   steptools.com 2026-11-14, verified): an apostrophe and a reverse solidus doubled
   (6.4.3.1), a control character, U+0000 to U+001F and U+007F, as `\X\` and two hex digits
   (6.4.3.4, "shall"), a line break among them, which a reader ignores (5.2, 5.6). A
   character past ASCII is an `\X4\` run (6.4.3.3), as arris writes its own strings, so
   that the text stays ASCII: arris declares the level `2;1`, which 8.2.2 lists as
   "additional" restrictions to `3;1`'s, whose strings encode U+0080 and past only so;
   that `2;1` includes them is a reading the text does not state (unverified), and the
   first and second editions were not read.
2. **The header and the data section are named apart**: arris's text is split at its one
   `DATA;` line, the file's name written in the header and the faces' names in the data,
   so that neither is searched for in the other.
3. **What OpenCASCADE reads back**, measured with DRAWEXE on a face's name (2026-11-14):
   `\\`, `''`, `\X\0A`, `\X\0D`, `\X\09`, `\X2\00E9\X0\` and `\X4\000000E9\X0\` as written;
   `\X4\0001F600\X0\`, past the BMP, as four other characters, whether in DRAWEXE or in
   stampino's reading not found. A lone reverse solidus is read as one, and `\N\` as a
   line break, which 13 says is no part of a string.

The human accepted this amendment on 2026-11-14.

## Amendment (2026-11-15, a skewed blade's edges)

The review of 2026-11-09, its defect #3, found that a thickening's B-rep turned its ends'
half-cylinders about S_t's direction, not in the plane normal to the ruling, so that a
blade whose ruling is not normal to S_t, skewed, had its ends off its zero set. Measured at
`3936f58`, with the distance to the zero set as `tests/write.rs` takes it, on blades whose
shroud path is turned or moved out: its half-tubes, which turned about the ruling, not in
the plane normal to their edge, are off as far, which the review did not name: 4.0 × 10⁻²
and 3.7 × 10⁻² at a skew (the largest |cos| between the ruling and S_t at a corner) of
0.354, 0.32 and 0.37 at 0.906, the half-thickness 0.2 to 0.6. The blades of the tests and
M1's have a skew of 0, which is why no test found it.

1. **Each round turns in the plane normal to its edge**: a point of the zero set off a sheet
   is at τ/2 from its nearest point on an edge, and the vector to it is normal to that edge.
   A half-tube turns from n through r = S_t × n, a half-cylinder from n through
   w = n × e, and a corner's quarter sphere spans ±n, ±w and ±r, the directions whose
   nearest point is the corner. The human decided (2026-11-15) that the half-tubes are put
   right with the ends.
2. **What remains is the fit's**: the faces lie on the zero set at the points they are
   fitted through, 10⁻¹⁰ off; between them a corner's quadrilaterals, wider than a right
   angle on a skewed blade, are off by 1.19 × 10⁻⁴ at a skew of 0.354 and 5.69 × 10⁻⁴ at
   0.906 at 17 points across (2026-11-15). The distance falls as the fourth power of the
   points' spacing, a skew multiplying it, and at 29 points across both lie within 10⁻⁴,
   4.84 × 10⁻⁵ at 0.906, M1's B-rep some tenth slower and its STEP text 1.8 times as large
   as at 17 (spikes/quarter-points, 2026-11-22). The rule set before measuring gave 25, the
   skewed blade there within 10⁻⁴ by a hundredth of it; the human chose 29 (2026-11-22),
   and a skewed blade is checked within 10⁻⁴, as every face is. A blade skewed farther may
   pass 10⁻⁴ at any fixed count (ROADMAP.md Q24).
3. **What it changes in an output**: a skewed blade's faces move onto its zero set; one that
   is not keeps its shape, but its STEP bytes change, the new frame rounding otherwise
   (measured: the hashes of `tests/write.rs`'s blade and of M1's changed, 2026-11-15). The
   29 points across move every blade's faces and change their STEP bytes (2026-11-22).
