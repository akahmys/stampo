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

## Amendment (2026-10-26, against the last `HEAD` checked)

With brodo pinned by a release tag (ADR-0005, amended 2026-10-25), its remote `HEAD`
differs from the pin whenever brodo has worked since its last release, so comparing the
two had every unit read brodo's documents again though nothing had moved since the last
check: on 2026-10-26, `HEAD` `3926e02` against the pin's `67a037c`. The human decided that
a unit compares brodo's remote `HEAD` with the `HEAD` ROADMAP.md §1 records as last
checked, and reads brodo's documents only when it moved. That `HEAD` is notice of what is
coming, read and recorded; the pin is raised only to a release tag, and no plan relies on
a feature brodo has not released (PLANNING.md §1). Measured when made (2026-10-26):
`HEAD` `3926e02` equals the one last recorded, so the check reads nothing; H2's plan
relies on v0.5.0's API alone. Enforced by nothing.

## Amendment (2026-11-05, measuring and judging)

ARCHITECTURE.md listed "manufacturability checks" among stampino's operations, and casting
constraints (a draft angle, whether a core can be removed) among those to come. Whether a
shape can be made depends on the making process (casting, printing in metal or polymer,
machining, and more to come), and its rules and thresholds differ by process, material and
maker. No measurement of those was recorded in the repository. The owner decided
(2026-11-05) to apply this record's line, that the engine holds no user's knowledge, to
the knowledge of making as well:

- stampino measures the shape's geometry. The rules and thresholds of each making process
  (a draft angle, a minimum wall, an overhang allowed), and judging whether a shape can be
  made, are the user's (ARCHITECTURE.md §1).
- `thin_walls` is such a measurement as it is: it takes the thickness to look for from the
  user and reports where walls are thinner, holding no threshold of its own. A field of
  wall thickness, which would let a user apply thresholds varying by region in one pass and
  lift the limit of twice the band, is a candidate (ROADMAP.md §2), not built.
- Casting constraints became candidate measurements in ROADMAP.md §2, by users' requests:
  the slope of faces against a given direction, whether a region is seen from a given
  direction, and closed voids.

The change was to documents only.
