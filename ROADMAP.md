# Roadmap

Where the work is, what is next, and what is still open. Rules are in the phase documents;
the design is in [ARCHITECTURE.md](ARCHITECTURE.md).

## 1. Status

Overwritten at the end of every unit of work (PLANNING.md §1), but for the two
retrospective entries, which grow until a retrospective empties them (PLANNING.md §7).
History is in git.

- **Done**: TPMS's Hermite data, the last of its three units (ADR-0020 and ADR-0033,
  amended): evaluation keeps each sheet's mesh where Hermite data is asked for, the field
  at any point takes the larger of the solid and that mesh's distance less T/2, bit for bit
  the grid's; a sheet's faces are `side +` and `side −`; its normal is the sheet's gradient
  as defined, the direction to the crossing from the surface's nearest point, found from
  the mesh's; the mesh's search uses cubes of half the reach, the same bytes and up to five
  times as fast; `EvalError::NoHermite` is removed. The plan's normal, the surface's at the
  mesh's nearest point within 0.01 rad, was measured against the wrong point and erred by
  up to 0.0655 rad; the human chose the nearest point's direction, within 4.5 × 10⁻⁸ rad of
  the surface's where the line back along it meets the surface. Five breaks each fail their
  test (`break_once.py`). The TPMS tests take 6.27 s and 68 MB, the field at a point's 6.52 s
  and 46 MB, in the dev profile (`scripts/audit/timed.py`, load 2.45 and 2.48 at the start,
  2026-11-07).
  Before it, the representability type, the second of TPMS's three units (ADR-0013,
  amended): `Node::has_brep`, false for a TPMS; `Graph::representation(root)` gives a
  `Brepable` or an `SdfOnly` naming the SDF-only node the root reaches; `stampino_brep::brep`
  takes a `Brepable`, and an `SdfOnly` passed to it does not compile, a `compile_fail`
  doctest beside its compiling twin. Four breaks each fail their test; the fourth, `brep`
  taking either, was run by hand in a copy, `break_once.py` not finding a `compile_fail`
  doctest's report, whose heading lacks the ` - compile fail` its FAILED line has. rustc
  1.98.1 does not check a `compile_fail` doctest's error code (E0599 written for E0308
  passed, 2026-11-07). The four tests take 0.45 s and 2.5 MB, the doctests 0.97 s and 158 MB,
  in the dev profile (`scripts/audit/timed.py`, load 2.42 at the start, 2026-11-07).
  Before it, TPMS sheets cut by a solid, the first of three units (ADR-0033, amended): a
  node `Tpms` (the gyroid, Schwarz P, the diamond), its sheet the distance to the
  `surface_nets` mesh of g = f(kp)/(k√3) less T/2, every region of the solid's box grown
  by the band, T/2 and a leaf a leaf of g, max with the solid; Hermite data refused
  (`EvalError::NoHermite`), `stampino-brep` refusing it at run time. In a cube of 10 mm at
  0.5 mm, against the distance to the analytic surface by projection, the walls of the
  three at 1 mm, Schwarz P at 2 mm and at 4 mm of period 20 mm, and their values in the
  band, lie within 0.06 mm; seven breaks each fail their test (`break_once.py`). The plan
  had the margin's removal fail on a wall at period 10 mm; no value there changes without
  it, up to 8 mm thick, so the case of period 20 mm, which it fails, was added. Its three
  tests take 7.64 s and 33 MB in the dev profile (`scripts/audit/timed.py`, load 1.62 at
  the start, 2026-11-07).
  Before it, Q10's spike (`spikes/q10-tpms`): the gyroid, Schwarz P and the diamond, sheets
  of 1 and 2 mm at a period of 10 mm and a voxel of 0.5 mm, made three ways against meshes
  at a quarter of the voxel. Only the distance to the mid-surface's mesh less T/2 gives the
  wall its thickness, half of it within 0.463 to 0.543 mm of 0.500 at T = 1; the field
  scaled by k√3 makes walls up to 2.076 mm at T = 2, and its values lie up to 1.754 voxels
  from the distance; redistancing it corrects the values, not the walls. The human chose
  the mid-surface's distance (ADR-0033), and Q10 leaves §3. `sheets` takes 44.06 s in the release profile
  (`scripts/audit/timed.py`, load 1.84 at the start, 2026-11-07).
  Before it, the twentieth retrospective (PLANNING.md §7): a spike keeps its output as
  `OUTPUT.txt`, and `reports.py` fails a decimal number its report writes that the output
  does not print; a test asserts the property of its fixture a break relies on (ADR-0023,
  amended); `timed.py` fails a `cargo` run that compiles (ADR-0004, amended). Refactoring:
  the leaf's edge, the conversion to `f32` and a region's origin, written twice in
  `raster.rs` and `offset.rs`, are `layers.rs`'s.
  Before it, offsets, closings and openings of an SDF (ADR-0032, amended): `offset`,
  `closing` and `opening`, functions on an `Sdf`, not nodes. A cylinder offset by ±1, ±4 and
  −8 voxels equals its closed form less r within 9·10⁻⁸ mm in the input's band and 0.243 mm
  past it, at 0.5 mm; closed it is itself and opened the shrunk cylinder less r, within
  0.250 mm; a closing fills a gap of 1.0 and an opening removes a fin 0.6 thick. Ten breaks
  each fail their test (`break_once.py`). The second offset of a closing or an opening takes
  every value from the first's mesh: φ − r is not the distance where surfaces join. Its six
  tests take 4.71 s and 45 MB in the dev profile (`scripts/audit/timed.py`, load 1.14,
  2026-11-06).
  Before it, manufacturability rewritten as measuring the shape's geometry (ADR-0011,
  amended): the rules and thresholds of each making process, and judging whether a shape can
  be made, are the user's (ARCHITECTURE.md §1); `thin_walls`, taking its thickness from the
  user, is such a measurement as it is; casting constraints became candidate measurements
  (§2). ADR-0013's type is named "SDF only: no B-rep, no STEP" (ADR-0013, amended), before
  TPMS makes its flag. Documents only.
  Before it, Q3's spike (`spikes/q3-redistance`, ADR-0032): five shapes evaluated by
  stampino, offset by ±0.5 to 8 voxels and closed, against a mesh of each at a quarter of
  the voxel. φ in the band gives an offset of up to 2 voxels within 0.617; first-order fast
  sweeping is worse there and off by up to 1.286 at 8; the distance to the shape's own mesh
  by 0.505 at 8. The human chose to keep the band and fill past it with the mesh's
  distance, redistancing only where an operation needs values past the band. The spike's
  `shapes` takes 151.11 s and 256 MB in the release profile (`scripts/audit/timed.py`, load
  1.08 at the start, 2026-11-06).
  Before it, a test failing on a value when a scroll's Lipschitz scaling is removed
  (ADR-0028, amended): the L a scroll needs measured first through stampino
  (`spikes/lipschitz scroll-need`), 3.5 for a unit circle turned 1.9π growing to radius 10
  at a voxel of 0.5 and the default band. Declaring 4, it is compared at every voxel with
  the same scroll at L = 1 and a band of 24, clamped, which agrees with a band of 32 and
  with L = 10; with the scaling removed 390 voxels are wrong. It takes 5.80 s and 13.7 MB
  in the dev profile, its test binary 5.36 s (`scripts/audit/timed.py`, load 1.19,
  2026-11-05).
  Before it, a test failing on a value when a thickening's Lipschitz scaling is removed
  (ADR-0028, amended): a blade winding past a full turn, its law from 0.05 to 4, needing
  1.489 at a voxel of 0.25, declares 1.6 and is compared with its closed form at every
  voxel; with the scaling removed 40 voxels are wrong. Before it the golden images alone
  failed, on the impeller's leaves, its values the same bit for bit. It takes 2.24 s and
  4.9 MB in the dev profile (`scripts/audit/timed.py`, load 1.84, 2026-11-05).
  Before it, the nineteenth retrospective (PLANNING.md §7): a result that found nothing
  states the range it covered and marks an unmeasured reason unverified, a spike the
  product will rely on runs through the product's own code, and a spike's report quotes
  only totals its program prints (ADR-0023, amended). A test failing when the Lipschitz
  scaling is removed is next. No refactoring.
  Before it, whether stampino can compute a shape's Lipschitz constant or check it
  (`spikes/lipschitz`, its second part, ADR-0028, amended). A bound from τ′ and the
  curvature is infinite in 53 of 54 thickenings. φ sampled at a tile's or the background's
  8 corner voxels finds every region misclassified at L = 1, in 17 thickenings and 2
  scrolls, and flags no other, for 8 evaluations a region. A jump of more than L·h across a
  constant region's faces, read from the grid, finds 16 of the 17 and both scrolls, and
  flags no case wrongly. Every misclassified region of a thickening holds a jump of its
  nearest point's t*. No code changed.
  Before it, the Lipschitz constant's scaling shown needed (`spikes/lipschitz`, ADR-0028,
  amended): at L = 1, 17 of 54 thickenings and 2 of 4 scrolls are misclassified, voxels
  within the band left to tiles or the background. Each case's need, worked out from a
  closed-form field over every region, reaches 2.84. Every case needing 1 or more is
  misclassified at L = 1 and none needing less, and an L declared above the need classifies
  rightly. M1's law needs at most 1.58, under its 1.7. The scaling costs M1's impeller 10 %
  more leaves. No code changed.
  Before it, the cause of `thin_walls`'s 7 voxels (`spikes/thin-walls`, ADR-0025, amended):
  voxel sampling. They are one column on a blade's trailing edge, each voxel 0.283 off the
  surface where the wall is 2 × 0.526 thick, so 0.243 deep and its neighbours' deepest; φ
  is the exact depth there to 10⁻⁴, set against a field worked out from the template alone
  and a depth by φ's sign alone, and the hub plays no part. At 0.5 and 0.25 mm no
  trailing edge is reported, the leading edges, 0.6 by design, instead. `thin_walls` is
  not changed.
  Before it, a revolution leaving the axis at a cone's apex built and written (ADR-0030,
  amended): `ProfileProblem::Apex` leaves, and a solid's edges carry arris's degenerate
  edge, of no curve, through its copies, which the spike, writing arris's body as it was,
  had not met. A cone and a double cone pass the full check, of their volume; three copies
  of the cone too; OpenCASCADE reads the cone as one valid solid of 1000π/3 (by hand).
  Before it, the cone's apex spike (`spikes/apex-arris`, ADR-0030, amended): arris turns a
  polygon leaving the axis at a cone's apex into a solid passing its full check, and
  OpenCASCADE reads it as one valid solid, volume and areas, the apex's face's among them,
  as by hand to the six figures it prints, where truck's apex read 3 × 10⁻⁴ short; at
  2¹⁶ faces, 1.11 s to turn, as a control without the apex. The refusal stands until the
  human decides.
  Before it, the eighteenth retrospective (PLANNING.md §7): a plan fixing a defect names
  the other code of the same shape and measures it or says why not, and a claim that no
  input reaches a case names the check bounding it, not a resource (ADR-0023, amended);
  the bound on brodo's arena within an edit measured from stampino's own edits, no API
  asked of brodo (ADR-0024, amended). No refactoring.
  Before it, the budget of regions at most 2³² − 1, the most leaves brodo numbers in a grid
  (ADR-0024, amended): past it refused as an invalid setting (`Requirement::AtMost`), so
  that brodo's `ArenaFull` is reached by no input; brodo's other refusals while a grid is
  built are stampino's own invariants broken, named by no node. Measured first
  (2026-11-04): in the workspace's 148 evaluations no grid had more leaves than the
  regions counted.
  Before it, the SDF's walk of instances held to what a graph holds (ADR-0024, amended):
  a pattern's copies taken one at a time, the budget checked at each, and Hermite paths
  kept as one, cut back and extended, a copy for each shape alone. Measured first
  (2026-11-04, release): nested patterns were refused within 0.45 GB, but one pattern of
  10⁸ copies passed 4 GB, and a chain of single copies 99 998 deep with Hermite data passed
  4 GB, its paths quadratic in the depth. Its tests: a pattern of 2 × 10⁸ refused at once, and a
  chain 30 000 deep named by its whole path, within 30 MB.
  Before it, a pattern's copies walked one at a time by the B-rep, the count of solids the
  one check of its limit (ADR-0030, amended): the pattern's own check of its count leaves.
  Measured first (2026-11-04): it kept a pattern's copies from being listed at once, but
  99 998 nested patterns of 1024, within the limits of a graph read, held 2.48 GB before
  the count of solids refused them; walked one at a time, 23 MB. Its test: 10⁸ copies, and
  the nested patterns, refused, named, within the gate's 2 GB.
  Before it, a scroll's axis and scale checked over its whole turn, not only at the points
  its faces are fitted through (ADR-0030, amended): ρ at the profile's least u, and the
  scale, each more than 10⁻⁷ mm, shown on each piece of the turn by the Bernstein form of
  its laws, halved until shown; the stations' own checks leave. A scroll reaching the axis
  or scaled to −0.5 between its points, built before, is refused; one touching the axis is
  refused; a curve's least u is its own, not its controls'. Measured first (2026-11-04):
  21 839 pieces of two laws of degree 25 checked in 1.45 s, the scroll built in 12.1 s.
  Before it, a profile crossing itself refused (ADR-0012, ADR-0030, amended): a polygon
  when its node is added (`GraphError::Crossing`), a curve where its turn is taken
  (`EvalError::Crossing`, naming the curve), by the sweep moved from `stampino-brep` to
  `stampino-param` (`crosses`); `ProfileProblem::Crossing` leaves. Measured first: a polygon
  crossing at points was exact, one with edges along each other 252 voxels off, a curve
  crossing itself 5 600 voxels of the wrong sign; the sweep checks 100 000 vertices in
  0.073 s at most (2026-11-02).
  Before it, the seventeenth retrospective (PLANNING.md §7), before it was due: `show()`
  leaves M3 and later, stampino showing nothing and a grid looked at through brodo's own
  outputs, ARCHITECTURE.md §1, §2 and §5.3 made to match (ADR-0031). A DRAWEXE script
  calling a command DRAWEXE lacks (`bcopy`), and `bfuse`, `bcut` and `explode`, run in the
  fusion and not written in `docs/tools/opencascade.md` as PLANNING.md §6 has it, are now
  there; no rule added, by the owner (2026-11-02). A T3 break's expected text, wrong, was
  refused by `break_once.py`, a format slip by the gate, and the apex's stale line fixed:
  no change. No refactoring: the fusion's naming is the difference's function.
  Before it, the fusion (ADR-0030): `Brep::fused` fuses a B-rep's solids into one with
  arris, each face named after the face it is a piece of, as a difference's, the naming
  shared; at most 300 faces, counted before any is fused (`BrepError::TooManyToFuse`).
  The gate tests two coaxial cylinders, a hub and a pattern, the limit, and OpenCASCADE's
  reading of the hub and pattern fused; M1's impeller, run by hand, is fused into one
  solid of 187 faces, read back named and valid, of the volume of OpenCASCADE's `bfuse`
  of its 8 solids apart, in 50.2 s (2026-11-02).
  Before it, M2's acceptance test: M1's two parts' graphs are checked in
  (`crates/stampino/tests/golden/m1_*.json`), each its template's serialization byte for
  byte in the gate, and `stampino-brep`'s `tests/acceptance.rs`, run by hand with DRAWEXE,
  writes each as STEP and reads it back through OpenCASCADE: the impeller 8 solids, 299
  faces, 21 107.26 against arris's 21 117.01, the volute 1 solid, 50 faces, 40 207.92
  against 40 209.39, each named as written and closed, in 160 s (2026-11-02).
  M2 accepted by the owner (2026-11-02) and closed by version 0.3.0.
  Before it, W6's writing reviewed at the input boundary (M2, TESTING.md T10; ADR-0024,
  amended): each difference is cut on its own, one in 19.8 s and three in 62.0 s, so a
  B-rep's differences now have at most 200 faces between them, counted before any is
  built (`BrepError::TooManyToCut`); arris's writing, 1556 s and 2.69 GB for 1024
  blades, is recorded and kept, the limits unchanged (2026-11-02).
  Before it, the sixteenth retrospective, M2's closing one (PLANNING.md §7): a T3 break's
  expected text no longer counts on an assertion's `right:` line, the value the test
  expected, and `edit_all.py` run from outside its tree refuses (ADR-0022); the gate fails
  a stale `fuzz/` or `fuzz/accepted/` lock file (ADR-0006), each amended (2026-11-01). No
  refactoring: the matches listing each kind of node are exhaustive, no wildcard allowed,
  not duplication.
  Before it, W6's fourth unit, the difference (ADR-0030): a difference is one solid, its
  operands, each a shape or a difference, cut by arris, each face named after the operand's
  face it is a piece of; its shapes have at most 200 faces between them, counted before any
  is built (`BrepError::TooManyToCut`). The gate tests a tube, a slot cut from it and
  patterned, and OpenCASCADE's reading of the tube; M1's volute, run by hand, is built in
  23.6 s, 50 faces each named, passes the full check in 570 s and is read valid by
  OpenCASCADE, of volume 40 209.4 (2026-11-01).
  Before it, W6's third unit, truck taken out (ADR-0030, ADR-0005): truck's three crates,
  `BrepError::Topology` and `deny.toml`'s two advisory exceptions leave, CoreFoundation
  with chrono; `stampino-brep`'s normal dependencies fall from 122 to 70 (2026-11-01).
  `fuzz/accepted/Cargo.lock`, stale since the first unit, is refreshed.
  Before it, W6's second unit, the scroll in arris (ADR-0030): its sides are patches fitted
  through its points and its ends planes on their edges, built in arris with no truck
  solid; a full turn is no longer cut at its half nor a curve of one span in two, so that a
  circle's full turn is four faces, not eight. M1's outer scroll and a circle's full turn
  pass the full check by hand (303 s, 150 s); at 2¹⁶ faces a scroll is built in 4.65 s
  and written in 555 s (2026-11-01).
  Before it, the fifteenth retrospective (PLANNING.md §7): a time quoted is measured by
  `scripts/audit/timed.py` on a quiet machine (TESTING.md T13, ADR-0004); a spike or a plan
  weighing a replacement measures it at the limits of the code it replaces, and a plan's
  options are checked against the rules before they go to the human (ADR-0023);
  ARCHITECTURE.md links CODING.md Rule 13 for brodo's pin (ADR-0005), each amended
  (2026-11-01). No refactoring: the converter goes with truck.
  Before it, W6's first unit, arris writes (ADR-0030): `stampino-brep` builds every solid in
  arris and writes its STEP with it, each checked fast; a blade's patches, a curve's swept
  or turned spans and a scroll's sides are NURBS faces with exact pcurves, a polygon's
  extrusion and revolution and a cylinder arris's sweeps of planes, cylinders and cones, a
  scroll still built by truck and rebuilt; a pattern's copies mapped by sine and cosine bit
  for bit. A cylinder is three faces, a revolution a face for each edge off the axis. The
  full check passes the exact shapes in the gate and a torus, a blade and M1's outer
  scroll run by hand (465 s); OpenCASCADE reads each test's shape valid, of its volume, named
  (2026-10-31).
  Before it, Q8's second spike (`spikes/q8-arris-native/REPORT.md`): built as a native
  writer would, each edge of a fitted face given its exact pcurve, a line along its
  surface's boundary iso-line (168 a blade, 96 a scroll, within 2.8 × 10⁻¹⁵), arris builds a
  blade in 0.006 s and M1's outer scroll in 0.005 s with its fast check, truck 0.018 s and
  0.002 s; the same valid, named, reproducible solids as the first spike. Its full check
  stays 108 s a blade and 287 s a scroll, timed on a quiet machine (2026-10-31).
  Before it, brodo's pin raised to v0.7.0: its archive profile, off in stampino's
  build, adds no crate to its tree; the gate passes (2026-10-31). Before it, Q8's spike
  (`spikes/q8-arris-write/REPORT.md`): every kind of solid W1 to W5
  build, rebuilt in arris from truck's curves and surfaces, is valid to OpenCASCADE, of
  truck's volume, its 247 faces each where its name says, and the same bytes in two
  processes; the volute cut from them in arris is Q7's. arris's full check took 136 s a
  blade and 368 s a scroll, its fast check the same bodies in 0.01 s; fitting pcurves on
  fitted faces 6 to 9 s, where truck builds them in 0.002 to 0.012 s (2026-10-31).
  Before it, Q7's second spike (`spikes/q7-arris/REPORT.md`): arris 0.9.1 cuts M1's volute
  from the STEP stampino writes, the outer scroll less the passage, then less the room, one
  solid of 50 faces in 24.7 s and 5.4 s, valid to OpenCASCADE with no free boundary, of the
  volume its `bcut` gives, 40 209.4; the overhang, the room, the box and the control too.
  The result is the same bytes in two processes, and a cut made again from its operands the
  same. The human accepted arris's provenance, its authors having studied OpenCASCADE's
  source (ADR-0007, amended); `docs/tools/arris.md` holds what it showed (2026-10-31).
  Before it, M2's retrospective, the fourteenth (PLANNING.md §7): a unit's commit
  rewriting the Done entry must change the count of units, which three units had not
  (ADR-0004); a break only the memory catches is said so in its spec (ADR-0022); a plan
  adding a limit names the tests past it (ADR-0023); T10's ways in include what takes a
  reader's output (ADR-0024); `fuzz/accepted` counts a corpus's accepted inputs
  (ADR-0006), each amended (2026-10-31). No refactoring: M2's closing one follows W6.
  Before it, M2's fuzz round (TESTING.md T6): each target ran 900 s with no finding,
  `read_graph` 75.8 million runs, 145 of 12 079 corpus inputs accepted; `parse_expression`
  71.7 million, 3941 of 6356; `read_output` 11.7 million, 17 of 4014 (2026-10-31). Before
  it, M2's input boundary review of writing (TESTING.md T10; ADR-0024, amended): a
  B-rep's exact faces had no bound, a revolution of a 100 000-gon taking 12.6 s, 3.39 GB
  and 696 MB of STEP; a B-rep now has at most 2¹⁶ faces, each instance's, counted from
  its shapes' profiles and turns before any is built (`BrepError::TooManyFaces`). Its
  tests: the count equal to the faces built for each kind of shape but a revolution along
  the axis, more; a revolution and a pattern past the limit refused within a second; the
  crossing check in time on the longest profile within it, an extrusion's 65 534 vertices,
  in place of the 100 000 now refused first (2026-10-31). Nine breaks, each failing where
  its spec says. Before it, STEP reading's input boundary review (M2, TESTING.md T10; ADR-0024, amended):
  DRAWEXE triangulated before any limit, a cylinder at 10⁻⁶ mm taking 25 s and 8.1 GB; its
  script now counts the faces and holds the deflection to a hundred-thousandth of the
  bounding box's diagonal before triangulating, `ReadError::TooFine`, and counts the
  triangles before writing any; DRAWEXE is stopped past `ReadLimits::seconds`, 300; a
  face's file is read no further than the limits let through, its output only in its last
  64 KiB; `pload ALL` is four command sets. Its tests: three in the gate with a shell
  script in DRAWEXE's place, two ignored without it, run and passing (2026-10-30). Nine
  breaks: eight failing where their spec says, the ninth, a face's file read whole,
  holding 3.01 GB, past the gate's 2 GB. Before it, reading's second unit (M2, R2; ADR-0018, amended): what DRAWEXE gives back is
  taken by a public `stampino_brep::take`, fuzzed by `read_output` from three seeds of
  its real output, a test keeping each accepted; `stampino-brep` is in `UNTRUSTED_INPUT`,
  measured with the whole gate on a copy, and a slice in `read.rs` fails Rule 3. 60 s of
  fuzzing, 1 036 358 inputs, found nothing, 4 of 741 accepted (2026-10-30). Before it,
  reading's first unit (M2, R1; ADR-0030, amended): `stampino_brep::read` runs
  DRAWEXE in a scratch directory on a copy of the file, a binary STL a face and its name
  where every face has a label, and gives a `Triangulation` in the caller's unit, closed,
  each triangle with its face, no B-rep (ADR-0018, amended); `ReadError` refuses a bad
  deflection, a file past 64 MiB, 2¹⁶ faces or 2²² triangles, no program, no result
  line, an STL of the wrong length or not finite, and triangles that do not close. Its
  tests: refusals before or without DRAWEXE in the gate; a cylinder, in millimetres and
  centimetres, M1's outer scroll and a pattern of prisms read back named and closed, and
  a shell missing a face refused, ignored without DRAWEXE (0.62 s, 0.06 GB). Eleven
  breaks, each failing where its spec says. Before it, the thirteenth retrospective: the gate's tests are held to 2 GB of resident
  memory by `/usr/bin/time -l`, 1.59 GB today, and a plan states each new test's time and
  memory, measured smaller first (PLANNING.md §5, §7, ADR-0004); what a library showed as
  run is kept in `docs/tools/` as a program's is, `docs/tools/truck.md` first
  (PLANNING.md §6, ADR-0023); a rule's proposal is measured with the whole gate on a copy
  (AGENTS.md, ADR-0004). Refactoring, R0 of STEP reading: the writing's 32 indexings
  removed, its STEP the same bytes. Before it, Q7's survey (§3). Before it, Q7's spike
  (`spikes/q7-truck-boolean/REPORT.md`): truck-shapeops 0.4.0 makes
  no difference of M1's volute. The outer scroll less the passage gives `None` at 0.2, 0.1
  and 0.05 (16 to 139 s), and so with the passage turned past the shared end planes; less
  the room it panics inside `and`; less a box of planes, `None`. The same box cut from a
  circle's extrusion, truck's own sweeps, is a valid solid that OpenCASCADE's `bcut`
  agrees with, 886.4 (2026-10-30), but its STEP data differ between two processes, and a
  second difference of the same operands in one process panicked. It takes vtk and so C
  unless its manifest is patched. Q7 stays open. Before it, PLANNING.md §3 changed: the
  agent decides when a spike is due, its plan approved first (ADR-0023, amended). Before
  it, writing's fifth unit (M2, W5; ADR-0030, amended): a scroll is built as one
  solid, its sides fitted through points of its definition, a face for each edge or knot
  span and each piece of the turn between its laws' knots, a point at least every π/64 of
  turn; its ends planes on the sides' edges; a full turn cut at its half and, its ends
  meeting, closed on itself. A B-rep's faces are fitted through at most 2²⁰ points,
  counted first (`BrepError::TooManyPoints`), and an interpolation's elimination is
  recorded once for each number of points and replayed, the same bits: a blade's STEP the
  same bytes, and a scroll at the limit built in 0.58 s, 7.9 s before (2026-10-29). Its
  tests: M1's outer scroll and its passage, closed, 26 faces, within 1 % of Pappus's
  volumes, one each way round; the outer scroll's sides within 1.07 × 10⁻⁵ mm of its zero
  set, and a law bending at t = 1/2 cut there; a circle turned half a turn each way round;
  a full turn closed, one not meeting refused; the axis, a scale below zero and a crossing
  refused; the limit; OpenCASCADE reading the outer scroll as one valid solid of 26 named
  faces, 86761.4 against 86761.45 (2026-10-29). Thirteen breaks, each failing where its
  spec says. Before it, brodo's pin raised to v0.6.0 and its changes followed (below): a grid's
  values written through `Grid::par_update_leaves` and `Grid::set_tile`; Hermite data
  written with metadata of its own, `Sdf::hermite_meta`, the SDF's without `sdf.version`
  and named `hermite` (ADR-0020, amended). Its tests: that metadata against the SDF's, the
  SDF's own refused as `ClaimsSdf`; every Hermite test's set written and found by v0.6.0's
  reader. M1's impeller, its SDF and its Hermite data, is written as one cache file by an
  ignored test, read back by brodo's reader, in about 110 s (2026-10-28). Seven breaks,
  each failing where its spec says. Before it, the twelfth retrospective: `break_once.py`
  runs each break under
  `/usr/bin/time -l` and fails one holding more than its spec's memory, 2 GB by default,
  and reports an expected test the output never names as such, not as passing (TESTING.md
  T3, ADR-0022): the sweep's breaks hold 0.21 to 0.29 GB, and a test named without its
  module path is reported (2026-10-28); work whose cost grows faster than its input is run
  at the readers' limit before its plan goes to the human, and a planned test made stronger
  is within the plan, a new test or public item not (PLANNING.md §1, §5, ADR-0023). The
  waste a compiler removed is checked by nothing. Refactoring: a node's lengths and a
  profile's points scaled and checked finite in one place each. Before it, writing's
  fourth unit's third part (M2, W4c; ADR-0030, amended): a closed curve
  profile is extruded and turned exact, an edge for each knot span, a span alone halved,
  wound by the SDF's turn; a profile crossing itself is found by a sweep line, a curve's
  through its samples, in place of every pair of edges. Its tests: a circle extruded in
  centimetres and a torus, each way round, closed, within 1 % of their volumes; a loop of
  one span, four faces; a cubic figure of eight refused; 100 000 vertices checked within a
  second, 15 ms; the sweep against every pair on 30 000 polygons, combs of up to 80 edges
  on the line among them; OpenCASCADE reading a circle's extrusion, 3.14159, a torus,
  59.2176, and a cubic's, 5.2 (2026-10-28). Nine breaks, each failing where its spec says.
  Before it, writing's fourth unit's second part (W4b): a polygon's
  extrusion and revolution are built exact, each wound by the sign of its area; a
  revolution along the axis is turned without its run there and closed by planes, which
  OpenCASCADE reads exact, where a face meeting the axis at a point reads short. A cone's
  apex, a lone vertex on the axis, a polygon crossing itself are refused by
  `BrepError::Profile`. Its tests: an L extruded in
  centimetres each way round, eight faces, its corners reached, signed volume 9 to 10⁻⁹; a
  ring each way round, twelve faces; M1's hub each way round, eleven faces, within 1 % of
  its volume; each refusal by name; OpenCASCADE reading the L, 9, and the hub, 16964.6
  (2026-10-28). Six breaks, each failing where its spec says. Before it, writing's fourth
  unit's first part (W4a): a cylinder
  is built exact by truck's sweeps, its rim turned a full turn about z and its disc swept
  up, five faces; the shapes truck's sweeps make exactly are built so, any other fitted.
  Its tests: a cylinder in centimetres closed, its triangulation's points within its radius
  and ends in millimetres, both ends reached, its signed volume positive and within 1 % of
  πr²h; a hub and three blades joined, four solids, the hub as it is alone; OpenCASCADE
  reading it as one valid solid of five named faces, 40.2124 (2026-10-28). The nodes the
  tests refuse are now a difference. Five breaks, each failing where its spec says, a disc
  swept down caught by the volume's sign alone. Before it, writing's third unit (W3): a composite is written as
  its root at its angle, in a pattern or a union as well; its faces' names do not say which
  composite they lie in. Its tests, with a template of its own, `blade_row`: a composite
  the same solids, bit for bit, and names as its root, its file named by its own hash; a
  parameter, n = 5, giving five solids; a composite in a pattern of two turned with it,
  six solids; a cylinder inside it refused by its own name (2026-10-28). Three breaks, each
  failing where its spec says. Before it, writing's second unit (W2): a circular pattern's copies
  and a union's operands are written as solids apart, each distinct instance once, ordered
  by node and angle, each copy the node's solid turned by `stampino::copy_angle`'s angle,
  now public; faces are named `n<node>/c<j>/f<k>`; past 1024 solids a B-rep is refused by
  `BrepError::TooMany`, naming the pattern. Its tests: three copies at the blade's vertices
  turned by 2πj/3 within 10⁻¹² (measured exact), closed and of its volume; nested patterns'
  angles added; a repeated operand written once; each of 126 names on its face, by its
  surface's first control point; the limit, alone and passed by two patterns; an operand
  refused by its own name; OpenCASCADE reading three valid solids, 126 named faces, three
  times the blade's volume (2026-10-28). Nine breaks, each failing where its spec says.
  Before it, the eleventh retrospective (ADR-0022, ADR-0023, amended), and writing's first
  unit: a thickening of
  a ruled surface is built with truck as one solid of 42 bicubic patches and written as STEP
  (`stampino_brep::brep`, `Brep::step`), in millimetres from the unit the caller states, the
  same bytes for the same graph. Its tests: the plate closed, its volume by the divergence theorem 19.914 220
  against 19.914 085 exactly; a blade's faces within 6.1 × 10⁻⁵ of its zero set; the text
  read by ISO 10303-21's draft N304 alone (T12); OpenCASCADE reading the plate as one valid
  solid of 42 named faces, 19.9142, in a test ignored without DRAWEXE, run and passing
  (2026-10-27). `stampino-brep` depends on `stampino` (ARCHITECTURE.md §2) and joins
  `LAYERS`; truck's two unmaintained crates are `deny.toml` exceptions and CoreFoundation
  ADR-0005's, a rule change of its own (ADR-0005, amended).
- **Next**, in this order, set by the owner (2026-11-02, the first 2026-11-05); each unit planned and approved
  on its own (PLANNING.md §5):
  1. M3, chosen by the owner then from M3 and later (§2): TPMS with the representability
     flags (ADR-0013), offset and smoothing done (ADR-0032). TPMS's three units are done;
     lattices are not planned, and what comes next is the owner's to choose.
  The rest of the unresolved problems are watched, not worked: no case of a field past the
  band's bound is built, the golden images need a Linux machine, arris's refusal of
  crossing solids is arris's, and a graph's unit is ADR-0019's decision. The fusion is in
  no version yet: V2 raises MINOR only as a milestone closes.
- **brodo** (checked 2026-11-07): its latest tag is v0.9.0 (2026-11-04), closing its P8,
  its `HEAD` `d4ef64a` past it, for its P9. Unreleased there, and breaking every user (its
  CHANGELOG, Unreleased): Hermite data at version 3 and the SDF convention at version 2,
  their keys moved under `brodo.` (`brodo.hermite.version`, `brodo.sdf.version`), which
  bears on stampino's Hermite data and SDF key once a release holds it. v0.9.0 breaks every user (its CHANGELOG
  0.9.0): `mestolo`, a command looking inside its files; `vdb::from_bytes` taking a limit;
  and what follows. v0.8.2 changes a slice image where a
  tile's voxel meets a leaf's (`slice::render`), not measured on stampino's golden images.
  In v0.9.0: the frozen layout, the cache and archive profiles and Hermite data at version
  2, which an earlier release's reader refuses, and Hermite data's crossings held sparsely,
  `Crossings` built by `Crossings::builder`, its three dense fields gone, which
  `crates/stampino/src/hermite.rs` fills today. Before, v0.8.0
  closed its P7, OpenVDB's `.vdb` read and written under a feature `vdb`, which depends on
  `lz4_flex`; v0.8.1 breaks no user, and fixes a topology edit removing a leaf and merging
  its region into an upper tile, where an old tile held it (its CHANGELOG 0.8.0, 0.8.1).
  stampino removes leaves (`layers.rs`); pinned at v0.8.1 with `vdb` on a copy, its
  gate's 228 tests pass, the golden images among them (2026-11-02, ADR-0031). Its `piatto`
  is held: not built until a user asks for a viewer or grids too large for VTK and `.vdb`
  must be looked at (its ROADMAP B-021, ADR-0018). The pin stays at v0.7.0 (owner,
  2026-11-02).
  Pinned at its tag v0.7.0, commit `4ad81fb`. v0.7.0
  closes its P6: the archive profile under a feature `archive`, chunks compressed by
  `lz4_flex`, quantised values and reading a region; `CacheError` and `FormatError` gain
  variants, and `BadMagic` and `UnsupportedVersion` name no profile (its CHANGELOG 0.7.0).
  stampino leaves `archive` off, so its tree gains no crate, and matches none of those
  variants; the gate passed against it on a copy before the pin was raised (2026-10-31).
  The archive is a way to write M1's cache file smaller. v0.6.0 closed its P5, colino's
  milestone (its CHANGELOG 0.6.0). What its breaking changes did
  to stampino, measured by building and testing against it (2026-10-28):
  - `Grid::parts_mut` removed: the evaluator's four updates of a grid, in `csg.rs` and
    `raster.rs`, now go through `Grid::par_update_leaves` and `Grid::set_tile`; breaks of
    a rasterized grid's tiles, a source grid's tiles and a join's leaves each fail a test,
    and so do the joins' tiles.
  - `Hermite::entries` refusing metadata that states the SDF convention
    (`HermiteError::ClaimsSdf`): of the workspace's tests, only the one writing a set with
    the SDF's metadata failed, as foreseen. A set is now written with `Sdf::hermite_meta`
    (ADR-0020, amended), and every set the Hermite tests make is found by v0.6.0's reader,
    which checks a set whole (its formats §4.2, rules 3 and 11 among them).
  - `Value` split from a sealed `Stored` that `freeze` and `CacheEntry::new` take:
    stampino freezes `f32` and `u32` grids, both `Stored`, and built unchanged.
  - `cache::write` writing a hidden file and renaming it: stampino's code writes no cache
    file; the impeller's cache file below is written by it, its bytes `to_bytes`'s.
  - A voxel on a mesh at distance 0, `Mesh::check_groups`, the OBJ and STL readers,
    `Converted::accuracy`: colino's, which stampino's build does not reach (`Cargo.lock`
    holds no colino; brodo's normal dependencies are rayon, thiserror and zerocopy).
  - An edit putting a leaf where it removed one now starts it from the background, and
    `Tree`, `FreezeError::Inconsistent` and the formats' new refusals: every other test,
    golden images and pinned hashes included, passed unchanged, and stampino names none
    of the removed items.
  - M1's impeller as one brodo cache file, for other readers to be checked against:
    `cargo test -p stampino --test acceptance -- --ignored --exact
    write_the_impeller_s_cache_file` writes `out/m1/impeller.cache`, its SDF `sdf` and its
    Hermite set `impeller`, 12 308 672 bytes, SHA-256
    `237f3faf769b63e0c6afb61a75d0b3f1b5c4afd2f24795c9828937ba28987e10`, made at commit
    `ce24e2e` in the dev profile on aarch64-apple-darwin, the same twice, about 110 s and
    0.30 GB each (2026-10-28).
  v0.4.0 brought Hermite data as a brodo format (its ADR-0032), which ADR-0020's
  implementation waited on; a small release is cut on a user's request.
  - stampino's SDF meets brodo's public SDF convention, version 1 (its ADR-0039,
    `docs/formats.md` §5), carrying `sdf.version` = `1`; its transform now takes a voxel to
    its corner (ADR-0016 amended), a test reading the SDF by the convention alone.
- **Unresolved problems**:
  - A field changing more than the band over √3/2 times as fast as the distance, 3.46 at a
    band of 3, may give a tile's neighbouring corner the other sign, by the bound worked
    out, which brodo's Hermite rule 10 refuses: none built; H4's three changed no sign.
  - A thickening's or a scroll's Lipschitz constant declared below what its shape needs
    misclassifies regions silently, and nothing tells the user what it needs: up to 2.84
    among the spike's shapes, past M1's 1.7 (`spikes/lipschitz`, ADR-0028). A bound
    from τ′ and the curvature is infinite there; φ sampled at a constant region's corners
    finds every misclassified region, a jump across its faces misses 11. Whether
    stampino checks it, and how, is the human's to decide.
  - `thin_walls` compares a medial voxel's depth, short of the wall's half thickness by
    the voxel's distance from the medial surface: a wall thicker than the minimum by less
    than twice that may be reported, as M1's trailing edge at 1 mm, 0.28 off
    (`spikes/thin-walls`, ADR-0025). How far the distance reaches, and whether the check
    allows for it, is the human's to decide.
  - A graph carries no unit (ADR-0019, u2): one written in millimetres and evaluated in
    metres is a thousand times larger, with no error.
  - The golden images were made on aarch64-apple-darwin; std's sine and cosine may round
    otherwise on x86_64-unknown-linux-gnu and change a pixel there (ADR-0017).
  - arris refuses to fuse solids crossing one another, 56 of M1's blades or two scrolls
    (`OpError::Internal`, a degenerate section), which are then written apart (ADR-0030).
- **Since the last retrospective** (PLANNING.md §7; at most 5 lines):
  - Corrected by measurement: the TPMS plan had a test catch g's grid without its margin
    by a false wall at a period of 10 mm; the solid's own leaves reach past the mesh's
    reach there, and only a period of 20 mm showed the break (2026-11-07).
  - Procedure redone: a break of a `compile_fail` doctest run by hand, `break_once.py`
    reading no report under its name (2026-11-07).
  - Corrected by measurement: the TPMS Hermite plan's normal bound, measured against the
    wrong point, failed; the human chose the normal anew (ADR-0020, 2026-11-07).
- **Units since the last retrospective**: 5 (at most 5)

## 2. Milestones

Every milestone closes with a retrospective and refactoring (PLANNING.md §7) and a fuzz
round with no finding (TESTING.md T6), before its version is set (TESTING.md V2).

### M0 — The smallest graph to an SDF

- [x] Nodes: cylinder, extrusion, revolution, circular pattern, union
- [x] Canonical serialization and the graph hash (ARCHITECTURE.md §4.4); with the first
      reading of a serialized graph, `stampino-param` joins `UNTRUSTED_INPUT` in
      `scripts/audit/project.py`, with its fuzz target (TESTING.md T6)
- [x] SDF evaluation of the graph into a brodo `Grid`
- [x] The smallest version of the interface (ARCHITECTURE.md §7)
- [x] The first golden image (TESTING.md §1, T7)
- [x] Retrospective and refactoring (PLANNING.md §7)
- [x] The input boundary reviewed (TESTING.md T10, ADR-0024)
- [x] Every fuzz target 900 s with no finding (TESTING.md T6)
- [x] **Accepted when** the SDF of the example impeller (cylindrical blades in a circular
      pattern) is generated from a shape graph, and checked in a cross-section PNG

### M1 — Templates, curved blades, STL

- [x] Nodes: curves, distributions, the meridional map, thickening, solids of revolution,
      sweeps
- [x] STL output
- [x] Minimum wall thickness check
- [x] The source-node field (ARCHITECTURE.md §5.2)
- [x] Templates (ARCHITECTURE.md §4.2)
- [x] Retrospective and refactoring (PLANNING.md §7)
- [x] The input boundary reviewed (TESTING.md T10, ADR-0024)
- [x] Every fuzz target 900 s with no finding (TESTING.md T6)
- [x] **Accepted when** the example impeller with curved blades and a volute casing are
      written as templates, and output as SDF and STL

### M2 — B-rep and STEP

- [x] Spike: truck's B-rep of a blade and its STEP output, time-boxed to about two
      weeks (answers Q2; `spikes/q2-truck-write`)
- [x] Spike: truck's reading of STEP, in a time box of its own after writing's two weeks
      (ADR-0018). It measures whether representative files, under licences S1 allows,
      are read; whether their triangulation is closed (no holes, one orientation); and
      whether each face's name is kept
- [x] `stampino-brep`, writing with truck, then arris (ADR-0030), a unit for each kind of root:
  - [x] W1: a thickening of a ruled surface; `stampino-brep` in `LAYERS`, truck's two
        advisory exceptions and CoreFoundation (ADR-0005)
  - [x] W2: the circular pattern and the union, as solids apart
  - [x] W3: the composite
  - [x] W4a: the cylinder, exact (ADR-0030)
  - [x] W4b: a polygon's extrusion and revolution, exact (ADR-0030)
  - [x] W4c: curve profiles, exact (ADR-0030)
  - [x] W5: the scroll, its sides fitted, its ends exact (ADR-0030)
  - [x] W6: the difference, M1's volute, once Q7 is answered
- [x] Retrospective and refactoring (PLANNING.md §7)
- [x] The input boundary reviewed (TESTING.md T10, ADR-0024)
- [x] Every fuzz target 900 s with no finding (TESTING.md T6)
- [x] STEP reading in `stampino-brep` through OpenCASCADE run as a program (ADR-0018,
      ADR-0030): its triangulation grouped by face, in `stampino-brep`'s own mesh type; `stampino-brep` joins `UNTRUSTED_INPUT`, with a fuzz target per way it reads (TESTING.md T6)
- [x] **Accepted when** STEP is written by arris and read through OpenCASCADE run as a
      program (ADR-0030)

### M3 and later — By users' requests

Prioritized by what users ask for; each becomes a milestone of its own when chosen.

- [x] Offset and smoothing: `offset`, `closing` and `opening` on an SDF (ADR-0032, amended)
- TPMS and lattices, with the representability flags (ARCHITECTURE.md §4.3, ADR-0013):
  - [x] TPMS: the node, the representability type and Hermite data (ADR-0033)
  - [ ] Lattices
- Measurements for making, each process's rules and thresholds the user's (ADR-0011,
  amended): the slope of faces against a given direction (what a draft angle or an overhang
  is judged from); whether a region is seen from a given direction (what parting and cores
  are judged from); closed voids; a field of wall thickness, which would let a user apply
  thresholds varying by region in one pass, without `thin_walls`'s limit of twice the band
- Dual Contouring with a QEF
- Shape sensitivities by dual numbers (ARCHITECTURE.md §4.5)
- Hermite data beside the SDF (ADR-0020), chosen 2026-10-26, in four units:
  - [x] H1: φ at any point, sharing each shape's field with rasterizing, and a dual number
  - [x] H2: the cylinder, a polygon's extrusion and revolution, and the joins
  - [x] H3: curve profiles
  - [x] H4: thickenings and scrolls

## 3. Open questions and spikes

Each question is answered by a spike's measurement and an ADR, never in passing by an
implementation (PLANNING.md §2).

| # | Question | Current proposal | Answered by |
| :--- | :--- | :--- | :--- |
| Q9 | Were brodo to hold a grid finer in places, which it does not (the owner, 2026-11-04): where does stampino refine, and how are the band, the budget, Hermite data and sources held across levels? | stampino chooses where, knowing the exact shapes (a wall thinner than k·h, a small radius, a node's own choice), the same input refining the same places | a spike once brodo's form for it is known, not before (AGENTS.md, principle 3) |

Q7's survey (2026-10-30, crates.io's search and each crate's licence on crates.io, then its
README alone, its source not read; the forbidden list checked): crates with Booleans of
B-reps, what their READMEs claim, unverified.

| Crate | Licence | Last release | The README's claim |
| :--- | :--- | :--- | :--- |
| arris 0.9.1 | MIT OR Apache-2.0 | 2026-10-24 | pure Rust, no `unsafe`; cut, fuse and common of NURBS faces free-form against free-form; a typed error, never a panic; deterministic, byte-identical across platforms; STEP AP214; pre-1.0 |
| monstertruck-solid 0.4.1 | Apache-2.0 | 2026-09-19 | truck-shapeops 0.4.0 forked, a typed error in place of `None`; on its own kernel's types, not truck's |
| vcad-kernel-booleans 0.10.0 | MIT | 2026-09-09 | Booleans of B-rep solids for vcad's kernel; one release |
| curvo 0.3.3 | MIT | 2026-10-19 | NURBS curves and surfaces, with Boolean operations; of which shapes not stated |

Left out by licence: brepkit (AGPL-3.0), ogeom (LGPL-2.1), BREP_kernel (non-standard),
cadrum (OpenCASCADE linked). Without Booleans in their READMEs: fj (fornjot), cadk,
geomcore. Any kernel but truck builds the B-rep on its own types, a choice of the writer's
kernel (ADR-0030); a spike measures the first candidates on M1's volute when the human
asks for one.

Q1 (where stampino lives) is answered: its own repository (ADR-0011); Q3 (after which
operations the SDF is redistanced): only where an operation needs values past the band,
filled by the distance to the zero set's mesh (ADR-0032, the Q3 spike); Q10 (a TPMS's
distance and wall): the distance to its mid-surface's mesh less half the thickness
(ADR-0033, the Q10 spike); Q2 (the B-rep and
STEP): arris writes, OpenCASCADE run as a program reads (ADR-0030, the truck, Q7 and Q8 spikes); Q4 (the expression
language) too: arithmetic and basic functions (ADR-0027); and Q6 (how fast a thickening's
field changes): faster than the distance, so it declares a Lipschitz constant (ADR-0028,
spike S); Q7 (a difference of B-reps) and Q8 (B-reps built in arris): arris builds and
writes every B-rep, and cuts (ADR-0030, the Q7 and Q8 spikes). Q5 is a question
of scope, not measurement, and are in §4.

| Spike | What | Answers |
| :--- | :--- | :--- |
| Q7 (`spikes/q7-truck-boolean`) | truck-shapeops on M1's volute, a box and a control | Q7 in part: not truck-shapeops as released |
| Q7 (`spikes/q7-arris`) | arris on the same, from stampino's STEP | Q7 in part: arris cuts the volute; how it joins stampino-brep open |
| Q8 (`spikes/q8-arris-write`) | W1 to W5's solids rebuilt in arris from truck's geometry | Q8 as geometry; its cost in arris |
| Q8 (`spikes/q8-arris-native`) | the same, each fitted face's edges with exact pcurves, timed on a quiet machine | Q8's cost as a native writer would pay it |
| Apex (`spikes/apex-arris`) | polygons leaving the axis at a cone's apex turned by arris, and a fan at 2¹⁶ faces, read by OpenCASCADE | arris writes the apex as one valid solid, exact to what DRAWEXE prints (ADR-0030, amended); the refusal lifted |
| Lipschitz (`spikes/lipschitz`) | 54 thickenings and 4 scrolls at L = 1 against L = 10, the L each needs from a closed-form field | the scaling is needed, up to 2.84 here; a bound from τ′ and the curvature is infinite, corner samples find every misclassified region (ADR-0028, amended) |
| Q3 (`spikes/q3-redistance`) | five shapes' offsets by ±0.5 to 8 voxels and closings, φ as evaluated, first-order fast sweeping and the distance to their own mesh, against a mesh at a quarter of the voxel; M1's impeller's topology grown by `dilate` | φ in the band within 0.617 to an offset of 2; sweeping off by up to 1.286 at 8, the mesh's distance 0.505 (ADR-0032) |
| Q10 (`spikes/q10-tpms`) | three TPMS sheets of 1 and 2 mm made from the field scaled by k√3, that redistanced, and the distance to the mid-surface's mesh less T/2, against meshes at a quarter of the voxel; offsets by `offset` | only the mid-surface's distance gives the wall its thickness, within 0.463 to 0.543 mm of 0.500; the scaled field up to 2.076 mm at T = 2 (ADR-0033) |
| Thin walls (`spikes/thin-walls`) | `thin_walls`'s reports on M1's impeller at 1, 0.5 and 0.25 mm, against a field and depths worked out from the template alone | voxel sampling, not the field or the hub (ADR-0025, amended) |

## 4. Administrative items still open

Decisions of scope for the human, each recorded in an ADR when made.

- **Q5**: when the `rhai` escape hatch (ARCHITECTURE.md §4.6) arrives. Proposed: after 1.0.

## 5. Releases

Each version, per TESTING.md V2 and V3.

| Version | Date | Milestones closed |
| :--- | :--- | :--- |
| 0.1.0 | 2026-10-24 | M0 |
| 0.2.0 | 2026-10-26 | M1 |
| 0.3.0 | 2026-11-02 | M2 |
