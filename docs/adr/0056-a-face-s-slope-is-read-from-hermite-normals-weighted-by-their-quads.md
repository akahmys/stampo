# ADR-0056: A face's slope is read from Hermite normals, each weighted by its quad's area

- **Status**: Accepted
- **Date**: 2026-12-12

## Context

M5 lists the slope of faces against a given direction (a draft angle, an overhang) among the
measurements for making (ROADMAP.md §2); the process's thresholds stay the user's
(ADR-0011). The owner chose its form on 2026-12-12: the surface's area by the angle its
outward normal makes with a direction d. Which normals, and which areas, were Q40's, answered
by `spikes/q40-slope` (2026-12-12, at `2296868`).

The spike set four modes against closed-form references (a cylinder, frustums drafted 1°, 3°
and 10°, a sphere, a torus, a box axis-aligned and turned, a union's boss), at 1/12.5 to 1/100
of the size and three places on the lattice. Its rule, set before measuring: at 1/50, at most
0.01 of the area off a voxel's strip along sharp edges erring past 1°, no area of the 1°
frustum's side read at the wrong sign, and the area within 0.01.

- The Dual Contouring mesh's own triangle normals (`dc_mesh`, and `dual_contouring`'s repaired
  mesh) failed it on curved faces: on the torus `8.209e-1` of the area erred past 1°, on the
  sphere `3.899e-2`, on the frustum of 10° `3.873e-2`; on a box turned, a corner's vertex
  turned a triangle off the strip by `2.770e1°`.
- Each Hermite crossing's normal, weighted by the area of its quad in `dc_mesh`, passed it,
  its normal within `f32`'s rounding of the field's gradient (`2.710e-6°` at the most). That
  figure measures nothing of the mode, being the same gradient at the same point; its error
  is in the area each normal stands for, which the area by angle measures: allowing 1°,
  within `2.060e-2` of the area at 1/50 on every fixture (the torus), within `7.026e-3` on
  the rest, and the torus's `7.082e-3` at 1/100.
- The modes cost alike, `0.02` s for the boss at 1/50 (`timed.py`).

## Decision

1. **A face's slope is read from the Hermite data**: each crossing's unit normal, the field's
   gradient where the surface crosses a voxel edge, stands for the area of its quad in the
   mesh `surface_area` sums (`qef::dc_mesh`, ADR-0047), so that the areas sum to that
   surface area exactly. An SDF without Hermite data is refused, as `surface_area` refuses it.
2. **The measurement is the area by angle**: the user gives a direction d and receives each
   crossing's area, normal and place, or the area whose normal lies within angles they give;
   stampo sets no threshold (ADR-0011). Its public form is the implementing unit's plan.
3. **Its error is stated by the voxel**: the area by angle, allowing 1°, within the spike's
   figures at the sizes it measured; a curved face's error falling with h, `2.060e-2` of the
   area on a torus whose tube's radius is a sixteenth of its size at 1/50, `7.082e-3` at 1/100.

Not taken: the triangles' own normals, which err past 1° over most of a curved face at 1/50,
and `surface_nets`'s, which fail the area too.

## Consequences

- The slope measurement takes no new mechanism: Hermite data and `dc_mesh` serve it as they
  serve `surface_area`.
- Not measured, so not claimed: walls thinner than a few voxels; a field found numerically or
  valued from a mesh (a thickening, a scroll, a shell, an offset, a TPMS), whose Hermite
  normal the spike did not set against a reference; how a sharp edge's strip, its area given
  to one face's normal or the other's, is told to the user; M1's parts. M5's acceptance
  measures M1's parts by each measurement (ROADMAP.md §2).

## Done so far

- `stampo::facets`, `Facet` and `area_between`, the grid operations' `qef::facets` taking
  each crossing in the order its quad is made; `tests/slope.rs`: the facets' areas within
  1e-12 of `surface_area`'s, a sphere's facets on it along its radius within 1e-6, its area
  by angle within 0.015 of 4π of 2π(1 − cos θ), and a frustum drafted 1° read whole in
  [88°, 90°) of z within 1e-3, none past 90°, at a voxel of 1/50 (2026-12-12).
- `tests/slope.rs`: the range `[from, to)` holds a facet at its start and not one at its
  end, facets at 0, π/2 and π from the direction exactly (2026-12-17); its tests were
  shown to fail by breaks at the retrospective of 2026-12-17, but for this end, none
  failing until then.
