# ADR-0036: A shell is hollowed by the distance to its mesh

- **Status**: Accepted
- **Date**: 2026-11-09

## Context

M4 adds a shell node: a solid hollowed to a closed wall of a thickness t (ROADMAP.md §2).
ADR-0035 left its field to the unit's plan. A wall is max(e, −e − t), e the solid's
signed distance; stampino's φ is that distance outside a solid but not always inside:
within a union it is min(a, b), shallower than the depth near a seam, and a blend's or a
thickening's φ is no distance either.

The plan's probe (2026-11-09) hollowed an L made as the union of two boxes, 10 by 3 and 8
high, to t = 1, against the same L as one extruded polygon, whose φ is exact inside, at
every voxel inside it:

| Field | Voxel 0.5 | Voxel 0.25 |
| :--- | ---: | ---: |
| (a) from φ: max(φ, −φ − t) | 0.5000 off | 0.4660 |
| (b) φ within the band, the mesh's distance past it, as `offset` | 0.5000 | 0.2589 |
| (c) the distance to the zero set's `surface_nets` mesh throughout | 0.1768 | 0.0884 |

(a) and (b) are off by however much shallower φ is, whatever t; (c) by the mesh cutting a
sharp edge, about 0.35 of a voxel. An inward offset from the mesh took 0.508 s on M3's
bracket at a voxel of 0.5 and t = 2, 0.975 s at t = 30, and 0.171 s on M1's impeller at
a voxel of 1, in a release build.

## Decision

The human decided (2026-11-09), each the proposal put:

1. **The wall from the mesh, (c).** Inside the solid its value is max(d, −d − t), d the
   signed distance to the solid's zero set as `surface_nets` meshes it, within the band as
   past it; over (a), cheaper and exact where φ is, but up to 0.5 thicker at a union's
   seam here.
2. **No openings.** A shell is closed; a hole is a difference with another solid. Naming
   a face to open is Q17's question of naming.
3. **No Hermite data** for a graph holding a shell (`EvalError::NoHermite`), until its
   unit, as a blend's.

## Consequences

- Outside the solid the shell keeps the solid's φ: the mesh cuts a convex edge too, and
  its distance there was found up to about 0.1 off a cylinder's and the L's while the unit
  was written, where φ is exact. The regions within t and the band of the solid's leaves
  are made leaves, its tiles farther in left to the background, the cavity.
- A voxel's source is the solid's where d ≥ −t/2, the shell's own past it, the inner
  surface.
- The inner surface's regions are counted against the budget, as many as the box of the
  shapes the solid reaches holds.
- The thickness is scaled with the shell's placement.
- A shell has no B-rep (ADR-0013, ADR-0035).
