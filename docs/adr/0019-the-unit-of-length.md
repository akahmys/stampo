# ADR-0019: The unit of length

- **Status**: Amended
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

## Amendment (2026-11-22, the graph carries its unit)

Under u2 a graph written in millimetres and evaluated in metres is a thousand times larger,
with no error, a problem ROADMAP.md §1 had watched since; the mass properties M5 adds scale
by the cube of a length and the inertia by its fifth, and the owner set the graph's unit
first among the whole review's remaining items (2026-11-22). The owner decided, as
proposed (2026-11-22):

- **U1. The graph carries its unit**, u1 in place of u2: `Graph::new` takes it, with no
  default; the canonical form writes it and the graph hash covers it, the format rising
  from 3 to 4; `Unit` moves to `stampino-param`, re-exported by `stampino`.
- **U2. The settings carry none.** `Settings::new` and `brep` take no unit; the voxel size
  and every output, the `GridMeta`, STL and STEP, are in the graph's unit. Converting a
  graph into the settings' unit was not chosen, a factor such as 10⁻³ not being exact, nor
  refusing a mismatch, which keeps a unit in two places. Reading STEP keeps the unit its
  caller asks.
- **U3. A graph of format 3 is refused** by `GraphError::UnsupportedFormat`, as any other
  format is; CHANGELOG.md says how to write it again with its unit.
- **U4. A template declares its unit** (`Template::unit`), and `instantiate` refuses one
  whose unit is not the graph's by a typed error.

What it changes: every pinned graph hash and golden graph file, and the API above, a break
recorded in CHANGELOG.md, built the same day; the golden images' pixels unchanged (verified:
every test and golden image passes, eleven tests tied to format 3 or a pinned hash taking
the new values).
