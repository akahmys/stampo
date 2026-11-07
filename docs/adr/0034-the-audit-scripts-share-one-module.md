# ADR-0034: The audit's scripts share one module

- **Status**: Accepted
- **Date**: 2026-11-08

## Context

A survey of the scripts (2026-11-08) found the tree's root worked out the same way in ten
of the thirteen scripts under `scripts/audit/`, all but `lint_filter.py`, `project.py` and
`timed.py`; the walk over the tree,
skipping `.git`, `target` and `out`, written three times, in `documents.py`, `paths.py` and
`provenance_guard.py`, with the same set of text suffixes; the pattern for Japanese text
written in `documents.py` and `commit_msg_check.py`; and `xtask` written by name in
`source.py`, `provenance.py` and `verify_compliance.sh` beside `project.py`'s `TOOLS`; and
the gate's two runs of clippy whose lints `lint_filter.py` reads, rules 2 and 3, written out
apart. A change to any of them had to be made in each place.

## Decision

The human decided (2026-11-08):

- `scripts/audit/common.py` holds the root, the directories never walked, the text
  suffixes and the hooks' names, the pattern for Japanese text, and the walk. The scripts
  under `scripts/audit/` import it by name; `provenance_guard.py` and `commit_msg_check.py`
  put `scripts/audit/` on Python's path first. `claude_guard.py` keeps its own root, so that
  the guard run before every command reads nothing past its own directory.
- `source.py`, `provenance.py` and `verify_compliance.sh` take the tools from
  `project.py`'s `TOOLS`.
- `verify_compliance.sh`'s function `warned` runs clippy on production code with the lints
  given warned and `lint_filter.py` on its output, for rules 2 and 3; its failures to
  finish say what they said. The gate's limits on a test binary's time and a test's memory
  name TESTING.md §4, their home.
- Nothing a script finds changes: each script's output was the same before and after, and
  the old and new walks gave the same files, 266 for `documents.py`, 268 and 5 PNGs for
  `paths.py`, and 1598 lines naming three words for the guard's scan (2026-11-08). In a
  copy, an `unwrap` put in `evaluate` failed rule 2 and an index put in
  `stampino_param::read` rule 3, through `warned`; Japanese text in README.md failed
  `documents.py`, and in a commit message `commit_msg_check.py`. The whole gate passed on a
  copy with the change at a load of 2.22.

## Consequences

A script added under `scripts/audit/` takes the root and the walk from `common.py`, and a
lint the gate warns and filters goes through `warned`.
