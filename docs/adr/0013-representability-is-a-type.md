# ADR-0013: Representability is a type

- **Status**: Amended
- **Date**: 2026-10-20

## Context

Some nodes (TPMS, lattices, arbitrary implicit functions) have an SDF but no B-rep. The plan
is to start from castable shapes and lift constraints later, and a STEP export of a shape
that cannot have one must not be attempted at run time.

## Decision

- Every node implements SDF and B-rep evaluation, or carries a flag that it cannot.
- The flag propagates through the graph, and a graph with an SDF-only node is a distinct
  type, "additive manufacturing only, no STEP", that `stampo-brep` does not accept.

## Consequences

Passing such a graph to `stampo-brep` is a compile error, and a test shows it.

## Amendment (2026-10-25, when)

M1 listed the flags. Every node M1 has, from the cylinder to the thickening and the
composite, has a B-rep in principle, so a flag made then would mark none SDF-only, and no
test could show a graph refused; the crate that would refuse one, `stampo-brep`, comes in
M2. The human decided that the flags come with the first SDF-only node, TPMS and lattices
in M3, its test with them.
