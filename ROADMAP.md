# Roadmap

Where the work is, what is next, and what is still open. Rules are in the phase documents;
the design is in [ARCHITECTURE.md](ARCHITECTURE.md).

## 1. Status

Overwritten at the end of every unit of work (PLANNING.md §1), but for the two
retrospective entries, which grow until a retrospective empties them (PLANNING.md §7).
History is in git.

- **Done**: H1 of Hermite data (ADR-0020, amended): each shape's field is one function
  that rasterizing and the pointwise evaluator (`point`) share; the evaluator gives φ, the
  value the grids hold, bit for bit at every leaf voxel of eleven graphs, numeric fields
  and every join among them, and by a dual number (`scalar::Dual`) the gradient of the term
  the joins chose; both test-only until H2. Normals at crossings measured: exact on two
  cubes, 4 of 2536 reversed within rounding of a 16-gon torus's vertex (ADR-0020).
- **Next**: H2, once the owner decides how a normal is taken within rounding of a
  polygon's surface (ADR-0020), with H2's face numbers, group names, output and bisection's
  bound; then H3, H4 and M2. The
  representability flags moved to M3, with the first SDF-only node (ADR-0013).
  - The Lipschitz constant's scaling is shown needed by no test: with L = 1 nine blades
    misclassified nothing (ADR-0028).
- **brodo** (checked 2026-10-26): pinned at its tag v0.5.0, commit `67a037c`, closing its
  P4, as it asks its users (its ADR-0040, ADR-0005); its `HEAD`, `16dce06`, untagged, builds
  its P5, colino's milestone: a third layer of colino's topology report finding thin walls
  and narrow gaps from a mesh (`Report::thin`), a sign by parity beside the winding number,
  faster Hermite data and labelling, and, breaking, `Value` split from a sealed `Stored`
  that `freeze` and the cache take (its ADR-0029; its CHANGELOG, Unreleased). stampino
  freezes only brodo's own value types, so is likely unbroken: not measured. v0.4.0 brought Hermite
  data as a brodo format (its ADR-0032), which ADR-0020's implementation waited on; a small
  release is cut on a user's request.
  - stampino's SDF meets brodo's public SDF convention, version 1 (its ADR-0039,
    `docs/formats.md` §5), carrying `sdf.version` = `1`; its transform now takes a voxel to
    its corner (ADR-0016 amended), a test reading the SDF by the convention alone.
  - Moving to v0.5.0 broke only stampino's tests building `Slice` and `Image`, now by
    `Slice::new` and `Image::new` (its ADR-0035); every test, golden images included,
    passed unchanged otherwise.
- **Unresolved problems**:
  - A polygon's distance has, within rounding of its surface, a gradient the rounding
    points: 4 of 2536 normals reversed on a 16-gon torus (2026-10-26, ADR-0020).
  - A field of Lipschitz constant L keeps a tile's sign at a neighbouring corner, by the
    bound worked out, only for L below the band over √3/2, 3.46 at a band of 3: not
    measured; brodo's Hermite rule 10 would refuse it past that (H4).
  - An error brodo raises while a node's grid is built does not name the node
    (ARCHITECTURE.md §7): no test makes brodo fail there yet.
  - A profile that crosses itself is not refused, and its distances are then not exact.
  - `thin_walls` at 0.6 reports 7 voxels on one of the M1 impeller's trailing edges, 1.0
    thick by design (measured 2026-10-26, ADR-0025): the cause, voxel sampling at the
    blade's end or the thickening's inexact distance (ADR-0028), is not shown.
  - A graph carries no unit (ADR-0019, u2): one written in millimetres and evaluated in
    metres is a thousand times larger, with no error.
  - The golden images were made on aarch64-apple-darwin; std's sine and cosine may round
    otherwise on x86_64-unknown-linux-gnu and change a pixel there (ADR-0017).
- **Since the last retrospective** (PLANNING.md §7; at most 5 lines):
  - T11 was approved as every written part checked at its minimum; the impeller, its
    blades thin at their edges by design, reported them: narrowed to parts declaring a wall.
  - The budget's chain test was worked out as nine links reaching the cylinder by ten
    paths; measured nine, the first union's repeat counting once: ten links.
  - ADR-0029 held that renaming the SDF's keys changes the written SDF; measured, the files
    M1 writes hold no key and are unchanged.
  - Regenerating the fuzzer's and the spike's lockfiles moved unrelated dependencies:
    redone as the old lockfiles renamed, cargo then resolving only what it must.
  - H1's planned break, a pattern's copy turned to the next, only permutes the copies a
    union of all of them joins, and passed: redone as each copy turned by half its angle.
  - H1's plan held that a face on a lattice plane puts a crossing on it, its gradient 0/0;
    measured, that cube's 1350 normals were exact, the 4 reversed by a torus's vertex.
- **Units since the last retrospective**: 3 (at most 5)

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

- [ ] Spike: truck's loft of blade surfaces and its STEP output, time-boxed to about two
      weeks (answers Q2)
- [ ] Spike: truck's reading of STEP, in a time box of its own after writing's two weeks
      (ADR-0018). It measures whether representative files, under licences S1 allows,
      are read; whether their triangulation is closed (no holes, one orientation); and
      whether each face's name is kept
- [ ] `stampino-brep`, by whichever means Q2's ADR chose; it joins `LAYERS` in
      `scripts/audit/project.py`
- [ ] Retrospective and refactoring (PLANNING.md §7)
- [ ] The input boundary reviewed (TESTING.md T10, ADR-0024)
- [ ] Every fuzz target 900 s with no finding (TESTING.md T6)
- [ ] STEP reading in `stampino-brep` (ADR-0018): a B-rep, and its triangulation grouped by
      face, in `stampino-brep`'s own mesh type; `stampino-brep` joins `UNTRUSTED_INPUT`, with a fuzz target per way it reads (TESTING.md T6)
- [ ] **Accepted when** STEP is written and read, by truck or by
      the external process an ADR switches both to

### M3 and later — By users' requests

Prioritized by what users ask for; each becomes a milestone of its own when chosen.

- Offset and smoothing (redistancing, Q3)
- TPMS and lattices, with the representability flags (ARCHITECTURE.md §4.3, ADR-0013)
- Casting constraints: draft angle, cores
- Dual Contouring with a QEF
- Shape sensitivities by dual numbers (ARCHITECTURE.md §4.5)
- `show()` (ARCHITECTURE.md §5.3); needs `piatto` in brodo
- Hermite data beside the SDF (ADR-0020), chosen 2026-10-26, in four units:
  - [x] H1: φ at any point, sharing each shape's field with rasterizing, and a dual number
  - [ ] H2: the cylinder, a polygon's extrusion and revolution, and the joins
  - [ ] H3: curve profiles
  - [ ] H4: thickenings and scrolls

## 3. Open questions and spikes

Each question is answered by a spike's measurement and an ADR, never in passing by an
implementation (PLANNING.md §2).

| # | Question | Current proposal | Answered by |
| :--- | :--- | :--- | :--- |
| Q2 | How is the B-rep built, and STEP written and read? | truck, if the spike passes; otherwise an external process (such as OpenCASCADE) exchanging files, reading as well as writing (ADR-0018) | the truck spikes (M2) |
| Q3 | After which operations is the SDF redistanced? | a policy per kind of operation | a spike, before offset and smoothing |

Q1 (where stampino lives) is answered: its own repository (ADR-0011); Q4 (the expression
language) too: arithmetic and basic functions (ADR-0027); and Q6 (how fast a thickening's
field changes): faster than the distance, so it declares a Lipschitz constant (ADR-0028,
spike S). Q5 is a question
of scope, not measurement, and are in §4.

| Spike | What | Answers |
| :--- | :--- | :--- |

## 4. Administrative items still open

Decisions of scope for the human, each recorded in an ADR when made.

- **Q5**: when the `rhai` escape hatch (ARCHITECTURE.md §4.6) arrives. Proposed: after 1.0.

## 5. Releases

Each version, per TESTING.md V2 and V3.

| Version | Date | Milestones closed |
| :--- | :--- | :--- |
| 0.1.0 | 2026-10-24 | M0 |
| 0.2.0 | 2026-10-26 | M1 |
