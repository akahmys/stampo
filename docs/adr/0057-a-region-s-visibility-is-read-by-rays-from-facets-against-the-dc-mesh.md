# ADR-0057: A region's visibility is read by rays from facets against the Dual Contouring mesh

- **Status**: Accepted
- **Date**: 2026-12-17, rewritten 2026-12-19

## Context

M5 lists whether a region is seen from a given direction (parting, cores) among the
measurements for making (ROADMAP.md §2); judging what a process allows stays the user's
(ADR-0011). How it is found on the sparse grid, and at what cost, was Q14, answered by
`spikes/q14-visibility` (2026-12-17, at `8d4ae1e`).

A facet (`stampo::facets`, ADR-0056) is seen from d when its normal n has n·d > 0 and the
half-line from its point along d meets no solid. The spike set five modes against a reference
that traces each facet's ray through a closed-form SDF and sorts it as visible, hidden
(blocked, or facing away), grazing (within 1° of edge-on at the facet or a voxel from it) or
marginal (its ray within a voxel of the surface, or into it by less). Its fixtures: a spool
whose upper disc shades the lower's ring from 5.83 bands away, a plate with blind holes wider
and narrower than the band, a torus shading itself, a plate three voxels thick over a base,
and a box turned; at 1/25 to 1/100 of the size, two directions each, three places on the
lattice. The reference agreed with closed forms (a ring's and a lens's visible area lying
between its visible and its visible-or-marginal areas) and, after the amendment below, with
itself at two step floors.

Its rule, set before measuring: no facet the reference calls visible or hidden read the other
way at 1/50 and 1/100. **No mode met it.**

- Each mode erred only one way: no hidden facet read seen, by any mode, at any size.
- Rays against `dc_mesh`'s triangles by a bounding-volume hierarchy, the facet's own quad left
  out (`ray_mesh`), read `9.221e-4` of the area hidden that is visible at the worst: 86 facets
  whose ray met the mesh within a voxel, where the mesh lies above the facet's point, and 41
  whose ray runs near the surface.
- Rays walked over the grid's cells, the field trilinear in each, from two voxels out
  (`ray_grid σ2`), `2.192e-2`, every such facet's ray running near the surface; from one voxel
  out, `1.204e-1`.
- A depth map across d, pixels a voxel wide, `2.708e-1`, its splats blurring each shadow by
  about two voxels.
- The pass cost at most `0.024` s on M1's impeller at 1/100 (`ray_mesh`), whose SDF and
  facets take `15.72` s.

The owner amended the rule on 2026-12-17, after that measurement: the failure the decision
prevents is a hidden region read as seen, which would let a designer miss an undercut; a
visible one read hidden asks only for a second look. The amended rule: none read seen that is
hidden, and at most `2e-3` of the area read hidden that is visible, a bound set so that
`ray_mesh`'s worst lies within half of it, confirmed on three placements the bound was not
chosen from. The reference was amended with it: a facet its two step floors class
differently is marginal (`1.671e-3` of the area at the most). Under it `ray_mesh` alone
passes, `4.873e-4` on the added placements.

M1's parts were measured at h 1 (ADR-0058) against arris's tessellation of each part's B-rep
at two chords, by `spikes/q44-m1-slope-visibility` (2026-12-19, at `ce285f0`), Q14's trace
taken to within the coarser chord and checked on Q14's spool against its closed form. On the
casing, from +z, −z, +x and a generic direction, on and off the lattice, no hidden facet was
read seen, and at most `4.0130e-4` of the area read hidden that is visible. The reference's
chords sorted up to `4.3034e-4` of the area differently, past the `2e-4` set before
measuring, every such facet between neighbouring classes; the owner amended that bound after
measuring to `1e-3`, the worst read hidden and it together within `2e-3` (2026-12-19), a
bound fitted to the casing it was chosen from, and unconfirmed on another case (ADR-0042). The
impeller, its blades about a voxel thick, was reported, not judged: off the lattice, from the
generic direction, one facet the reference hides was read seen, `6.3915e-5` of the area.

## Decision

1. **A facet is seen from d** when its Hermite normal has n·d > 0 and the ray from its point
   along d meets no triangle of `dc_mesh` (the mesh `surface_area` sums, ADR-0047) but its own
   quad's two, found through a bounding-volume hierarchy over the triangles.
2. **Its error is one-sided and stated**: on the spike's fixtures no hidden facet is read seen,
   and at most `2e-3` of the area that is seen is read hidden at 1/50 and 1/100, at shadow
   edges, along rays that leave the surface slowly, and where the mesh lies above a facet's
   point within a voxel.
3. **The measurement is per facet**, as the slope's is (ADR-0056): which facets are seen from a
   direction the user gives, whose areas they sum, from d and from −d; stampo sets no
   threshold (ADR-0011). Its public form is the implementing unit's plan.

Not taken: the walk over the grid's cells, whose trilinear field wrongly hides `2.192e-2` of
the area near the surface; the depth map, whose blur wrongly hides up to `2.708e-1`.

## Consequences

- Visibility takes no new data: Hermite data and `dc_mesh` serve it as they serve
  `surface_area` and the slope; the hierarchy over triangles is new code.
- The bound was set after measuring, and the rule then confirmed on placements it was not
  chosen from; that it holds on other shapes is not measured.
- Not measured, so not claimed: a tile shading a facet (the spool's discs held no tile at
  1/50); walls thinner than three voxels, where M1's impeller had one hidden facet read seen;
  a field found numerically or valued from a mesh; directions besides those the fixtures and
  M1's casing used.

## Done so far

- `stampo::Visibility` and `seen`, the grid operations' `qef::facets_and_mesh` giving the
  facets and `dc_mesh`'s triangles from one pass and `sight::Tree` the hierarchy, its hits
  past 1e-9 of the mesh's largest extent where the spike took 1e-9 of the fixture's size;
  `tests/visibility.rs`, at a voxel of 1/50: a spool's flat faces along z and z turned
  30°, both ways, none the closed form hides read seen and at most `2e-3` of the area read
  hidden that it sees (measured 0), no facet facing away by its normal read seen, its
  sides edge-on among them; a sphere and a box turned, none facing away read seen and at
  most `2e-3` of the area read hidden facing the direction (measured `2.19e-4` on the
  sphere, 0 on the box) (2026-12-17). The spool's curved sides are not set against the
  closed form's shadows.
- M5's acceptance, `stampo-brep`'s `tests/acceptance_m5_slope_visibility.rs` at the
  version stage (ADR-0058): M1's casing at h 1, from +z, −z, +x and g, on the lattice and
  off it, none the reference hides read seen and at most `2e-3` of the area read hidden
  that it sees, with its chords' disagreement, itself at most `1e-3` (2026-12-19).
