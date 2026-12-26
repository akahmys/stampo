# ADR-0047: A solid's mass properties are weighted by φ, and state their error by the voxel

- **Status**: Accepted
- **Date**: 2026-11-29, rewritten 2026-11-29 (the estimate), rewritten 2026-11-30 (surface area, Q22b), rewritten 2026-12-25 (pentola's sum)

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
   clamp(½ − φ/h, 0, 1), summed by `pentola::mass` without Hermite data since 2026-12-25
   (ADR-0060).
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
5. **Surface area from the SDF is the triangle area sum of the Hermite-QEF Dual Contouring
   mesh (`qef::dc_mesh`, ADR-0045)** (`surface_area(&sdf)`, returning `EvalError::NoHermite`
   when `sdf` lacks Hermite data and `EvalError::NoVolume` when empty), summed by
   `pentola::mass` since 2026-12-26 (ADR-0060), the same to 3.8e-16 of it on four parts. Q22b
   (`spikes/q22b-area`, 2026-11-30) compared four volume-derivative means along φ's threshold
   against `qef::dc_mesh` and `arris`'s B-rep area on Q22's eight non-plate references and
   thin plates: `qef::dc_mesh` was the only SDF means within 1 % at 1/50 across all eight
   non-plate references (worst `2.321014e-3` on the torus, order ~2 on smooth curved
   surfaces, `1.075971e-13` on the axis-aligned box, `3.487956e-4` on the turned box), and
   stayed within 1 % on thin plates from `t/h = 2` (`4.2936e-4`). All four volume-derivative
   means failed at 1/50 (`3.690509e-2` to `5.622855e-2` worst), with an O(1) bias on touching
   unions (`boss`, where `min` reaches 0 on the internal shared disk and `V(−ε)` carves a
   slit along it). Keeping `surface_area(&sdf)` separate from `mass_properties(&sdf)` avoids
   imposing Hermite evaluation cost on callers that need volume, centroid and inertia alone.
6. **Where a shape has a B-rep, `Brep::mass_properties` and `Brep::surface_area` integrate
   over its faces in millimetres by arris's `ops::measure::mass_properties`**, fusing
   multi-solid B-reps first so overlapping operands are not double-counted and combining any
   separate bodies by the parallel-axis theorem; they agree with the 1/50 SDF within items
   3–5's bounds (`crates/stampino-brep/tests/mass.rs`).

Not taken: a voxel from the thinnest part, Q22's `surface_nets` mesh or plain occupancy, and
Q22b's volume-derivative area means.

## Consequences

- M1's blades' rims are within the stated error, not within 0.5 % each; M1 as a whole is.
- The estimate takes a second evaluation at h and one at 2h.
- The factor holds on the fixtures it was measured on and a fourth placement; on other
  shapes it is not measured.
