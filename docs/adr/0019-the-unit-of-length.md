# ADR-0019: The unit of length

- **Status**: Accepted
- **Date**: 2026-10-22

## Context

A shape graph carries no unit of length; its dimensions are numbers. Three needs meet here:

- `evaluate` returns no `GridMeta`, since brodo's `GridMeta::new` takes a unit, a non-empty
  string brodo does not interpret (brodo's public API at the pinned `rev`; ROADMAP.md §1).
- A STEP file states its unit, and ADR-0018's option d asks how values read are converted.
- Hermite data is written with the grid's metadata (ADR-0020), so it needs the same unit.

`colino`'s `Mesh` carries the unit its file states, uninterpreted, or none.

## Decision

Open, for the owner to choose (chosen below, 2026-10-22):

**u. Where the unit lives.**
- u1. In the graph: a field of `Graph`, written in its canonical serialization, so that the
  hash covers it. The format's version rises, every pinned hash changes, and ADR-0014 is
  amended.
- u2. In the evaluation settings: `Settings` states the unit, `evaluate` writes it into the
  `GridMeta` it returns, and the graph and its hash stay unitless; the same graph is the
  same numbers in any unit.
- u3. Nowhere in stampo: `evaluate` returns no `GridMeta`, and the caller writes one with
  its unit. The present state, recorded as decided.

**r. How a unit is named**, under u1 or u2.
- r1. A closed `enum` of the units stampo converts between (millimetre, metre, inch and
  the like), each with its factor to the metre; a unit not in it is a typed error.
- r2. A free string, passed on uninterpreted, as brodo and `colino` do; no conversion.

Under r1, ADR-0018's option d1 (convert to the unit the caller states) has its factors; under
r2 only d2 (values as the file has them, with its unit) is possible.

**Chosen** by the owner (2026-10-22): u2, the unit in the evaluation settings, written into
the `GridMeta` `evaluate` returns, the graph and its hash unitless; r1, a closed `enum` of
units with their factors to the metre, a unit not in it a typed error.

## Consequences

Once accepted: ROADMAP.md §1's problem on `GridMeta` is answered or recorded as decided;
ADR-0018's option d and ADR-0020's metadata follow it.
