# ADR-0042: Plans and spikes measure before they claim

- **Status**: Accepted
- **Date**: 2026-11-20, rewritten 2026-11-22, 2026-11-23, 2026-11-25, 2026-11-26,
  2026-11-27, 2026-11-28, 2026-12-01, 2026-12-02, 2026-12-03, 2026-12-05, 2026-12-18,
  2026-12-20, 2026-12-22, 2026-12-26, 2026-12-27, 2026-12-28, 2026-12-29 and
  2026-12-30

## Context

ADR-0023 (2026-10-24) made plans mark their claims and work out their preconditions, and
gathered 34 amendments by 2026-11-19, each a retrospective's decision. This record states
the rules they held on 2026-11-20, each with what made it, and supersedes ADR-0023, which
keeps the history (ADR-0039 D7). Most are lines of `docs/templates/plan.md` (cited as P)
and `docs/templates/spike.md` (S) since PLANNING.md's rewrite (ADR-0039). A later decision
on these topics rewrites this record.

## Decision

**A plan's claims** (PLANNING.md §5):

- A claim about anything outside the repository is marked verified, with where, or
  unverified, and no decision rests on an unverified one (P5): num-dual's `Dual` was taken
  to implement `Float` from memory (2026-10-24). An outside API relied on is quoted as read
  (P5), a plan having rested on brodo following a grid's edits (2026-10-24); a property of
  a dependency's output, run on a small case (P5), Surface Nets having been taken to share
  each edge by two triangles (2026-10-26); an ADR marks its claims about an output so too
  (P5), ADR-0029 having said files would change that did not (2026-10-26).
- A decision on a measurement covers only the range measured (P5), a figure at lattice
  points having been quoted for crossings (2026-11-10). A figure from a test bed names its
  reference, one a later spike mended taken from the mended one (P5): U2's and U3's plans
  quoted Q29a's wrong signs on `flush` (36) and `boss` (4), Q29a's M's errors Q29b had
  mended, found in U4 (the retrospective after U4, 2026-11-28, the owner deciding).
- A quantity not measured is written so, no figure guessed, and a figure names its command
  (PLANNING.md §5): "some hundreds of MB" was 1.95 GB (2026-11-08), and two of a
  survey's figures were wrong (2026-11-08).
- Each option put to the human is first checked against the rules (P2), a full check in
  tests having been chosen that T1 forbade (2026-11-01).
- The changes name each rule file touched and each ADR ARCHITECTURE.md's lines need (P3),
  the plan raising brodo to 1.0.0 having left both out (2026-11-08). A claim or a figure an
  ADR rewrites is searched for by the old claim's own words over `docs/`, ARCHITECTURE.md
  and `crates/*/src`, the commit naming the words and what each found (P3): `c77d7c8`
  rewrote ADR-0056's claim that a sharp edge's quads take one face's normal or the other's,
  Q44 having measured their bisector on a lattice plane, and left it in ARCHITECTURE.md
  and `slope.rs`'s documentation, found by the retrospective of 2026-12-20 (the owner
  deciding).
- A plan adding a dependency states what `cargo deny` finds and what default features turn
  on (P6): truck's tree brought C back and failed two advisories (2026-10-27).

**A plan's checks** (P4, P7–P11):

- What makes each test's property hold is measured by running its fixture, and the test
  asserts each property a break relies on: a cylinder's tiles never reached the depth a
  break needed (2026-11-07), and steps said to swap rows swapped none (2026-11-19).
- A test of a mechanism holds a fixture at each end of what the checks before it let through
  (P4): no test had asked a curve past degree 3 with uneven weights for its nearest point, 958
  of 20 916 missed (`spikes/r7-nearest`), a sample on a curve's corner for its sign, nor a
  sheet off the lattice for its normal, each a defect found by a spike or a unit and by no
  test (the retrospective of 2026-12-28, the owner deciding). The knots and the numbers are
  named since the reading of `stampo-param`: no test had caught any of the 27 defects in
  `docs/review/code.md`, of which five are of knots (P3 to P6, P26) and nine of a zero, a NaN or a size
  past f64's range (P7, P11, P13 to P17, P20, P21) (the retrospective of 2026-12-29, the owner
  deciding). A shape's own ends, and the slopes there, are named since the first reading of
  `stampo`: of its 18 defects, which no test had caught, 11 lie at a place the list did not
  name, a cusp, repeated control points, a path's end or seam, a law's kink, a shape far off
  (E1, E3 to E6, E10 to E13, E15, E16), and 8 are of a slope alone (E8 to E13, E15, E16) (the
  retrospective of 2026-12-30, the owner deciding).
- Each break is named by file and `break_once.py` label, one for each transform, operation
  or part the test claims to check, with the other routes that could give the same result:
  four planned breaks could not fail by another route (2026-10-27), and M3's plan listed
  none, a mirror being left unchecked (2026-11-09). Each is run on the prototype before
  the plan goes to the human, the tests it fails named from that run: of five units'
  planned breaks, two could not be built, one could not fail, one was caught by its
  fixture before the table it was planned for, and one interfered with tests running
  beside it (the retrospective after R1, 2026-11-25, the owner deciding).
- A mechanism replaced names the property the old one held and a break undoing it: a
  corner's sign went one-sided with every test passing (2026-10-24).
- A bound, and each figure quoted for a test, is measured by the test's own comparison, its
  error first on an exact case, and a bound on a part names and bounds that part: a normal
  was bounded by another comparison (2026-11-07), a deviation quoted by another formula
  (2026-11-19), a part's size drawn three times (2026-11-17). It is measured on every
  fixture the test holds, and a test added to a binary the gate judges states the
  binary's whole CPU against its limit: M4b's acceptance set its bounds from two of four
  shapes, the third exceeding them, and put M2's binary at 254.8 s of CPU against 300,
  each found after the test was written (2026-11-21).
- Work whose cost grows faster than its input is run at the readers' limits, also work
  already there that the plan feeds, and a limit added names the tests it fails: a check
  of every pair (2026-10-28), a pattern's joins (2026-11-09), a test refused by a new
  limit (2026-10-31). A claim that no input reaches a case names the check bounding it, not
  a resource running out (2026-11-04). Any change, a limit or not, names the existing
  tests whose assertions it reverses, the whole gate run in the prototype's copy first:
  M4b's path limit reversed a Hermite test naming a chain of 30 000, found by the gate
  after the plan (2026-11-21), and U2's prototype, its suite passing, failed the gate's
  `cargo doc` by a link to a private item (the retrospective after U4, 2026-11-28, the
  owner deciding). The prototype's copy is `HEAD`'s tree under `out/<name>` with the
  repository's `.git` copied in, its hooks standing (P3): M9 Unit 4's prototype was
  twice to be committed with its hooks skipped (`--no-verify`, `core.hooksPath=/dev/null`),
  `claude_guard.py` refusing both, the way being kept nowhere in the repository (the
  retrospective of 2026-12-02, the owner deciding). A fixture whose signs, crossings or normals are set against
  a reference keeps its plane faces and radii off the lattice (P4): the pairings' Hermite
  probe found 26 and 37 crossings a right angle off where a cylinder's faces lay on the
  lattice of 0.5, both operands zero at a lattice point (the retrospective of 2026-11-23,
  the owner deciding). Since ADR-0044's units signed a sample on a face along d, one set
  against M_d, decided exactly, may lie on the lattice (`tests/ties.rs`, the owner
  deciding, 2026-11-28).
- A defect fixed names the code of the same shape, each measured or said why not
  (2026-11-04); places gathered into one mechanism are found by a search, its command and
  count named: the rework's register, read by eye, counted eleven places deciding a node's
  role where fourteen were, and `git grep -E "(Node|Self)::Shell\(_\)"` over
  `crates/*/src/*.rs` at 141fd16 gives 21 lines in 10 files, the three missed among them
  (the retrospective after R1, 2026-11-25, the owner deciding), searched for by what takes
  the value as well as by what makes it: U2's search for `field.at(placement.invert` found
  one path where `sampled(` finds the grid's six writers, a TPMS sheet's among them, which
  the suite then failed (the retrospective after U4, 2026-11-28, the owner deciding); a
  node taking operands is checked with each kind of operand field, 37 of 81
  pairings having had no test (2026-11-10); work to make something faster is first placed
  by a whole run's profile, a shell's time having been put in a search (2026-11-18), taken
  in the build the claim is about, the release profile for a user's time (P11): the
  rework's register put an error's drop as a point's cost, 16% of the dev profile's
  samples of M1's impeller's Hermite data but 1.4% of release's, where allocation was 66%
  (the retrospective after R2a, 2026-11-26, the owner deciding).
- A grid's or Hermite data's bits claimed unchanged, by a plan or a refactoring, are shown
  by `xtask bits compare` of `HEAD`'s build and the change's on the fixtures the plan
  names, each shown to reach the code changed by a break the comparison finds (P4,
  PLANNING.md §7): Unit 5b's and F2's harnesses doing it were each written by hand in the
  scratchpad and lost with it, and the tool reproduced F2's claim, `w1`, `w2`, `l1` and
  `l2` the same at c18e114 and d1b3ee7, F2's bound halved found in 105 fields of `l1`
  (the retrospective after F2, 2026-12-03, the owner deciding). The plan quotes how many
  leaves, tiles and crossings each fixture holds, which `compare` prints: of the thirteen
  that f91ad4d, 8a99735 and 94c97af were compared on, M3's bracket alone held a tile, and
  a break dropping every tile passed on two others; compared again on seventeen,
  thirteen of them holding tiles, 0.11.0 and 94c97af were the same (the retrospective of 2026-12-26, the owner
  deciding).

**A plan's commit** (PLANNING.md §1): approving a plan approves only what it holds, a
planned test made stronger within it, a new test or public item put to the human first
(2026-10-24, 2026-10-28); a commit touching `crates/`, `spikes/` or ROADMAP.md says
`Plan: as approved` or what changed and when it was approved (`commit_msg_check.py`),
three commits having held unseen changes (2026-10-27); each item is set against the diff
before the commit, two commits having said "as approved" with items undone (2026-11-08).
A planned break replaced, and a place changed beyond those the plan counts, are changes
put to the human before the commit: R1's first part said "as approved" with a fourteenth
place where its plan counted thirteen and two breaks replaced, and named both after
(the retrospective after R1, 2026-11-25, the owner deciding). A plan names each commit its
changes land in, a rule's and the code's apart (P3): the plan of M6's input boundary's
review put `boundary.py`'s figures and the code in one, which the hook refused after its
approval (6c59d23, the retrospective of 2026-12-26, the owner deciding).

**Spikes** (PLANNING.md §3, S): the agent decides when one is due and runs it once the human
approves its plan (2026-10-29); it measures the failure its decision prevents (S1), a
constant having been measured in place of misclassification (2026-10-24); a replacement at
each limit along the product's path (S2), arris's having been weighed on M1's shapes alone
(2026-11-01), and on the input boundary's probe's rows, Q39 having taken offsets and shells
for pentola on parts and closed forms, whose largest row then held 4.55 GB, past the
probe's 4 GB (991aa03, the retrospective of 2026-12-27, the owner deciding), at each reason its ADR records and with the nodes it meets (S2), a shell's
differences without its walls having taken a shape in its cavity to `NoNormal` and its
solid's φ within t/2 having failed the union's seam ADR-0036 had chosen the mesh for, each
found after the owner chose it (the retrospective of 2026-11-23 after Q27, the owner
deciding); through the product's own code (S3), the apex spike having missed a
degenerate edge (2026-11-05); a copy of the workspace by `git archive`, a separate
workspace taking `HEAD`'s toolchain, lock and profiles (S4), a hand-picked copy, a probe
19.4 s without the dev profile and a spike on another `serde_json` (2026-10-28,
2026-11-19); times and memory by `timed.py`, smaller first (S5), a run having held 6.9 GB
unwatched (2026-10-27); its totals printed and its output kept as `OUTPUT.txt`, checked by
`reports.py` (S6), hand tallies having been wrong twice (2026-11-05, 2026-11-07). The
figures its rule compares are taken by one measure, at one kind of point, and a cause read
and not measured decides nothing (S1): Q21 set a tie's normals, by steps of 10⁻⁷ at every
point, against untied ones where the closed form is smooth, read a fix as due from a cause
it had not measured, and a second run found both wrong (the retrospective of 2026-11-22,
the owner deciding). A rule choosing a setting by a bound sets its margin too (S1): a
blade's quarter's rule chose 25 points across, its worse blade within the bound by a
hundredth, and the owner took 29 for the margin. A spike's reference has its error
measured first, by two of its settings agreeing (S1): Q23's reference, worked out apart
and taken as exact, was itself imprecise, found only after a prototype's guard had
refused a narrowed t* at a flat minimum's rounding (both the second retrospective of
2026-11-22, the owner deciding). A cause's measure counts every route by which it acts,
and the failures it leaves are counted before the rule decides (S1): Q25 counted a shell's
differences straddling as `wall` against `dual`'s terms, one mechanism, and left 30 of
the thin blade's crossings unexplained until a wider measure, the shell's field against
its solid's, was run again (the retrospective of 2026-11-23, the owner deciding). A spike
to make something faster is first placed by a whole run's profile, and its rule bounds the
time's growth between sizes ten times apart (S1): Q28's rule asked a row of 1000 shapes
to be twice as fast, and B1 passed it at three times while a row of 10 000 still took
1248.848 s (1401.339 s run again by the spike's `run.sh`), each point set against every
shape; a profile taken only after the owner asked twice for a fundamental fix found the
named mesh on one thread and each point's work growing with the shapes' number (the
retrospective of 2026-11-25, the owner deciding). A rule setting a ratio names the two
measurements it compares (S1): Q28's extension asked the edges in parallel to make a row
of 1000 twice as fast, naming no measure to set them against, and they were more than
five times as fast as `HEAD` on one thread (7.657 to 7.781 s against 41.644 to 43.311 s)
but a little under twice as fast as R1 on one thread (0.587 to 0.605 s against 1.123 to
1.153 s), and a little over twice run again by `run.sh` (0.538 to 0.542 s against 1.142
to 1.154 s) (the retrospective of 2026-11-25, the owner deciding). A spike's fixtures
keep their plane faces and radii off the lattice, and each runs at `HEAD` alone before
any mode is set against it (S3): Q28's extension added a row of rings of pins with faces
on the lattice of 0.25, which `HEAD` failed with `NoNormal`, and a TPMS under a
transform, which `HEAD` refuses as `TransformedSheet`, both found only when the
comparison ran (the retrospective of 2026-11-25, the owner deciding). Two modes' times
are compared on the same work, the counts of what each makes equal (S1): Q29b found 3lx
no slower than `HEAD`, 9.17 to 9.63 s against 12.44 to 12.69 s, on 17224 crossings
against 20268, and Q29c, with M1 moved so that both made 16726, found it more than a
twentieth slower (the retrospective after Q29c, 2026-11-27, the owner deciding). A
failure set down to rounding is shown so by exact arithmetic of the inputs as stored
(S1): Q29b took a sample on a torus for rounding by a trace in f64, and Q29c, computing
the torus exactly, found the sample on it and stampino's value off by 1.8·10⁻¹⁰ to
3.9·10⁻¹⁰ (the same retrospective, the owner deciding). A mode of several parts measured
as one is measured with each part taken out alone before a decision takes them (S1): Q29b
measured 3lx's crossing as one, the edge probe, the end whose term changes sign and the
gradient at the bracket's outside end, ADR-0044 took the first two, and U3 found them
deciding nothing, each taken out alone changing no byte of the suite or the bed (the
retrospective after U4, 2026-11-28, the owner deciding). Each fixture states the property
it exercises and the spike prints a figure showing that it does, and a field's quoted
figures are set against a reference worked out apart on every fixture they come from
(S1): Q33's rule asked a sweep's frame to close on a C1-closed path, and its one such path
was a plane circle, whose holonomy is 0, so that the correction was never exercised until
a trefoil of −2.226 rad was added; and its helix's Hermite figures (0 `no_normal`) were
taken on a field no reference was set against, which Unit 3a's prototype found 0 or above
at 178 of 199 points of the helix's own path, inside (the retrospective after M9 Unit 3b,
2026-12-01, the owner deciding). A `run.sh` that patches the product copies its base, the
commit its patch was written against, named in it, not `HEAD` (S5): Q35's `csg.patch`
stopped applying once ADR-0053 moved `csg.rs` into `grid/`, and was written again and its
run repeated (c27646f) (the retrospective of 2026-12-02, the owner deciding). A bound
raised by the reference's error states first the most it accepts of it (S1): Q17's bound
was 1e-4 or ten times the reference's error, and a tessellation's chord of 0.01 carried
the reference's points past their faces' trimmed boundaries, 9.7e-3 off, so that the
bound stood at 9.7e-2 and B2 read as agreeing on nothing shown, found by reading the
output, the chord then narrowed to 1e-5. The plan lists the properties the answer may
depend on and places a fixture varying each (S1): Q17's plan set every blend's seams at
right angles, the angle that decided it untried until B6 was added, and its first
fixtures' faces at 2.7 and 3.1 lay on the lattice of h = 0.1, against S3 (both the
retrospective of 2026-12-05, the owner deciding). The points the product will ask at are
among those properties: Q15 measured a lattice at voxel centres and crossings, and a point
query at a region's corner, asked by the owner after its first report, differed at 5049 of
53554 points (c95726e) (the retrospective of 2026-12-22, the owner deciding). Where a
library's operation is weighed as a replacement, every way its public API gives the result
is listed and measured, or left out with why (S2): Q39 set stampo's mass against pentola's
integral over a mesh alone and concluded that mass stays, where pentola without Hermite
data sums it as stampo did (596b5a7, corrected in aeaf0b2; the retrospective of
2026-12-26, the owner deciding). A cost a test will pay is taken as the
gate judges it, CPU, user and system, not the wall clock alone (S, item 5): Q41 timed the
wall clock, and the impeller's area test, 217.95 s of CPU against the 80 s a test binary
may take, was found only on its plan's prototype (79d1ae1). A value claimed over a region
is tested across it, every voxel along a line, not at one point (P, item 4): the
thickness field had been claimed at every voxel inside since 2026-11-30 and tested at one
point of each shape, and Q42, reading every voxel across M1's walls, found their surface
voxels read near zero (8bf3f4d) (both the retrospective of 2026-12-18, the owner
deciding). A run whose result led to the reference, the fixtures or the rule being changed
keeps its whole output as `OUTPUT-<n>.txt`, the report naming what it led to (S6): Q44's
first run led three of Q14's choices to be mended in its reference, and its output was not
kept, the report quoting none of its figures but one, about 4·10⁻² of the area sorted
differently by the reference's chords. A bound changed after measuring is confirmed on a
case it was not chosen from before a test asserts it, or called fitted and unconfirmed in
the report and the ADR (S8): Q14's bound was set after measuring and confirmed on
placements it was not chosen from, and Q44's on the lattice, 2.4e-2 against the 1.1641e-2
measured, was taken by the casing's acceptance from the measurement it was chosen from
(47daea7) (both the retrospective of 2026-12-20, the owner deciding).

**Finding out** (PLANNING.md §6): a result of nothing states its range and marks an
unshown reason unverified (item 4), nine blades having stood for 54 thickenings
(2026-11-05); what a program or library showed is kept in `docs/tools/<name>.md` and read
first (item 8), DRAW's and truck's behaviours having been found twice (2026-10-28,
2026-10-30); a document read in part or through a summary verifies only what was read
word for word (item 9), a STEP clause having been quoted from a summary (2026-11-14).

## Retired

- A spike's time by `/usr/bin/time -l`: `timed.py` takes it (2026-11-19, ADR-0040).
- PLANNING.md §5's numbered items 13 to 20 named by the amendments are `plan.md`'s items
  since its rewrite (ADR-0039).

## Consequences

Most of these are held by the human's reading of the plan and the report; the commit's
plan line by `commit_msg_check.py`, a spike's figures by `reports.py`. ADR-0023 keeps how
each came, and is cited still where code and documents name it.
