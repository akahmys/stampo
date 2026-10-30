# Q7: can truck-shapeops build M1's volute, a scroll less a scroll and a cylinder?

The spike of ROADMAP.md §3, run 2026-10-30 against stampino at 97c992b and truck-shapeops
0.4.0 (Apache-2.0, published 2024-09-20; its licence checked on crates.io and in its
manifest before it was read, AGENTS.md S1), with truck-modeling 0.6.0 and truck-topology
0.6.0 as stampino-brep has them. Its plan was approved by the human in the session. The
times are of `--release` builds on the owner's machine, with `/usr/bin/time -l`.

## Summary

**No, not as released.** truck-shapeops makes no difference of M1's volute: the outer
scroll less the passage gives `None` at every tolerance tried, the outer scroll less the
room panics inside it, and the outer scroll less a box of six planes gives `None`. The same
box cut from an extrusion of a circle, faces truck's own sweeps, is right, and OpenCASCADE
agrees. Two faults besides make it unfit as it stands: the same difference written twice,
in two processes, gives different STEP data; and the second difference of the same operands
in one process panicked.

## The dependency

truck-shapeops takes truck-meshalgo with its default features, `vtk` among them, which
brings `lzma-sys` and compiles C through `cc` (measured, `cargo tree`), against ADR-0005.
The spike patches a copy (`vendor/truck-shapeops-0.4.0`, truck's LICENSE added from its
repository, the crate shipping none): its manifest alone changed, truck-meshalgo with
`tessellation` and `analyzers`, and its own default `step-test` off. With the copy, no C
crate is in the tree, and `cargo deny check` under stampino's `deny.toml` finds advisories,
bans, licences and sources ok. Its `#![cfg_attr(not(debug_assertions), deny(warnings))]`
stops a release build as a path dependency on an unused enum; the spike builds with
`RUSTFLAGS="--cap-lints warn"`.

## Measured

`q7-truck-boolean <mode> <wall> <room> <tolerance>`, the wall 3 and the room 46 as M1 has
them.

| Mode | What | Tolerance | Result | Time | Memory |
| :--- | :--- | :--- | :--- | :--- | :--- |
| volute | outer scroll less passage | 0.2 | `None` | 16.4 s | 81 MB |
| volute | outer scroll less passage | 0.1 | `None` | 23.7 s | 99 MB |
| volute | outer scroll less passage | 0.05 | `None` | 139 s | 355 MB |
| overhang | the passage turned 0.01 rad past both ends, no faces in one plane | 0.2 | `None` | 18.2 s | 81 MB |
| room | outer scroll less the room, a cylinder | 0.2 | panic: "This shell is not oriented and closed", in `and` | 2.1 s | 48 MB |
| box | outer scroll less a box across its far side, planes alone | 0.2 | `None`, 5 runs of 5 | 1.9 s | 49 MB |
| control | a circle's extrusion, radius 8, less the same box | 0.2, 0.05 | one closed shell of 9 faces, 40 runs of 40 at each | 0.02 s | 15 MB |

- **The control is right.** OpenCASCADE 7.9.3 (`check.tcl`) reads truck-shapeops' result
  as valid, volume 886.4, and its own `bcut` of the same operands, read, gives a valid
  shape of 886.4; by hand, π·8²·7 less the slot 7·∫₋₅⁵ √(64 − y²) dy, 886.40. Its
  triangulation at 0.1 is closed and oriented, 878.49, under as an inscribed one is.
- **Not the coplanar ends.** The outer scroll and the passage share their end planes; with
  the passage turned past them the difference still fails, so that is not the cause.
- **The scroll's faces.** What fails in every case and not in the control is the scroll:
  B-spline faces fitted through points, edges fitted with them, planes at its ends. Why
  truck-shapeops fails on them was not found; finding it means reading and debugging its
  2 900 lines (its intersection curves, `loops_store`, `divide_face`).
- **Not reproducible.** The control written twice, in two processes, gives STEP data that
  differ in 380 lines (`cmp` of the data sections); ADR-0014 requires the same bytes.
- **Operands not reusable.** With a name given, the binary makes the difference a second
  time from the same operands; for the control that second call panicked as the room case
  does. The hypothesis, not verified: `and` changes the operands' shared edges in place.

The checks the plan named against the volute itself (OpenCASCADE's `bcut` of the volute,
`checkshape` of its STEP, |φ| on its faces, the variations of wall and room) have nothing
to run on: no volute was made.

## What it leaves open, for the human

1. Find why truck-shapeops fails on fitted faces, a debugging spike of its own with no
   bound known, and then mend in-place changes and its order in a copy kept by stampino.
2. Another permissively licensed Boolean kernel: none looked up yet.
3. No general Boolean for M1: the passage's walls written directly, one solid whose profile
   is the outer polygon with the passage's as a hole, both swept by the same laws; the room
   still needs a cut of a scroll by a cylinder.
