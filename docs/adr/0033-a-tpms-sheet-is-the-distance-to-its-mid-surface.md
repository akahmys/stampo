# ADR-0033: A TPMS sheet is the distance to its mid-surface, less half its thickness

- **Status**: Amended
- **Date**: 2026-11-07

## Context

A TPMS is given by a periodic field f whose zero set is the surface: the gyroid, Schwarz P
and the diamond. f is not a distance, and a sheet of it needs a wall of a thickness T the
user gives. How the field is made a distance, and how the thickness is given, was left open
(Q10).

The Q10 spike (`spikes/q10-tpms/REPORT.md`, 2026-11-07) made sheets of 1 and 2 mm on the
three surfaces at a period of 10 mm and a voxel of 0.5 mm, three ways, against meshes at a
quarter of the voxel:

- **scaled**: |f(k p)|/(k √3) − T/2, √3 the largest |∇f| sampled over a period. Its walls
  are never thinner than T there but up to 2.076 mm thick at T = 2 on Schwarz P, and its
  values lie up to 1.754 voxels from the distance.
- **redistanced**: the scaled sheet, each value replaced by the distance to its own mesh.
  Its values lie within 0.432 voxels of the distance, its walls as uneven as the scaled
  sheet's, up to 2.105 mm at T = 2.
- **mid-surface**: the distance to the `surface_nets` mesh of the zero set, less T/2. Half
  its wall lies within 0.463 to 0.543 mm of 0.500 at T = 1, and 0.969 to 1.044 mm of 1.000
  at T = 2; its values within 0.105 voxels of the distance.

## Decision

Chosen by the human (2026-11-07) over the scaled field, the two ways put; the redistanced
way was not put, its walls as uneven as the scaled field's: **a TPMS sheet of thickness T is the
distance to the `surface_nets` mesh of its field's zero set, less T/2.** It is the only way
of the three giving the wall the thickness asked for.

Not taken:

- the scaled field, fast (538.67µs to 622.58µs a sheet in the spike, against 521.81ms to
  898.66ms for the mid-surface's) but thicker than asked and uneven;
- the scaled field redistanced, correct in value but as uneven in its walls.

## Consequences

ARCHITECTURE.md §5.1 says so, and Q10 leaves ROADMAP.md §3.

Not measured, left to the TPMS unit's plan:

- **A sheet cut by a body**, max(body, sheet), and where the two surfaces meet.
- **The band before the mesh exists.** The spike made every region a leaf. Classifying a
  region (ADR-0016) before the mid-surface's mesh is made needs a bound on how fast the
  sheet's first estimate changes; √3 bounds |∇f| on Schwarz P, and on the gyroid and the
  diamond it is the largest sampled, not a proven bound (**unverified**).
- **Making the mid-surface's mesh while a node is evaluated**, its cost beside the rest of
  evaluation.
- A period other than 10 mm, a voxel other than 0.5 mm, a box larger than one of 22 mm.

## Amendment (2026-11-07, the node)

Planned and approved by the human (2026-11-07), the first of three units (the node, the
representability type, Hermite data):

- **A node cutting the sheet by a solid.** `Tpms` takes its surface (the gyroid, Schwarz P
  or the diamond), a solid, a period and a thickness; its field is max(solid, sheet).
- **Every region a leaf.** g = f(kp)/(k√3) is rasterized with every leaf-sized region of
  the box of the solid's regions, grown by the band, T/2 and a leaf, a leaf: no region is
  classified by g, √3 being a bound on Schwarz P alone. The sheet is valued at the
  solid's own leaves and tiles. The box is counted against the budget beforehand.
- **No Hermite data** for a graph holding a TPMS (`EvalError::NoHermite`), until its unit.
- **No B-rep**: `stampino-brep` refuses it at run time until the representability type
  makes the refusal a compile error (ADR-0013).

Measured as it was written (2026-11-07), at a period of 10 mm, a voxel of 0.5 mm, in a cube
of 10 mm, against the distance to the analytic surface by projection: the walls of the
three surfaces at 1 mm and Schwarz P at 2 mm within 0.06 mm of half the thickness, and the
sheet's values in the band within the same.

The plan had removing the margin past the solid's regions fail on a false wall at a period
of 10 mm. It did not: the solid's own leaves reach past the band from its surface, and no
value inside a cube changed without the margin at that period, up to 8 mm thick. At a period
of 20 mm a sheet 4 mm thick has voxels farther from the surface than the false surface
would be, and the test holds that case.

## Amendment (2026-11-07, the mesh's search)

The search is `pentola`'s, a tree of the triangles' boxes, since 2026-12-27 (ADR-0060); the
cubes below are gone.

Planned and approved by the human (2026-11-07) with the third unit, Hermite data
(ADR-0020): the sheet's distance to its mesh searches cubes of half the sheet's reach, the
band and T/2, in place of a leaf's. The search is exact whatever the cubes' side, a triangle
in a ring not yet searched lying farther than the rings searched reach, so the side changes
no value: the SDFs of the gyroid, Schwarz P and the diamond at a period of 10 mm and 1 mm
thick, and of Schwarz P at 20 mm and 4 mm, in a cube of 10 mm at a voxel of 0.25 mm, and of
the gyroid at 0.5 mm, were the same at both sides, by a digest of every leaf voxel's bits
(measured 2026-11-07). Evaluating each with Hermite data took, at the two sides, 12.29 and
3.08 s, 8.19 and 2.45 s, 17.67 and 3.52 s, 10.08 and 6.09 s, and 6.10 and 0.84 s, in the dev
profile at a load of 3.4 to 4; of eight voxels, two, one, the reach and half the reach, half
the reach was the fastest on four and 0.01 s behind two voxels on the fifth, the gyroid at
0.5 mm, where two voxels took 18.06 s for Schwarz P of 20 mm. The mesh is kept, where Hermite data is asked for,
for the field at any point, and `EvalError::NoHermite` was removed.

## Amendment (2026-11-30, Q32: `surface_nets` kept over Hermite-QEF)

Measured in Q32 (`spikes/q32-tpms-qef/REPORT.md`, 2026-11-30) against ADR-0045 item 2's
Hermite-QEF Dual Contouring surface (`qef.rs`), across Gyroid, Schwarz P and Diamond
(`period = 10`, `T = 1`, on- and off-lattice at `h = 1.0`, `0.5`, `0.25`), ADR-0033's
margin/thickness cases, `CircularPattern` rotation, Hermite data and surrounding nodes
(`Union`, `Shell`, `Offset`, `Blend`):

- **Accuracy**: at `h = 0.25` (off-lattice), `surface_nets` had lower worst-case half-wall
  error on all three surfaces (`5.802147e-3` vs `8.839374e-3` on Gyroid, `5.737406e-3` vs
  `5.909572e-3` on Schwarz P, `9.347522e-3` vs `1.029882e-2` on Diamond), lower worst-case
  band SDF error on Gyroid and Diamond, and faster `0.50` to `0.25` convergence (`4.570` to
  `4.714` vs `2.612` to `2.835`).
- **Cost (`timed.py --wait`, `--release`)**: Hermite-QEF took `0.11` to `0.29` s vs `0.04`
  to `0.13` s for `surface_nets`, and roughly twice the peak RSS (`29442048` to `57737216`
  bytes vs `14319616` to `27033600` bytes).

Decided by the owner (2026-11-30): **keep `surface_nets` for the TPMS mid-surface `f = 0`**
as an explicit measured exception to ADR-0045 item 2, because `f = 0` is a single C∞ smooth
surface with no sharp CSG seams or corners.
