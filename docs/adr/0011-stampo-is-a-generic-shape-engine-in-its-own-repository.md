# ADR-0011: stampo is a generic shape engine in its own repository

- **Status**: Amended
- **Date**: 2026-10-20

## Context

The design document set stampo's purpose and scope and left open where it lives (S-001),
proposing its own repository. Its users design devices, and their knowledge could easily
leak into the engine.

## Decision

- stampo is a pure-Rust library that evaluates parametric shape graphs into an SDF, a mesh
  and a B-rep. It knows no device and no user, depends on no integration platform, and has
  no editing GUI. A user who wants it as a platform's engine writes the adapter, on the
  public API.
- It lives in its own repository (S-001 answered), and depends on brodo for the sparse
  volume.
- It is split into `stampo-param` (graphs), `stampo` (evaluation) and `stampo-brep` (B-rep
  and STEP), the last depending on graphs only.
- The design's phases S0 to S3 became milestones M0 to M3, and its open questions S-001 to
  S-005 became Q1 to Q5, so that no identifier reads as a Sources rule (AGENTS.md S1 to S3).

## Consequences

Anything a device needs is a template (ADR-0012) or the user's. Importing meshes and the
volume data structure stay brodo's.

## Amendment (2026-10-20)

ARCHITECTURE.md listed Mesh → SDF (the nearest triangle, the sign by the generalized
winding number) among stampo's operations, while its scope gave importing meshes to
`colino`, which already converts meshes to narrow-band SDFs on brodo's tree. The human
decided that converting a mesh to an SDF is `colino`'s alone: stampo does not implement it
and does not depend on `colino`.

## Amendment (2026-10-24)

The owner asked that brodo's progress be checked from time to time. Each unit of work
starts by comparing brodo's remote `HEAD` with the pinned `rev`; if it moved, brodo's
ROADMAP.md §1, CHANGELOG.md and ADR index are read, its documents only, and what bears on
stampo is recorded in ROADMAP.md §1 (PLANNING.md §1). The pin is raised by a change of its
own (ADR-0005).
