# ADR-0058: M1's parts are measured against arris's B-rep, each at its own voxel

- **Status**: Accepted
- **Date**: 2026-12-17, rewritten 2026-12-19

## Context

M5 is accepted when M1's parts are measured by each measurement against references worked
out apart from the code (ROADMAP.md §2). The impeller's mass properties had one, arris over
its fused B-rep (`spikes/q22c-m1-reference`, asserted at h 1 by `tests/mass.rs`); the
casing's had none, and neither part's area had one whose error was bounded. ADR-0047 bounds
the SDF's volume within 0.5 %, its centroid within 0.5 % of the size and its inertia within
1 % for shapes without thin walls, and its area within 1 %, at 1/50 of the largest
dimension; plates thinner than two voxels it leaves out. Which voxel holds those bounds on
M1's parts, and at what cost, was Q41, answered by `spikes/q41-m1-parts-reference`
(2026-12-17, at `f702bc2`).

The reference, arris's `mass_properties` through `Brep::mass_properties` and
`Brep::surface_area`, had its error measured first, two ways: d, the B-rep's surface off the
part's own field, `9.699828e-6` on the casing and `4.865085e-6` on the impeller; and a second
setting with twice the fitted faces' points, agreeing in every quantity, the area among them,
to within 10⁻⁷ of it. Each lay below a tenth of its tolerance.

Its rule, set before measuring: a part's voxel is the coarsest measured at which, on the
lattice and off it, the volume, the centroid and the inertia lie within ADR-0047's bounds,
each estimate at least its error, and the area within half of 1 %; its run within half of a
test's 80 s. The casing met it at h 1, 1/122.7 of its size: at 1/50 its walls of 3 lie a
voxel and a quarter thick, and its volume is off by `2.019322e-2`. The impeller's volume,
centroid and inertia met it from h 1; its area did only at h 0.5, whose area alone took
`45.7` s of wall clock, so that no voxel met both clauses. Its area at h 1 was off by
`1.042118e-2` on the lattice and `9.757642e-3` off it, its blades a millimetre thick at
most, as ADR-0047's thin plates are. The owner chose (2026-12-17) to measure the impeller's
area at h 1 against a bound widened for its blades, the spike's worst there lying within
half of it, rather than at h 0.5 in a binary of its own or not at all.

## Decision

1. **The reference for M1's parts is arris's**, over the B-rep `stampo-brep` builds, the
   impeller fused, its figures taken from the spike's `OUTPUT.txt` into the tests as Q22c's
   are: a test of a figure does not run arris, 324.0 s for the impeller. The slope and the
   visibility are judged facet by facet (ADR-0056, ADR-0057), which no figure holds: their
   test tessellates the casing's B-rep by arris at the two chords of
   `spikes/q44-m1-slope-visibility`, as that spike's reference, at the version stage
   alone (the owner, 2026-12-19).
2. **The casing is measured at h 1**, within ADR-0047's bounds: volume 0.5 %, centroid 0.5 %
   of the size, inertia 1 %, area 1 %, each estimate at least its error.
3. **The impeller is measured at h 1**: its volume, centroid and inertia within ADR-0047's
   bounds, as `tests/mass.rs` asserts; its area within 2.1 %, twice its worst error measured
   there, a part whose walls are thinner than two voxels taking a wider bound on its area
   than ADR-0047's 1 %. Its area's test is a binary of its own run at the version stage
   alone (ADR-0040): 217.95 s of CPU, its two placements' Hermite data at a millimetre past
   a test's 80 s, which the spike, timing wall clock, had not measured.
4. **The size** a centroid's error is set against is the part's largest extent by its
   tessellation, 122.650492 for the casing and 79.987540 for the impeller.

## Consequences

- M5's acceptance's first unit asserts these, the casing's mass properties and both parts'
  areas, on the lattice and off it: the casing's in `tests/acceptance_m5.rs`, 3.61 s of
  CPU, the impeller's area in `tests/acceptance_m5_impeller.rs`, at the version stage.
- The casing's slope and visibility are asserted by `stampo-brep`'s
  `tests/acceptance_m5_slope_visibility.rs`, by Q44's rule as the owner amended it, at the
  version stage: 98.36 s of CPU (ADR-0040). The impeller's are not judged, its blades
  about a voxel thick at h 1 (ADR-0056, ADR-0057).
- A thin-walled part's area error past 1 % is stated by this ADR for M1's impeller alone;
  no bound by the ratio of wall to voxel is measured.
- Not measured: arris's quadrature against an independent integral; d between the tessellation's
  points; voxels between those listed.

## Done so far

- `spikes/q41-m1-parts-reference`: the reference and its error, and the SDF's against it at
  four voxels for each part, on and off the lattice (2026-12-17).
