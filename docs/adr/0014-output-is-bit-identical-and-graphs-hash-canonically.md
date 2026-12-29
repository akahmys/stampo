# ADR-0014: Output is bit-identical, and graphs hash canonically

- **Status**: Amended
- **Date**: 2026-10-20, amended 2026-10-22 and 2026-10-27, rewritten 2026-12-28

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

The rework's R10 (2026-12-28) made in parallel what a profile of whole runs showed worth it:
a rasterized shape's value at each region's centre, surface nets' quads and vertices, and the
search of the medial axis for thin walls. Each is joined in the order of the regions or the
leaves, so that the result and the first error are those of the walk in turn: the meshes,
their names and the thin voxels of 138 runs were the same as before. The regions' centres are
no grid's leaves, which brodo's `par_reduce` walks, so `stampo` names `rayon` itself, already
in its build through brodo. Left in turn: a B-rep's instances, 0.05 s for M1's impeller and
0.04 s for 1000 cubes, and a beam lattice's regions, 4 % of a run.

## Amendment (2026-10-22)

The first serialization needed a format, a notation for floats, a canonical form and a
hash. The human decided:

- JSON, by `serde_json`, carrying the format's version. A format written by hand was
  rejected.
- A float as the hex of its bits, −0 as +0: a decimal notation would follow the JSON
  writer's version, and a change of it would change every hash. −0 and +0 were shown to
  give the same SDF; but a formula tells them apart, `atan2(p, -1)` being −π and π, so that a
  graph and what it was written as had one hash and two shapes. A parameter of −0 is taken as
  +0 when it is made (2026-12-29), and a formula's value is worked out afresh from those.
- Canonical form: the nodes the root reaches, numbered afresh in depth-first finishing
  order, nodes alike written once. A union's operands keep their order: min is
  commutative, but not between −0 and +0, and the order is the user's.
- The hash is SHA-256, by `sha2`. FNV-1a, with no dependency, was rejected: it does not
  resist collisions.
- `serde_json` and `sha2` are pinned exactly, at the newest versions at least two weeks
  old (2026-10-22).

## Amendment (2026-10-27)

The exact pins of `serde_json` and `sha2` failed a user's build: with another library that
asked `sha2` 0.11.1 or later by a range, cargo could not resolve the two together, since a
library's `=` admits no other version. The human decided:

- `serde_json` and `sha2` are asked by ranges, `1.0.151` and `0.11.0`, as every
  dependency a user's build shares. The versions the pinned hashes and golden images are
  checked against are held by stampino's own `Cargo.lock`, unchanged.
- Measured on the change (2026-10-27): `Cargo.lock` unchanged; the hash and golden tests
  pass, and the ten files the parts' writing tests make (SDFs, STLs, PNGs) have the same
  SHA-256, with the locked versions and with the newest, `sha2` 0.11.1 and `serde_json`
  1.0.154, in a copy of the workspace; a crate asking those two with stampino now
  resolves, where it failed before. No way input enters changed.
- A user's build may take a version stampino has not checked; a change in how
  `serde_json` writes would change a hash there. Floats are written as the hex of their
  bits, so its number formatting does not reach a hash.
- The version stays 0.2.0: the change is released with M2's 0.3.0, not as a patch.
