# ADR-0040: Retrospectives are due by count, and times are taken on a quiet machine

- **Status**: Accepted
- **Date**: 2026-11-20, rewritten 2026-12-09, 2026-12-18, 2026-12-22, 2026-12-26,
  2026-12-27, 2026-12-28 and 2026-12-29

## Context

ADR-0004 (2026-10-16) made a retrospective and refactoring close every milestone, and
gathered 23 amendments by 2026-11-18, each a retrospective's decision. Read through, they
held the rules below in force and some since replaced. This record states them as they
stood on 2026-11-20, each with what made it, and supersedes ADR-0004, which keeps the
history (ADR-0039 D7). A later decision on these topics rewrites this record.

## Decision

**Retrospectives and refactoring** (PLANNING.md §1, §7; `docs/templates/retrospective.md`):

- A retrospective is due before a milestone closes, and past 5 units in ROADMAP.md §1 since
  the last; `retrospective.py` fails the audit past them. None had been held by 2026-10-24,
  when eleven lines of claims corrected had gathered.
- It turns each corrected claim, check passing without checking and procedure redone into
  a proposal the human decides; what is decided rewrites the ADR on its topic.
- Refactoring changes no behaviour and no public API, the tests unchanged and the gate
  passing before and after. It reads the code the milestone changed for duplication,
  names, shapes, code nothing needs and stale comments: read only for duplication since the
  last one, M4's code gave 4 candidates, read so 20 (2026-11-18). Code it changes that no
  `xtask bits write` reaches is held by a test shown failing by a break (the template's
  item 9): the retrospective closing M9 (3ff5871) said redistancing's prune was held by
  `tests/redistance.rs` alone, and flipping prune's inside tiles to outside failed no test,
  found when 726994f moved it (the retrospective of 2026-12-05, the owner deciding).
- A unit's commit rewriting the Done entry changes the count of units, and a commit
  changing `crates/`, `spikes/`, ROADMAP.md or Cargo.lock rewrites it or says
  `Unit: continues — <what is left>` (`commit_msg_check.py`): three units left the count at
  2 where it was 5 (2026-10-31), and two raises of brodo counted no unit (2026-11-18).
  One that changes `crates/` and ticks a box of §2 ends a unit whatever its `Unit:` line
  says: the lattice node's commit (5e270ea) had said it continued, leaving its count and
  its Done entry out, alone among the commits so marked by 2026-12-22 to do both.
- A unit's end says what it redid, `Redone: <what>` or `Redone: none`
  (`commit_msg_check.py`), and `none` is refused past a gate or breaks failed since the
  last unit's end, which `redone.py` keeps, a prototype's under `out/` among them (the
  retrospective of 2026-12-27, the owner deciding). f91ad4d and 94c97af had left out a gate
  failed by a fuzz lock file and six breaks run again, so from 2026-12-26 a unit's end
  adding nothing to the list said `Redone: none`, its truth held by nothing: all three that
  said it, 1db0956, 493dc01 and 3130bd8, had run breaks or the gate again, the last by a
  fuzz lock file once more.
- A unit's end says what a measurement corrected, and each check found passing without
  checking, `Corrected: <what>` or `Corrected: none` (`commit_msg_check.py`), its truth held
  by nothing. ROADMAP.md §1 listed them, at most 5 lines, and nothing asked a unit for its
  own: from 687bd11 to ff8fd31, five units, none wrote one, while adb1883's and e397fa0's
  messages told of a map's inverse and a search wrong with no error (the retrospective of
  2026-12-29, the owner deciding).
- An open milestone's checklist lists its retrospective, its input boundary's review and
  its fuzz round (`retrospective.py`): M5's and M6's had lacked all three until their ends
  (the retrospectives of 2026-12-20 and 2026-12-22).
- The Done entry is one unit's, chaining none and at most 20 lines (`retrospective.py`): it
  had grown to 394 lines, 52 units (2026-11-08).
- A tree whose count of units is above `HEAD`'s fails while its Done entry is `HEAD`'s still
  (`retrospective.py`), before the gate's tests: the hook refused it at the commit alone, and
  672488a's and aaad883's gates were stopped and run again for it (the retrospective of
  2026-12-28, the owner deciding).
- A retrospective runs the version stage's slow checks but the fuzz round,
  `tests.py --version` and `boundary.py`, and quotes them in its commit (the template's
  item 6), the owner deciding at the retrospective of 2026-12-05: M2's acceptance had
  passed its 300 s of CPU since 4376fd0 (2026-11-22), found by the version's gate and
  mended in 3eda76c (`git rev-list --count 4376fd0..3eda76c`: 161), and the probe's
  s3 10000 its figure since 0803b60, mended in 9924078 (73). Enforced by **nothing** but
  the human's reading of the commit.
- A retrospective checks brodo's record against its tags, remote `HEAD` and crates.io, and
  a dependency's version and source are stated in `Cargo.toml` and that record alone:
  v1.0.0 was tagged two hours after the record named v0.9.0 the latest, and brodo was called
  private in five places, wrongly (2026-11-08).

**A rule's proposal is measured** (AGENTS.md, "Changing the rules"): it states what the
whole gate finds on a `git archive` copy with the change applied. T11 was approved as
checking every part and narrowed once run, M1's blades being thin by design (2026-10-26);
a change to `UNTRUSTED_INPUT` was measured on one check of the two it moves (2026-10-30).

**The tests' build and limits** (`Cargo.toml`, TESTING.md §4, `tests.py`):

- The dev profile builds the dependencies at opt-level 2 and stampino's crates at 1,
  overflow checks and debug assertions on: the determinism test took 5 to 12 s with
  brodo unoptimized, and M1's acceptance 16.4 s with stampino's crates so, 2.0 s at 1
  (2026-10-24, 2026-10-25).
- A plan states each new test's time and memory, measured on a smaller case and scaled
  (`docs/templates/plan.md` item 7): three tests ran 112 s, 7.9 s and 88 s at 15.7 GB,
  none measured first (2026-10-30).
- The gate fails a test process holding over 2 GB, the tests built first and unmeasured:
  read around `cargo test`, the figure was rustc's, 1.73 GB of 1.75 (2026-11-04).
- The tests ignored for needing OpenCASCADE's DRAWEXE run in the gate, each binary
  `project.py` names run again with `--ignored`: at the push stage when DRAWEXE is on the
  PATH, and at the version stage always, failing without it, M2's acceptance, 203.7 s of
  CPU (`timed.py`, load 2.26 3.92 3.12 at the start), there alone under 300 s. Nothing ran them: four had failed since a cylinder became three
  faces (2026-11-01), across three versions, and two tests wrote one file, read by each
  other in parallel (2026-11-21). M4b's acceptance of names, 45.3 s of CPU, is a binary
  of its own at the push stage: in M2's it brought that one to 254.8 s, too near its 300
  (2026-11-21). M2's parts, the impeller and the volute apart, are a binary of their own
  at the version stage, 252.2 s of CPU, the rest of M2's acceptance 93.3 s (`timed.py`,
  load 1.77 1.70 1.67 at the start, 2026-12-04): together they took 365.8 s, past the
  300, once the blades' faces were fitted through 29 points across (4376fd0), arris's
  volume of the impeller taking 197 s of it; the check was kept whole rather than its
  reference taken from OpenCASCADE's own volume of the file it reads, which a STEP written
  wrong moves alike (the owner, 2026-12-04). A hollowed sphere's mass properties and void
  are a binary of their own, `m5_shell_sphere`, 43.3 s of CPU, the rest of `m5_shell`
  34.8 s (`timed.py`, load 2.17 3.50 3.49 at the start, 2026-12-05): together they took
  76.4 s quiet and 79.0 to 81.0 s in four gates, failing the 80 s in two, the CPU a
  binary takes stretched by the load the gate itself makes. Two more were split so
  (2026-12-09, `timed.py`, load under 2.3 at each start): two plates bridged by a closing
  are `m5_closing_plates`, 34.1 s, a closed sphere's measurements left in `m5_closing`,
  35.7 s, together 71.0 s, 76.7 s in a gate (2026-12-06) and 81.7 s in another
  (2026-12-08), failing it; a shell's wall is `operand_kinds_shell`, 30.5 s, the other
  laws left in `operand_kinds`, 39.2 s, together 69.4 s and 73.0 s in a gate.
- A test binary needing nothing the repository lacks but past the push stage's 80 s is
  named in `project.py`'s `VERSION_TESTS`: `tests.py` leaves it unrun at the push stage,
  a line naming it, and runs it at the version stage, and so at each retrospective's
  `tests.py --version`, under 300 s of CPU, as M2's acceptance. M1's impeller's area at a
  millimetre against arris (ADR-0058), `acceptance_m5_impeller`, took 217.95 s of CPU
  (`timed.py`, load 1.69 1.70 1.76 at the start, 2026-12-17), its Hermite data at a
  millimetre evaluated twice, on the lattice and off it; T1 lets a test be ignored only
  as needing what the repository lacks, and the rest were to measure it in the spike
  alone or not at all (the owner, 2026-12-17). M1's casing's slope and visibility against
  arris's tessellation of its B-rep (ADR-0058), `acceptance_m5_slope_visibility`, took
  98.36 s of CPU (`timed.py`, load 2.49 3.08 3.71 at the start, 2026-12-19), the
  tessellation at two chords and every facet's ray traced through it; the owner chose the
  version stage over a reference held as figures, which cannot judge a facet (2026-12-19).

**Times** (TESTING.md T13): a time quoted is taken by `timed.py`, on a machine whose load
averages over 1 and 5 minutes are under 2.5 and 4.0 at the start, quoted with the loads at
start and end; arris's check took 136 s a blade loaded and 108 s quiet (2026-11-01).
`timed.py --wait` waits for a quiet machine, a shell loop waiting so having passed a loaded
start (2026-11-08); it fails a `cargo` command that compiles, a timed run having nearly
held a rebuild (2026-11-07); `claude_guard.py` blocks `time` and `/usr/bin/time`, a time
having been taken by one into a plan (2026-11-08). It keeps a run's whole output in
`out/timed.log`, a time having been cut off by `tail` and measured again (2026-11-21). Its
load line names the command, each path by its last name, so that each figure in a run's
output names the run it came from: Q43's report had quoted the casing's largest resident
memory as the impeller's, corrected by Q43b (671a527) (the retrospective of 2026-12-18,
the owner deciding). A
time set against another is run in the
same session, one after the other, never against another run's figure or one taken under
a profiler (2026-11-18).

## Retired

- A test binary's 10 s in the dev profile (2026-10-24), and `timed.py --settle` waiting for
  a 1-minute load under 6 before the tests were timed (2026-11-14): replaced by 80 s of
  CPU time a binary, which the load stretches less than a time, though not by nothing
  (ADR-0039; `m5_shell`, above).
- The amendments of the first to sixth retrospectives listed their lines and the records
  they amended; they held no rule of their own.

## Consequences

The rules above are held where each names; ADR-0004 keeps how each came, and is cited
still where code and documents name it.
