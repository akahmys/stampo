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
