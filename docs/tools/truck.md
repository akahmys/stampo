# truck's crates, as run

What running truck's crates has shown of their behaviour, past their documentation. It is
read before a plan relies on them, and added to after (PLANNING.md §6). truck is
Apache-2.0, its source readable (AGENTS.md S1; ADR-0030). Each entry names the crate and
version it was seen on, the date and where.

## Building B-reps

- `Edge::try_new` refuses an edge from a vertex to itself (`SameVertex`): a closed curve or
  a full turn is cut into two edges at least (truck-topology 0.6.0, 2026-10-29,
  `crates/stampino-brep/src/scroll.rs`, a full turn cut at its half).
- A face meeting a surface of revolution's axis at a point is built with a point for its
  edge there, which OpenCASCADE reads short in area ([OpenCASCADE's page](opencascade.md))
  (truck-modeling 0.6.0, 2026-10-28, W4b's probe).

## Triangulating

- `triangulation` of M1's outer scroll, 26 faces fitted through points: at 0.1, 0.74 s and
  98 424 points; at 0.05, 2.5 s and 3.1 GB; at 0.01, 88 s and 15.7 GB, the memory growing
  far faster than the points (truck-meshalgo 0.4.0, 2026-10-29,
  `crates/stampino-brep/tests/write.rs`).

## Reading STEP

- truck-stepio refuses every face with a seam, a cylinder's, a cone's, a torus's, with
  `Two same vertices cannot construct an edge`; reads no unit and no placement; keeps no
  face's name (truck-stepio 0.3.0, 2026-10-27, `spikes/q2-truck-read/REPORT.md`).

## Booleans

- truck-shapeops takes truck-meshalgo with its default features, `vtk` among them, which
  compiles C through `lzma-sys` (truck-shapeops 0.4.0, 2026-10-30, `cargo tree`,
  `spikes/q7-truck-boolean/REPORT.md`).
- `and` of solids with faces fitted through points, against a scroll, a cylinder or a box,
  gives `None` or panics with "This shell is not oriented and closed"; of truck's own
  sweeps it is right. The same difference written twice, in two processes, gives
  different STEP data, and a second difference of the same operands in one process
  panicked (truck-shapeops 0.4.0, 2026-10-30, `spikes/q7-truck-boolean/REPORT.md`).
