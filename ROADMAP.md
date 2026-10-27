# Roadmap

Where the work is, what is next, and what is still open. Rules are in the phase documents;
the design is in [ARCHITECTURE.md](ARCHITECTURE.md).

## 1. Status

Overwritten at the end of every unit of work (PLANNING.md §1), but for the two
retrospective entries, which grow until a retrospective empties them (PLANNING.md §7).
History is in git.

- **Done**: Q2 answered (ADR-0030, accepted): truck writes the B-rep and its STEP, and
  STEP is read by OpenCASCADE's DRAWEXE run as a child process, which the user installs;
  ARCHITECTURE.md §2 and §6, ADR-0018 and M2 say so. Before it, Q2's reading spike
  (`spikes/q2-truck-read`, its REPORT.md): of 19 STEP files,
  16 written by OpenCASCADE, truck reads 10 as it should; it refuses every face with a seam
  (cylinder, cone, torus, loft, a round hole), reads no unit and no placement, keeps no
  face's name, and on 1000 broken files panics in 52 and drops faces without an error in
  75, naming no entity in any error. OpenCASCADE reads all 19. Before it, Q2's writing spike summed up (`spikes/q2-truck-write/REPORT.md`, its Summary):
  truck holds and writes the blade as a valid solid, with ten costs besides it, among them
  a fit of its own, face names written into the text, two unmaintained crates needing an
  advisory exception and no release since 2024-09-20. Before it, `serde_json` and `sha2` asked by ranges, `1.0.151` and `0.11.0`, where exact
  pins failed a user's build beside a library asking `sha2` 0.11.1 or later (ADR-0014,
  amended); Cargo.lock, unchanged, holds the versions. The ten files the parts' writing
  tests make keep their SHA-256, with the locked versions and with `sha2` 0.11.1 and
  `serde_json` 1.0.154, and a crate asking those two with stampino now resolves. The
  version stays 0.2.0, for M2's 0.3.0. The audit now refuses an exact `=` version in
  `[workspace.dependencies]` (CODING.md Rule 20, ADR-0005). Before it, the tenth retrospective: a plan adding a dependency measures cargo deny and the
  default features first (PLANNING.md §5), and a spike's or probe's run its memory (§6),
  both ADR-0023; a commit touching crates/, spikes/ or ROADMAP.md holds a `Plan:` line
  (§1, ADR-0023, commit-msg); the guard blocks inline interpreter code that writes a file
  (ADR-0022). The corner patch and the reader's repair change nothing. No refactoring.
  Before it, Q2's writing spike measured in full (`spikes/q2-truck-write`, its REPORT.md).
  Its last step, the dependency tree: truck's writer alone adds 45 crates to stampino's
  35, compiles no C and links CoreFoundation on macOS through chrono; the project's
  cargo deny fails it on two unmaintained crates under truck's base, cgmath and
  proc-macro-error. Before it, truck wrote a blade as a solid of 42 bicubic patches within
  3.3 × 10⁻⁶ of its zero set, and an impeller as eight solids apart, which OpenCASCADE's
  DRAWEXE reads as valid and fuses; truck-shapeops, its union, is left unmeasured.
- **Next**: the plan of `stampino-brep`'s writing with truck, its advisory exceptions a
  rule change landing with it. The
  representability flags moved to M3, with the first SDF-only node (ADR-0013).
  - The Lipschitz constant's scaling is shown needed by no test: with L = 1 nine blades
    misclassified nothing (ADR-0028).
- **brodo** (checked 2026-10-27): pinned at its tag v0.5.0, commit `67a037c`, closing its
  P4, as it asks its users (its ADR-0040, ADR-0005); its `HEAD`, `b2cf92c`, untagged, holds
  `GridView::thaw` (its ADR-0042) and its review's fixes, among them Hermite sets refused
  whose fields hold more leaves or tiles than their signs, or whose nodes are shared (its
  formats §4.2, rules 3 and 11; its ADR-0038), and, breaking, `Hermite::entries` refusing
  metadata that states the SDF convention (`HermiteError::ClaimsSdf`): the test writing
  stampino's Hermite set with the SDF's metadata (tests/hermite.rs) would fail on it, read
  from its CHANGELOG, not measured. It builds its P5, colino's milestone: a third layer of colino's topology report finding thin walls
  and narrow gaps from a mesh (`Report::thin`), a sign by parity beside the winding number,
  faster Hermite data and labelling, and, breaking, `Value` split from a sealed `Stored`
  that `freeze` and the cache take (its ADR-0029; its CHANGELOG, Unreleased). stampino
  freezes only brodo's own value types, so is likely unbroken: not measured. Its next
  version, 0.6.0, closes P5. v0.4.0 brought Hermite
  data as a brodo format (its ADR-0032), which ADR-0020's implementation waited on; a small
  release is cut on a user's request.
  - stampino's SDF meets brodo's public SDF convention, version 1 (its ADR-0039,
    `docs/formats.md` §5), carrying `sdf.version` = `1`; its transform now takes a voxel to
    its corner (ADR-0016 amended), a test reading the SDF by the convention alone.
  - Moving to v0.5.0 broke only stampino's tests building `Slice` and `Image`, now by
    `Slice::new` and `Image::new` (its ADR-0035); every test, golden images included,
    passed unchanged otherwise.
- **Unresolved problems**:
  - A field changing more than the band over √3/2 times as fast as the distance, 3.46 at a
    band of 3, may give a tile's neighbouring corner the other sign, by the bound worked
    out, which brodo's Hermite rule 10 refuses: none built; H4's three changed no sign.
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
  - The workspace's copy for the newest versions left out fuzz/; two tests read its seeds
    and dictionary there and failed, passing once it was copied.
  - The reading spike's corpus was written twice more: a DRAW shape is not seen inside a
    proc, nor do one session's STEP writes stay apart: met before, in the writing spike and
    in the plan's own probe.
- **Units since the last retrospective**: 4 (at most 5)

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
- [ ] `stampino-brep`, writing with truck (ADR-0030); it joins `LAYERS` in
      `scripts/audit/project.py`, and truck's two advisory exceptions and CoreFoundation
      land with it as a rule change (ADR-0005)
- [ ] Retrospective and refactoring (PLANNING.md §7)
- [ ] The input boundary reviewed (TESTING.md T10, ADR-0024)
- [ ] Every fuzz target 900 s with no finding (TESTING.md T6)
- [ ] STEP reading in `stampino-brep` through OpenCASCADE run as a program (ADR-0018,
      ADR-0030): its triangulation grouped by face, in `stampino-brep`'s own mesh type; `stampino-brep` joins `UNTRUSTED_INPUT`, with a fuzz target per way it reads (TESTING.md T6)
- [ ] **Accepted when** STEP is written by truck and read through OpenCASCADE run as a
      program (ADR-0030)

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
  - [x] H2: the cylinder, a polygon's extrusion and revolution, and the joins
  - [x] H3: curve profiles
  - [x] H4: thickenings and scrolls

## 3. Open questions and spikes

Each question is answered by a spike's measurement and an ADR, never in passing by an
implementation (PLANNING.md §2).

| # | Question | Current proposal | Answered by |
| :--- | :--- | :--- | :--- |
| Q3 | After which operations is the SDF redistanced? | a policy per kind of operation | a spike, before offset and smoothing |

Q1 (where stampino lives) is answered: its own repository (ADR-0011); Q2 (the B-rep and
STEP): truck writes, OpenCASCADE run as a program reads (ADR-0030, the truck spikes); Q4 (the expression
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
