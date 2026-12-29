# ADR-0043: The input boundary is reviewed before each version, and its findings bounded

- **Status**: Accepted
- **Date**: 2026-11-20, rewritten 2026-12-10, 2026-12-20, 2026-12-23,
  2026-12-26, 2026-12-28 and 2026-12-29

## Context

ADR-0024 (2026-10-24) set the input boundary's review, after the owner asked that a
published account of reducing attack surface be weighed, and gathered 15 amendments by
2026-11-19, most of them a review's findings and the limits decided for them. This record
states the rule and those limits as they stood on 2026-11-20, and supersedes ADR-0024,
which keeps each finding's measurements (ADR-0039 D7). A later decision on these topics
rewrites this record.

## Decision

**The review** (TESTING.md T10), chosen by the owner (2026-10-24): before each version, and
when a way of reading untrusted input is added, three passes over each way in: what it
reaches by default that nothing needs, what costly work runs before its limits, and which
settings weaken a check together; each finding shown by a test or a fuzz input that fails
before its fix. The ways in include each public function taking what a reader returns, a
graph read, evaluated, written as a B-rep or STL, M2's review having first taken STEP
reading alone (2026-10-31). The audit fails when stampino's normal build reaches `png`, so
brodo's default output stays out (2026-10-24). A review's times are `timed.py`'s, each run
stopped past 60 s or 4 GB: the probe runner had timed itself (2026-11-18); its cases are
`xtask boundary`, run by `boundary.py` at the gate's version stage (ADR-0039). A finding
whose fix is not known is recorded as an open question (ROADMAP.md §3), answered by a spike
and an ADR, not as a fix to come (the owner, 2026-12-03, at the retrospective): M9's review
recorded its fourth finding, nested shells' time, as to be fixed in a unit of its own, and
Q36 then found no way that kept the bits, the time accepted instead. Each probe case is
held to the last figure a review accepted (`boundary.py`'s `FIGURES`, the owner, 2026-12-03,
at the retrospective): it fails past twice that time or memory, by more than 1 s or
0.1 GB, stopped, or without a figure; a review then fixes it or raises its figure in a
commit naming this record. No figure is of a run stopped (the retrospective of 2026-12-27,
the owner deciding): `s2 16`'s had been, 0.16 GB held by 60 s, and the rule for measuring
pentola's shells, twice that at most, was failed by their run to its end at 0.39 GB, where
stampo's own, run to its end, held 0.28 GB. Two cases had grown unseen, no review
setting a time against the last: nested shells, 16 levels from 1.23 s to past 60 s, and a
row of 10 000 cubes hollowed (`s3 10000`), from 9.66 s and 1.81 GB (2026-11-18) to 29.21 s
and 3.50 GB at M9's review, 28.38 s and 3.46 GB at the retrospective, which the check
failed on. Its figure was raised to 28.64 s and 3.45 GB (2026-12-04, at `7f48cd5`, load
2.06 2.10 1.98 at the start), the cost of a shell's surface by Hermite data and a QEF
(0803b60, ADR-0045): 9.95 s and 1.81 GB at its parent `341ed10`, 28.45 s and 3.45 GB at
it, each by `timed.py` the same day (the owner, 2026-12-04). With shells `pentola`'s
(ADR-0060, 2026-12-26) three figures are set again by `boundary.py`'s run that day: `s2 16`
to 13.08 s and 0.38 GB and `s2 16 h` to 14.04 s and 0.38 GB, in place of a stop at 60 s with
0.16 and 0.17 GB, so that a return to the stop fails; and `s3 10000` lowered to 12.85 s and
3.00 GB, within 1 GB of the probe's 4 GB stop.

**The limits the reviews decided**, each still in the code:

- M1's (2026-10-26): a formula's operands at most `MAX_OPERANDS`, 1024; a curve's and a
  law's degree at most `MAX_DEGREE`, 25; the region budget counting a shape once per path
  from the root, a union evaluating a repeated operand once.
- STEP reading's (2026-10-30): faces counted and a deflection under 10⁻⁵ of the box's
  diagonal refused before DRAWEXE triangulates (`ReadError::TooFine`), triangles counted
  after, DRAWEXE stopped past `ReadLimits::seconds`, its output and each face read no
  further than the limits, and four command sets loaded, not `pload ALL`.
- Writing's (2026-10-31): a B-rep at most 2¹⁶ faces, counted before any is built; W6's
  (2026-11-02): a B-rep's differences at most 200 faces between them
  (`BrepError::TooManyToCut`), arris's writer's volume integration recorded and kept.
- The SDF's walk (2026-11-04): a pattern's copies taken one at a time against the budget,
  one path kept and cut back; the budget at most 2³² − 1 (`Settings::MOST_MAX_REGIONS`), so
  that brodo's `ArenaFull` is reached by no input.
- M3's (2026-11-09): a curve's span found by halving (whole since M6's), at most 256 control points
  (`ReadLimits::curve_points`); a pattern's copies joined in pairs, then pairs of pairs.
- M4's (2026-11-17, closed 2026-11-18): the joins counted against the budget apart from the shapes
  (`EvalError::JoinsOverBudget`); a shell's lookups through brodo's `ValueAccessor`; at
  most 16 shells along a path (`Shell::MOST_NESTED`, `GraphError::NestedShells`); Hermite
  data made a leaf at a time in parallel, its bytes unchanged.
- M4a's (2026-11-19): an overflow while interpolating refused as
  `InterpolationError::Overflow`, not `Singular`.
- M4b's (2026-11-21): an instance's path from the root, which every name of its faces
  carries, at most `MAX_PATH`, 1024 bytes (`EvalError::PathTooLong`), checked as the
  instances are walked. The names had grown with a chain's depth times the faces: 20000
  transforms over 1000 cylinders wrote a STEP of 0.93 GB holding 3.16 GB, about 100 GB at
  the reader's limits, where the golden parts' longest name is 57 bytes; a chain of
  100 000 is refused in 0.17 s (`xtask boundary n1`).
- The reader's limit on one list of numbers, a profile's vertices and a curve's or a law's
  knots, points, weights or values, 100 000 entries: named `ReadLimits::profile_vertices`
  and `Limit::ProfileVertices` though it held every list, it was renamed `list_entries`
  and `ListEntries` (R8d, 2026-11-26), and a test holds a curve's lists and a law's to
  it, which none had.
- M9's (2026-12-02), of a curve in space, a sweep, a loft and a chamfer: no limit added.
  The reader holds a path to 256 control points and a section's polygon and a loft's
  sections to 100 000; a chamfer's band and its nesting are a blend's. Three findings of
  M9's, the owner deciding that each is fixed in a unit of its own: a chain of 8 chamfers or 16
  blends of cubes whose faces lie on the lattice refused with `EvalError::NoNormal`
  (`xtask boundary c2 8`, `b2 16`); a sweep's field searching every span of its path at
  each point, 0.97 s, 5.69 s and 53.49 s along a helix of 16, 64 and 256 points over 359
  to 411 leaves (`w1`), 1.83 s for 256 once the spans that cannot hold a point were left
  out (ADR-0050, 2026-12-03), the probe then running `w1 256` in place of `w1 64`, its
  figure 2.13 s and 0.01 GB, as the owner decided (2026-12-04); and a sweep's or a loft's B-rep within `MAX_POINTS` and
  `MAX_FACES` taking 234 s and 1.14 GB for a polygon of 10 000 sides swept, 208 s and
  1.32 GB for two sections of 9000 lofted, where `MAX_POINTS` was set at about 5 µs a
  scroll's point; measured again (spike Q37, `spikes/q37-step-write-cost`, 2026-12-03), the time is not the build but arris's
  STEP writer integrating each face's flux, about 6 ms a surface of degrees 1 × 3 and
  50 ms one of 3 × 3, which no limit counts. The owner decided (2026-12-03) that this time
  is accepted, not bounded by a new count: the heaviest writes the limits admit are copies
  of one shape, 1024 blades written in 2697.77 s and 4.7 GB, 992 circles swept about 86
  minutes and 14 GB by 124's; a limit on the model's weight, fewer surfaces or lower
  degrees are not taken for now. The probe had stopped running: `b2 1000`, refused as the graph was
  built since a blend's redistanced operands count as shells (ADR-0035), left no result;
  a graph refused so is now a result. It found a fourth, in M4's cases: shells nested on
  a box of 100 at h = 1, 1.23 s for 16 when bounded (2026-11-18), took 1.05, 3.32, 11.33
  and 40.12 s for 1, 2, 4 and 8 and past 60 s for 16 since a shell's wall comes from its
  operand's mesh (ADR-0036, ADR-0045), each level's nearest triangles searched again at
  every level above it (`s2`, macOS `sample`). Spike Q36 (`spikes/q36-nested-shells`,
  2026-12-03) measured two ways of making each level cost once, a shell's solid's φ taken
  from its grid and a narrower search: each kept every bit and neither changed how the
  time grows, 16 levels taking 145.93 s at the base, 234.98 s and 134.25 s with them, in
  the dev profile. The owner decided (2026-12-03) that this time is accepted, not fixed:
  k shells nested cost about k²/2 levels' searches, the price of a wall taken from its
  operand's mesh, and `Shell::MOST_NESTED` bounds it; `s2 16` was stopped past the probe's
  60 s until shells were `pentola`'s, and has ended in 13.08 s since (2026-12-26).
- M8's (2026-12-08), of `sensitivity` and `Graph::tangents`, the ways a read graph's
  derivative is taken: no limit added. The probe runs a chain of 99 990 formulas (`d1`),
  a chain of 3770 formulas of 512 operands each, 16 742 170 bytes, the most the reader's
  16 MiB holds (`d2`), a pattern of 10 000 cylinders whose step is p (`d3`) and w1's sweep
  of 256 points moved by p at 100 points (`d4`): 0.23 s and 0.10 GB, 1.93 s and 0.25 GB,
  3.85 s and 2.23 GB, 2.35 s and 0.02 GB, their figures (`boundary.py`, load 2.17 3.18
  3.79 at the first's start, 2026-12-08). A formula's tangent looks
  up its names as its value does on reading, each within `MAX_OPERANDS`. Three findings,
  the owner deciding (2026-12-08) that each is fixed in a unit of its own before the
  version: a sweep's derivative 5.373e-5 off the reference at a point 2e-15 from a knot,
  a station of its frame, where `tests/sensitivity.rs`'s bound is 1e-9; a point not finite
  answered, not refused, a moved sweep's value 0.0 at a NaN or an infinite point; and the
  root's whole grid evaluated at each call to keep meshes no part may need, `d3`'s one
  point taking 3.85 s and 2.23 GB in the dev profile, and `d4`'s 2.35 s about w1 256's
  evaluation alone, 2.13 s. With the grid evaluated only where a part valued from a mesh
  is reached (ADR-0055), `d3` took 0.48 s, 0.24 s and 0.24 s, 0.03 GB, and `d4` 0.13 s
  and 0.02 GB (load 2.39 2.38 2.33 at the first's start, 2026-12-10). Their figures were
  lowered to 0.24 s and 0.03 GB and to 0.13 s and 0.02 GB (the owner, 2026-12-10), so
  that a return to the whole grid fails the probe.
- M5's (2026-12-20), of the measurements on an SDF evaluated from a read graph, which no
  review had taken: `thickness_field` and `thin_walls`, `closed_voids`, `facets`,
  `area_between` and `Visibility`, `mass_properties`, `surface_area` and `estimated`, and
  `stampo-brep`'s `Brep::mass_properties` and `surface_area`. No limit added. The probe
  runs a cube's thickness field (`m1`), two cubes far apart for their closed voids (`m2`),
  a cube's walls thinner than a minimum past its size (`m3`), a row of cubes seen from
  above (`m4`) and along it, its rays leaving the cubes' tops at 0.001 (`m5`), a cube's
  mass properties, area and estimate (`m6`), and a row of cubes' B-rep measured by arris
  (`m7`). Each was run at sizes ten times apart (`boundary.py`, 2026-12-20): `m2` 0.13 s
  at 100 and at 10 000; `m3` 1.47 s at 10, 7.52 s at 100, 8.56 s at 1000, the split
  bounded by the cube; `m4` and `m5` 0.13 s at 10, 0.78 s at 1000, 7.44 s and 7.49 s and
  1.74 GB at 10 000, no ray found crossing the row's boxes one by one; `m6` 0.13 s at 20,
  1.95 s at 200, 7.60 s and 0.74 GB at 400; `m7` 0.13 s at 10 and 50, its fusing
  refused past 300 faces at 100 before arris runs. Their figures are those runs, `m1`'s
  at 100. One finding, its fix not known: a thickness field's time grows past its voxels',
  `m1` 0.35 s at 20, 0.67 s at 50, 4.04 s at 100 (4.63 s run again), 24.59 s at 150 and
  past 60 s at 200, about the side to the power 4.5 between 100 and 150, a solid of
  8·10⁶ voxels within the default budget. Each inside voxel is set against every medial
  ball binned in its leaf (`grid/thickness.rs`'s `stamp_thickness`), and a thick solid's
  balls grow in number and in reach with its walls, which the region budget does not
  count. It is open as Q46.
- M6's (2026-12-23), of a beam lattice, which a read graph may hold. No limit added; three
  findings fixed, each timed at `8d336bb` and as fixed, one after the other (load 2.36 3.39
  3.71 at the first's start). **A law's or a curve's value walked every knot**: M3's
  halving had found the span, and the loop left for where it did not still went over the
  knots; and a graph read may repeat a knot past its degree, where it did not find it. The
  span is now found by halving alone. A thousand lattices of a cube of 2, their radius one
  law of 99 990 values (`g5 1000`), took 20.17 s, then 0.48 s. **Each node taking a law read all of
  its values**, for their sign and a lattice's slope, so that 90 000 lattices sharing one,
  15 288 719 bytes, took 11.00 s to read, then 0.26 s (`g3 90000`); a thickening, a scroll
  and a sweep did the same. A law finds what it keeps within once, when it is made.
  **A lattice whose points are asked was made before it was refused** (ADR-0059), with
  Hermite data (`g1 4000 h`) 5.70 s and 2.02 GB, then 0.16 s and 0.01 GB, and hollowed
  (`g6 4000`) 5.19 s and 2.02 GB, then 0.15 s and 0.01 GB. Measured and not findings: cells
  of 0.25 filling a cube of 10 (`g1 4000`) 5.56 s and 2.02 GB, counted at 1 409 946 regions
  of the budget's 4 194 304, cells of 1/6 refused; a chain of 1000 lattices (`g2`) 1.92 s;
  a cube of 380 filled with cells of 10 (`g4`) 2.50 s and 1.31 GB, one of 400 refused at
  4 534 608 regions, 140 608 of them its body's: the count takes every strut a list may
  consider, more than it keeps, so that such a part asks for a larger budget. `n3 10000`'s
  figure, 2.35 s and 1.19 GB, is lowered to the 0.14 s and 0.03 GB it takes.
- The code's reading (2026-12-29, ADR-0012) found two inputs whose reading took time as their
  square, which no case held: blends over a long chain of transforms and a profile near the
  largest float. `r2 49000` and `p1 100000` hold them, each of a file near what a read takes.
- The reading of `stampo` (2026-12-30, ADR-0012) found a meridian whose map took seconds for its
  distance from the axis, and no case held a map. `o1 256` holds one: 256 points of degree 25,
  weights 10⁶ apart, 10⁵ off, 2.28 s and 0.01 GB, refused before.

**Errors no input reaches** (the whole review's register, 2026-11-22, the owner approving
that such an error is kept and named rather than removed): `EvalError::UnsupportedTile`,
evaluation's every tile added at a leaf's level, gone with stampo's own Booleans, and
`EvalError::SdfRefused` in its place, evaluation joining only SDFs of one lattice and one
band that reaches their blends (ADR-0060); `EvalError::SourcesApart`, gone with the
sources' grid (ADR-0060); `EvalError::HermiteRefused`, each crossing's fraction a bisection's and its
normal a unit vector along the edge's change of sign; `BrepError::Kernel` from arris's
fast check on a solid stampino assembled. Each is a defect's guard, its documentation
naming what keeps input from it. `EvalError::NoNormal` is reached by whole-number
profiles, a crossing lying exactly on an edge or a corner, and by some solids less a sheet or a
shell, until ADR-0020's amendment of 2026-12-28 is built (`spikes/r6-normals`); offsets and
closings of a cylinder through lattice points did, an `f32`'s rounding read as a direction
(ADR-0032, 2026-12-26), a defect once before (2026-11-12), and M9's review the chains
above, a fillet's or a bevel's normal then taken from its own gradient where the field's
differences find none (ADR-0035, 2026-12-02).

**Recorded, not prevented:** a graph carries no unit (ADR-0019); a large Lipschitz constant
makes every region a leaf, within the budget; `ReadLimits` and the reader's program are the
caller's; the scratch directory's name is foreseeable; a pattern's angle is not reduced by
2π; a curve's B-rep costs about 17 ms a face; a solid moved past 10³⁰⁰ is written as a
B-rep; Hermite data's work at a crossing, watched (ROADMAP.md); the lowest leaf's error
returned, by nothing checked; a named mesh's work at a quad, outside the budget, every
shape evaluated at each step of its bisection on one thread, 41.92 s for a row of 1000
cubes whose SDF and one point's face took 0.27 s, and past 60 s for 10 000 (`xtask
boundary n2`, `n3`), recorded by the owner's choice (2026-11-21) to be narrowed with
Hermite data's: since 2026-11-25 only the steps whose reach holds the point (ADR-0020),
the leaves in parallel, 4.641 s for 10 000 (ROADMAP.md); `faces_at` evaluating the whole SDF for a TPMS's sheet or a shell's surface,
within the budget, 2.17 s for 10 000 cubes.

## Retired

- The B-rep's 2.8 s and 0.74 GB at 2¹⁶ faces, truck's, which arris replaced (2026-11-02).
- The review's probe runner kept outside the repository (2026-11-18): `xtask boundary`.

## Consequences

T10 is held by the version's checklist (`docs/templates/version.md` item 2), the `png`
check by the audit, and each limit by its test. ADR-0024 keeps each finding's
measurements, and is cited still where code and documents name it.
