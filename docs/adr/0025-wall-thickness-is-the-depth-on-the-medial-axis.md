# ADR-0025: Wall thickness is the depth on the medial axis

- **Status**: Amended
- **Date**: 2026-10-24, amended 2026-11-30, rewritten 2026-12-17, amended 2026-12-18 and 2026-12-28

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
  inside tiles within that reach of leaves are split on demand (`grid/thickness.rs`'s `splits`,
  which walks the tiles outwards from the leaves since 2026-12-28, where it had looked at
  every region about each leaf, 10 s of 15 for a cube of 200 voxels; bounded by
  `settings.max_regions()`) and evaluated against `qef::dc_mesh`, with unsplit deeper
  tiles set to `reach` (`a_thickness_past_twice_the_band_is_checked`: a 12 mm plate with
  inside tiles at `band = 1.5` reports its medial layer under `min_thickness = 13.0`, while
  a 16 mm plate reports nothing).

## Amendment (2026-11-30, wall thickness field, M5; its medial balls rewritten 2026-12-17)

`stampo::thickness_field(graph, root, settings)` returns a `ThicknessField` (`grid: Grid<f32>`,
`meta: GridMeta`) giving the local wall thickness at every inside voxel (and `0` outside),
defined as the diameter of the largest inscribed sphere covering that voxel (Hildebrand &
Rüegsegger, 1997):

- Every inside tile is split into leaves (counted against `settings.max_regions()` before
  allocation, refusing overflow with `EvalError::OffsetOverBudget`), and `d_QEF(S)` is
  evaluated at every inside voxel, so there is no `2 × band` thickness cap and no
  union-seam false thinning.
- Its medial balls were first the 26 neighbours' deepest voxels `(m, r = d_QEF(m))`, each
  covering the voxels within `r`. Q42 (`spikes/q42-m1-thickness-design`) found the voxels
  at a wall's face read about nothing on M1's parts, no ball reaching them; the owner took
  it for a defect (2026-12-17). Q43 (`spikes/q43-thickness-cover`) and Q43b
  (`spikes/q43b-thickness-medial`) measured the remedy, and Q43b's rule, set before
  measuring, took its D′, which the field became: at every inside voxel the unit normal
  n = (p − q)/d to its nearest point q was kept beside its depth; a voxel held a ball
  where its depth was at least its 26 neighbours', or where an inside neighbour's normal
  faced its own, n · n′ < −0.5; its radius was corrected across over those neighbours,
  r* = max(d, (d + d′ + (m′ − m) · n)/2), and its centre moved to m + (r* − d) n; each
  inside voxel `p` took `max(2·d_QEF(p), 2r*)` of the largest ball with |p − c| ≤ r* + h,
  with early exit in parallel across leaves.
- Each part answered a failure measured. The 26 neighbours' deepest voxels left a wall's
  middle where it ran along a lattice axis, 6.5192 voxels from a tube's normal at h 0.25;
  the neighbours across held it. A ball fell short of the voxels at a face by up to a
  voxel; without the margin h, D′ read one on M1's casing at h 0.5 0.996 under
  (2026-12-17). A medial
  voxel lay up to half a voxel off the middle, twice its depth a third short on a slab 3
  voxels thick; the correction and the move gave the wall's half thickness. Corrected over
  every neighbour across, a ball beside a corner read the thick part into a thin wall, a
  disc on a hub 0.31 over; the bound of 60° left those faces out.
- Q43b's rule judged slabs at four angles, a tube, a disc on a hub and M1's casing, from 3
  voxels across, each within 10 % at a wall's middle and at every voxel across. Where two
  faces were not parallel the correction read long, the casing's flats meeting at 15° read
  6.7571e-2 over at h 0.5. The normals cost memory: on the casing at h 0.25 the field held
  1034256384 bytes at most against 551010304 before, its CPU 69.87 s against 60.30 s, in
  the dev profile (2026-12-17).
  `thin_walls` was left as it was: it reports the 26 neighbours' deepest voxels by their
  depth.
- Q42, run again on D′'s field at 429be47 by its program and rule unchanged, answered at
  which voxel the field met M1's design within 10 %, at a wall's middle and at every
  inside voxel across, in both placements, within 80 s of CPU. No voxel read short. The
  casing met it at h 0.5, within 6.9554e-2, its fields 10.4 s and 10.5 s of CPU; at h 1 it
  read 1.3907e-1 over, at h 0.25 its fields took past 80 s together. The impeller met it
  at no voxel measured: at h 0.5 radius 18 to 34 lay within 10 %, radius 14, its blade
  1.209564 thick and under two and a half voxels across, read 2.0504e-1 over, why not
  measured; its fields there took 437.3 s and 458.3 s of CPU.
  The owner decided (2026-12-18), as Q43b's rule had for its fixtures: a wall under 3
  voxels across is not judged against the design, its reading reported alone. M5's
  acceptance takes the casing's field at h 0.5 in both placements against its zero set;
  the impeller's blades are not judged by it.

## Done so far

- The field's medial balls as rewritten (2026-12-17), in `grid/thickness.rs`, the normals
  kept from the depth's own nearest-point search; `tests/thickness.rs`: a tube's wall
  along the lattice's axes off the lattice at h 0.5 and a disc on a hub off the lattice at
  h 1, every inside voxel across each wall within 10 %, each failing on the field before it.
- Q42's answer as M5's acceptance (2026-12-18): `tests/acceptance_m5.rs`, M1's casing at
  h 0.5 on the lattice and off it, every inside voxel across its wall at Q42's 20 points
  within 10 % of its design, failing with a ball covering within its radius alone and with
  the 26 neighbours' deepest voxels alone; the correction across, which the casing at h 0.5
  does not reach, guarded by the tube's test.
