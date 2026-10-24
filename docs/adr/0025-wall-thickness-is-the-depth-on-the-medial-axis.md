# ADR-0025: Wall thickness is the depth on the medial axis

- **Status**: Accepted
- **Date**: 2026-10-24

## Context

ARCHITECTURE.md §5.1 described the minimum wall thickness as what vanishes under erosion
then dilation, the opening by a ball of half the minimum. Worked out before the check was
written (ADR-0023), on exact distances at h = 0.5 and a minimum of 2.0, the opening
reported 392 voxels along the convex edges of a box 8 × 8 × 4, whose walls are all thick:
a ball cannot reach into a convex corner, so the region around every edge vanishes,
whatever the shape's thickness.

## Decision

The human decided: a wall is thinner than `t` where the depth on its medial axis is under
`t`/2. An inside voxel is on the medial axis, discretely, where its depth is at least each
of its 26 neighbours'; near a convex edge the medial axis deepens away from it, so no voxel
there qualifies. Worked out the same way, a plate 8 × 8 × 1 reports all its voxels, the box
and a cylinder none, and a thin fin on a thick block the fin alone.

## Consequences

`thin_walls` reports the medial voxels of a thin wall, so where it is, not the whole wall.
The minimum is at most twice the band, past which φ is clamped. Inside a union φ is
shallower than the true depth, so a seam may be reported too: the report errs towards
too much.
