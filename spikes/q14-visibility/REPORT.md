# Whether a solid's facets are seen from a direction, from its SDF

Q14 (ROADMAP.md §3), run 2026-12-17 against stampo at `8d4ae1e`, the base `run.sh` copies, its
plan approved by the owner in the session, its rule amended by the owner on 2026-12-17 after
the first measurement (below). It reads no code from outside the repository; `run.sh` adds to
the copy alone a public door to the grid operations' `dc_mesh`, so that `ray_mesh` runs on the
product's own mesher. Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q14-visibility/run.sh >> spikes/q14-visibility/OUTPUT.txt 2>&1
```

## The question

How is a region seen from a direction d found on the sparse grid, and at what cost? A facet
(`stampo::facets`, ADR-0056) is seen when its normal n has n·d > 0 and the half-line from its
point along d meets no solid; the facets hidden from both d and −d are where a two-part mould
needs a core or a side action. What a process allows stays the user's (ADR-0011).

## The modes, the reference and the rule, as set before measuring

Five modes, each on the product's SDF and its facets:

- **`ray_grid σ`**, σ 1 and 2: each ray walked cell by cell (Amanatides–Woo) over the dual
  cells of the narrow-band grid from σ voxels along d, the field trilinear in each cell and
  sampled four times along the ray's run through it, solid below 0; it stops past the box
  holding every leaf and tile.
- **`depth_map σ`**, σ 1 and 2: every solid voxel (a leaf's below 0, a solid tile's on its faces
  towards d) splatted onto a raster across d of pixels a voxel wide, into each pixel its
  circumscribed disc touches, the pixel keeping the greatest depth along d; a facet is seen
  where its depth plus σ voxels reaches its pixel's.
- **`ray_mesh`**: each ray against `dc_mesh`'s triangles through a bounding-volume hierarchy
  (median splits, four triangles to a leaf), the facet's own quad (triangles 2k and 2k + 1)
  left out, hits past 1e-9 of the size.

**The reference** sorts each facet by its fixture's closed-form SDF, whose magnitude is at most
the distance to the surface: **back** where the closed-form normal at the facet and at the six
points a voxel from it all face away from d by more than 1°; **grazing** where they neither all
face towards d by more than 1° nor all away; else it traces the ray, its step no longer than the
way to the nearest of −μ, 0, μ and 2μ (μ one voxel) and at least a floor: **blocked** where it
goes deeper than μ; **visible** where it reaches μ from the surface without going inside, and
stays farther than μ after; else **marginal**. Its own error is measured by tracing at two
floors, 1/64 and 1/256 of a voxel, and against closed forms: on flat discs and rings, by a polar
quadrature, the visible area must lie between the reference's visible and its visible-or-marginal
areas (a spool's ring seen along z, a hole's bottom seen along z and turned 30°, a lens).

**Fixtures**, each at 1/25, 1/50 and 1/100 of its size and placed at three places on the lattice:

| Fixture | Chosen to exercise | Printed at 1/50 | Directions |
| :--- | :--- | :--- | :--- |
| spool | far shading, past the band | the upper disc 5.83 bands above the lower's ring | z, generic |
| holes | near shading, concave corners, a lens | radii 2.50 and 0.83 bands | z, tilt |
| torus | a curved surface shading itself | | x, generic |
| overhang | a thin wall over a base | the plate 3.00 voxels thick | z, diag |
| box turned | sharp edges, convex | tiles 16 | generic |

**The rule:** a mode is a candidate if at 1/50 and 1/100, on every fixture, direction and
placement, no facet the reference calls visible, blocked or back is read the other way. The
cheapest candidate on the spool and M1's impeller at 1/100 is chosen; σ the smaller that passes.

## Findings

**The reference.** Every closed-form check bracketed: the spool's ring along z visible 1.187536,
marginal or grazing 0.678658, of a closed form of 1.602212; the wider hole's bottom turned 30°
visible 0.125208 under its lens of 0.163832. Its two floors disagreed on facets whose ray runs at
about μ from the surface, at the most `1.671e-3` of a run's facets' area.

**No mode met the rule** (the first three placements):

| Mode | Worst wrong area | Wrong facets | Largest elevation of one |
| :--- | :--- | :--- | :--- |
| ray_grid σ1 | 1.204e-1 | 46008 | 60.000° |
| ray_grid σ2 | 2.192e-2 | 7424 | 60.000° |
| depth_map σ1 | 2.708e-1 | 106844 | 90.000° |
| depth_map σ2 | 2.539e-1 | 81827 | 90.000° |
| ray_mesh | 9.221e-4 | 127 | 78.522° |

Every error was a visible facet read hidden; no mode read a blocked or back facet seen, at any
size. Sorted by why (a diagnosis made after the first run, not part of the rule): a facet's
reference ray is **near** when it first lies 2μ from the surface past 4 voxels or comes back
within three halves of μ after; for `ray_mesh`, a **near hit** is one whose every hit lies within a voxel of
the facet:

- `ray_mesh`: near ray 41, near hit 86, rest 0: where the mesh lies above a facet's point on
  a concave or saddle-shaped face, its neighbouring quads hide it.
- `ray_grid σ2`: near ray 7424, rest 0: the trilinear field near the surface; `σ1` leaves 980
  others, its start inside the field's error.
- `depth_map σ1` and `σ2`: rest 12164 and 1838, up to 90° of elevation: a splat's disc and its
  pixel blur each shadow's edge by about two voxels, past μ.

**The amended rule** (the owner, 2026-12-17). The failure the decision prevents is a hidden
region read as seen; a visible one read hidden asks only for a second look. Amended: none read
seen, and at most 2e-3 of the area read hidden, the bound set so that `ray_mesh`'s worst lies
within half of it, confirmed on three placements added with it, which it was not chosen from;
the reference's facets its two floors class differently made marginal. Under it:

| Mode | First placements: seen, hidden | Added placements: seen, hidden | |
| :--- | :--- | :--- | :--- |
| ray_grid σ1 | 0.000e0, 1.204e-1 | 0.000e0, 1.204e-1 | not a candidate |
| ray_grid σ2 | 0.000e0, 2.192e-2 | 0.000e0, 2.149e-2 | not a candidate |
| depth_map σ1 | 0.000e0, 2.708e-1 | 0.000e0, 2.708e-1 | not a candidate |
| depth_map σ2 | 0.000e0, 2.539e-1 | 0.000e0, 2.539e-1 | not a candidate |
| ray_mesh | 0.000e0, 9.221e-4 | 0.000e0, 4.873e-4 | candidate |

**The marginal area** over the area not facing away, the worst placement, at 1/25, 1/50 and
1/100: the spool along z 6.388e-2, 3.310e-2, 1.673e-2 (order 0.967); the overhang along z
1.680e-1, 5.452e-2, 2.789e-2; the torus along x 1.013e-1, 9.424e-2, 7.870e-2, falling slowly
(order 0.182), its rays running along the other side of the tube.

**M1's impeller** at 1/50 along z, with no reference: 6578 facets; `ray_mesh` reads 5952.743833
of 15757.418738 seen, `ray_grid σ2` differs from it on 426.518793, `depth_map σ2` on 801.999892.

**Cost** (`timed.py`, the program's `pass` figure the pass alone, at 1/100): on the spool, 40750
facets, `ray_mesh` 0.038 s, `ray_grid` 0.009 s, `depth_map` 0.003 s; on M1's impeller, 26898
facets, whose build and facets alone take 15.72 s of wall time, every mode's pass 0.003 s or less
but `ray_mesh`'s, 0.024 s. Largest resident memory 52215808 bytes on the spool with `ray_mesh`. The
whole run's load at its start and end is in `OUTPUT.txt` beside each command.

## What it chose

`ray_mesh`, under the amended rule: no hidden facet read seen; at most `9.221e-4` of the area
read hidden at 1/50 and 1/100 where it was chosen, `4.873e-4` where it was confirmed.

## What it did not measure

- A tile shading a facet: the spool's discs held no tile at 1/50; only the box turned did,
  convex, shading nothing.
- Walls thinner than three voxels; at 1/25 the overhang's plate is half as thick in voxels as at 1/50, its figures
  printed, not ruled on.
- A field found numerically or valued from a mesh (a thickening, a scroll, a shell, an offset,
  a TPMS), whose facets and mesh the spike did not set against a reference.
- Directions besides z, x, (1, 1, 1)/√3, the program's `generic()` and z turned 30° about x.
- `ray_mesh` with its start moved off the mesh, which would remove the 86 near hits: a change
  of the mode, left to the implementing unit's plan.
- M1's parts against a reference: M5's acceptance.
