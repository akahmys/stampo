# The cone's apex: does arris write a revolution leaving the axis at a point?

The spike of ROADMAP.md §1 (Next, small spikes), run 2026-11-04 against stampino at
c3c7d95 and arris 0.9.1 (MIT OR Apache-2.0, ADR-0007), its default feature `serde` left out
as the workspace has it. Its plan was approved by the human in the session. OpenCASCADE
7.9.3 was run as a program, DRAWEXE, its source never read (AGENTS.md S1).

## Summary

**Yes.** Each polygon leaving the z axis by an edge not perpendicular to it, which
stampino-brep refuses (`ProfileProblem::Apex`, ADR-0030, decision 1 of 2026-10-28), is
turned by `arris::ops::revolve` as `revolution.rs` turns a polygon, passes arris's check at
`Level::Full`, and is written; OpenCASCADE reads each file as one valid solid with no free
boundary and no face turned, its volume and every face's area, the apex's face's among
them, as computed by hand to the six figures `vprops` and `sprops` print. The deficit
OpenCASCADE showed for truck's apex, a face 3 × 10⁻⁴ short in area
(docs/tools/opencascade.md), is not there. At the limit of faces, 2¹⁶, the apex costs
nothing more: case d, a quarter circle of 65 535 edges up to its apex, was turned in 1.11 s
and checked fast, as its control e, the same polygon flat at the top as stampino-brep
builds today, in 1.16 s; each took 141 s and 0.82 GB in all, 107 s of it the full check,
which stampino-brep runs in tests only (ADR-0030).

## How

`apex-arris <case> [n]` winds the case's polygon clockwise in (ρ, z), as stampino-brep
winds it, sketches it on the xz plane as `revolution.rs` does, and turns it a full turn by
`arris::ops::revolve(&mut m, &sketch, Axis::z_at(origin), TAU, &Control::NONE)`. It then
checks the body at `Level::Fast` and `Level::Full`, takes its volume by
`arris::ops::measure::mass_properties`, and writes `target/step/<case>.stp` by
`arris::io::step::write`. `check.tcl` reads each file with `stepread` and prints
`checkshape`, the shape's type, `freebounds` at 10⁻⁴, `vprops` and each face's `sprops`.

| Case | Polygon in (ρ, z) | Apex | Exact volume |
| :--- | :--- | :--- | :--- |
| a | (0,0) (1,0) (0,2) | one, up | 2π/3 = 2.094 395 102 |
| b | (0,−1) (1,0) (0,1) | two | 2π/3 = 2.094 395 102 |
| c | (0,0) (1,1) (1,2) (0,2) | one, down, under a cylinder | 4π/3 = 4.188 790 205 |
| d | (0,0), a quarter circle's `n` points from (1,0), (0,1) | one, up | the frusta's sum, by Pappus |
| e | d's, its last point's height on the axis in place of (0,1) | none: the control | the same sum |

## Measured

By arris (release build):

| Case | Faces | Full check | Volume off the exact |
| :--- | ---: | :--- | ---: |
| a | 2 | ok, 0.001 s | 0 |
| b | 2 | ok, 0.000 s | 1.3 × 10⁻¹⁵ |
| c | 3 | ok, 0.001 s | 0 |
| d, n = 1000 | 1001 | ok, 0.077 s | 4.0 × 10⁻¹⁵ |
| d, n = 65 535 | 65 536 | ok, 107.4 s | 4.0 × 10⁻¹⁵ |
| e, n = 65 535 | 65 536 | ok, 107.5 s | 2.7 × 10⁻¹⁴ |

At the limit, by `scripts/audit/timed.py` on a quiet machine (loads at the start 2.36 and
2.37 over 1 minute, 2.28 and 2.32 over 5): d revolved in 1.109 s, 141.4 s and 0.82 GB in
all; e revolved in 1.162 s, 142.3 s and 0.83 GB in all.

By OpenCASCADE, every file: "This shape seems to be valid", a `SOLID`, no closed or open
free boundary, and no "faces incorrectly oriented" warning.

| Case | Volume read | Faces' areas read | Exact areas |
| :--- | ---: | :--- | :--- |
| a | 2.0944 | 3.14159, 7.02481 | π, π√5 = 7.024 815 |
| b | 2.0944 | 4.44288, 4.44288 | π√2 = 4.442 883 each |
| c | 4.18879 | 4.44288, 6.28319, 3.14159 | π√2, 2π, π |
| d, n = 1000 | 2.09439 | the apex's 7.75157 × 10⁻⁶ | 7.751 565 × 10⁻⁶ |
| d, n = 65 535 | 2.0944 | not read | |

The limit's file was read in 28 s holding 2.86 GB, by DRAWEXE.

arris writes the apex as a vertex: case a's file holds one `CONICAL_SURFACE`, two
`VERTEX_POINT`, two `EDGE_CURVE` (the rim's circle and the seam) and one `SEAM_CURVE`,
the seam ending at the apex, with no edge of zero length there.

## Not measured

- A curve's revolution meeting the axis: stampino-brep's NURBS faces for a curve are always
  clear of it (`revolution.rs`), and the refusal measured here is a polygon's alone.
- A polygon meeting the axis at a lone vertex, or along more than one run of edges
  (`ProfileProblem::Touch`): a different shape, not this spike's question.
- Faces' names, which stampino-brep adds to arris's text, are not involved.
