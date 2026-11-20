# ADR-0004: A retrospective and refactoring close every milestone

- **Status**: Superseded by ADR-0040
- **Date**: 2026-10-16

## Context

The same kinds of error recur unless something collects them: claims written from memory
and later corrected by measurement, checks that pass having checked nothing, and
procedures redone. Duplication also builds up across units of work.

## Decision

- A unit of work that is a retrospective, then refactoring, is held before every
  milestone closes and whenever a unit leaves duplication behind (PLANNING.md §7).
- The retrospective turns each corrected claim, vacuous check and redone procedure into a
  proposal, which the human decides as any rule change.
- Refactoring changes no behaviour: tests stay as they are and the gate passes before and
  after.

## Consequences

Each milestone's checklist in ROADMAP.md carries the item; nothing else enforces it.
Lessons that are not decided into a rule or a check leave no record beyond git.

## Amendment (2026-10-24)

No retrospective had been held, though eleven corrected claims and redone procedures had
gathered since the start. The human decided that retrospectives and refactoring are due by
measure, not only at milestones:

- **R1.** ROADMAP.md §1 keeps, between retrospectives, a line for each corrected claim,
  vacuous check and redone procedure, written when the unit ends, and the count of units.
- **R2.** A retrospective is due past 5 lines or 5 units, or before a milestone closes;
  `scripts/audit/retrospective.py` fails the audit past either count. That a unit adds
  its lines and raises the count is held by review.
- **R3.** A retrospective turns each line into a proposal the human decides, records what
  is decided in the ADR on its topic, and empties the list and the count.
- **R4.** Refactoring is a unit of its own that changes no behaviour (PLANNING.md §7).
- **R5.** Refactoring is also due when a unit leaves duplication behind, or a test binary
  takes over 10 s in debug; the audit fails on the second.

## Amendment (2026-10-24, the first retrospective)

The first retrospective turned its eleven lines into proposals, and the human decided
them: ADR-0022 (breaks run mechanically, references independent, fixtures checked),
ADR-0023 (plans mark claims and work out preconditions), ADR-0006's amendment (a fuzz run
reports what it reached), and a refactoring to bring the determinism test under 10 s by
measuring and speeding up the code, the test unchanged.

## Amendment (2026-10-24, the second retrospective)

Its four lines: the 10 s check flaking with the load, already answered by the dev
profile; a planned break that did not make its defect, which `break_once.py` reported as
meant; scripted edits stopping halfway, answered by `edit_all.py` (ADR-0022); and a write
in cargo's copy of brodo, answered by `claude_guard.py` (ADR-0003).

## Amendment (2026-10-24, the third retrospective)

Its five lines: the wall thickness's opening, found by working out a precondition first,
and a test-found ambiguity (`Source::Beyond`) and bracket (the nearest point), each caught
as the rules mean; a change of design committed without its ADR, answered by the
commit-msg hook (ADR-0003); and a plan approved on an unmarked claim about an outside API,
answered by listing such APIs in plans (ADR-0023).

## Amendment (2026-10-24, the dev profile)

The determinism test took 5 to 12 s on the same code, with the machine's load averages at
21 to 35, so the 10 s check failed or passed by the load. Most of its time was spent in
brodo's code built unoptimized. The human decided that the dev profile optimizes the
dependencies (`[profile.dev.package."*"] opt-level = 2`) and leaves stampo's crates
unoptimized, with overflow checks and debug assertions; R5's 10 s are measured there. The
test then took 1.9 s; the frozen bytes of an L, a revolution and a pattern of seven were
the same with the dependencies unoptimized and optimized, and the build commands showed
`opt-level=2` for brodo and none for stampo's crates.

## Amendment (2026-10-24, the fourth retrospective)

Its six lines: the nearest point's missed minimum at a corner, caught by a test as the
rules mean; edits made twice outside `edit_all.py`, answered by its spec on standard input
and the guard's block on in-place edits (ADR-0022); `break_once.py` reading quiet output as
passes, answered by refusing it (ADR-0022); the fuzz dictionary left at format 1,
answered by a test (ADR-0006); and a mechanism replaced outside the plan with a property
lost, answered by naming the property and bounding commits by their plans (ADR-0023).
Refactoring found no duplication left: curves and laws share one check and one de Boor's
algorithm.

## Amendment (2026-10-24, the fifth retrospective)

Its three lines: two planned breaks that could not fail, the Gauss–Legendre rule's order,
which the halving makes up for, and the thickening's Lipschitz constant, which no blade
showed needed; and a box that lost the thickness hidden by leaves rounded up. The first
and the last are what ADR-0023 already asks to work out first; the second is answered by
spikes measuring the failure their decision prevents (ADR-0023). Refactoring shared the
walk from a path node to its meridian, which the thickening's box repeated.

## Amendment (2026-10-25, the sixth retrospective)

Its three lines: the expression language written back fully parenthesized, past its own
limits, which the fuzzer found as T6 means; a break both sides of a comparison shared,
answered by breaking one side only (ADR-0022); and a precondition worked out wrongly,
which the test's own count caught as T9 means. Refactoring shared the lookup of a law node.

## Amendment (2026-10-25, stampo's crates at opt-level 1)

M1's acceptance, an impeller of seven thickened blades evaluated at 1 mm, took 16.4 s in
the dev profile with stampo's crates unoptimized, past R5's 10 s; 2.0 s at opt-level 1,
1.5 s at 2, 0.78 s in release (2026-10-25, load averages near 20). The human decided that
the dev profile builds stampo and stampo-param at opt-level 1. Debug assertions stay on,
the profile's own, and with them overflow checks: the build commands showed
`opt-level=1` and `debug-assertions=on` for both crates, and an addition of 1 to 255 as
a `u8` panicked with "overflow" in a test of stampo. Not taken: a coarser acceptance, too
coarse for 2 mm blades, or a test ignored in debug, which TESTING.md T1 does not allow.

## Amendment (2026-10-26, a rule's proposal)

TESTING.md T11 was approved as every part written as STL checked at its minimum wall; run,
it reported M1's impeller, whose blades are thin at their edges by design, and was
narrowed after its approval to parts declaring a wall. The human decided that a proposal
to change a rule states what the rule finds when run on the present code and tests,
measured (AGENTS.md, "Changing the rules"). Enforced by nothing.

## Amendment (2026-10-30, the thirteenth retrospective: tests' memory)

Three of its six lines were tests whose cost was not measured before their plans: the
impeller's cache file read back in a gate test, 112 s in the dev profile; the scroll at the
limit of points, foreseen at about 5 s, 7.9 s; M1's scrolls triangulated at 0.01 with no
smaller case first, 88 s and 15.7 GB. The human decided that a plan states each new test's
time and memory, measured on a smaller case and scaled (PLANNING.md §5), and that the gate
runs the tests under `/usr/bin/time -l` and fails if a test process holds more than 2 GB
(PLANNING.md §7), as `break_once.py` holds a break (ADR-0022). Measured (2026-10-30): the
gate's tests held 1.57 GB at most and ran in 9.2 s. Only macOS's `time -l` is read; on
another system the gate fails, reading no figure.

## Amendment (2026-10-30, the thirteenth retrospective: a rule measured whole)

R0's plan put `stampino-brep` in `UNTRUSTED_INPUT` and measured Rule 3 on it, 32 indexings;
the fuzzer's check (TESTING.md T6) on the same setting, which needs a fuzz target depending
on the crate, was not run, and the change moved to the unit that writes the target. The
human decided that a proposal to change a rule states what the whole gate finds on a copy
of the tree with the change applied (AGENTS.md, "Changing the rules"). Enforced by
nothing.

## Amendment (2026-10-31, M2's retrospective: a unit counts itself)

Three units in a row, STEP reading's and writing's input boundary reviews and M2's fuzz
round, rewrote ROADMAP.md's Done entry and left the count of units since the last
retrospective at 2, where it was 5: `retrospective.py` reads the count as written, so each
passed. The human decided that `commit_msg_check.py` refuses a commit whose staged
ROADMAP.md rewrites the Done entry without changing the count. Run on the last 60 commits
touching ROADMAP.md, it found those three and no other (2026-10-31). Three cases in
`scripts/audit/selftest.py`; with the check removed, the self-test failed. That the count
rises by one is not checked: a retrospective sets it to 0.

## Amendment (2026-11-01, the fifteenth retrospective: a quiet machine)

Q7's and Q8's first spikes timed arris's full check while the machine was loaded, 136 s a
blade and 368 s a scroll; Q8's second, on a quiet machine, measured 108 s and 287 s. The
condition was the human's instruction in the sessions and written nowhere in the
repository. The human decided that a time quoted in a document, a plan or a report is
measured by `scripts/audit/timed.py` on a quiet machine, its load averaged over 1 minute
under 2.5 and over 5 minutes under 4.0 at the start, and quoted with the loads at its start
and end (TESTING.md T13). `timed.py` refuses to run a command otherwise; five cases in
`scripts/audit/selftest.py`. That a quoted time was taken by it is not checked, and times
quoted before it stand as they were measured.

## Amendment (2026-11-04, the tests' memory, not rustc's)

The gate read the tests' memory with `/usr/bin/time -l` around `cargo test`, which reports
the largest of every process it waits on, rustc's among them. On a copy of the workspace
built from nothing the gate read 1.75 GB, and the build alone, `cargo test --no-run`, held
1.73 GB (2026-11-04): the reading was rustc's, 0.27 GB short of the limit, so that a
dependency could fail the gate with no test at fault. `break_once.py` read a break's run
the same way, its rebuild included. The human decided (2026-11-04) that both build the
tests first, unmeasured, and read the memory of the run alone (PLANNING.md §7,
TESTING.md T3 and §4). On a copy with the change, built from nothing, the gate passed
reading 0.30 GB; a test holding 2.5 GB, added for the purpose, failed it ("the tests held
2.50 GB"), nothing else failing; and the two memory breaks of the SDF's walk still failed
`break_once.py`, at 3.21 GB and 7.90 GB (the same day). `timed.py` measures whatever
command it is given, a build too, which its user chooses; it is left as it is.

## Amendment (2026-11-07, the twentieth retrospective: a timed build)

An offset's test was set to be timed after `cargo fmt` had changed its sources, so that
`timed.py cargo test` would have rebuilt them and timed rustc with the tests; it was
stopped and built first by hand (2026-11-06). The human decided (2026-11-07) that
`timed.py` fails a `cargo` command whose output shows it compiling, status 3, its message
saying to build first (TESTING.md T13). Its self-test gives it a `cargo` saying
"Compiling", which must fail, and one that does not, which must pass. Shown to fire: with
the failure removed, the self-test failed ("a cargo saying 'Compiling stampino v0.3.0'
gave 0, not 3").

## Amendment (2026-11-08, ROADMAP.md §1 a snapshot)

PLANNING.md §1 had ROADMAP.md §1 overwritten at each unit's end, a snapshot, not a log,
held by nothing; its Done entry had grown to 394 lines, 52 units chained by "Before it,",
two thirds of the file, until a unit of refactoring cut it to the last unit (2026-11-08).
The human decided (2026-11-08) that `retrospective.py` fails a Done entry holding
"Before it," or longer than 20 lines; of the 53 it held, the longest ran to 16 lines,
counted from one "Before it," to the next (`git show e1af582:ROADMAP.md`).
Five cases in `scripts/audit/selftest.py`; with either failure removed, the self-test
failed ("chains gave []", "past 20 gave []"). Measured on a copy of the tree with the
change and the cut ROADMAP.md (2026-11-08): the whole gate passed, 257 tests, at a load of
1.59 at the start.

## Amendment (2026-11-08, the twenty-second retrospective: a dependency's record)

ROADMAP.md §1 recorded brodo's latest tag as v0.9.0 at 04:49; v1.0.0 was tagged at 06:49
the same day and published to crates.io. That brodo is a private repository was written
apart in five places, `Cargo.toml`, `.cargo/config.toml`, README.md, ARCHITECTURE.md and
ADR-0005, none checked; it is public (`gh repo view akahmys/brodo --json visibility`,
2026-11-08). The human decided (2026-11-08) that a retrospective checks ROADMAP.md §1's
record of brodo against its tags (`git fetch --tags`) and crates.io, and that a
dependency's version and source are stated in `Cargo.toml` and that record alone, other
documents linking there (PLANNING.md §7). Enforced by nothing. The five places are put
right by the unit that raises brodo to 1.0.0.

## Amendment (2026-11-08, the twenty-third retrospective)

Since the twenty-second, a run of Q11's spike was started above the load the human set,
a shell loop meant to wait for a quiet machine having passed on a test that failed
silently; and a time for the intersection's limit was taken by `/usr/bin/time`, outside
`timed.py`, and written into a plan before it was taken again. The human decided that
`scripts/audit/timed.py --wait` waits for a quiet machine, 30 s at a time for an hour at
most, and that `scripts/hooks/claude_guard.py` blocks a command run by `time` or
`/usr/bin/time`, so that a time is taken by `timed.py` alone (TESTING.md T13). The hook is
Claude Code's; a time taken another way, and whether a quoted time was taken by
`timed.py`, are held by nothing.

## Amendment (2026-11-14, the retrospective after M4's)

The gate failed a test binary over 10 s on a busy machine, the binary's time holding the
load's, and was rerun by hand once the 1-minute load fell under 6, a wait the human's
standing instruction asked for and nothing ran. The human decided that the gate runs
`scripts/audit/timed.py --settle` after building its tests and before timing them: it
waits, 30 s at a time for an hour at most, for the 1-minute load to fall under 6, and the
gate fails if it does not, the times not judged (TESTING.md §4). The 10 s limit is
unchanged. Four cases in `scripts/audit/selftest.py`; with `busy` reading the 5-minute load
in place of the 1-minute, all four failed. The whole gate, run on a copy of the tree at
3936f58 with the change applied, passed (2026-11-14), the wait 0 s at a 1-minute load of
3.29; how long it waits after a fresh build or on a busy machine was not measured.

## Amendment (2026-11-18, the retrospective after F2: times set side by side)

The nearest triangle's search with each triangle's box worked out at each test was first
set against the times the spike's report gave for it with the boxes kept, measured another
day, and was rerun one after the other to tell the change from the machine; and a shell's
time at h = 0.1 was set against one taken while `sample` ran. The human decided
(2026-11-18) that a time set against another is measured in the same session, the two run
one after the other on a quiet machine, never against a figure from another run or one
taken under a profiler (TESTING.md T13), held by nothing. The whole gate, run on a copy of
the tree at 0a3e373 with the change applied, passed (2026-11-18).

## Amendment (2026-11-18, the retrospective after M4's close: a unit's end written)

brodo was raised to 1.2.0 and to 1.4.0 by commits that rewrote no Done entry and counted
no unit; the second was found only by the next unit, and nothing checks that a unit's
commit writes its end. The human decided (2026-11-18) that `commit_msg_check.py` refuses
a commit changing `crates/`, `spikes/`, ROADMAP.md or Cargo.lock, but a rule's, whose
ROADMAP.md does not rewrite the Done entry, unless its message holds a line
`Unit: continues — <what is left>`. Run over the 37 commits after 0.4.0, it refused
five: the two raises, and three commits within a unit, a spike before its decision twice
and a refactoring before a retrospective's close, which the line would have passed.

## Amendment (2026-11-18, the retrospective after M4's close: what refactoring reads)

The retrospective's refactoring read only what had changed since the last one, and only
for duplication. The human decided (2026-11-18) that it reads the code the milestone has
changed so far, for duplication, names, shapes, code nothing needs and stale comments,
and that it changes no public API as well as no behaviour, each defined in PLANNING.md
§7, held by review alone: checking the public API by machine needs a nightly rustdoc or a
new tool. Read so on M4's code (`v0.4.0..HEAD`, 30 files), a reader found 20 candidates
past the 4 found before, none touching the public API.
