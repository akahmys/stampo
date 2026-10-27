# Q2, writing: can truck hold a thickened blade as a B-rep and write it as STEP?

The spike of ROADMAP.md M2, time-boxed to about two weeks from 2026-10-27, against
stampino at da2f127 and truck's released crates: truck-modeling 0.6.0, truck-stepio 0.3.0,
truck-meshalgo 0.4.0 without `vtk`, ruststep 0.4.0, all published 2024-09-20, Apache-2.0
(checked on crates.io and in the repository's LICENSE before any was read, AGENTS.md S1).
**In progress**: step 1 of the plan's four.

## What truck has, read in its released sources

- Surfaces: `Plane`, `BSplineSurface`, `NurbsSurface`, `RevolutedCurve`; faces bounded by
  wires of `Line`, B-spline or NURBS curves; `builder::homotopy` and `try_wire_homotopy`
  for ruled surfaces, `rsweep` for revolutions.
- No interpolation or approximation through points: the spike fits its own cubic
  B-splines (`src/fit.rs`, the global interpolation of Piegl and Tiller, §9.2.1).
- STEP out: `CompleteStepDisplay::new(StepModel::from(&solid.compress()), header)`, its
  unit fixed at the millimetre and its uncertainty 10⁻⁶ mm; every face written
  `FACE_SURFACE('')`, its name empty, `CompressedFace` holding none. Its crate says that
  shapes made by set operations cannot be written yet.
- STEP in: `Table::to_compressed_shell`, behind the default feature `in`.
- Dependencies: truck-meshalgo's default `vtk` brings `lzma-sys`, which compiles C
  (ADR-0005); without it no crate builds C. On macOS chrono, through truck-stepio, brings
  `core-foundation-sys`, a system library linked (ADR-0005's exception, open).

## Step 1: the blade's sides

`cargo run --release` (2026-10-27). The blade of stampino's tests: the ruled surface
between θ = k·m′ on discs at z = 0 and 3, ρ from 1.5 to 6, thickened by τ. Its zero set's
sides are four patches, across a and along t: the sheets S ± (τ(t)/2)·n, n = S_s × S_t
made a unit, and the half-tubes about its edges s = 0 and 1; a point S + (τ/2)·n has S as
its nearest point, so it lies where φ = d − τ(t*)/2 is zero. Each patch is fitted through
na × nt of those points, bicubic, its boundaries the curves through its boundary points,
so that neighbours share their edges. The ends t = 0 and 1 are left open. |φ| is
stampino's field (`Ruled::nearest`, `law::value`) at the middles between fitted points.

| shape | na × nt | max \|φ\| | shell | STEP bytes | faces read back | time |
| :--- | :--- | ---: | :--- | ---: | ---: | ---: |
| plate, k = 0, τ = 1 | 5 × 9 | 4.30 × 10⁻³ | oriented | 27 807 | 4 | 0.02 s |
| plate | 9 × 17 | 2.95 × 10⁻⁴ | oriented | 73 159 | 4 | 0.06 s |
| plate | 17 × 33 | 1.91 × 10⁻⁵ | oriented | 239 991 | 4 | 0.63 s |
| blade, k = 0.7, τ 0.4 to 1.2 | 5 × 9 | 5.31 × 10⁻³ | oriented | 29 341 | 4 | 0.08 s |
| blade | 9 × 17 | 3.68 × 10⁻⁴ | oriented | 75 782 | 4 | 0.08 s |
| blade | 17 × 33 | 2.40 × 10⁻⁵ | oriented | 245 008 | 4 | 0.69 s |

The deviation falls about fifteenfold as the points double, the fourth order of cubic
interpolation; at 5 × 9 it passes a tolerance of 10⁻³ mm, so the measure catches a fit too
coarse. The shell is oriented and, its ends open, not closed. Written and parsed back by
ruststep and truck's reader, it is one shell of four faces. That reader is truck's own, so
not an independent check (TESTING.md T8): the plan's independent reader is to come.

## Still to measure

1. The ends: caps rounding t = 0 and 1 by τ/2, closing the shell into a solid; the solid's
   triangulation closed and oriented by the spike's own check, and failing it with a face
   left out.
2. An independent reader, OpenCASCADE or FreeCAD run as a program (the owner's approval of
   the installation first), and whether names put into `FACE_SURFACE('')` survive it.
3. An impeller: seven blades and a hub, joined by truck-shapeops or written as solids
   apart; size and time.
4. The dependency tree under the features chosen.
