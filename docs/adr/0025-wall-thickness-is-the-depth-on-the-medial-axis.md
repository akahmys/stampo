# ADR-0025: Wall thickness is the depth on the medial axis

- **Status**: Amended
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

## Amendment (2026-10-26, parts are checked)

M1's acceptance had planned the volute's room as a cut grazing the shell; `thin_walls` found
the slivers 0.2 thick it left, a claim of the plan the check corrected. The human decided
that a test writing a template's part as STL checks, for each part declaring a minimum wall
thickness, that `thin_walls` at it reports nothing (TESTING.md T11). A part thin at its
edges by design declares none and says so: measured at 1 mm (2026-10-26), the impeller's
blades, 0.6 at their leading edges, reported 7 voxels at 0.6, on one blade's trailing edge, 1.0 thick by design and not yet
explained (ROADMAP.md §1), and 56 at 1.0. The audit
holds only that such a test file calls `thin_walls`; which parts it checks, review.

## Amendment (2026-11-04, the 7 voxels explained)

The spike `spikes/thin-walls` (its REPORT.md) found the cause of the 7 voxels: voxel
sampling. They were one column on one blade's trailing edge, 0.7 mm from its end, each
0.283 off the blade's surface where the wall was 2 × 0.526 thick, so 0.243 deep and deeper
than its 26 neighbours. φ was the exact depth there to 10⁻⁴, by a field worked out from
the template's numbers alone and a depth found by φ's sign alone, and the hub played no
part. At voxels of 0.5 and 0.25 mm no trailing edge was reported; the leading edges, 0.6
thick by design, were instead, by the same sampling. A medial voxel is shallower than the
wall's half thickness by its distance from the medial surface, so a wall thicker than the
minimum by less than twice that distance may be reported. How far that distance can reach,
and whether the check should allow for it, were left open for the human; `thin_walls` was
not changed.
