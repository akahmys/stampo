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
- `ops::fuse_many` fuses M1's impeller, its hub and 7 blades sunk 1 mm into it, 299 faces,
  into one solid of 187 faces in 20.0 s and 45 MB in the dev profile, 28 blades, 1181 faces,
  in 463 s and 112 MB, the time near the square of the faces; every face of the result keeps
  an operand's face's id or is recorded in the provenance as made from one. OpenCASCADE
  reads the result valid, of the volume of its own `bfuse` of the solids written apart,
  20 448.5, and `bcut` either way of the two leaves nothing (0.9.1, 2026-11-02, the fusion's
  probe, `scripts/audit/timed.py`).
- `fuse_many` of two scrolls, one inside the other, takes as long as their `cut`: 196 faces
  in 234 s, 300 in 592 s and 24 MB; the two run one decomposition, `pave::build`, and differ
  in what they select (0.9.1, 2026-11-02, the same probe, and `boolean/mod.rs`).
- `fuse_many` refuses, as `OpError::Internal`, 56 of M1's blades, which cross one another
  ("the section of the NURBS surface and the NURBS surface is degenerate: turning points of
  the section that cannot be told apart"), in 3.8 s, and two scrolls crossing each other
  along their turn ("tube circles of the torus lie along the other surface"), of a 6-gon
  and a 12-gon (0.9.1, 2026-11-02, the same probe).
- `fuse_many` of solids that do not meet gives one body of a lump each, which `step::write`
  writes as a `MANIFOLD_SOLID_BREP` each, read by OpenCASCADE as that many solids; it
  refuses fewer than two bodies (0.9.1, 2026-11-02, the same probe, and its source).
- `ops::common` of two scrolls of a 24-gon, one inside the other, 52 faces, takes 688.79 s
  and 15 MB in the dev profile, some thirty times their `cut` (0.9.1, 2026-11-08,
  `scripts/audit/timed.py`, loads 2.11 and 2.26 at the start, 2.65 and 3.08 at the end).
- `ops::common` intersects two solids of planes, cylinders and tori, and a blade of 42 fitted
  faces against a cylinder through it (50.091 s in the dev profile), each valid to
  OpenCASCADE and of the volume of its own `bcommon`, every face of the result an operand's
  kept whole or recorded in the provenance as made from one. It refuses M1's outer scroll
  against a cylinder through it, and a blade against itself turned 1/10 rad, as
  `Internal(Geometry(DegenerateSection { …, fault: UnresolvedTurning }))`, the second after
  206.650 s; solids apart as `Boolean(Empty)`, and solids sharing only a face as
  `Input(ZeroThickness)` (0.9.1, 2026-11-08,
  [Q11's report](../../spikes/q11-arris-common/REPORT.md)).

## Placing a solid

- `ops::transform` (an `Isometry`, a rotation and a translation alone) and `ops::mirror` (a
  `Reflection` in a plane) copy a body whole through `Builder::assemble`, every curve and
  surface moved exactly, each entity recorded `Modified` one-to-one; the result's k-th face
  in `Model::faces` is made from the solid's k-th alone. Each of stampino-brep's kinds of
  solid so moved is valid to OpenCASCADE and leaves nothing either way in `bcut` against the
  same solid moved by OpenCASCADE's `ttranslate`, `trotate` or `tmirror`; a blade of 42
  faces moved in 0.236 s at most in the dev profile. arris has no scaling (0.9.1, 2026-11-08, the
  same report).
- Every operation checks its input at `Level::Fast` in a debug build, refusing it as
  `OpError::InvalidInput`, and its output, panicking on a failure; a release build checks
  neither without the `paranoid` feature (0.9.1, 2026-11-08, `arris-ops/src/lib.rs`).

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
- `step::write` sorts each body's shells into lumps by their volumes (`arris_check::lumps`),
  integrated over every face: about 1.4 s a blade of 42 bicubic faces of 17 × 33 control
  points, in the dev profile and a release build alike, so that 1024 blades took 1556 s and
  2.69 GB to write; 65 536 planes or cylinders took 2.4 s (0.9.1, 2026-10-31, `sample` of
  W6's first unit's probe).
- `step::write` names every face `''` and has no option to name one; it writes a model's
  bodies in order and each body's faces in `Model::faces`' order, which is the order of the
  faces given to `assemble` (0.9.1, 2026-10-31, the same report).
- `Builder::assemble` takes each face's loops in effective order, as walked seen from outside
  the material; a model stores them the face's own way, and `builder::effective_uses`
  turns one into the other. A reversed face given its stored loops is refused ("used twice
  in the same direction") (0.9.1, 2026-10-31, W6's first unit).
- The fast check orders tolerances: a face's no more than its edges', an edge's no more than
  its vertices' ("E5 ... out of order"); a vertex further from a surface at a pcurve's end
  than its tolerance is refused ("V3"). `pcurve_on` refuses an edge 10⁻⁷ off a plane
  (`NotOnSurface`), as the ends of a scroll of a 4096-gon have, fitted through points of
  their planes (0.9.1, 2026-10-31, the same unit).
- `geom::pcurve_on` took about 19 ms an edge's use on truck's surfaces of revolution as
  rational NURBS, in the dev profile (0.9.1, 2026-10-31, the same unit's probe).

## Sweeps

- `ops::extrude` writes a profile's faces as its start cap, its end cap, then a side for
  each segment, in the profile's order, each named by its provenance (`Role::Extrude`,
  `SweepPart`); the start cap is a reversed face on the profile's plane. A circle's
  extrusion is three faces, the side a cylinder whose seam is a line edge used twice
  (0.9.1, 2026-10-31, W6's first unit's probe).
- `ops::revolve` of a full turn writes a face for each segment off the axis, in the
  profile's order: planes, cylinders and cones, each with its seam a line edge used twice
  and its circles closed edges; a segment along the axis makes no face. M1's hub is five
  faces (0.9.1, 2026-10-31, the same probe).
- `NurbsSurface::revolution` takes u along the turn and v along the profile, so that a
  profile anticlockwise in (ρ, z) gives a normal S_u × S_v pointing out (0.9.1, its
  documentation's example, 2026-10-31).
- arris's profiles are lines, circular and elliptic arcs; a NURBS profile is not swept by
  `extrude` or `revolve` (0.9.1, `geom::ProfileSegment`, 2026-10-31).

## Triangulating and checking

- `mesh::tessellate` gives a closed mesh, but on NURBS faces its points lie further from the
  surface than the chord: the plate's volume from it was 2.6 % under at a chord of 0.01,
  1.7 % at 10⁻³ and 8.7 × 10⁻⁴ at 10⁻⁴, and a cubic loop's extrusion 1.5 % under at 0.01;
  on planes, cylinders and cones it is as close as the chord asks (0.9.1, 2026-10-31, W6's
  first unit).
- `Level::Fast` passes a closed solid with every face turned over, inside out; `Level::Full`
  refuses it (0.9.1, 2026-10-31, a break of W6's first unit).
- `check::check` at `Level::Full` took 0.1 s at most on planes, cylinders, cones and NURBS
  extrusions in the dev profile, and 5.4 s on a torus of four rational NURBS faces of
  revolution (0.9.1, 2026-10-31, the same unit).

## Fillets and shells

- `ops::fillet` builds a constant-radius fillet on edges between planes, cylinders and
  cones, each result valid to OpenCASCADE and of the volume of its `blend`; it refuses a
  seam, an edge between a face and itself, as `Blend(TangentChain)`, an edge between two
  NURBS faces as `Unsupported`, and a radius too large for a face as `Blend(TooLarge)`.
  Edges it fillets alone it may refuse together as `Blend(VertexBlend)` where they meet:
  an extruded L's 18 edges and M3's bracket's body 1's 14, which OpenCASCADE's `blend`
  fillets together; a cube's 12 it fillets together (0.9.1, 2026-11-09,
  [Q13's report](../../spikes/q13-smooth/REPORT.md)).
- Its cost on NURBS solids is large even to refuse: the blade's 84 edges, each refused,
  took 1486.354 s at r = 0.1, the slowest 244.759 s, in the release profile; M1's scroll's
  22 edges to a plane, 117.028 s together (0.9.1, 2026-11-09, the same).
- `ops::shell` offsets each face's own surface and joins the offsets sharp, as
  OpenCASCADE's `offsetperform` after `offsetparameter … c i`, to the same volume; it
  refuses a solid with any NURBS face as `Offset(NoExactOffset)`, a torus or sphere of
  revolution among them (0.9.1, 2026-11-09, the same).
- On a fused union's seams, given by the provenance `Brep::fused` names faces with, `fillet`
  and `chamfer` build the rolling ball and the bevel at `distance` from the edge on each
  face, at any angle between the faces; where seams meet an edge of an operand's they carry
  each to the corner and mitre them. Four seams of a wall leaning at 60° on a plate, each
  made alone, it refused together as `Blend(VertexBlend)`; the seams of a cylinder with a
  blade's NURBS faces, together and each alone, as `Unsupported` between two NURBS
  surfaces, 44.191 s to refuse the ten together. Its provenance records a fillet's faces as
  generated from the edge's `Forward` shape, whatever the edge's handle's orientation
  (0.9.1 and 0.13.0 alike, 2026-12-05, [Q17's report](../../spikes/q17-blend-shell/REPORT.md)).
- 0.13.0 builds in place of 0.9.1 with no change to stampino's code, its fillets, chamfers
  and shells on Q17's fixtures the same to rounding; stampino's tests were not run on it
  (2026-12-05, the same).
