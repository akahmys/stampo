# ADR-0024: The input boundary is reviewed before each version

- **Status**: Accepted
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

## Consequences

Once accepted: ROADMAP.md's milestones carry the item, and option c's check, if chosen,
lands with its row in AUDITING.md.
