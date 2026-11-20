# OpenCASCADE's DRAWEXE, as run

What running OpenCASCADE's `DRAWEXE` has shown of its behaviour, past its own `help`. It is
read before `DRAWEXE` is run again, and added to after (PLANNING.md §6). OpenCASCADE is
LGPL-2.1: it is run as a program, and its source and its Tcl resources are never read
(AGENTS.md S1; ADR-0030). Each entry names the version it was seen on and where.

The version run is 7.9.3, Homebrew's bottle for arm64 macOS 27, installed on 2026-10-27
([the writing spike's report](../../spikes/q2-truck-write/REPORT.md), step 3).

## Running a script

- `DRAWEXE -b -f <script>` runs a Tcl script in batch. The script gets no `argv`: a
  value it needs, a file's path, is written into the script, as a first line
  `set file {<path>}` (7.9.3, 2026-10-27, `crates/stampino-brep/tests/occt.rs`).
- `pload ALL` loads every command set, the STEP and XDE commands among them (7.9.3,
  2026-10-27, both Q2 spikes). `pload MODELING OCAF XDE DATAEXCHANGE` is enough for
  reading STEP with its names, triangulating and writing STL; without `OCAF`, `XDumpDF` is
  not there (7.9.3, 2026-10-30, `crates/stampino-brep/src/read.rs`'s review).
- `dlog reset`, `dlog on`, a command, `dlog get` gives as a value what the command
  printed; `trinfo` prints and returns nothing (7.9.3, 2026-10-30, the same review).
- A DRAW shape is a variable of the top level. Inside a `proc` a shape is not seen unless
  named `global` there, and a command given a shape's name there, `nbshapes`, finds no
  shape (7.9.3, 2026-10-27, `spikes/q2-truck-write/check.tcl`; met again in
  `spikes/q2-truck-read/gen.tcl`).

## Writing STEP

- One session's `stepwrite` calls accumulate into one model: each file written holds the
  shapes of every earlier write too, unless `newmodel` is run before it (7.9.3,
  2026-10-27, `spikes/q2-truck-read/gen.tcl`).

## Reading STEP

- `stepread <file> s *` names the shapes it reads `s_1`, `s_2`, … (7.9.3, 2026-10-27,
  both Q2 spikes).
- The reader repairs what it reads: it makes the edges' curves on their surfaces, which
  truck does not write, and turns a face written turned over the right way, with the
  warning "faces incorrectly oriented in the shell, corrected"; `checkshape` then finds the
  shape valid. A turned-over face therefore shows as that warning, not as an invalid shape
  or a changed volume (7.9.3, 2026-10-27, the writing spike's report, step 3).
- Faces' names reach a document only with `param read.stepcaf.subshapes.name 1` set
  before `ReadStep D <file>`; `XDumpDF D` then prints them (7.9.3, 2026-10-27,
  `crates/stampino-brep/tests/occt.rs`). A name holding spaces, `#`, `/` and `−`, the last
  written as an `\X4\` run, is printed whole, the `−` as UTF-8 (7.9.3, 2026-11-20, the same
  test).

- A file it cannot read is reported on standard output, "Could not read file … ,
  abandon", and DRAWEXE still exits with 0: a script's success is read from a line it
  prints last (7.9.3, 2026-10-30, `crates/stampino-brep/src/read.rs`'s plan).
- With `param read.stepcaf.subshapes.name 1`, `ReadStep` gives each named face a label
  under the shape's, `0:1:1:<k>:<j>`, listed by `XDumpDF`; `XGetShape g D <label>` gives
  the face, the same shape as the one `explode` gives (`compare`), and `GetName D <label>`
  its name. A file whose faces have no names has no such labels. Comparing each face with
  each label took 66 s for 6144 faces; taking the faces from the labels, 1.8 s (7.9.3,
  2026-10-30, the same plan).

## Triangulating

- `incmesh <shape> <deflection>` triangulates a shape, in the millimetres it was read into;
  `writestl <face> <file> 1` writes one face's triangles as binary STL, `f32`, each
  triangle the way the face points; joined by their points' bits, the faces of 19 files
  read are closed and oriented, but a sphere's two triangles with two corners at one point
  in `f32` (7.9.3, 2026-10-30, the same plan). Run twice on M1's outer scroll and on a
  loft, the bytes were the same.
- Its cost grows as the deflection shrinks against the shape: a cylinder 6.8 mm across
  its box took 0.95 s and 0.36 GB at 10⁻⁵, 25 s and 8.1 GB at 10⁻⁶, and held 17.6 GB when
  stopped at 100 s at 10⁻⁷; M1's outer scroll, 3 s and 0.12 GB at 1.3 × 10⁻³, and 20.6 GB
  at 100 s at 10⁻⁶ (7.9.3, 2026-10-30, `crates/stampino-brep/src/read.rs`'s review).
- `bounding <shape>` returns its box as six numbers, xmin ymin zmin xmax ymax zmax, a
  little larger than the shape (10⁻⁷ on each side for the cylinder); `trinfo <shape>`
  prints "<n> triangles." among its counts (7.9.3, 2026-10-30, the same review).

## Checking a shape

- There is no `bcopy`: a script calling it stops with "invalid command name" (7.9.3,
  2026-11-02, `crates/stampino-brep/tests/acceptance.rs`).
- `bfuse <result> <a> <b>` fuses two shapes; more are fused one at a time onto the result,
  `bfuse u u <c>`. M1's impeller's 8 solids, read apart from STEP, were fused into one valid
  solid of volume 20 448.5, as arris's fusion of them, in 64 s and 0.52 GB (7.9.3,
  2026-11-02, the fusion's plan; `crates/stampino-brep/tests/acceptance.rs`).
- `explode <shape> So` names a shape's solids `<shape>_1`, `<shape>_2`, …; three blades
  written apart as three `MANIFOLD_SOLID_BREP`s are read as three solids (7.9.3,
  2026-11-02, the fusion's plan).
- `bcut` of arris's fused impeller and OpenCASCADE's `bfuse` of its solids, either way,
  leaves volume 0 (7.9.3, 2026-11-02, the fusion's plan).
- `bcut <result> <a> <b>` cuts `b` from `a`, the shapes read from STEP: a circle's
  extrusion less a box gives a valid solid of the volume by hand, 886.4 (7.9.3,
  2026-10-30, `spikes/q7-truck-boolean/check.tcl`).
- `freebounds <shape> <tolerance>` makes `<shape>_c` and `<shape>_o`, the closed and open
  free boundaries. Where there are none it leaves a null shape, which `nbshapes` reports as
  nothing at all, not as zero wires (7.9.3, 2026-10-27,
  `spikes/q2-truck-write/check.tcl`).
- `vprops <shape> <tolerance>` prints the volume on a line `Mass : <value>` (7.9.3,
  2026-10-27, `crates/stampino-brep/tests/occt.rs`).
- A solid whose faces all point in is read as valid by `checkshape`, and `vprops` prints
  its volume positive: neither shows it turned inside out (7.9.3, 2026-10-28, a cylinder
  swept down by truck, in W4's probe; ADR-0030).
- A face meeting a surface of revolution's axis at a point, written by truck with a point
  for its edge there, is read about 3 × 10⁻⁴ short in area: a disc's third of radius 1,
  1.04688 against π/3, and the volume of a solid with such faces short with it (7.9.3,
  2026-10-28, W4b's probe; ADR-0030). The same disc closed by a plane reads exact.
- A cone's apex written by arris, a vertex where the seam ends, its face's loop through a
  degenerate edge there that the file leaves out, is read exact: the face's area and the
  solid's volume as by hand to the six figures printed, π√5 = 7.02481 for a cone of radius
  1 and height 2 (7.9.3, 2026-11-04, `spikes/apex-arris`; ADR-0030).
- A solid of B-spline faces fitted through points and planes bounded by fitted B-spline
  edges, M1's outer scroll as truck writes it, is read as valid, with no free edge and no
  face reported turned over, its volume the exact one to its print's six figures, 86761.4
  against 86761.45 (7.9.3, 2026-10-29,
  `crates/stampino-brep/tests/occt.rs`).

## Fillets and offsets

- `blend <result> <shape> <radius> <edge> [<radius> <edge> …]` fillets the edges, named
  from `explode <shape> E`; an edge is found by the one nearest a point, `vertex v x y z`,
  `distmini d v <edge>`, `dval d_val` (7.9.3, 2026-11-09, `spikes/q13-smooth/check.tcl`).
- A command that fails may leave the name it would have made holding an earlier shape:
  `catch {unset r}` before, and `isdraw r` after, tell a made shape (7.9.3, 2026-11-09,
  the same).
- `offsetshape` joins the offset faces by arcs by default, so its shell of an L differed
  from a sharp one by 0.0137 in volume; `offsetparameter 1.e-7 c i`, then
  `offsetload <shape> <offset> [<face> …]` and `offsetperform <result>`, joins them sharp
  (7.9.3, 2026-11-09, the same).
- Its offset of a torus or sphere of NURBS faces of revolution, of tests/occt.rs's blade
  and of M1's scroll, made no shape (7.9.3, 2026-11-09, the same).
