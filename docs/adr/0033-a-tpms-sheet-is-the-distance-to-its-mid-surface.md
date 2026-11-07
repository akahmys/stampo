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
