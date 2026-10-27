# Q2, writing: can truck hold a thickened blade as a B-rep and write it as STEP?

The spike of ROADMAP.md M2, time-boxed to about two weeks from 2026-10-27, against
stampino at da2f127 and truck's released crates: truck-modeling 0.6.0, truck-stepio 0.3.0,
truck-meshalgo 0.4.0 without `vtk`, ruststep 0.4.0, all published 2024-09-20, Apache-2.0
(checked on crates.io and in the repository's LICENSE before any was read, AGENTS.md S1).
**Measured**: the plan's five steps, summed up below; Q2's ADR waits for the reading
spike (ADR-0018: reading goes where writing goes).

## Summary

truck can hold a thickened blade as a B-rep and write it as STEP that an independent
reader takes as valid; what it takes besides truck is listed after.

- **Geometry.** A blade is 42 bicubic patches through points of its zero set, within
  3.3 × 10⁻⁶ of it at 33 × 65 points, falling about sixteenfold as the points double (steps
  1 and 2). No patch may have a flat corner: one did, and its triangulation folded.
- **The solid.** truck's shell is closed and its solid valid; its triangulation at 0.01 is
  closed and outward, by a count that fails with a face left out or turned over (step 2).
- **STEP.** OpenCASCADE 7.9.3 reads the plate and the blade as valid solids of 42 faces, the
  plate's volume 19.9142 against the known 19.914 085, and finds a missing face and a face
  turned over (step 3). An impeller, seven blades and a hub, is written as eight solids
  apart in 3.4 MB in 0.75 s; the reader fuses them into one valid solid (step 4).
- **Time and memory.** A blade fits and writes in under a second and 0.3 GB; truck's
  triangulation at 10⁻³ takes about 6.5 GB (step 2), which reading's triangulation would
  meet.

What it takes besides truck, each found by measurement:

| | what | the cost |
| :--- | :--- | :--- |
| 1 | a fit through points: truck has none | the spike's own, 111 lines (`fit.rs`, Piegl and Tiller §9.2.1) |
| 2 | face names: truck writes `FACE_SURFACE('')` | written into the STEP text after truck; OpenCASCADE keeps all 42 |
| 3 | a header truck writes wrong: `FILE_NAME`'s author and organization as lists of lists | flagged by the reader on every file, harmless; mended in the text, or left |
| 4 | no curve of an edge on its surface | the reader must repair on reading; OpenCASCADE does by default |
| 5 | a union of parts: truck-shapeops brings back C through `vtk` | not measured; parts written apart, joined by the user's CAD |
| 6 | two unmaintained crates under truck's base, `cgmath` and `proc-macro-error` | an exception in `deny.toml`'s advisories, a rule change (ADR-0005) |
| 7 | CoreFoundation linked on macOS, through chrono, for the header's date | ADR-0005's exception, open |
| 8 | the millimetre fixed, an uncertainty of 10⁻⁶ mm | a graph in another unit converted before writing (ADR-0019) |
| 9 | 45 crates added to stampino's 35 | no C compiled |
| 10 | truck's last release, 2024-09-20 (crates.io, 2026-10-27); its repository's last commit 2026-10-26 | a fix in truck waits for a release, or is worked round |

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
- STEP in: `Table::to_compressed_shell`, behind the default feature `in`; the shell is
  rebuilt by `truck_topology::Shell::extract`, truck-topology 0.6.0 named directly since
  truck-modeling re-exports only its aliases.
- Solids: `Solid::try_new` refuses a shell not closed, not connected or not manifold.
  Triangulation: `MeshableShape::triangulation(tol)` then `to_polygon`, its faces' meshes
  apart until `put_together_same_attrs` joins their equal points; its triangle count
  follows `tol`, not the surfaces' control points.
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

Step 1 was measured at 0b3ef64; step 2 below divides the same sides more finely.

## Step 2: the ends, and the solid

`cargo run --release` (2026-10-27). Beyond t = 0 and 1 the nearest point of the surface
is on its end ruling, or at a corner, so the zero set's ends are a half-cylinder of radius
τ/2 about each end ruling and a quarter sphere about each corner. The solid is 42 patches,
each four-sided and bicubic (quadratic at three points a side): the two sheets; the tubes
and the half-cylinders each in quarters; and each corner's quarter sphere as its two
octants, each three quadrilaterals about its middle, the Coons patch of four great arcs
made a unit. Neighbours share their edges, found by their points, so that both are fitted
through the same points; each face is turned outward by φ's gradient at its middle. The
triangulation is checked by the spike's own count (`holes`): every directed edge of its
triangles has its reverse, none comes twice, none runs from a point to itself; and its
volume Σ a·(b × c)/6 is positive.

| shape | na × nt | max \|φ\| | shell | mesh at 0.01: triangles, holes, volume | STEP bytes | read back | time |
| :--- | :--- | ---: | :--- | :--- | ---: | :--- | ---: |
| plate | 9 × 17 | 7.30 × 10⁻⁴ | closed | 4 496, none, 19.830 396 | 182 171 | 42 faces, closed, same | 0.15 s |
| plate | 17 × 33 | 4.61 × 10⁻⁵ | closed | 4 496, none, 19.833 574 | 467 155 | 42 faces, closed, same | 0.45 s |
| plate | 33 × 65 | 2.74 × 10⁻⁶ | closed | 4 496, none, 19.833 527 | 1 470 474 | 42 faces, closed, same | 1.57 s |
| blade | 9 × 17 | 8.77 × 10⁻⁴ | closed | 5 126, none, 20.589 071 | 187 175 | 42 faces, closed, same | 0.26 s |
| blade | 17 × 33 | 5.53 × 10⁻⁵ | closed | 5 126, none, 20.593 293 | 474 333 | 42 faces, closed, same | 0.35 s |
| blade | 33 × 65 | 3.29 × 10⁻⁶ | closed | 5 126, none, 20.593 243 | 1 487 041 | 42 faces, closed, same | 1.41 s |

"Same" is the read-back shell's triangulation finding the same holes and volume. The
deviation falls about sixteenfold as the points double. The plate's volume is known:
4.5 × 3 × 1, the tubes' and half-cylinders' πr² over 7.5, and a sphere, 13.5 + 7.5π/4 + π/6
= 19.914 085. Its mesh at 0.01 holds 0.40 % less, its chords inside the arcs; at 10⁻³,
61 056 triangles with no holes, 19.909 322, 0.024 % less. The blade at 10⁻³: 70 082
triangles, no holes, 20.631 069. Triangulating at 10⁻³ took truck about 6.5 GB, on the
plate at 17 × 33 0.14 to 6.76 GB resident (61 650 triangles), whatever the fit's points,
measured with temporary marks reading `ps` (2026-10-27); 10⁻⁴ ran ten minutes without
ending and was stopped. So the run triangulates at 0.01 only since step 4, and the
volume on the surfaces themselves is step 3's. truck's own mesh analyser says closed whenever the count
finds no holes.

The check fails as it should, at 17 × 33: with the first face left out, 28 directed edges
on the plate and 30 on the blade have no reverse, and `Solid::try_new` refuses the shell
(`NotClosedShell`); with the first face turned over, as many have no reverse and as many
come twice, and the shell is `Regular`, not closed.

A first build of the ends, fourteen patches with each corner's quarter sphere one
four-sided patch with two flat (180°) corners, was closed as a shell but not as a mesh at
17 × 33: one triangle in each corner at t = 1 came out inward, 12 directed edges
unpaired, and truck's analyser said `Regular`. A flat corner leaves the patch's Jacobian
zero there, and its deviation fell slowest, 3.1 × 10⁻⁴ at 9 × 9 points. No patch has a
flat corner now. `SPIKE_DEBUG=1` prints each patch's deviation and how many of its own
triangles face outward: all, in every run above.

## Step 3: an independent reader

OpenCASCADE 7.9.3, LGPL-2.1, Homebrew's bottle for arm64 macOS 27, installed with the
owner's approval on 2026-10-27 (with tbb, hwloc, fontconfig and freetype, 166 MB as Homebrew counts them), its
`DRAWEXE` run as a program and its source never read (AGENTS.md S1); its commands taken
from its own `help`. `cargo run --release` writes the STEP files to `target/step/`, and
`DRAWEXE -b -f check.tcl` reads each (2026-10-27):

| file | checkshape | faces, shells, solids | free wires | volume | reader's warnings |
| :--- | :--- | :--- | ---: | ---: | :--- |
| plate 9 × 17 | valid | 42, 1, 1 | 0 | 19.9085 | none |
| plate 17 × 33 | valid | 42, 1, 1 | 0 | 19.9142 | none |
| plate 33 × 65 | valid | 42, 1, 1 | 0 | 19.9141 | none |
| blade 9 × 17 | valid | 42, 1, 1 | 0 | 20.632 | none |
| blade 17 × 33 | valid | 42, 1, 1 | 0 | 20.6373 | none |
| blade 33 × 65 | valid | 42, 1, 1 | 0 | 20.6371 | none |
| plate 17 × 33, a face left out | valid | 41, 1, **0** | **1** | 17.6093 | none |
| plate 17 × 33, a face turned over | valid | 42, 1, 1 | 0 | 19.9142 | **faces incorrectly oriented in the shell, corrected** |
| blade 17 × 33, a face left out | valid | 41, 1, **0** | **1** | 22.4698 | none |
| blade 17 × 33, a face turned over | valid | 42, 1, 1 | 0 | 20.6373 | **faces incorrectly oriented in the shell, corrected** |

The volume is `vprops` on the B-rep's own surfaces, its relative error about 10⁻⁹: the
plate's, 19.9142, meets the known 19.914 085 where truck's mesh at 10⁻³ fell 0.024 % short.
The two broken files are written as solids unchecked (`Solid::new_unchecked`) for the
reader to find: it makes no solid of the open shell, whose missing face leaves one wire of
free edges, and turns the face back with a warning.

- The reader repairs what it reads, by default (`FromSTEP.exec.op` = `FixShape`), and
  needs the repair: truck writes no edge's curve on its surface, and read with the repair
  off (`None`) every face is `BRepCheck_NoCurveOnSurface` and unorientable, the volume 0.
  So a fault it can correct shows as a transfer warning (`tpstat c`), not as an invalid
  shape, and `check.tcl` reports the warnings.
- Every file draws `Unresolved Reference : Fails Count : 2`: truck's header writes
  `FILE_NAME`'s author and organization as `((''))`, a list of lists of strings, where the
  schema has a list of strings (`data c`: "Parameter n0.1 (author) not a quoted String").
  No entity of the data section is unresolved.
- Names survive: with each `FACE_SURFACE('')` given a name `face k` in the STEP text
  (`named`), the reader with `read.stepcaf.subshapes.name` on holds 42 distinct face names
  in its document; the faces under the first three labels have the areas of the two sheets
  and a tube's quarter, on the plate 13.5, 13.5 and 1.767 16 (π · 0.5 · 4.5/4 = 1.767 146),
  so the names are on the faces written in that order. truck itself writes no name.

## Step 4: an impeller, as solids apart

`cargo run --release` (2026-10-27): the blade at 17 × 33 turned by `builder::rotated` to
seven places 2π/7 apart, and a hub, the cylinder of radius 1.6 from z = −1 to 4 made by
`rsweep`, `try_attach_plane` and `tsweep`, which the blades' roots (from ρ = 1.3) enter.
truck-stepio's `StepModels` writes the eight solids apart in one file.

| | solids | triangulation at 0.01 | STEP bytes | read back by truck | time | resident at most |
| :--- | ---: | :--- | ---: | :--- | ---: | ---: |
| impeller | 8 | each closed; blades 20.5933, hub 40.0952 | 3 425 179 | 8 shells | 0.75 s, 0.27 s of it fitting the blade | 0.27 GB, the whole run |

`DRAWEXE -b -f check.tcl` reads it as one compound of 8 valid solids, 299 faces, volume
184.673: seven blades' 20.6373 and the hub's π · 1.6² · 5 = 40.2124, 184.6735. Fused by the
reader (`bfuse`, the hub and each blade in turn, 13 s, 0.15 GB), it is one valid solid of
208 faces, volume 182.046, the roots inside the hub, 0.375 a blade, counted once.

So truck writes an impeller whose parts overlap, which a CAD reading it can join; a file
of one solid needs the union made before writing. truck's union is truck-shapeops 0.4.0
(Apache-2.0, 2024-09-20), not measured: it asks truck-meshalgo with its default features,
so `vtk` and `lzma-sys`, which compiles C (ADR-0005), return with it (crates.io's
dependency list, 2026-10-27); and truck-stepio's crate says such shapes cannot be written
yet.

## Step 5: the dependency tree

On aarch64-apple-darwin, normal and build edges (`cargo tree -e normal,build --target
aarch64-apple-darwin`, 2026-10-27), against stampino's own tree, `cargo tree -p stampino`,
35 crates with stampino and stampino-param:

| tree | crates | new to stampino | C compiled | system library linked | cargo deny, the project's deny.toml |
| :--- | ---: | ---: | :--- | :--- | :--- |
| the spike: truck-modeling, truck-stepio, truck-meshalgo without `vtk`, ruststep, truck-topology | 106 | 71 | none | `core-foundation-sys` | licences, bans, sources pass; advisories fail |
| a writer alone: truck-modeling, truck-stepio without its default `in` (a scratch crate, not kept) | 62 | 45 | none | `core-foundation-sys` | licences pass; advisories fail |

No crate in either has a `cc`, `cmake`, `pkg-config` or `bindgen` build dependency or a
`links` naming a native library (`cargo metadata`; rayon-core's `links` only keeps it
unique). `core-foundation-sys` comes through chrono and iana-time-zone, from truck-stepio,
which dates the file's header; it links macOS's CoreFoundation (ADR-0005's exception,
open). On x86_64-unknown-linux-gnu the spike's tree has 70 crates new to stampino.

The advisories that fail are two crates no longer maintained, both under truck's base:
`cgmath` 0.18.0 (RUSTSEC-2026-0196), truck-base's vectors and matrices through
matext4cgmath, and `proc-macro-error` 1.0.4 (RUSTSEC-2024-0370), through truck-derivers
and ruststep-derive. Neither is a vulnerability; the project's policy fails the audit on
either, so adding truck would need an exception in deny.toml, a rule change (ADR-0005).
cargo deny also warns of five crates in two versions: syn, thiserror, thiserror-impl,
itertools and hashbrown.

The writer alone builds from clean in 14 s on this machine (`cargo build --release`,
36 s of CPU).
