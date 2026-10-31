# arris, as run

What running arris has shown of its behaviour, past its own documentation. It is read before
arris is used again, and added to after (PLANNING.md §6). arris is MIT OR Apache-2.0, its
licence files read before its source (AGENTS.md S1); its own PROVENANCE.md says its
algorithms were studied in OpenCASCADE's source and others' and reimplemented, which the
human accepted (ADR-0007). Each entry names the version it was seen on and where.

## Reading STEP

- `arris::io::step::read` reads the STEP stampino-brep writes with truck: a cylinder as one
  solid of 5 faces, volume 40.212 386 (π · 1.6² · 5 is 40.212 386), and M1's outer scroll,
  its sides fitted through points, as one solid of 26 faces, neither repaired (`Healing`
  empty). The scroll took 6.3 s to read in a release build, and its volume by
  `measure::mass_properties` about 9 s more (0.9.1, 2026-10-31, the plan of
  `spikes/q7-arris`).

## Booleans

- `arris::ops::cut` cuts M1's volute, the outer scroll less the passage, then less the
  room, read from stampino's STEP: one solid of 50 faces in 24.7 s and 5.4 s, valid to
  OpenCASCADE, of the volume its `bcut` gives. Outer scroll and passage share their end
  planes, and are cut as when they do not (0.9.1, 2026-10-31,
  [the spike's report](../../spikes/q7-arris/REPORT.md)).
- A cut's result written by `step::write` is the same bytes in two processes; a cut made
  again in the same model from its operands gives the same solid, so it leaves them as they
  were (0.9.1, 2026-10-31, the same report).
- `cut_many`'s documentation says it takes operands "whose faces lie on planes and
  cylinders", and `cut` calls `cut_many` with one tool; `cut` all the same cut faces fitted
  through points (0.9.1, 2026-10-31, the same report). What `cut_many` does with several
  free-form tools was not run.

## Building a solid

- A solid is built from faces given outright: `Builder::assemble` of vertices, edges with
  their curves, and faces with their surfaces, each use of an edge with its pcurve, then
  `ops::build`, which checks the body at `Level::Full` in every build, or
  `Builder::finish` and `check::check` at the level asked. arris computes no pcurve in the
  builder; `geom::pcurve_on` gives one on any surface, exact where it can and a NURBS fitted
  otherwise (0.9.1, 2026-10-31, [Q8's report](../../spikes/q8-arris-write/REPORT.md)).
- stampino-brep's solids, W1 to W5, rebuilt so from truck's geometry, a revolution as
  `NurbsSurface::revolution`, are valid to OpenCASCADE, of truck's volume and with every
  face where its name says. `Level::Full` took 136 s for a blade of 42 fitted faces and
  368 s for M1's outer scroll; `Level::Fast`, 0.01 s, and the same bodies, byte for byte
  in STEP. Fitting the pcurves on fitted faces took about 8 s a blade or scroll, and
  `measure::mass_properties` on rational surfaces of revolution tens of seconds (0.9.1,
  2026-10-31, the same report).
- Given each edge of a fitted face its exact pcurve, a `Curve2::Line` along the surface's
  boundary iso-line by the edge's own parameter, in place of `pcurve_on`'s fit, arris
  builds a blade in 0.006 s and M1's outer scroll in 0.005 s with `Level::Fast`, valid to
  OpenCASCADE as before; `Level::Full` still took 108 s and 287 s, timed on a quiet machine
  (0.9.1, 2026-10-31, [Q8's second report](../../spikes/q8-arris-native/REPORT.md)).
- `step::write` names every face `''` and has no option to name one; it writes a model's
  bodies in order and each body's faces in `Model::faces`' order, which is the order of the
  faces given to `assemble` (0.9.1, 2026-10-31, the same report).
