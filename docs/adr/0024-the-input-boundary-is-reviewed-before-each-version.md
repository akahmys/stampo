# ADR-0024: The input boundary is reviewed before each version

- **Status**: Superseded by ADR-0043
- **Date**: 2026-10-24

## Context

The owner asked that a published account of reducing attack surface be weighed for stampo.
It holds that making less code reachable from untrusted input lowers the risk of faults
not yet found, by three passes: code reachable by default that nothing needs; costly or
complex work done before the checks; and settings that weaken a check together. For a
library, the boundary is where untrusted bytes enter: `stampo_param::read` now, STEP in
`stampo-brep` from M2 (ADR-0018).

Applied once (2026-10-24), the passes found: brodo's PNG and VTK output built into stampo
though unused, now left out; a serialized graph parsed whole before any limit, now bounded
by `ReadLimits`; an evaluation allocating before any bound, now within a budget of
regions; and a fuzz target that accepted none of its corpus. A graph has no unit, so one
written in millimetres and evaluated in metres is a thousand times larger with no error
(ADR-0019's choice); it is recorded, not prevented.

## Decision

Open, for the owner to choose (chosen below, 2026-10-24):

**a. When.** a1. Before each version (TESTING.md V2), as an item of every milestone's
checklist. a2. Also when a way of reading untrusted input is added.

**b. What.** For each way untrusted input enters: what it reaches by default that nothing
needs; what costly work runs before its limits; which settings weaken a check together.
Each finding is shown by a test or a fuzz input that fails before its fix (TESTING.md T3),
as the account confirms each by running it.

**c. A check on dependency features.** c1. The audit fails when stampo's normal build
reaches `png` (`cargo tree -e normal -i png`), so that brodo's default features stay out.
c2. Nothing; review only.

**Chosen** by the owner (2026-10-24): a1 and a2, before each version and when a way of
reading untrusted input is added; b, as written (TESTING.md T10); c1, the audit fails when
stampo's normal build reaches `png`.

## Amendment (2026-10-26, M1's review)

Before 0.2.0 the passes were applied to what M1 added: expressions, scalars, composites,
the new kinds of node and `read`. Each finding was measured in the dev profile, and the
human decided its fix as proposed:

- A formula's operands had no bound, and the check that no two share a name compares each
  pair: 99 999 of them, 6.7 MB, took 9.8 s to read. A formula takes at most
  `MAX_OPERANDS`, its expression's most tokens, 1024, since each name it uses is a token.
- A curve's and a law's degree was bounded only by their points, and a point costs the
  degree squared: 20 ms at degree 3000, so about 20 s a point near the reader's 100 000.
  The degree is at most `MAX_DEGREE`, 25.
- The region budget counted each shape instance once, but its grid is copied and combined
  at each use: a union repeating one cylinder 10 000 times took 3.3 s, which 16 MiB of
  repeats would make about 45 minutes, within any budget the cylinder fitted. A union now
  evaluates a repeated operand once, and the budget counts each shape instance once per
  path from the root to it, so a tree counts as before and a shape shared along a chain of
  unions once per link.

A thickening's or a scroll's Lipschitz constant has no upper bound; a large one makes
every region of its box a leaf (at 1 mm, a scroll's 509 leaves became 972 at L = 100 and
at 10⁶), which the region budget still bounds. Recorded, not prevented: that budget allows
2²² leaves, about 8 GiB, whatever L is.

## Amendment (2026-10-30, STEP reading's review)

When STEP reading was added (ADR-0030), the passes were applied to it, measured with
OpenCASCADE 7.9.3, and the human decided the fixes as proposed:

- DRAWEXE triangulated the whole shape before any limit was checked, and its cost grows as
  the deflection shrinks against the shape, which the file sets: a cylinder at 10⁻⁶ mm took
  25 s and 8.1 GB; at 10⁻⁷, and M1's outer scroll at 10⁻⁶, each held about 20 GB when
  stopped at 100 s. The script now counts the faces against the limit and refuses a
  deflection under 10⁻⁵ of the bounding box's diagonal before triangulating
  (`ReadError::TooFine`; the cylinder about 1 s and 0.36 GB at that bound), and counts the
  triangles after it, before any face is written. DRAWEXE is stopped past
  `ReadLimits::seconds`, 300 by default, in case it hangs; past it, `TooLarge` of
  `Size::Seconds`, in place of a variant of its own.
- Each face's STL was read whole before its count was checked. It is now read no further
  than 84 bytes and 50 a triangle of the limit, a name no further than the file's limit,
  and DRAWEXE's output only in its last 64 KiB. Read whole, a 3 GB face held 3.01 GB,
  which only the gate's 2 GB catches: the test asserts the refusal, not the memory.
- `pload ALL` loaded every command set; four are enough. No test can fail on it: held by
  review.

Recorded, not prevented: `ReadLimits` and `Reader::with_program` take any value, the
caller's; the scratch directory's name is foreseeable, and one made first makes reading
fail, never followed.

## Amendment (2026-10-31, writing's review)

The passes were applied to `stampino_brep::brep` on a graph read, measured in the dev
profile, and the human decided the fix as proposed. The solids, 1024, and the points faces
are fitted through, 2²⁰, were bounded; a B-rep's exact faces were not, and grow with a
profile's vertices, which a graph read allows to 100 000: an extrusion of a 100 000-gon
took 4.75 s and 1.02 GB, a revolution of one 12.6 s, 3.39 GB and 696 MB of STEP, and 1024
copies of it come to about 3.5 TB. A B-rep now has at most 2¹⁶ faces, each instance's,
counted from each shape's profile and turn before any is built: about 2.8 s and 0.74 GB.
The crossing check's test at 100 000 vertices then met the face limit first; it was moved
to the longest profile within it, an extrusion's 65 534 vertices.

Measured and not a finding: patterns nested past 1024 instances were refused within 1 ms,
and `stampino-brep`'s normal build reaches no dependency it does not use. A pattern's
angle is not reduced by 2π, so twenty nested pairs make 35 instances, not one; evaluation
does the same (ADR-0017), and it is recorded, not changed.

## Amendment (2026-10-31, M2's retrospective: what a reader's output reaches)

M2's review first took STEP reading alone as the way in; a graph read and written as a
B-rep, where the faces had no bound, was reviewed after. The human decided that T10's ways
in include each public function taking what a reader returns: a graph read, evaluated,
written as a B-rep or as STL. Held by review and each milestone's checklist.

## Amendment (2026-11-02, W6's writing reviewed)

W6 built every solid in arris, cut differences and wrote STEP with arris's writer, after
writing's review; the passes were applied again to `stampino_brep::brep`, measured in the
dev profile on a quiet machine by `scripts/audit/timed.py`.

A difference's shapes had at most 200 faces, but each difference node is cut on its own:
one difference of two scrolls of a 24-gon was cut in 19.8 s, three in a union in 62.0 s
(2026-11-02), so that 1024, the most solids, would take hours, and at 200 faces each,
about 235 s a cut, days. The human decided (2026-11-02) that the shapes of a B-rep's
differences have at most 200 faces between them, each difference's once however often it
is copied, counted before any is built (`BrepError::TooManyToCut`). Its test, three
differences of 70 faces each, is refused before any cut; with the count removed, arris
refused the first cut and the test failed.

The review's 2.8 s and 0.74 GB at 2¹⁶ faces were truck's. arris's writer integrates each
shell's volume to tell an outer shell from a void, even for a solid of one shell (its
`arris_check::lumps`, read in source): 1024 blades were written in 1556 s and 2.69 GB
(2026-10-31), a scroll of 2¹⁶ faces in 555 s (2026-11-01). The human decided (2026-11-02)
that this cost, bounded by the limits, is recorded and kept, the limits unchanged; a
writer of stampino's own, or lower limits, would be its own decision.

Measured and not a finding: arris is built without its default features.

## Amendment (2026-11-04, the SDF's walk of instances)

The B-rep's walk held 2.48 GB on nested patterns before it took a pattern's copies one at
a time (ADR-0030, amended the same day), so the SDF's walk was measured too, in a copy of
the workspace, release profile, killed past 4 GB. 99 998 nested patterns of 1024 were
refused by the budget holding 0.45 GB. One pattern of 10⁸ copies, built by hand past a
graph read's 10 000, passed 4 GB in 3 s: its copies were listed before the budget was
checked. A chain of single copies evaluated with Hermite data held 0.9 GB at 10 000 deep
and passed 4 GB at 99 998, within a graph read's limits: each instance kept its whole path
from the root, for its group's name (ADR-0020). The human decided (2026-11-04): the walk
takes a pattern's copies one at a time, checking the budget at each, which refuses the
same graphs; the paths are made by keeping one, cut back and extended along the walk, and a
copy for each shape alone, the names unchanged. In their tests (dev profile, 2026-11-04),
a pattern of 2 × 10⁸ copies is refused at once, and a chain 30 000 deep holds 30 MB; with
each fix undone they held 3.21 GB and 7.90 GB.

## Amendment (2026-11-04, brodo's refusals while a grid is built)

An error brodo raised while a node's grid was built named no node (ARCHITECTURE.md §7).
brodo v0.7.0's source (MIT OR Apache-2.0) was read for what the evaluation's calls can
raise: a leaf, tile or field it does not hold, which only stampino misusing its own grid
reaches, and `TreeError::ArenaFull`, a grid of more leaves than `u32` numbers (`tree.rs`,
`next_id`). The latter an input reaches: the budget was any `u64`, so a budget past 2³²
let a large enough shape exhaust the numbering, about 8.8 TB of leaves. Each shape's grid
has at most a leaf per region it considers, a union's leaves are where its operands' are,
a difference's arena within an edit at most its operands' leaves and tiles, and every
commit rebuilds the arenas (`topology.rs`), so no grid holds more leaves than the regions
the budget counts. Measured (2026-11-04, a copy of the workspace): in all 148 evaluations
of the workspace's tests, no grid built had more leaves than the regions counted, one as
many (8); nor, within an edit, the leaves before it with one more for each edit making a
leaf (`Activate`, `Split`), which bounds the arena there since only those push to it
(`tree.rs`, `push`), brodo giving the arena's length no API (the same day). The human decided (2026-11-04): the budget is at most 2³² − 1
(`Settings::MOST_MAX_REGIONS`), past it refused as an invalid setting
(`Requirement::AtMost`), so that `ArenaFull` is reached by no input; brodo's other
refusals are stampino's own invariants broken, recorded so, and wrapped with no node, which
would name a node that is not the cause and which no input could test. Its test: 2³² − 1
taken, 2³² refused; the bound one off, it failed.

## Amendment (2026-11-09, M3's review)

Before 0.4.0 the passes were applied to what M3 added, the intersection, the transform, the
linear pattern and a curve meeting the axis, each graph written canonically and read back,
then evaluated at 1 mm, with Hermite data, and written as a B-rep, in the workspace's dev
profile by `scripts/audit/timed.py`, each run stopped at 60 s. The human decided:

- A curve profile's evaluation grew as its points squared: a revolution of one of 100
  points in 1.06 s, 400 in 15.0 s, 1000 past 60 s, where a graph read held 99 999, about
  days; each point of the curve was found by walking its knots to its span. The span is
  found by halving the knots (400 points in 2.1 s), and a curve has at most 256 control
  points (`ReadLimits::curve_points`, `Limit::CurvePoints`): 256 in 1.18 s, 2.26 s meeting
  the axis, 52 s so with Hermite data, since its nearest point is still searched over all
  its spans.
- A pattern's copies were joined one after another, each join going over all that was
  joined before: 1000 copies in 1.78 s holding 269 MB, 4000 in 15.3 s and 1.10 GB, the 10 000
  a graph read holds past 60 s and 2.32 GB. Joined in pairs, then pairs of pairs, in their
  order, 10 000 took 5.88 s and 910 MB, and every output of M1's parts, M3's bracket and
  overlapping patterns kept its bytes, the SDF's, its Hermite data's and each voxel's
  source. The limit of copies stays. Making each copy only as it is joined as well held
  227 MB, 683 MB less, but no test could fail on it within the gate's 2 GB, and it was left
  out.
- A curve's B-rep takes about 17 ms a face (998 faces in 17.2 s, 1998 in 34.8 s), about 19
  minutes at the 2¹⁶ faces a B-rep holds, not measured there: recorded and kept, as W6's
  writing was.
- A solid moved past what a coordinate holds, 10³⁰⁰, is refused by the SDF, its band past
  brodo's voxel coordinates, but written as a B-rep, its coordinates meaningless: it costs
  nothing, and is recorded, not prevented.

Measured and not a finding: a transform's scale of 10³⁰⁰ or 10⁻³⁰⁰, nested scales past a
float, moves of 10¹⁰ to 10³⁰⁰ and steps of 10¹⁰ and 10³⁰⁰ were refused or made nothing within
1 ms; a grid of 10⁸ copies was refused by the placements' limit in 0.54 s holding 483 MB;
intersections far apart or past the budget, at once; a curve meeting the axis checked in
29 ms at 99 999 points; M3 added no dependency.

## Amendment (2026-11-17, M4's review: the joins counted)

Before 0.5.0 the passes were applied to what M4 added, the blend and the shell, in the
workspace's dev profile, each run on a quiet machine (`timed.py`'s limits), stopped at 60 s
or 4 GB. A chain of two-operand Booleans, each joining the last with a cube moved further
along x, grew as its links squared, hard unions and blends alike: 1000 links in 0.60 s,
10 000 in 42 s holding 1.77 GB, 100 000 past 4 GB, a graph read holding 50 000. Each join
edits the grid joined so far, and brodo rebuilds a grid's numbering at each edit (its
`Mask::count_before`, sampled 2026-11-17), so that a chain goes over all it has joined at
every link. The region budget did not see it: it counts each shape, not what the joins go
over. The human decided (2026-11-17) that the joins are counted against the budget, apart
from the shapes, before anything is allocated: a node of k ≥ 2 parts goes over the regions
below it ⌈log₂ k⌉ times, once per path from the root, those regions being its own and its
parts', at most as many as their box holds, since a union's leaves are where its operands'
are; past the budget, `EvalError::JoinsOverBudget` naming the node. Measured with a prototype
of it on a copy (2026-11-17): every test of the workspace passed unchanged, the most any reached
799 992 regions of the 2²² (the chain of 99 999 blends of one cylinder, its grid the
cylinder's), and that test took 7.53 s and 135 MB against 7.46 s and 98 MB (7.41 s and 141 MB with the
count as landed); a chain of
cubes side by side is evaluated up to 3330 links, 4.94 s and 0.59 GB, and refused from
3340 within 0.02 s. Its tests count a union's joins, a union reached by two paths, and the
two caps by the box, exactly, and refuse a chain of 4000; each fails with its part undone,
and with the count removed the chain took 7.2 s.

The box a shell's or an offset's regions are counted in was found by following every path
below it, so that refusing a union of a solid and two offsets of it, nested, took about three
times as long a level: 0.0166 s at 10 levels, 0.6152 s at 13, 0.0001 s now (`timed.py`,
2026-12-27, loads 2.10 and 3.68 at the start). Each
instance's box is now made once, from its parts' (ADR-0017's one walk).

The review found too, and left to units of their own: a shell costs about 1 s a level at
h = 1 on a box of 100, nested shells growing with their levels within the budget, the
nearest triangle's search testing 1044 to 7408 triangles a search; a shell's Hermite data
searching once a step of each crossing's bisection, 44 times the SDF's searches on a
pattern of 100 cubes; and Hermite data evaluating every shape at each crossing, a chain of
1000 blends in 27.8 s. Measured and not a finding: brodo 1.0.0 to 1.2.0 the only change to
the dependencies since 0.4.0; a blend's radius past the budget, and blends of a node with
itself doubling, refused at once; a graph of 99 999 nodes holding a blend found SDF-only
in 0.010 s; the band a blend widens checked as `Settings::new` checks it.

## Amendment (2026-11-18, a shell's lookups)

The review put a shell's cost in the nearest triangle's search; most of it lay in brodo's
lookups. `surface_nets`, a shell's wall and an offset read the grid voxel by voxel with
`Grid::value_at`, which walks the tree from its root each time (`Mask::count_before`,
macOS `sample`, 2026-11-18). They read through brodo's `ValueAccessor` instead (brodo
1.2.0, `src/accessor.rs`), which starts from the regions last visited, one for each leaf
the parallel updates visit. Measured on a copy at c63e9d1 (2026-11-18), with the review's
probe, each run on a quiet machine and stopped at 60 s: every test passed unchanged, 341;
the cache bytes of a box hollowed, a row of cubes hollowed and a gyroid were 0 unlike;
10 nested shells took 1.78 s against 6.76, a row of 10 000 cubes hollowed 9.66 s against
26.93, holding 1.81 GB as before, and a box of 100 hollowed at h = 0.25 10.53 s against
18.67. At h = 0.1, run to its end, it took 179.31 s holding 3.52 GB; the search before
was timed there only while `sample` ran, and is not set against it. What is left of a shell's time is the search. Nested shells cost about
0.17 s a level, 16.35 s for 100; the budget counts 2744 regions a level of a box of 100
at h = 1, so it takes 1527 levels, which took 251.32 s, and refused 99 999 only after
6.73 s. The human decided (2026-11-18) that the shells nested along a path are bounded by
a fixed number, 16, checked as a graph is built and read, in a unit of its own.

## Amendment (2026-11-18, the shells nested bounded)

`Graph::add` keeps, for each node, the shells along its deepest path, itself counted and
the most any operand holds added, so that an operand reached twice counts once, and
refuses a node past `Shell::MOST_NESTED`, 16, as the new `GraphError::NestedShells`;
`read` adds each node through it, so a file is held to the same bound. The human chose
the new error over `InvalidParameter`, whose operand is not what is wrong (2026-11-18).
With the bound in place on a copy, every test passed, 341: none nests shells. Measured
on a copy at `c6914fd`, brodo 1.4.0, with the review's probe on a quiet machine, a box of
100 at h = 1: 1, 16 and 17 shells in a row took 0.12, 1.23 and 1.31 s, holding 0.04 GB;
with Hermite data 1, 2, 4 and 8 took 4.00, 7.94, 16.20 and 34.10 s, and 16, timed with
`timed.py --wait`, 71.72 s holding 0.18 GB. Hermite data's time a level is left to its
own unit (ROADMAP.md).

## Amendment (2026-11-18, Hermite data in parallel)

A whole run's profile (macOS `sample`, 2026-11-18) of each of the review's Hermite cases
put its time on the main thread alone, the other nine of the machine's ten cores waiting
in `rayon`'s pool, which the SDF's evaluation had used: of a box hollowed, 2687 of the
main thread's 3034 samples in the nearest triangle's search, and 12492 of a box hollowed
four times; of a chain of 1000 blends, `Pointwise::phi` 5297, an extrusion's distance 4975
and `ShapeField::at` 1571, every shape evaluated at each point; a pattern of 100 cubes
hollowed, both. The human decided (2026-11-18) that Hermite data is made a leaf at a time
in parallel, brodo's `par_update` for the signs and `par_reduce` for the crossings, joined
in leaf order, a neighbour's sign read through brodo's `ValueAccessor`, and its work at a
crossing left as it is, watched (ROADMAP.md). Its bytes are the same: every test passed,
the thread count's among them, and the cache files of six of the probe's cases were
identical (`cmp`). Measured one after the other on a quiet machine, the binary before
built at `c6914fd`, whose evaluation is `825a192`'s: a box of 100 3.85 s against 0.82 s,
hollowed four times 15.99 against 3.16, 100 cubes hollowed 4.41 against 0.83, 1000 blends
19.29 against 3.66, a gyroid 12.74 against 2.70, and a box of 100 alone 0.33 against
0.10, the most held 0.17 GB against 0.14. Folding the leaves out of order, reading a
neighbour's sign only within the leaf, and writing the signs to the wrong points each
fail the thread count's test and a union's. That the lowest leaf's error is returned,
as the walk in turn returned it, is checked by **nothing**: only `NoNormal` names a
place, and no shape known gives it in two leaves.

## Amendment (2026-11-18, M4's review closed)

Each finding of M4's review (amended 2026-11-17) has had its unit: the joins are counted
against the budget, a chain of 4000 refused by a test; a shell's search ends by the cubes
searched and reads its grids through brodo's accessor (ADR-0032; amended 2026-11-18, a
shell's lookups); the shells along a path are at most 16, refused by a test (amended
2026-11-18, the shells nested bounded); Hermite data is made in parallel, its work at a
crossing watched (amended 2026-11-18, Hermite data in parallel; ROADMAP.md). The
dependencies changed since 0.4.0 only by brodo, 1.0.0 to 1.4.0 (ROADMAP.md): its
additions behind the `archive` and `vdb` features stampino leaves off reach no way in,
and what it changed inside that stampino calls, a cache file's writing and a topology's
remap, left every test passing unchanged. M4's review is closed.

## Amendment (2026-11-18, the retrospective after M4's close: how the probe timed)

The times of the amendments on the shells nested bounded and on Hermite data in parallel,
but the 71.72 s, were taken by the review's
probe runner, kept outside the repository, which waits for a quiet machine by `timed.py`'s
limits but times its run itself, not by `timed.py` as TESTING.md T13 asks; nothing
checked it. The human decided (2026-11-18) that the rule stands, and that the probe's
place in the repository, still open, gives it a runner timing through `timed.py`. It is
`xtask boundary`, run by `scripts/audit/boundary.py` in the gate's version stage
(ADR-0039, 2026-11-20).

## Amendment (2026-11-19, M4a's review)

Before 0.6.0 the passes were applied to what M4a added, `Interpolation`, `Curve::through`
and `Law::through`, which read no file but take points a caller may have read, in the dev
profile on a quiet machine (`timed.py`). The dependencies had not changed since 0.5.0
(`git diff v0.5.0..HEAD` over the manifests and lock files), and a curve or a law made
through points is a NURBS of at most 256 control points, as a reader may already return.

- **Found: an overflow reported as a singular system.** Finite values whose control values
  passed the largest float, a law through 0, 1.7e308, −1.7e308, 0, 1 at 0, 1, 1.1, 2, 3, and
  finite parameters whose knots' sums did, 1.0e308 to 1.7e308, were refused as
  `InterpolationError::Singular`. The human decided (2026-11-19) on a variant of its own,
  `InterpolationError::Overflow`, the knots checked before the elimination and a control
  point not finite after it; `Singular` is left to a leading value of 10⁻¹² or less. Its
  tests, one of each, failed as `Singular` before the fix. The error was added after 0.5.0,
  so the variant breaks no user of a version.
- **Measured and not a finding,** as the human decided (2026-11-19): `Curve::through` and
  `Law::through` build their parameters before counting the points, refusing ten million
  in 216 ms and 104 ms, linear in an input the caller already holds.
- **Measured and not a finding:** steps of 5e-324, the least float, gave a law.

## Consequences

Once accepted: ROADMAP.md's milestones carry the item, and option c's check, if chosen,
lands with its row in AUDITING.md.
