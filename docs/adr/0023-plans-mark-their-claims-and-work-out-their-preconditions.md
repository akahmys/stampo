# ADR-0023: Plans mark their claims and work out their preconditions

- **Status**: Accepted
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

## Consequences

Enforced by nothing; the next retrospective counts what slips through.
