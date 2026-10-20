# ADR-0014: Output is bit-identical, and graphs hash canonically

- **Status**: Accepted
- **Date**: 2026-10-20

## Context

Users cache and reproduce results, which needs the same graph and settings to give the same
output, and a stable key for a graph. Parallel evaluation can combine results in the order
threads finish, and floating-point addition is not associative.

## Decision

- The same graph and settings give bit-identical output, in parallel too. CODING.md Rule 22:
  results are combined in an order fixed by the input, never by completion.
- A graph is canonicalized and serialized with a fixed notation for floats, and its hash is
  taken from that serialization.

## Consequences

Golden images can be compared exactly (ADR-0010). Rule 22 is held by the determinism tests,
not by a lint.
