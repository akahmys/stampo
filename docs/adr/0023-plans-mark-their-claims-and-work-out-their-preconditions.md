# ADR-0023: Plans mark their claims and work out their preconditions

- **Status**: Superseded by ADR-0042
- **Date**: 2026-10-24

## Context

The first retrospective (ADR-0004) found that a plan's claim about a library, written
from memory (that num-dual's `Dual` implements `num_traits::Float`), became a decision the
human approved before it was checked; and that tests were planned on preconditions not
worked out, three shapes too small to hold a tile and a section said to show blades it
did not cut.

## Decision

The human decided (PLANNING.md §5):

- Every claim a plan makes about anything outside the repository is marked verified,
  with where it was looked up, or unverified; no decision rests on an unverified one.
- A plan's check states, worked out, what makes each test's property hold, and the test
  each break is expected to fail.

## Amendment (2026-10-24)

The third retrospective found a plan approved on an unmarked claim about brodo's API (that
a second field could follow a grid's edits). The human decided that a plan lists each
outside API it relies on, its signature quoted as read before the plan goes to the human.

## Amendment (2026-10-24, replaced mechanisms and the plan's bounds)

The fourth retrospective found the signed distance's chords replaced by exact tangents,
outside the approved plan, and the sign at a corner made one-sided with every test
passing; a T3 break showed the voxel test could not tell. The human decided:

- A change that replaces a mechanism names the property the old one held (here, that the
  tangents straddle a corner) and a break of the new one, undoing that property, that a
  test must fail.
- Approving a plan approves its commit only for what the plan holds; a change outside it
  is put to the human before the commit.

## Amendment (2026-10-24, spikes measure the failure)

The fifth retrospective found spike S answering Q6 by how fast a thickening's field
changes, while the failure the answer guards against, a region classified wrongly, was not
measured; once the thickening was built, nine blades misclassified nothing with the
declared constant ignored, and no test could show it needed (ADR-0028). The human decided
that a spike measures the failure its decision would prevent, not only a quantity that
stands for it.

## Amendment (2026-10-26, a dependency's output)

M1's acceptance plan held that each edge of a part's mesh is shared by exactly two
triangles, a property of brodo's Surface Nets taken as given, not marked unverified; at
1 mm the mesher pinched thin parts into edges of four triangles, and the check became one
for holes, odd counts. The human decided that a property of a dependency's output that a
plan's checks rely on is a claim about the outside, verified by running the dependency on
a small case before the plan goes to the human (PLANNING.md §5). Enforced by nothing.

## Amendment (2026-10-26, an ADR's claims)

ADR-0029 held that renaming the SDF's free keys changes the SDF M1 writes; measured once
made, those files hold none of the free pairs and were unchanged. The human decided that
an ADR marks each claim it makes about what its decision changes in an output, verified
with where or unverified, as a plan marks its claims (PLANNING.md §5). Enforced by nothing.

## Amendment (2026-10-27, a break's other routes)

Four planned breaks could not fail, another route giving the tested result all the same:
H1's copy turned to the next, which a union of all the copies joins anyway; H2's refusal
before rasterizing removed, which the crossings' own refusal repeated; H3's curve normal
turned, which the face's normal, the same curve's, replaced; H4's difference step of a
voxel, exact on a plate whose faces are planes. `break_once.py` reported each. The human
decided that a plan names, for each break, the other routes that could give the result its
test looks for, a later check, a fallback taking the same input, a symmetry or a flatness of
the fixture, and why the test fails anyway (PLANNING.md §5). Applied to H1's to H4's plans,
it finds all four. Enforced by nothing.

## Amendment (2026-10-27, a dependency's tree)

Q2's writing spike was planned on truck's released crates with their licences checked and
nothing more; only its fourth and fifth steps found that truck-shapeops asks truck-meshalgo
with its default features, bringing back `vtk` and `lzma-sys`, which compiles C, and that
the project's `cargo deny` fails truck's tree on two unmaintained crates under its base,
`cgmath` and `proc-macro-error`. The human decided that a plan adding a dependency, a
spike's too, states what `cargo deny check` under `deny.toml` finds in the tree with it and
what its dependencies' default features turn on, both measured before the plan goes to the
human (PLANNING.md §5). Applied to the spike's plan, it finds both. Enforced by nothing.

## Amendment (2026-10-27, what a run holds)

No run of Q2's writing spike had its memory watched: its triangulation at a tolerance of
10⁻³ held about 6.5 GB, the whole run 6.9 GB at most, and one at 10⁻⁴ ran ten minutes
before it was stopped, found only when a crash elsewhere prompted a look. The human
decided that a spike's or a probe's run records its time and its largest resident memory
(`/usr/bin/time -l`), and that one which may pass a minute or 2 GB is run first on a
smaller case (PLANNING.md §6). Measured (2026-10-27): the gate's tests, the whole of
`cargo test --workspace`, 8 s and 0.16 GB; the spike, since, 4.4 s and 0.27 GB. Enforced by
nothing.

## Amendment (2026-10-27, a commit's plan line)

Three commits of Q2's writing spike, 07a158c, df9917f and cd8ad63, held changes outside
their approved plans, committed before the human saw them, against the rule above. The
human decided that a commit touching `crates/`, `spikes/` or ROADMAP.md holds a line
`Plan: as approved`, or `Plan: changed — <what>, approved <YYYY-MM-DD>` for a change the
human approved outside the plan (PLANNING.md §1). `scripts/hooks/commit_msg_check.py`
refuses a commit without it, and its self-test holds the cases; whether the human
approved, nothing checks. Of the five commits since the ninth retrospective, none holds
such a line.

## Amendment (2026-10-28, a copy of the workspace)

The probe of truck's newest versions, in the plan of `stampino-brep`'s first writing unit,
worked on a copy of the workspace whose directories were chosen by hand: it left out
`fuzz/`, and two tests reading its seeds and dictionary there failed until it was copied.
In the same probe a failed redirect emptied the copy's manifest, which was rebuilt from the
repository's by hand. The human decided that such a copy takes every committed file,
`git archive HEAD | tar -x -C <dir>`, and that a file the probe damages is copied again
(PLANNING.md §6). Measured (2026-10-28): 0.05 s and 0.01 GB, 1.4 MB copied, `fuzz/`
among it. Enforced by nothing.

## Amendment (2026-10-28, what a program showed)

Q2's reading spike wrote its corpus twice more than needed: a DRAW shape is not seen inside
a `proc`, which the writing spike had found and written only in a comment of its own
script, and one session's STEP writes accumulate; the writing unit's test then found that
`DRAWEXE` gives a script no `argv`. The human decided that what running a program from
outside the repository shows of its behaviour, past its documentation, is written in
`docs/tools/<program>.md`, each entry with its version, date and source, read before the
program is run again and added to after (PLANNING.md §6, AGENTS.md). The first page,
`docs/tools/opencascade.md`, holds nine entries. Enforced by nothing.

## Amendment (2026-10-28, cost at the limit, and a plan's bounds)

The twelfth retrospective found W4b's check of a profile against itself, every pair of
edges, landed without its cost measured at the readers' limit: run in W4c's plan, 20 000
vertices took 0.72 s in release, about 18 s foreseen at 100 000. It found too that W4b
made three planned tests stronger (an L's corners checked, a closure checked before its
names, refusals compared as values) and committed them before telling the human. The human
decided that work a plan adds whose cost grows faster than its input is run at
`ReadLimits::DEFAULT` before the plan goes to the human, its time stated, held by a test at
that size where one is written; and that a planned test made stronger is within the plan,
named in the unit's report, while a new public item or a new test is put to the human
before the commit (PLANNING.md §1, §5). Measured (2026-10-28): the sweep that replaced the
pairs checks 100 000 vertices in 15 ms. Enforced by nothing, past the test at the limit.

## Amendment (2026-10-29, when a spike runs)

PLANNING.md §3 held, from the project's template (ADR-0001), that a spike runs only when
the human asks; after W5, Q7's spike, the next step, waited on that request alone. The
human decided that the agent decides when a spike is due and puts its plan to the human,
who approves it in the session before the spike runs (PLANNING.md §3, §5). Measured
(2026-10-29, `grep -rn "human asks"` over the documents): the old wording appeared in
PLANNING.md §3 and ROADMAP.md §1 alone, and both are changed. Enforced by nothing.

## Amendment (2026-10-30, the thirteenth retrospective: libraries as run)

W5's plan built a full turn of one piece; truck-topology refused its edge from a vertex
to itself, a behaviour found before and written nowhere it would be read. The human
decided that what running a library showed, past its documentation, is kept as a
program's is, in `docs/tools/<name>.md`, read before a plan relies on it (PLANNING.md §6).
The first library page, `docs/tools/truck.md`, holds six entries. Enforced by nothing.

## Amendment (2026-10-31, M2's retrospective: a limit's tests)

The limit of 2¹⁶ faces made an existing test, a revolution of 100 000 vertices checked for
crossings in time, refused by its faces first; the plan had not looked for tests past the
limit, and the change went to the human after it was found. The human decided that a plan
adding a limit states which existing tests pass it, found by running the tests with the
limit in place before the plan goes to the human (PLANNING.md §5). Enforced by nothing.

## Amendment (2026-11-01, the fifteenth retrospective: a replacement at the limits)

Q8's spikes measured arris on M1's shapes alone. W6's first unit then found, at the limits
`stampino-brep` already held, that truck's surfaces of revolution converted for arris would
take over an hour at 2¹⁶ faces, that a scroll at the limit of points could not be
converted, and that arris's writer took 1556 s for 1024 blades; its plan went to the human
twice more. The human decided that a spike or a plan weighing a replacement for a mechanism
measures it at each limit the code it replaces holds, along the whole path the product
takes it, before the decision goes to the human (PLANNING.md §3, §5). Enforced by nothing.

## Amendment (2026-11-01, the fifteenth retrospective: an option against the rules)

The human decided W6's plan that the full check runs in tests; a check of a blade or a
scroll takes minutes, and TESTING.md T1 lets a test be ignored only for what the repository
lacks, so the decision could not hold, which the audit found and the human decided again.
The human decided that each option a plan puts to the human is first checked against the
phase documents' rules, and one a rule forbids is said so, naming the rule
(PLANNING.md §5). Enforced by nothing.

## Amendment (2026-11-04, the eighteenth retrospective: the same shape elsewhere)

The B-rep's walk of instances was fixed to take a pattern's copies one at a time, and the
SDF's walk, of the same shape, was left unmeasured to the next unit, which found two
defects in it: a pattern's copies listed before the budget, and a path kept per instance.
The human decided that a plan fixing a defect names the other code of the same shape and,
for each, measures it in the unit or says why not (PLANNING.md §5). Enforced by nothing.

## Amendment (2026-11-04, the eighteenth retrospective: reach by a check, not a resource)

brodo's numbering of leaves was first called beyond reach since 8.8 TB of leaves would
exhaust memory first; the owner asked whether it was reachable in principle, and it was,
the budget taking any `u64`. The human decided that a claim that no input reaches a case
names the check in the code that bounds it, never a resource that would run out first, a
value the API's types accept being reachable (PLANNING.md §5). Enforced by nothing.

## Amendment (2026-11-05, the nineteenth retrospective: a finding of nothing)

ADR-0028 explained in 2026-10 why nine blades at L = 1 misclassified no region: φ changing
faster than the distance only near the surface. No measurement showed it, and
`spikes/lipschitz` found 17 of 54 thickenings misclassified (2026-11-04). The human decided
that a result that found nothing states the range it covered, and a reason given for it
that no measurement showed is marked unverified (PLANNING.md §6). Enforced by nothing.

## Amendment (2026-11-05, the nineteenth retrospective: a spike along the product's path)

The apex spike wrote arris's body as it was, not through `stampino-brep`'s solid held
apart, which gave every edge a curve and refused the cone's degenerate edge once built; the
plan went to the human again (2026-11-04). The human decided that a spike whose answer the
product will rely on runs through the product's own code where it exists, not the library
alone (PLANNING.md §3). Enforced by nothing.

## Amendment (2026-11-05, the nineteenth retrospective: a report's totals)

Three counts in `spikes/lipschitz/REPORT.md`, tallied by hand from the program's output,
were wrong, and were found by recounting before the commit (2026-11-05). The human decided
that a spike's report quotes only the totals its program prints (PLANNING.md §6). Enforced
by nothing.

## Amendment (2026-11-07, the twentieth retrospective: a report's figures, a break's precondition)

The rule of the nineteenth retrospective, enforced by nothing, did not hold. Three
figures in `spikes/q3-redistance/REPORT.md` were tallied by hand across its shapes and
were wrong until checked before the commit (2026-11-05): a range of 0.792 to 1.286 that
was 0.731 to 1.286, a largest error of 0.276 that was 0.364, and the gradient start
"within 0.12" of the other where it differed by 0.123. And an offset's plan had a test
fail when tiles were not grown inwards; its cylinder held tiles only 4.7 deep and more,
which no offset it made reached, and the break passed until an offset of −8 voxels was
added (2026-11-06). The human decided (2026-11-07):

- A spike keeps its program's output, as run for its report, beside it as `OUTPUT.txt`,
  and its report writes no decimal number the output does not print
  (`scripts/audit/reports.py`, PLANNING.md §6). The spikes written before, which kept no
  output, are listed in `project.py`'s `REPORTS_WITHOUT_OUTPUT`. The check catches a figure
  typed, converted or tallied into a number not printed, not a printed number chosen
  wrongly: on Q3's report, given its timed runs, it found 0.84 and 0.78, written in ms
  for the 840.33 µs and 780.75 µs printed, and nothing else; those were corrected.
- A test asserts each property of its fixture that a planned break relies on, where it is
  cheap to (PLANNING.md §5). Enforced by nothing.

Measured on a copy of the tree with the change (2026-11-07): the whole gate passed, 246 tests, at a load of 1.74, once a run at a load of 18.6 had
failed on a test binary taking 11.76 s; `reports.py` passed, the ten older spikes listed. Shown to fire:
0.617 written 0.618 in Q3's report failed `reports.py` ("not printed in OUTPUT.txt:
0.618").

## Amendment (2026-11-07, the twenty-first retrospective: a bound measured as tested)

The plan for a TPMS sheet's Hermite data bounded its normal by 0.01 rad, measured by a
probe that set the surface's normal at the mesh's nearest point against the same point's;
the test compared it with the surface's where the line back along the normal meets the
surface, and the plan's normal erred there by up to 0.0655 rad. The test's angle, taken by
`acos` of `f32` normals, could measure nothing under 2.6 × 10⁻⁴ rad, which `atan2` of the
cross and dot products does not floor (2026-11-07). The human decided (2026-11-07) that a
bound a plan sets on a test is measured by the comparison the test will make, against the
same reference and by the same formula, and that comparison's own error first, on a case
whose answer is exact, the bound lying above it (PLANNING.md §5). Enforced by nothing.
Measured on a copy of the tree with this and ADR-0022's change of the same retrospective
(2026-11-08): the whole gate passed, 257 tests, at a load of 1.56 at the start.

## Amendment (2026-11-08, the twenty-second retrospective: a plan's items and figures)

Two pushed commits said `Plan: as approved` with approved items left undone: a53db64, the
audit scripts' shared module, did not share their calls of git; 382bb44, `lib.rs` split by
job, shared neither the angles kept as bits, nor `Bounds::union`, nor one of the constants
derived from a leaf's size. A first commit of a53db64 said a change was approved that the
human had not seen, and was reset before the push. Two figures of the survey that planned
those units were corrected by a measurement: the root worked out in 10 of 13 scripts, not
12; the longest Done entry 16 lines, not 13. A third, the angles kept as bits on 5 lines in
3 files, was itself read from a listing cut at 20 lines; they are on 18 lines in 7 files
of `stampino` and `stampino-brep` (`git grep -n "from_bits(bits)\|angle.to_bits\|0.0_f64.to_bits"
crates/stampino crates/stampino-brep`), as the survey had it. The human decided
(2026-11-08) that before a commit each item of the approved plan is set against the diff,
an item left undone put to the human first and the plan line then
`Plan: changed — <item> not done, approved <YYYY-MM-DD>` (PLANNING.md §1); and that a
figure in a plan names the command that measured it (PLANNING.md §5). Enforced by nothing.
The items left undone are not done: git is called four times for four ends; `Bounds::union`
and the second constant from a leaf's size would each serve one place; and each of the 18
lines calls `f64::from_bits` or `to_bits` once, so a helper would only rename one call of
the standard library.

## Consequences

Enforced by nothing; the next retrospective counts what slips through.

## Amendment (2026-11-08, the twenty-third retrospective)

Since the twenty-second retrospective, a plan guessed a spike's memory, "some hundreds of
MB", where it measured 1947516928 bytes and more; and the plan raising brodo to 1.0.0 left
out the ADRs its lines of ARCHITECTURE.md needed and that AGENTS.md is a rule file. The
human decided that a quantity not measured is written "not measured" with no figure
guessed for it, and that a plan's changes name each rule file touched and each ADR the
lines of ARCHITECTURE.md changed need (PLANNING.md §5). Both held by nothing.

## Amendment (2026-11-09, M3's retrospective)

The plan of M3's acceptance test listed no break. The test it planned for the B-rep
checked the bracket's faces and volume, which a mirror left out of the B-rep's placement
keeps: the lug lands on its twin, of the same faces and volume. Breaking the code for T3
found it, and the read-back's extent was checked then, a change put to the human before
the commit. The human decided that a plan lists one break for each transform, operation
or part its test claims to check, in each crate that builds it, by its file and by the
label it takes in `break_once.py`'s spec (PLANNING.md §5). Held by nothing.

## Amendment (2026-11-09, the twenty-fifth retrospective)

M3's input boundary review found a pattern's copies joined one after another, each join
going over all joined before: the 10 000 copies a graph read holds took past 60 s and
2.32 GB. The join was older than M3, but the linear pattern's plan (2026-11-08) gave it a
new node's copies, and its commit and ADR-0017 record their limit refused but no join
timed at the readers' limit: PLANNING.md §5 item 14 named work a plan adds, not work
already there that it feeds. The human decided that item 14 covers too work already there
that a plan gives a larger input or one of a new kind (PLANNING.md §5). Held by nothing.

## Amendment (2026-11-10, M4's retrospective)

M4 found two gaps no plan item named. The probe deciding the shell's inner normals
measured points inside shells, and its result was applied outside them too; a figure
measured at lattice points, 0.0768, was quoted for crossings, where it is 0.0590. And the
shell's Hermite data was the first output checked with an operand valued from a mesh: a
survey of the tests (2026-11-10) found, of nine nodes taking shapes as operands, three
kinds of operand field and three outputs, 37 of the 81 pairings with no test, among them
every pairing of Hermite data or sources with a mesh-valued operand. The human decided that
a decision resting on a measurement covers only the measured range, the rest measured
first or marked unverified (PLANNING.md §5 item 18), and that a node taking shapes as
operands is checked, for each output, with an operand of each kind of field, as is each
form of input a reader newly accepts (item 19); the 37 pairings are filled in the review
after M4's acceptance. Both held by nothing. The whole gate, run on a copy of the tree at
633a08d with both items applied, passed (2026-11-10).

## Amendment (2026-11-14, the retrospective after M4's)

Defect #5's plan rested on ISO 10303-21's third edition, N304, a web page of some 236,000
characters, which the fetching tool gave word for word only in stretches and summarised
elsewhere; a summary said sections were absent that the page holds, and clause 13 was first
quoted from a summary. The human decided that a document read in part, or through a
summary, verifies a claim only where its text was read word for word, the rest marked
unverified with the part not read named (PLANNING.md §6 item 11), held by nothing. The
whole gate, run on a copy of the tree at 3936f58 with the change applied, passed
(2026-11-14).

## Amendment (2026-11-17, the retrospective after M4's acceptance)

M4's acceptance bounded the housing's SDF at 0.15 near the box's edges, where the shell
takes its distance from a mesh, and at 2 × 10⁻⁶ elsewhere. The plan measured the bound but
not the part it applied to: first drawn, that part held 112 896 voxels, and it was
narrowed twice to 40 960 (2026-11-17). The human decided that a bound applied
to a part of a test's input names that part, its size measured, and the test asserts its
size bounded (PLANNING.md §5 item 13), held by nothing. The whole gate, run on a copy of
the tree at b1f4149 with the change applied, passed (2026-11-17).

## Amendment (2026-11-18, the retrospective after F2: where the time goes)

M4's review put a shell's cost in the nearest triangle's search, from the triangles a
search tested. A profile of a whole run (macOS `sample`, 2026-11-18) found most of it in
brodo's lookups by voxel, which the search's change had not touched (ADR-0024, amended
2026-11-18). The human decided (2026-11-18) that a plan for work meant to make something
faster places its time by a profile of a whole run, its largest frames with their counts,
before it names what to change (PLANNING.md §5 item 20), held by nothing. The whole gate,
run on a copy of the tree at 0a3e373 with the change applied, passed (2026-11-18).

## Amendment (2026-11-19, the retrospective in M4a: a fixture's property measured)

M4a's plans stated three things about their tests that running them corrected
(2026-11-19):
- steps alternating 1 and 4 were said to swap rows in elimination, and swapped none, which
  the test's own assertion of a swap caught;
- parameters 1e-9 apart were said to make a system singular, and did not;
- a law's deviation was quoted as 2.320e-15, measured by another form of the cubic and
  another divisor than the test's, which gave 1.377e-15.

The human decided (2026-11-19):
- what makes a test's property hold is measured by running its fixture before the plan
  goes to the human, the command named, reasoning alone not establishing it (PLANNING.md
  §5 item 5);
- each figure a plan quotes for a test is measured by the test's formula, as its bound is
  (item 13).

Both are held by nothing. The whole gate, run on a copy of the tree at cb50454 with the
change applied, passed (2026-11-19).

## Amendment (2026-11-19, the retrospective before M4b's implementation)

Three probes and spikes built as workspaces of their own were built again: M4a's
acceptance probe, built without the repository's dev profile, took 19.4 s to evaluate
where 1.5 s was its time with it; Q19's probe, without its `rust-toolchain.toml`, did not
build on rustc 1.97; and Q19's spike, its `Cargo.lock` taken from Q18's, built with another
`serde_json` than the workspace's. PLANNING.md §6 item 8 also named `/usr/bin/time -l` for
a spike's time, which `claude_guard.py` blocks for `scripts/audit/timed.py` (TESTING.md
T13). The human decided that such a workspace takes the repository's build at `HEAD`, its
toolchain, its `Cargo.lock` as the start of its own and its profiles (PLANNING.md §6 item
9), held by nothing, and that item 8 names `timed.py`.
