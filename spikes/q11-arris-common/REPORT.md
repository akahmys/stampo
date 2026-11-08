# Q11: does arris intersect and place stampino's solids?

The spike of ROADMAP.md §3, Q11, run 2026-11-08 against stampino at 11b82b4 and arris 0.9.1
(its licence on `deny.toml`'s allow-list, ADR-0007), its default feature `serde` left out as the workspace has
it, in the dev profile. Its plan was approved by the human in the session. OpenCASCADE
7.9.3 was run as a program, DRAWEXE, its source never read (AGENTS.md S1). Every figure
below is printed in [OUTPUT.txt](OUTPUT.txt).

## Summary

**Placement: yes.** `arris::ops::transform` (a translation, a turn about a slanted axis)
and `arris::ops::mirror` (a slanted plane) moved each of stampino's kinds of solid, built
by stampino-brep's own `brep`: a cylinder, a polygon's and a circle's extrusion, a
polygon's and a circle's revolution, a thickening and M1's outer scroll. OpenCASCADE read
every result as valid with no free boundary, of the solid's volume, and `bcut` either way
between it and the solid moved by OpenCASCADE's own `ttranslate`, `trotate` or `tmirror`
left 0. Each result's k-th face is recorded in the provenance as made from the solid's k-th
face alone, so that faces' names carry over by place. The blade, 42 faces, took 0.236 s at
most, the scroll 0.135 s.

**Intersection: for exact faces and a thickening against a cylinder, yes; for a scroll
against a cylinder and a thickening against a thickening, no.** `arris::ops::common` gave
five results that OpenCASCADE read as valid with no free boundary, of the volume of its own
`bcommon`, `bcut` either way leaving 0, three of them of the exact volume to the six
figures printed. It refused M1's scroll against a cylinder through it, in 4.614 s, and a
blade against itself turned 1/10 rad about z, in 206.650 s, each as
`Internal(Geometry(DegenerateSection { …, fault: UnresolvedTurning }))`, the refusal of
crossing solids `fuse_many` gives (docs/tools/arris.md); OpenCASCADE's `bcommon` of the same
operands gave one solid each, 37478.1 and 12.4906. Two solids apart are refused as
`Boolean(Empty)` and two sharing a face as `Input(ZeroThickness)`, where `bcommon` gives
nothing.

The two runs wrote the same bytes for every file (`diff -r`).

## How

`q11-arris-common <dir>` builds each solid with `stampino_brep::brep` and works in a clone
of the model it built (PLANNING.md §3.4); an intersection's two operands are a union's two
solids, built so in one model, the second moved by `transform` where the case says. Every
operand and result is written to `<dir>` by `arris::io::step::write`, and `cases.tcl`
lists them. `check.tcl` reads each file with `stepread` and prints `checkshape`, the free
boundaries at 10⁻⁴, `vprops`; for a placement, the solid as built moved by OpenCASCADE's own
command and `bcut` either way against arris's; for an intersection, `bcommon` of the
operands read and `bcut` either way against arris's result.

Placements: a translation by (3, −2, 5); a turn of 7/10 rad about the axis through (1, 2, 3)
along (1, 2, 3); a mirror in the plane through (1, 0, 0) with normal (1, 1, 0).

| Intersection | Operands | Exact volume |
| :--- | :--- | :--- |
| steinmetz | cylinders of radius 5, z from −10 to 10 and −11 to 11, the second turned about x | 16 · 5³ / 3 |
| cube-cylinder | a cube of side 10 about the origin, a cylinder of radius 4 turned along x | π · 16 · 10 |
| torus-half | a circle of radius 1 about (ρ, z) = (3, 0) turned, a box over x ≥ 0 | 3π² |
| hub-box | tests/occt.rs's hub, a box [0, 30] × [−10, 10] × [−5, 2] | |
| blade-cylinder | tests/occt.rs's pattern's blade, a cylinder of radius 9/2 through it | |
| scroll-cylinder | M1's outer scroll, a cylinder of radius 50 from z −10 to 20 | |
| blade-blade | the blade, and itself turned 1/10 rad about z | |
| disjoint | a cylinder of radius 5, and itself moved 20 along x | 0 |
| touching | the same, moved 10 along z, onto its top | 0 |

The check's own reach: the same file read twice and cut either way left 0 for the cylinder,
the blade and the scroll; OpenCASCADE's translation off arris's by 1/100 along x left 1 for
the cylinder and 0.224206 for the blade, either way.

## Measured

By arris, in the dev profile, at a load of 2.09 over 1 minute and 2.35 over 5 at the
start:

| Solid | Faces | Built | Translated | Turned | Mirrored |
| :--- | ---: | ---: | ---: | ---: | ---: |
| cylinder | 3 | 0.006 s | 0.002 s | 0.002 s | 0.002 s |
| ell | 8 | 0.012 s | 0.005 s | 0.005 s | 0.005 s |
| disc | 6 | 0.009 s | 0.018 s | 0.018 s | 0.018 s |
| hub | 5 | 0.006 s | 0.002 s | 0.002 s | 0.002 s |
| torus | 4 | 0.009 s | 0.016 s | 0.016 s | 0.016 s |
| blade | 42 | 0.295 s | 0.232 s | 0.236 s | 0.235 s |
| scroll | 26 | 0.130 s | 0.135 s | 0.135 s | 0.132 s |

| Intersection | Operands' faces | arris | Faces | Each face named after an operand's |
| :--- | :--- | ---: | ---: | :--- |
| steinmetz | 3 and 3 | 2.491 s | 4 | yes |
| cube-cylinder | 6 and 3 | 0.204 s | 3 | yes |
| torus-half | 4 and 6 | 9.575 s | 10 | yes |
| hub-box | 5 and 6 | 0.493 s | 9 | yes |
| blade-cylinder | 42 and 3 | 50.091 s | 27 | yes |
| scroll-cylinder | 26 and 3 | refused, 4.614 s | | |
| blade-blade | 42 and 42 | refused, 206.650 s | | |
| disjoint | 3 and 3 | refused, 0.197 s | | |
| touching | 3 and 3 | refused, 0.198 s | | |

The whole run took 863.03 s and 32129024 bytes resident at most; most of it beyond the
operations is `step::write` integrating each body's volume (docs/tools/arris.md). The
second run, 874.05 s.

By OpenCASCADE, at 234.28 s and 450658304 bytes resident at most for the whole check:
every placement and every result of arris's valid, no free boundary, and no face reported
turned over.

| Placement | Volume as built | Moved | `bcut` either way |
| :--- | ---: | ---: | :--- |
| cylinder | 785.398 | 785.398 | 0, 0 each motion |
| ell | 12 | 12 | 0, 0 each motion |
| disc | 50.2655 | 50.2655 | 0, 0 each motion |
| hub | 16964.6 | 16964.6 | 0, 0 each motion |
| torus | 59.2176 | 59.2176 | 0, 0 each motion |
| blade | 20.6373 | 20.6373 | 0, 0 each motion |
| scroll | 86761.4 | 86761.4 | 0, 0 each motion |

| Intersection | arris's volume | `bcommon`'s | Exact | `bcut` either way |
| :--- | ---: | ---: | ---: | :--- |
| steinmetz | 666.667 | 666.667 | 666.6666666666666 | 0, 0 |
| cube-cylinder | 502.655 | 502.655 | 502.6548245743669 | 0, 0 |
| torus-half | 29.6088 | 29.6088 | 29.608813203268074 | 0, 0 |
| hub-box | 2114.16 | 2114.16 | | 0, 0 |
| blade-cylinder | 10.487 | 10.487 | | 0, 0 |
| scroll-cylinder | refused | 37478.1, one solid | | |
| blade-blade | refused | 12.4906, one solid | | |
| disjoint | refused | 0, no solid | | |
| touching | refused | 0, no solid | | |

## Not measured

- Other crossings of a scroll or a thickening: the refusals are of these two fixtures
  alone, and whether a scroll against a plane, or a thickening against a scroll, is
  refused was not run. The refusal names a turning point of the section between two
  surfaces, at least one fitted; why these sections have one was not looked into.
- Uniform scale: arris 0.9.1 has no operation for it; `transform` takes an `Isometry`, a
  rotation and a translation (arris-math's `isometry.rs`).
- `common` of more than two operands, of a difference, or of solids placed by both
  operations at once.
- A release build, and `Level::Full` on any result.
