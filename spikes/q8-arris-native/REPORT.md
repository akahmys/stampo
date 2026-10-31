# Q8, second spike: built natively, at what cost does arris build stampino-brep's B-reps?

The spike of ROADMAP.md §3, run 2026-10-31 against stampino at 81b8010 and arris 0.9.1
(MIT OR Apache-2.0; its provenance accepted by the human, ADR-0007), truck-modeling 0.6.0
as stampino-brep has it. Its plan was approved by the human in the session. The times are
of `--release` builds on the owner's machine with `/usr/bin/time -l`, each run started only
when the 1-minute load was under 2.5 and the 5-minute under 4.0 on 10 cores, one run at a
time; the load at each start was 1.47 to 2.49 and 3.25 to 3.93.

## Summary

**Yes, at truck's cost, checked fast.** Built as a native writer would build them, every
edge of a fitted face given its exact pcurve, a line in (u, v), in place of a fitted one,
arris builds a blade in 0.006 s and M1's outer scroll in 0.005 s with its fast check, where
truck builds them in 0.018 s and 0.002 s; under the 1 s the plan set, so the plan's
proposal follows: arris writes (ADR-0030, for the human). Its full check is what costs, 108 s
a blade and 287 s a scroll, exact pcurves or not: it is a test's, not each write's.

## How

`q8-arris-native <mode> [fast]` is [Q8's first spike](../q8-arris-write/REPORT.md) with one
change. An edge on a fitted face (a B-spline surface) whose degree and knots are one of the
surface's boundary rows or columns, and whose control points are that row's within 10⁻¹²,
forward or backward on symmetric knots, takes the line in (u, v) along that iso-line, by
the edge's own parameter; any other edge keeps `pcurve_on` and is counted. Each exact
pcurve is checked at 17 points: the surface at its point against the edge's curve. A mode
`blade`, the pattern's curved blade alone, is added. `check.tcl` is the first spike's, with
OpenCASCADE 7.9.3 run as a program.

## Measured

| Mode | Faces | Exact, fitted pcurves | Built, fast check | Pcurves | Full check | truck |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| plate | 42 | 168, 0 | 0.007 s | 0.002 s | | 0.018 s |
| blade | 42 | 168, 0 | 0.006 s | 0.002 s | 107.8 s | 0.018 s |
| pattern | 3 × 42, 5 | 3 × 168, 18 on the hub | 0.005 to 0.006 s a blade, 0.099 s the hub | 0.001 to 0.002 s a blade, 0.097 s the hub | | 0.020 s |
| scroll | 26 | 96, 48 on its end planes | 0.005 s | 0.002 s | 286.7 s | 0.002 s |

- **Exact.** Every edge of a fitted face is one of its surface's boundary iso-lines: 168 a
  blade, 96 the scroll. Each exact pcurve's points on the surface lie within 2.8 × 10⁻¹⁵ of
  its edge's curve. The other edges, 48 on the scroll's end planes and 18 on the hub's
  planes and revolution, are fitted, in 0.1 s at most.
- **The same solids as the first spike.** Every mode, the volute too, reads in OpenCASCADE
  as valid, with no free boundary, of truck's volume to the six figures `vprops` prints;
  every one of the 247 named faces is in both files, the areas the same to the figures
  `sprops` prints and the centres within 5.5 × 10⁻⁷. With two names of the blade swapped,
  the check finds a centre 0.86 away: it can fail. The volute cut in arris from these
  operands has the volume 40 209.391 093 157, Q7's second spike's.
- **Reproducible.** A blade written in two processes is the same bytes, and with the full
  check the same bytes as with the fast one; each mode built again in its process writes the
  same text.
- **Against the first spike, on the same quiet machine.** The first spike, checked fast,
  fitted the plate's pcurves in 6.42 s and the scroll's in 5.74 s; here 0.002 s each. Its
  full check was timed before at a load near 10.8 (136 s a blade, 368 s a scroll); here,
  quiet, 108 s and 287 s.
- **What remains slow is measuring.** `measure::mass_properties`, used here only to report
  the volume, took 15 to 20 s a blade and 6 to 9 s the scroll. Memory stayed under 106 MB.

## What it leaves open, for the human

1. **arris as the writer** (ADR-0030): stampino-brep builds its B-reps in arris, each fitted
   face's edges with their exact pcurves, checked fast in every write and fully in tests,
   and writes STEP with arris, faces named in arris's order.
2. **What it does not show.** Planes were given as arris's planes, but revolutions (the
   hub's cylinder, the ring, the torus) as rational NURBS of truck's profiles, not as
   arris's analytic surfaces, their edges' pcurves fitted; and names are injected into
   arris's STEP text, which has no option to name a face.
