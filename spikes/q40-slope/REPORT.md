# The slope of a solid's faces, from its SDF

Q40 (ROADMAP.md §3), run 2026-12-12 against stampo at `2296868`, the base `run.sh` copies,
its plan approved by the owner in the session. It reads no code from outside the repository;
`run.sh` adds to the copy alone a public door to the grid operations' `dc_mesh`, the mesh
`surface_area` sums, so that the spike measures the product's own mesher. Every figure below
is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q40-slope/run.sh >> spikes/q40-slope/OUTPUT.txt 2>&1
```

## The question

How is the slope of a solid's faces against a direction d measured from its SDF, as its
surface's area by the angle its outward normal makes with d, and within what error at a
voxel of 1/50 of the largest dimension? The form, the area by angle, is the owner's
(2026-12-12); the thresholds a process sets on it stay the user's (ADR-0011).

## The modes, the measures and the rule, as set before measuring

Four modes, each through the product's own code: **`dc_tri`**, `dc_mesh`'s triangles and their
own normals; **`dc_repaired`**, `dual_contouring`'s, the mesh a user is given;
**`hermite_quad`**, each Hermite crossing's normal, weighted by its quad's two triangles in
`dc_mesh` (crossing k makes triangles 2k and 2k + 1, `grid/qef.rs`'s `collect_crossings`, the
spike refusing a count that differs); **`sn_tri`**, `surface_nets`'s triangles, a baseline.

Each element's error is the angle between its normal and the reference's, the gradient of the
fixture's closed-form SDF at the element's centroid by central differences. Elements whose
centroid lies within a voxel of a sharp edge form the edge strip, counted apart. Per run:

- **past 1°, 2°, 5°**: the area off the strip whose normal errs past each, over the whole area;
- **wrong sign**: on a frustum and d = z, the side's area off the strip read at or under 0° of
  draft, over the side's area;
- **sup** and **levy1°**: the area by angle set against the reference's, sup over half degrees
  of |F_est − F_ref| / A_ref, and the same allowing a shift of 1° (a Lévy distance's form),
  F_ref from each closed-form surface's quadrature, for d = z and d = (1, 2, 3)/√14.

**The rule:** a mode is a candidate if at 1/50, on every fixture, the area past 1° off the
strip is at most 0.01 of the whole, the frustum of 1° has no area of the wrong sign, and the
area is within 0.01 (Q22b's bound). Among candidates, the smaller largest angle error, then
the cost.

Fixtures, each at 1/12.5, 1/25, 1/50 and 1/100 and at Q22's three placements on the lattice:
a cylinder (planes at 0° and 180° from z, a side at 90°); frustums drafted 1°, 3° and 10°;
a sphere (every angle); a torus (curvature of both signs); a box, axis-aligned and turned
(planes off the lattice's axes, sharp edges); and the boss (a union's seam, a concave edge).

## The reference's own error

- Its normal, on points of a box's faces exact by construction, axis-aligned and turned:
  worst `0.000e0°`.
- Its area by angle, its quadrature at two settings: apart by at most `2.438e-4` of the area
  (the frustum of 10°), every fixture's line under `reference …` in `OUTPUT.txt`.
- The frame: the elements' centroids lie on the reference's zero set, at most `1.0743e-2`
  voxels off for `dc_tri`, `5.8894e-8` for `hermite_quad`, `4.7343e-2` for `sn_tri` (the
  sphere at 1/25), and no run printed a `RESIDUAL` line, the check of more than a voxel.

## Findings

### The decision at 1/50

| Mode | past 1° off the strip, worst | area, worst | frustum 1°, wrong sign | largest angle off the strip | |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `dc_tri` | `8.209e-1` (torus) | `2.321e-3` | `0.000e0` | `2.770e1°` (box turned) | not a candidate |
| `dc_repaired` | `8.226e-1` (torus) | `2.237e-3` | `0.000e0` | `2.618e1°` (box turned) | not a candidate |
| `hermite_quad` | `0.000e0` | `2.321e-3` | `0.000e0` | `2.576e-6°` | **candidate** |

**`hermite_quad` is the rule's only candidate.** The mesh's own normals fail it on curved
faces: on the torus at 1/50, `8.209e-1` of `dc_tri`'s area errs past 1° and `3.732e-1` past
2°; on the sphere `3.899e-2` past 1°; on the frustum of 10° `3.873e-2`. At 1/100 the torus is
still `3.759e-1`. Its largest error on a box turned, `2.770e1°` at 1/50 and `2.589e1°` at
1/100, lies off the strip of one voxel: a corner's vertex moves a triangle's normal farther
from its face than a voxel reaches.

### What the rule's measure cannot see

A Hermite crossing's normal is the field's gradient at a point of the zero set, and the
reference's is the same gradient of the same surface at the same point: their difference,
at most `2.710e-6°` on every fixture and size, is `f32`'s rounding of the stored normal, not
a measure of the mode. Its error lies elsewhere, in the area each normal stands for: a quad's
area is given to one normal, its crossing's, while the quad spans a voxel of a curved face.
That error is in the area by angle, which every mode shares:

| Fixture at 1/50 | `dc_tri` levy1° z / oblique | `hermite_quad` levy1° z / oblique | `hermite_quad` sup z |
| :--- | :--- | :--- | :--- |
| cylinder | `1.145e-4` / `1.382e-4` | `1.145e-4` / `1.382e-4` | `1.145e-4` |
| frustum 1° | `1.198e-4` / `1.418e-4` | `1.200e-4` / `1.418e-4` | `5.792e-3` |
| frustum 3° | `2.496e-3` / `1.527e-4` | `6.041e-3` / `3.462e-4` | `6.041e-3` |
| frustum 10° | `1.274e-2` / `7.515e-4` | `7.026e-3` / `1.317e-3` | `7.026e-3` |
| sphere | `4.003e-4` / `3.828e-4` | `8.508e-4` / `3.828e-4` | `9.480e-3` |
| torus | `1.671e-2` / `2.411e-3` | `2.060e-2` / `2.572e-3` | `2.616e-2` |
| box turned | `4.753e-4` / `4.607e-4` | `3.488e-4` / `3.488e-4` | `3.488e-4` |
| boss | `9.849e-5` / `4.209e-4` | `1.106e-4` / `4.420e-4` | `1.106e-4` |

Allowing 1°, the area by angle of `hermite_quad` is within `2.060e-2` of the area at 1/50 on
every fixture, the torus's at the most, its tube's radius a sixteenth of its size; within `7.026e-3` on the rest. At
1/100 the torus's is `7.082e-3`, the frustum of 10°'s `3.761e-3`. Where a frustum's side is a
single angle, the area there, `sup z`, is the error of where its rim falls between voxels.

### Drafts

Every DC mode reads the side of each frustum at the right sign at 1/50 and 1/100 (`0.000e0`);
`dc_tri` read `8.650e-4` of the 1° frustum's side at or under 0° at 1/12.5, `surface_nets`
`5.071e-2`. `hermite_quad`'s mean draft is `1.0000°`, `3.0000°` and `10.0000°` at every size;
`dc_tri`'s `1.0019°`, `3.0063°` and `10.0233°` at 1/50.

### Cost

At 1/50, the boss: evaluation `0.03` s, then `dc_tri` `0.02` s, `dc_repaired` `0.03` s,
`hermite_quad` `0.02` s with `10900` elements against `21800` triangles, each under `16` MB
resident (`timed.py`, load at the start `2.34`). The modes cost alike; the rule's second key
does not decide.

## What it did not measure

- No fixture thinner than a few voxels (Q22b's plates): a crossing on a wall thinner than a
  voxel, and its quad, are not measured.
- Shapes whose field is found numerically or valued from a mesh (a thickening, a scroll, a
  shell, an offset, a TPMS): a Hermite normal there is the normal its node gives, which this
  spike did not set against a reference.
- The edge strip's own figures are printed but the rule leaves them out: what a user should
  be told of a sharp edge's area, given to one face's normal or the other's, is not decided
  here.
- M1's parts: not run.
