# ADR-0022: Tests are broken mechanically and checked independently

- **Status**: Superseded by ADR-0041
- **Date**: 2026-10-24

## Context

The first retrospective (ADR-0004) found, since the start: a T3 backup that failed
silently in zsh and let breaks pile up unseen; a break that did not apply because its text
did not match; one that tripped another lint; planned breaks their tests could not catch;
a replacement across tests that was too broad; a revolution's distance wrong at its axis,
caught only because the test's reference was worked out another way; and the impeller's
blades built wrong twice, seen only in its image.

## Decision

The human decided:

- T3's breaks run through `scripts/audit/break_once.py`: a spec names each break, its
  exact text and the tests it must fail. The tool refuses a text that does not occur
  exactly once, keeps the file in memory with its SHA-256, restores and compares it
  whatever happens, and reports an expected test that passed.
- T8: an integration test's reference is worked out by a method independent of the code
  under test.
- T9: code that builds a test's input asserts numerically the properties it is meant to
  have, before its output is compared or an image read.

## Amendment (2026-10-24)

The second retrospective found scripted edits that stopped halfway, some replacements
written and the next refused. The human decided that an edit of several replacements runs
through `scripts/audit/edit_all.py`, which writes nothing unless every one applies.

## Amendment (2026-10-24, a spec on standard input)

The fourth retrospective found edits of several replacements made twice by a script of the
agent's own, since a JSON spec holds text of many lines only escaped. The human decided
that `edit_all.py -` reads its spec from standard input as a Python literal, a list of
(file, old, new) tuples, so that a heredoc holds the text as it is; `ast.literal_eval`
reads it, so no code in it runs. `scripts/audit/selftest.py` runs it in a scratch tree: a
spec applies whole, one that fails once writes nothing, and a literal with a call in it is
refused. Breaking each (`eval` for `ast.literal_eval`, writing despite a failure) failed
the self-test.

## Amendment (2026-10-24, in-place edits blocked)

The same retrospective decided that `scripts/hooks/claude_guard.py` blocks an in-place
edit, `sed -i` or `perl -i`, of a file in the repository, a word of the command naming,
from its working directory, a file under the root: such an edit goes through
`edit_all.py`. A script that writes a file (Python's `write_text`) still passes, as does a
command written another way. Six cases in `scripts/audit/selftest.py`, three blocked and
three passed; with the check made to find no file, the three blocked ones passed and the
self-test failed.

## Amendment (2026-10-24, output that names no test)

The same retrospective found `break_once.py` run with `cargo test -q`, which names no test,
reporting every break as passing. The human decided that `break_once.py` refuses a command
with `-q` or `--quiet` before it runs, and fails a break whose output names no test and
shows no failed build, as unreadable. Four cases in `scripts/audit/selftest.py`, on a
scratch file; with either check removed, the self-test failed.

## Amendment (2026-10-25, one side of a comparison)

The sixth retrospective found a planned break of the evaluator halving a radius in a test
that compared a shape given by scalars with the same shape given by numbers: both were
evaluated by the code broken, so both changed alike and the test passed. The human decided
that a test comparing two results is broken on one side only. Enforced by nothing.

## Amendment (2026-10-27, inline scripts that write)

The tenth retrospective counted 49 shell commands, since the ninth, that ran Python on
code in the command to replace text in the repository's files, past `edit_all.py`: the
guard stopped `sed -i` and `perl -i` only, and the 2026-10-24 amendment let a script that
writes pass. The human decided that `scripts/hooks/claude_guard.py` blocks an interpreter
(python, perl, ruby, node) given its code in the command, on standard input, a heredoc or
`-c`/`-e`, that writes a file, wherever the file is: an edit goes through `edit_all.py`,
a new file through the Write tool. A script run from its own file passes, as does inline
code that only reads; inline code holding such text as data, a string it searches for, is
blocked as well, the guard reading the whole command, and is written to a file and run from
it. Eight cases in `scripts/audit/selftest.py`, five blocked and three
passed; on the 49 commands, the guard blocks every one.

## Amendment (2026-10-28, where a test fails)

The eleventh retrospective reran the nine breaks of `stampino-brep`'s first writing unit,
reading where each expected test panicked: three failed before the check they were aimed
at, two at an `unwrap` of truck's refusal to join the faces, one at the closure check
instead of the distance to the zero set, and `break_once.py`, reading only that they
failed, reported all three as expected. The human decided that a spec's `expect` maps each
test to the text its failure shows where the check it guards fails, the output from
`---- <test> stdout ----` to the next such line holding it, and that `break_once.py`
refuses a spec that names none and reports a test failing without it. On the nine breaks,
each given the text of the check it was aimed at, `break_once.py` reports the three and
passes the six (2026-10-28). Seven cases in `scripts/audit/selftest.py`, three new; with
either new check removed, the self-test failed.

## Amendment (2026-10-28, a break's memory and its tests' names)

The twelfth retrospective found two of the limit's breaks of W2 holding 9.0 GB, not first
run smaller, and three of W4c's expected tests named without their module path, which
`break_once.py` reported as passing, so that a test looked weak that had not been run under
that name. The human decided that `break_once.py` runs each command under
`/usr/bin/time -l`, prints its largest resident memory and its time, and fails a break
whose run holds more than its spec's `memory`, in GB, 2 by default, or whose memory is not
read; and that it reports an expected test the output never names, run or failed, as never
named rather than as passing. Measured (2026-10-28): the breaks of `stampino-brep`'s sweep
hold 0.21 to 0.29 GB, and W2's limit breaks, 4.8 GB, would state their `memory`; the same
break, its test named without `profile::tests::`, is reported never named. Ten cases in
`scripts/audit/selftest.py`, three new; with the memory's check or the name's removed, the
self-test failed, and with the check that `memory` is a number removed, it stopped on the
case giving `"lots"`.

## Amendment (2026-10-31, M2's retrospective: a break only the memory catches)

STEP reading's review made a face's file read no further than the limits; the break
reading it whole held 3.01 GB, which only the gate's 2 GB catches, its test passing, and
`break_once.py` reported a mismatch that had to be read by eye. The human decided that a
spec may say `"fails_by_memory": true`, with an empty `expect`: the run must then hold
more than its `memory`, and one holding no more is a mismatch. The break above then went
as expected (2026-10-31). Four cases in `scripts/audit/selftest.py`, fourteen in all; with
the check removed, the self-test failed.

## Amendment (2026-11-01, the sixteenth retrospective: the expected value, a copy's edits)

W6's difference unit broke its limit on the faces cut, and `break_once.py` reported the
test failing where expected; run again by hand, the test had failed on arris refusing the
cut, its expected `TooManyToCut` shown only on the assertion's `right:` line, which shows
the value expected whatever the test got. The human decided (2026-11-01) that a failure's
`right:` lines are left out before its text is looked for, a test asserting with
`assert_eq!` putting what it got on the left; the same break is then a mismatch. One case
in `scripts/audit/selftest.py`, fifteen in all; with the lines kept, the self-test failed.

The fifteenth retrospective's break of `timed.py`, meant for a copy, was written into the
repository by the repository's `edit_all.py`, which resolves paths from its own tree. The
human decided (2026-11-01) that `edit_all.py` run from outside its tree refuses and writes
nothing. One case in the self-test, five in all; with the check removed, it failed.
Measured with the whole gate on a copy of the tree with all three of M2's retrospective's
changes, the sixteenth retrospective's, it passed, finding nothing on the present code
(2026-11-01).

## Amendment (2026-11-07, the twenty-first retrospective: a `compile_fail` doctest)

A break of `stampino_brep::brep`'s `compile_fail` doctest, making it compile, was reported
by `break_once.py` as failing with no report: cargo names it with ` - compile fail` on its
FAILED line and without it on its report's heading ([Rust's page](../tools/rust.md)). It
was run by hand in a copy. The human decided (2026-11-07) that `break_once.py` reads such a
report under the name less ` - compile fail`. One case in `scripts/audit/selftest.py`,
sixteen in all; with the lookup removed, the self-test failed. The same doctest made to
compile then went as expected through `break_once.py`, its report read (2026-11-08).

## Consequences

A break is described before it is run, so one its test cannot catch shows as a mismatch
instead of a pass. T8 and T9 are held by review.

## Amendment (2026-11-08, the twenty-third retrospective)

Since the twenty-second retrospective, two breaks passed their tests by a fixture's
coincidence: a cube less a cylinder lay within 1 % of their intersection, the bound the
volume was held to, and a box left short of the band lay within the leaf-sized regions
rasterized anyway. The human decided that a test comparing a quantity with a bound says in
a comment how far from the bound the nearest result a break could give lies (TESTING.md
T3), held by nothing.

## Amendment (2026-11-10, M4's retrospective)

The shell's Hermite data gained, beyond its plan, two conditions for taking a foot: that it
lay near the mesh's nearest point, and that its value lay within a bound of zero. Neither
decided in any of 30 shells built to make it decide, and both were removed (ADR-0036,
amended). A third, the review's early stop of the foot's moves, did decide, and the test
of the cylinder's inner normals caught its fault. One break, removing the clamp of the
shell's wall in the point field, changed no output, since the root clamps again (ADR-0036,
amended). The human decided that a
condition the code gains beyond its plan is shown by a break a test fails, one deciding in
no case built for it is left out, and a break that changes no output is named in the ADR
with why and not run (TESTING.md T3), held by nothing. The whole gate, run on a copy of the
tree at 633a08d with the change applied, passed (2026-11-10).

## Amendment (2026-11-14, the retrospective after M4's)

Of the five defects of the review of 2026-11-09 fixed since M4's retrospective, #4's test
was said to fail on the code before the fix, by reasoning, not by running it; run at the
retrospective on that code (2a46e26's tree, `path.rs` from 572b6f9), it failed, a corner's
derivative 0.25 long where 2 is right. #5's tests were shown to fail so, by a break restoring
the replaced code. The human decided that a test added for a defect is shown to fail on the
code before the fix, by a break whose `new` restores the code the fix replaced (TESTING.md
T3), held by nothing. The whole gate, run on a copy of the tree at 3936f58 with the change
applied, passed (2026-11-14).

## Amendment (2026-11-17, the retrospective after M4's acceptance)

The breaks of two rule changes of 2026-11-15, P2's and P5's, checked by the self-test, were
run by hand on a copy of the tree: `break_once.py` read only `cargo test`'s output, a
test's `FAILED` line, and the self-test prints `FAIL:`. The human decided that a check that
is not a Rust test is broken through `break_once.py` too, its spec naming the text its
whole output shows and its command exiting other than 0 (TESTING.md T3), held by
`break_once.py` and its cases in `selftest.py`. The whole gate, run on a copy of the tree
at b1f4149 with the change applied, passed (2026-11-17).

## Amendment (2026-11-19, the retrospective before M4b's implementation)

An amendment to ADR-0037 was appended by `cat >> … <<'EOF'`, getting round the rule that
an edit of the repository goes through the Write and Edit tools or `edit_all.py`:
`claude_guard.py` stopped `sed -i` and inline interpreters only. The human decided that it
stops text written by hand, `cat`, `echo` or `printf`, redirected into a file in the
repository that git does not ignore, held by `claude_guard.py` and its cases in
`selftest.py`. A program's output, a spike's `OUTPUT.txt`, passes. Run over the 4313 shell
commands of the last six sessions' transcripts (2026-11-19), each from the repository's
root, it stopped 116: ADRs, sources, tests and fuzz seeds written so, and scripts a probe
wrote in a scratch directory, which ran there and would have passed.
