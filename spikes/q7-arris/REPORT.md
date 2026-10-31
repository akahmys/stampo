# Q7, second spike: can arris build M1's volute, a scroll less a scroll and a cylinder?

The spike of ROADMAP.md §3, run 2026-10-31 against stampino at 0d2a1e0 and arris 0.9.1
(MIT OR Apache-2.0, published 2026-10-24; its licence files and its seven crates' read
before its source, AGENTS.md S1), its default feature `serde` left out. Its plan was
approved by the human in the session, with arris's provenance (below). The times are of
`--release` builds on the owner's machine, with `/usr/bin/time -l`, on a machine whose
load was not recorded and may have been near 10 on 10 cores, another program running
beside them.

## Summary

**Yes.** arris cuts M1's volute from the STEP stampino writes: the outer scroll less the
passage, then less the room, gives one solid of 50 faces that OpenCASCADE reads as valid,
with no free boundary, and of the volume OpenCASCADE's own `bcut` gives of the same
operands, 40 209.4 mm³. So do the overhang, the room alone and the box, and the control. The
result is the same bytes in two processes, and a cut made again from its operands in the
same model gives the same solid. Unlike truck-shapeops (`spikes/q7-truck-boolean`), nothing
failed.

## The dependency

arris 0.9.1 and its crates arris-math, -geom, -topo, -check, -ops, -mesh and -io, each MIT OR
Apache-2.0. `cargo deny check` under stampino's `deny.toml` finds advisories, bans, licences
and sources ok; the tree has 50 crates and no C (no `-sys` crate, no `cc`), and arris forbids
`unsafe`. Its default feature is `serde` alone.

Its PROVENANCE.md and README say that its authors read OpenCASCADE's source (LGPL-2.1), and
truck's, monstertruck's and Fornjot's, for their algorithms and failures, and reimplemented
them, with no code, comment or identifier carried over and no line-by-line translation;
OpenCASCADE is its test oracle, run through Python, never a dependency. The human accepted
this provenance before the spike ran (ADR-0007, amended).

## How

`q7-arris <mode>` builds each operand as tests/acceptance.rs's volute has it, the wall 3 and
the room 46, writes it as STEP with stampino-brep (truck), reads it with
`arris::io::step::read`, and cuts with `arris::ops::cut`; the box is arris's
`primitive_box`. The modes are the first spike's, so that the two compare. `check.tcl` has
OpenCASCADE 7.9.3 read arris's result and make the same differences with `bcut`.

## Measured

| Mode | What | Cuts | Faces | Volume, arris | Time, whole run | Memory |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| volute | outer scroll less passage, less room | 24.7 s, 5.4 s | 50, 50 | 44 863.83, 40 209.39 | 130 s | 74 MB |
| overhang | the passage 0.01 rad past both ends | 28.9 s, 5.5 s | 50, 50 | 44 863.83, 40 209.39 | 140 s | 69 MB |
| room | outer scroll less the room | 2.4 s | 31 | 78 572.21 | 31 s | 40 MB |
| box | outer scroll less a box across its far side | 3.8 s | 43 | 84 574.07 | 34 s | 29 MB |
| control | a circle's extrusion, radius 8, less the box | 0.11 s | 9 | 886.40 | 1.8 s | — |

The whole run's time holds reading each STEP twice (the outer scroll took 6.3 s to read),
the volumes, and the cuts made again; the cuts alone are in the third column.

- **Valid and of the right volume.** OpenCASCADE reads each result as valid ("This shape
  seems to be valid"), with no closed or open free boundary, and its volume equals that of
  `bcut` of the same operands to the six figures `vprops` prints: 40 209.4, 40 209.4,
  78 572.2, 84 574.1 and 886.4. The control's, by hand, is 886.40.
- **Reproducible.** The volute's result written in two processes is the same bytes, and the
  same as a third run; the control's too. In each run, the cuts made again from the
  operands read again write the same text.
- **Operands reusable.** The first cut made again in the same model from its operands gives
  the same volume, 44 863.826 303 127 31 for the volute.
- **The coplanar ends** of the outer scroll and the passage are cut as well as the overhang;
  the two volumes agree to 10⁻⁹.

## What it leaves open, for the human

How W6 builds the difference with arris (ADR-0030):

1. **The difference alone in arris, through STEP.** truck writes each operand, as now; arris
   reads them, cuts, and writes the result. Two kernels, the STEP text between them; truck's
   writing stays as it is, its names on faces through arris's provenance to be worked out.
2. **arris as the writer.** stampino-brep builds its solids in arris instead of truck. One
   kernel; every unit of writing, W1 to W5, rebuilt on arris's types.
