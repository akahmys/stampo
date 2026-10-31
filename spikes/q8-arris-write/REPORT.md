# Q8: can stampino-brep's B-reps be built in arris?

The spike of ROADMAP.md §3, run 2026-10-31 against stampino at a196226 and arris 0.9.1
(MIT OR Apache-2.0, as Q7's second spike took it; its provenance accepted by the human,
ADR-0007), truck-modeling 0.6.0 as stampino-brep has it. Its plan was approved by the human
in the session. The times are of `--release` builds on the owner's machine, six cases run
at once, with `/usr/bin/time -l`, at a 1-minute load near 10.8 on 10 cores, another
program running beside them: [the second spike](../q8-arris-native/REPORT.md) timed the
same on a quiet machine.

## Summary

**Yes, as geometry; not yet at truck's cost.** Every kind of solid writing's units W1 to W5
build, rebuilt in arris from the same curves and surfaces, is valid to OpenCASCADE, of
truck's volume, with every face where its name says, and the same bytes in two processes;
M1's volute cut from them in arris is the volute Q7's second spike made. What it costs is
arris's own work on faces it did not make: its full check, 136 s a blade and 368 s a scroll,
which its fast check replaces with the same bodies in 0.01 s, and fitting each edge's pcurve
on a fitted face, 6 to 9 s a blade or scroll, where truck builds the solid in 0.002 to
0.012 s.

## How

`q8-arris-write <mode> [fast]` builds each mode's graphs with stampino-brep, and rebuilds
each solid in arris: each vertex and edge once, each curve and surface a NURBS of the same
control points (a plane as arris's plane; truck's revolutions by `NurbsSurface::revolution`
of their curve and axis), each use's pcurve by `pcurve_on`, a face's orientation by the
sign of its loops' area in (u, v), assembled by `Builder::assemble` and built by
`ops::build`, which checks the body at `Level::Full`, or with `fast` by `Builder::finish`
and `check::check` at `Level::Fast`. Each face is named as stampino names it, in the order
arris writes them, checked against its build key. `check.tcl` has OpenCASCADE 7.9.3 read
both files: arris's validity, free boundaries and volume against truck's, and each face by
its name in both, through the labels stampino-brep reads names by: its area and its centre.

## Measured

| Mode | Unit | Solids, faces | Volume, arris | OpenCASCADE | Full check | Pcurves |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| plate | W1 | 1, 42 | 19.914 220 | valid, 19.9142 as truck | 136 s | 8.9 s |
| pattern | W2, W4a | 4, 131 | 3 × 20.637 263, 40.212 386 | valid, 102.124 as truck | 116 to 136 s a blade | 7.4 to 8.6 s a blade |
| polygons | W4b | 3, 30 | 11.25, 15.707 963, 16 964.600 | valid, 16 991.6 as truck | 14 to 26 s | 1.2 s |
| curves | W4c | 2, 18 | 24.127 432, 59.217 626 | valid, 83.3451 as truck | 0.2 s, 86 s | 0.2 s, 1.4 s |
| scroll | W5 | 1, 26 | 86 761.449 | valid, 86 761.4 as truck | 368 s | 7.9 s |
| volute | W6 in arris | 1, 50 | 40 209.391 | valid, 40 209.4 | as scroll | as scroll |

- **Exact.** The ring is π(3² − 2²) = 15.707 963, the hub π(40² · 3 + 10² · 6) = 16 964.600,
  the circle's extrusion π · 1.6² · 3 = 24.127 432 and the torus 2π² · 3 · 1² = 59.217 626,
  each to every printed figure; the volute's cut is Q7's second spike's, 40 209.391 093 157.
- **Valid, closed, and named.** OpenCASCADE reads each of arris's files as valid, with no
  free boundary, and of truck's volume to the six figures `vprops` prints. Every one of the
  247 named faces is in both files; by name, the areas agree to the figures `sprops` prints
  and the centres within 5.5 × 10⁻⁷. With two names swapped in a copy, the check finds a
  centre 1.0 away: it can fail.
- **Reproducible.** Each mode built again in the same process writes the same text, and
  built in another process with the fast check, the same bytes as with the full one.
- **The cost is arris's, on faces it did not make.** `Level::Full`, which `ops::build`
  runs in every build, took 99 % of a blade's or scroll's time; `Level::Fast` gives the
  same bodies in 0.01 s. Fitting the pcurves, a NURBS for each edge on a fitted face, took
  6 to 9 s a blade or scroll; truck built the plate in 0.012 s and the scroll in 0.002 s.
  arris's `mass_properties` on rational surfaces of revolution, measurement alone, took
  tens of seconds. Memory stayed under 125 MB.

## What it leaves open, for the human

1. **Whether to write with arris** (ADR-0030). Built natively, stampino-brep would know
   each fitted face's boundary as its own iso-parameter lines, and could give their
   pcurves exactly instead of fitting them, and analytic surfaces (planes, cylinders, tori)
   instead of rational NURBS; neither was measured here (unverified). The fast check would
   be stampino's choice, and the full one a test's.
2. **Or the difference alone in arris, through STEP** (Q7's second spike): truck writes,
   arris reads its own STEP in 6.3 s a scroll and cuts.
