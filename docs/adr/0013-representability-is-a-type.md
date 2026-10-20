# ADR-0013: Representability is a type

- **Status**: Accepted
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
