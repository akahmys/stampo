# ADR-0047: A solid's mass properties are weighted by φ, and state their error by the voxel

- **Status**: Accepted
- **Date**: 2026-11-29, rewritten 2026-11-29 (the estimate)

## Context

M5 set a target (the owner, 2026-11-22, proposed, not derived): volume and mass within
0.5 %, the centroid within 0.5 % of the size, inertia and area within 1 %, at a voxel of
1/50 of the largest dimension. Q22 (`spikes/q22-mass`, 2026-11-29) set a closed mesh,
voxels' occupancy, occupancy weighted by φ and a smoothed delta against closed forms.
Occupancy weighted by clamp(½ − φ/h, 0, 1) alone held volume, centroid and inertia at 1/50
on every reference but thin plates, the unions included. No means held area: the mesh and
the delta lay past 1 % on every shape with a sharp edge, at an order of one. On plates the
error was the rim's, about 2 h²/(tL) in volume for a plate of side L and thickness t, so
that t/h 8 held at 1/100 and none at 1/50; M1's blade, 600 µm at its thinnest, would need a
voxel of 0.075 mm, about 4 to 4.8 million regions against the budget of 2²².
Q22c (`spikes/q22c-m1-reference`, 2026-11-29) measured M1 against arris's mass properties
over its fused B-rep, within 1.4·10⁻⁶ in volume: the weighted occupancy held M1's volume,
centroid and inertia within the target at h 1, about 1/80 of its size.

## Decision

The owner decided (2026-11-29):

1. **The voxel is not set by the thinnest wall.** M1's would sit at the edge of the region
   budget.
2. **Volume, centroid and inertia are taken by occupancy weighted by φ**, each voxel by
   clamp(½ − φ/h, 0, 1).
3. **Their error is stated by the resolution**, as ADR-0046 item 4 asks: a formula and its
   constants measured on Q22's references, in the API's documentation and ARCHITECTURE.md,
   so that a user picks h from the precision needed; and a result carries an estimate of
   its error. The estimate's blind side, walls thinner than twice the voxel, lost alike at
   h and 2h, is stated with it. The difference at 2h alone fell under the error on the
   unit's test, at 2.33 times on a hollow cylinder's volume, and Q22d
   (`spikes/q22d-estimate`) found it nothing on a box whose faces lie on the lattice, where
   the lattice's place sets the error; the owner chose (2026-11-29) a factor measured on it,
   then the solid moved by half a voxel added: the estimate became 5.5 times the larger spread
   from the same at 2h and from it moved by half a voxel, the largest ratio of error to that
   spread on the fixtures, 3.5556, times one and a half.
4. **M5's target is rewritten so**: the errors within the bounds the resolution states,
   their constants measured, the estimate at least the error on every reference; the
   figures at 1/50 kept as what shapes without thin walls reach.
5. **Area waits for a spike of its own** (Q22b): the derivative of the weighted volume by
   φ's threshold alone, one-sided and two-sided, and arris's area where a B-rep exists.

Not taken: a voxel from the thinnest part, and Q22's mesh or plain occupancy.

## Consequences

- M1's blades' rims are within the stated error, not within 0.5 % each; M1 as a whole is.
- The estimate takes a second evaluation at h and one at 2h.
- The factor holds on the fixtures it was measured on and a fourth placement; on other
  shapes it is not measured.
