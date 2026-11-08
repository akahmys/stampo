# ADR-0001: The rules and the design are split by the question each document answers

- **Status**: Amended
- **Date**: 2026-10-16

## Context

One document answering many questions is where facts get stated twice and drift apart,
and agents forget rules that sit far from the work they govern. A status file updated
every session, kept apart from the plan, drifted from it.

## Decision

- Each document answers one question, and AGENTS.md lists them and what outranks what.
  The rules are split by the phase of work they govern (planning, coding, testing,
  auditing); the design is in ARCHITECTURE.md, the plan and the status in ROADMAP.md, and
  the reasons in these records.
- The status is ROADMAP.md §1, overwritten at the end of each unit of work, so that
  status and plan are read in one place.
- Documents, code and commit messages are in English. Rules state what enforces them.
- A rule changes only with the human's approval and a record here, in one commit with its
  enforcement.

## Amendment (2026-11-08, the rules restated)

A survey of the documents (2026-11-08) found PLANNING.md §5 one paragraph of about twelve
rules under one "Enforced by nothing", §3 and §1's commit step the same; what
`break_once.py` does written in TESTING.md and AUDITING.md both, and the time and memory
limits in TESTING.md and PLANNING.md; TESTING.md's rules out of order; AGENTS.md saying
`documents.py` checks rule 1, of which it checks only links; and ARCHITECTURE.md showing
the Booleans by a reference implementation, which no test has, a rejected alternative in
its design, and a pointer to the closed M2. The human decided (2026-11-08) that the rules
are restated, their meaning unchanged: one rule to an item, each naming its enforcement;
`break_once.py` described in AUDITING.md alone and the limits in TESTING.md §4 alone;
`edit_all.py`'s rule in PLANNING.md §8 of its own; TESTING.md's rules in order; and those
claims corrected to what the scripts and tests do.

## Amendment (2026-11-08, an amended record's Status)

The ADR index asked an amended record's Status set to `Amended`, held by nothing: three
records with amendments, ADR-0018, ADR-0022 and ADR-0027, still said `Accepted`, and
ADR-0030's title named truck, which its own amendment had replaced by arris. The human
decided (2026-11-08) that `documents.py` fails a record holding an `## Amendment` whose
Status is `Accepted`, a superseded one passing; the three were marked, and ADR-0030
retitled, its file renamed. Shown to fire: ADR-0022 set back to `Accepted` failed it.

## Amendment (2026-11-08, a changelog)

brodo 1.0.0 changed what stampino gives its users, an SDF's key and Hermite data's version,
and no document said what breaks a user: ROADMAP.md §5 lists versions and milestones, and
ROADMAP.md §1 is overwritten. The human decided (2026-11-08) that `CHANGELOG.md` lists each
change that breaks a user, newest first, under its version or Unreleased, AGENTS.md's table
giving it the question it answers. Enforced by nothing.

## Consequences

The design changes only by ADR. `scripts/audit/documents.py` checks the links, the
language, the tense of the present-tense documents and this index; the `commit-msg` hook
requires an ADR for a commit that changes a rule.
