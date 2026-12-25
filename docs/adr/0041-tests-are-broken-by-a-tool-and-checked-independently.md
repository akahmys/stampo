# ADR-0041: Tests are broken by a tool and checked independently

- **Status**: Accepted
- **Date**: 2026-11-20, rewritten 2026-12-02 and 2026-12-26

## Context

ADR-0022 (2026-10-24) made T3's breaks run through a tool and set T8 and T9, and gathered
16 amendments by 2026-11-19. This record states the rules they held on 2026-11-20, each
with what made it, and supersedes ADR-0022, which keeps the history (ADR-0039 D7). A later
decision on these topics rewrites this record.

## Decision

**A break runs through `break_once.py`** (TESTING.md T3; its docstring holds the spec): a
backup in zsh had failed silently and let breaks pile up, and a break whose text did not
match had not applied (2026-10-24). The tool:

- refuses a text that does not occur exactly once, keeps the file's bytes with their
  SHA-256, and restores and compares them whatever happens;
- maps each expected test to the text its failure shows where the check it guards fails:
  three of nine breaks failed at an earlier `unwrap` or check and were reported as
  expected (2026-10-28);
- refuses a quiet command and fails output naming no test: `cargo test -q` reported every
  break as passing (2026-10-24);
- runs under `/usr/bin/time -l`, failing a break past its `memory`, 2 GB by default, and
  reports an expected test never named: two breaks held 9.0 GB unforeseen, and three
  tests named without their module looked weak, never run (2026-10-28);
- takes `fails_by_memory` for a break only the gate's memory catches (2026-10-31);
- leaves out a failure's `right:` lines, which show the value expected whatever the test
  got (2026-11-01);
- reads a `compile_fail` doctest's report under its name less ` - compile fail`
  (2026-11-07);
- breaks a check that is not a Rust test by the text of its whole output: two rule
  changes' breaks were run by hand (2026-11-17);
- shows of a mismatch the panic's place and the three lines after it, an assertion's
  message and its `left:` value among them: the panic's first line, long with its
  thread and path, had cut the rest off, and two breaks were run again, placeholders
  standing for texts that could not be read (the retrospective of 2026-11-22);
- gives a `cargo test` command `--no-fail-fast` where it lacks it: a break's expected test
  in one binary was never run, another binary's tests failing first and cargo stopping
  there (the retrospective after R1, 2026-11-25);
- runs each command once on the code unbroken before any break, failing a break whose
  expected test fails there, or whose check that is not a Rust test exits other than 0:
  M9 Unit 5a's break of a chamfer of a blade or a sheet was reported as failing where
  expected while its test failed on the code as planned, its operands evaluated at too
  narrow a band, found only by the gate (the retrospective of 2026-12-02);
- runs those commands for every break first, and no break where an expected test is never
  named there: 94c97af's seven breaks ran to their end with unit tests named without their
  module, and six ran again (the retrospective of 2026-12-26, the owner deciding).

**What a break must show** (TESTING.md T3), held by review:

- a test comparing two results is broken on one side only: a break both sides shared
  passed (2026-10-25);
- a test bounding a quantity says how far from the bound a break's nearest result lies: a
  cube less a cylinder lay within the 1 % its volume was held to (2026-11-08);
- a condition the code gains beyond its plan is shown by a break a test fails, one deciding
  in no case built for it left out, and a break changing no output is named in the ADR with
  why and not run: two of a shell's conditions decided in none of 30 shells (2026-11-10);
- a test added for a defect fails on the code before the fix, by a break restoring that
  code: one was said to by reasoning alone (2026-11-14).

A commit adding a test names its break's run (ADR-0039 D6).

**Every test is listed** (T2), in its package's `test-list.txt`, doctests included, the
gate's `tests.py` holding the lists and the tests alike, either way, and `commit_msg_check.py`
asking an ADR of a commit whose lists lose a test's name; the listing is taken from
brodo's `tests.py`. A count of `#[test]` lines, the check before, let through, on cases
set before measuring, a test renamed, one swapped for another, one left out by `cfg` and a
doctest removed, and caught only a file of tests removed; a test moved to another file
passes both (the retrospective after M4b, 2026-11-21, the owner approving its plan).

**References and fixtures**, held by review: an integration test's reference is worked out
by a method independent of the code under test (T8), a revolution's distance at its axis
having been caught only so; code that builds a test's input asserts the properties it is
meant to have (T9), the impeller's blades having been built wrong twice and seen only in
its image (2026-10-24).

**Edits of several places** go through `edit_all.py`, all or none, its spec on standard
input a Python literal, refusing to run from outside its tree: scripted edits stopped
halfway, were made twice, and once wrote a copy's break into the repository (2026-10-24,
2026-11-01). That edits go through it, the Write tool or the Edit tool is the owner's
working agreement.

## Retired

- `claude_guard.py`'s blocks on `sed -i` and `perl -i` (2026-10-24), on an interpreter given
  code that writes (2026-10-27), and on text redirected into a file (2026-11-19), from this
  record: how a file is edited is ADR-0039 D2's, which guards an in-place edit by a
  pattern and a write into the repository by the shell.

## Consequences

The rules above are held where each names; ADR-0022 keeps how each came, and is cited
still where code and documents name it.
