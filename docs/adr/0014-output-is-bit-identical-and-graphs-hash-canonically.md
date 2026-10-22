# ADR-0014: Output is bit-identical, and graphs hash canonically

- **Status**: Amended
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

## Amendment (2026-10-22)

The first serialization needed a format, a notation for floats, a canonical form and a
hash. The human decided:

- JSON, by `serde_json`, carrying the format's version. A format written by hand was
  rejected.
- A float as the hex of its bits, −0 as +0: a decimal notation would follow the JSON
  writer's version, and a change of it would change every hash. −0 and +0 were shown to
  give the same SDF.
- Canonical form: the nodes the root reaches, numbered afresh in depth-first finishing
  order, nodes alike written once. A union's operands keep their order: min is
  commutative, but not between −0 and +0, and the order is the user's.
- The hash is SHA-256, by `sha2`. FNV-1a, with no dependency, was rejected: it does not
  resist collisions.
- `serde_json` and `sha2` are pinned exactly, at the newest versions at least two weeks
  old (2026-10-22).
