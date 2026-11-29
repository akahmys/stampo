# ADR-0025: Wall thickness is the depth on the medial axis

- **Status**: Amended
- **Date**: 2026-10-24, amended 2026-11-30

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


## Amendment (2026-11-30, Euclidean depth from the Hermite-QEF surface, Unit Q30-4)

Under ADR-0045, `thin_walls` moved from reading raw φ on an `&Sdf` to reading Euclidean
depth `d_QEF(S)` from the solid's Hermite-QEF Dual Contouring surface (`qef::dc_mesh`):

- **Signature**: `thin_walls(graph, root, settings, min_thickness)`, matching `redistance`
  and `mass::estimated`. `EvalError::ThicknessPastBand` is removed.
- **No union-seam false positives**: overlapping or touching operands in a union share no
  internal boundary in `qef::dc_mesh`, so union seams are not falsely reported as thin
  (`a_union_seam_in_a_thick_solid_is_not_reported`: two 1.6 mm plates overlapping to 2.6 mm
  report 0 thin voxels under `min_thickness = 2.0`). On the fin-on-block fixture
  (`a_thin_fin_on_a_thick_block_is_reported_on_the_fin_alone`), the 16 root voxels at
  `x = 8.25` (depth 0.25) now see the true Euclidean depth `√(0.25² + 0.25²) ≈ 0.354 > 0.25`
  at their block-side neighbour `x = 7.75` rather than the raw-φ union-seam tie of 0.25,
  reducing the reported medial count from 128 to the exact 112 (`7 × 8 × 2`) fin voxels.
- **No `2 × band` cap**: when `min_thickness / 2 + 2h` exceeds the band's half-width,
  inside tiles within that reach of leaves are split on demand via `offset::grown` (bounded
  by `settings.max_regions()`) and evaluated against `qef::dc_mesh`, with unsplit deeper
  tiles set to `reach` (`a_thickness_past_twice_the_band_is_checked`: a 12 mm plate with
  inside tiles at `band = 1.5` reports its medial layer under `min_thickness = 13.0`, while
  a 16 mm plate reports nothing).

## Amendment (2026-11-30, wall thickness field, M5)

`stampino::thickness_field(graph, root, settings)` returns a `ThicknessField` (`grid: Grid<f32>`,
`meta: GridMeta`) giving the local wall thickness at every inside voxel (and `0` outside),
defined as the diameter of the largest inscribed sphere covering that voxel (Hildebrand &
Rüegsegger, 1997):

- Every inside tile is split into leaves (counted against `settings.max_regions()` before
  allocation, refusing overflow with `EvalError::OffsetOverBudget`), and `d_QEF(S)` is
  evaluated at every inside voxel, so there is no `2 × band` thickness cap and no
  union-seam false thinning.
- Discrete medial balls `(m, r = d_QEF(m))` are sorted by descending radius `r` and binned
  by overlapping active leaves; each inside voxel `p` takes `max(2·d_QEF(p), max_{m: |p−m| ≤ r} 2r)`
  with early exit in parallel across leaves.
