# ADR-0060: Booleans, voids, mass, offsets, shells and Dual Contouring's mesh go to pentola

- **Status**: Accepted
- **Date**: 2026-12-24, rewritten 2026-12-26

## Context

brodo 3.0.0 holds in `pentola` the grid operations it took from stampo's `grid/`
(ADR-0053), some of them changed. Q39 asked which of them stampo hands over. The spike
(`spikes/q39-pentola`, 2026-12-23) switched each inside a copy of stampo and measured it
against today's: the bits of Booleans and voids, the error of offsets, shells and mass
against closed forms, the names Dual Contouring gives, and each one's time and memory, held
to 1.1 times today's. A second (`spikes/q39b-pentola31`, 2026-12-26) measured offsets,
shells, the nearest point, Dual Contouring and the area again on 3.1.0 as released.

## Decision

1. **Booleans, blends and chamfers are pentola's.** 94 of 94 fixtures and M1's, M3's and
   M4's parts kept every bit of their SDF and Hermite data, and M6's of its SDF, having no
   Hermite data. stampo holds its SDF as pentola's `Sdf` through a graph's joins, since
   checking and copying each operand anew made a union 3.698 ms against 2.631 ms, and an
   intersection 2.331 ms against 1.311 ms. `round`, `bevel` and `blended` stay in stampo
   for the pointwise field, which must give the grid's values bit for bit; a test compares
   the two. Done 2026-12-25 on 3.1.0, a band the `f32` held rounds below a blend's reach
   widened by a voxel, since pentola refuses it. On boxes and cylinders at a voxel of 0.5
   the time was 1.04 to 1.09 times stampo's own, the memory 1.0 to 1.12; on the parts the
   evaluation's peak memory was past the 1.1 set: 23.2 MiB against 18.1 on M1's impeller at
   0.5, 77.7 against 65.0 at 0.25, 37.1 against 32.2 on its volute, 58.2 against 52.1 on
   M3's bracket, 165.9 against 163.8 on M4's housing. pentola's Booleans copy the second
   operand, by their source; that this is the whole of it is unverified. The owner took it
   so with this record.
2. **Closed voids are pentola's**, the same count, volume and bounds on every fixture.
3. **Offsets, shells and the search for a mesh's nearest point stay stampo's until a
   pentola needs less memory for them** (the owner, 2026-12-26), then measured again. On
   3.1.0 their errors are stampo's in all 252 cases and on four parts, and their time less
   on a box of 60 and 200 voxels, 1.1158 s against 17.2571 s on the larger offset inwards
   by 50. But the input boundary's row of 10000 cubes hollowed, `xtask boundary s3 10000`,
   took 15.46 s against 12.67 s, and 4545576960 B against 3487727616 B, past the 4 GB the boundary allows (ADR-0024), and 4342841344 B with
   each piece given up once used; Q39 had not measured it. Raising the boundary for them was
   not taken. When they are handed over, a point at the search's cap itself, which
   `Nearest::within` finds and stampo's search does not, is left out: found, it turned 88
   of 40160 normals of M4's housing by up to 0.898 rad.
4. **Dual Contouring's mesh and the surface's area are pentola's**, the mesh for distances
   and area unrepaired, the user's repaired. On 3.1.0 four parts keep their area to 3.8e-16
   of itself and every quad its two triangles' places, which facets rely on, in stampo's
   time and memory; the row of item 3 takes 3570778112 B with it alone.
5. **Volume, centroid and inertia are pentola's, called without Hermite data**, when it
   sums the voxels' shares as ADR-0047 has it: the same volume and centroid as stampo's on
   Q22's shapes and M1's impeller, the inertia to rounding, in the same time. The spike's
   bound asked for an error under today's; it was today's, taken so that stampo keeps no
   second copy of the sum. stampo's public `Sdf` keeps its fields, so mass and voids copy
   the grid into pentola's at each call: on M1's impeller at 0.5, mass 1.13 ms against
   0.88 ms, voids the same 13.05 ms, the peak memory of a run of mass 26.9 MiB against
   18.1 and of voids 30.5 against 22.1 (2026-12-25), taken so by the owner. stampo keeps the estimate of their error, which evaluates the
   graph again. Given Hermite data, pentola integrates the mesh instead: nearer on
   solids and on walls of two voxels and more, but it loses a thinner wall and takes far
   past 1.1 times as long.
6. **What else stays**: the dual numbers (`scalar`), wall thickness, redistancing, facets
   and visibility, and STL's writing, which Q39 did not measure; and Hermite data for
   offsets and shells. pentola's `solid::Solid` makes its own, whose normals over 0.1 rad
   off were more than stampo's in 19 of 252 cases, a torus's shells most of them, and on a
   cylinder's offset 4 of 20490 pointed into the solid.
7. **The order**: brodo was asked for items 3 and 4 and for the sign of a voxel's centre
   lying on the mesh (its issues 38 to 41, 2026-12-24), and 3.1.0 held all four
   (2026-12-25), so stampo moves to 3.1.0 at once and hands over in units of their own: the
   version alone, no bit changed; then the sources' grid dropped (item 8); then items 1, 2
   and 5; then item 4. Item 3 waits for a release of brodo's, and holds up nothing else.

8. **The sources' grid is dropped** (the owner, 2026-12-11; done 2026-12-25), and with it
   `evaluate_with_sources`, `Source`, `Sourced` and `EvalError::SourcesApart`, superseding
   ADR-0026: pentola's Booleans keep one field, and `faces_at`, `named_mesh` and Hermite
   data name the face deciding a point, a pattern's copies by their paths. On a tie
   the sources' grid took the earlier operand's; the pointwise field does where the slopes
   along its probe tie too (ADR-0044 item 2). Where a deciding shape
   is placed, `Sourced::placement_at`, has nothing in its place.

Not taken: pentola's repaired mesh for distances, worse in 42 of 252 cases; mass by the
mesh; offsets by 3.0.0 or 3.1.0 as it is; `solid::Solid`.

## Consequences

- `EvalError::Analysis` holds `pentola`'s error, and `evaluate_with_sources` goes: both
  break a user, and go in CHANGELOG.md. ADR-0053, ADR-0048 and
  ARCHITECTURE.md are rewritten with the moves.
- CODING.md Rule 23 lets `grid/` name `pentola` and `colino` (ADR-0053, 2026-12-25).
- Dual Contouring's vertices change by rounding, at most 1.005e-14 voxels on the parts
  measured, and with them the bits of offsets, shells and their golden files.
- A repaired mesh's triangles change where pentola's repair, run in other units, takes the
  other diagonal.
