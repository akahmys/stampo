# Roadmap

Where the work is, what is next, and what is still open. Rules are in the phase documents;
the design is in [ARCHITECTURE.md](ARCHITECTURE.md).

## 1. Status

Overwritten at the end of every unit of work (PLANNING.md §1), but for the two
retrospective entries, which grow until a retrospective empties them (PLANNING.md §7).
History is in git.

- **Done**: A2, scrolls (`Scroll`, ADR-0012 amended): a full turn unscaled is its
  revolution, and a growing circle turned three quarters its closed form's field, at every
  voxel of a box holding the band. M1's sweeps are in, as ruled surfaces and scrolls.
- **Next**: M1's acceptance as planned and approved: A3, the impeller with curved blades
  and the volute, as templates, output as SDF and STL. The
  representability flags moved to M3, with the first SDF-only node (ADR-0013). After M1:
  the pin moved to brodo's v0.4.0 tag, a small release with `SDF_KEY` asked of brodo by
  the owner, stampo's SDF shown to meet brodo's convention, and Hermite output
  (ADR-0020).
  - The Lipschitz constant's scaling is shown needed by no test: with L = 1 nine blades
    misclassified nothing (ADR-0028).
- **brodo** (checked 2026-10-25): pinned at `f27b1f2`, between v0.2.0 and v0.3.0; its
  `HEAD` is `a148f19`, v0.4.0 tagged 2026-10-25, closing its P3 with Hermite data as a
  brodo format (its ADR-0032), which ADR-0020's implementation waited on. Its users now pin
  a release tag, and a small release is cut on a user's request (its ADR-0040).
  - The SDF's sampling convention (ADR-0016, ARCHITECTURE.md §5.1) is now brodo's public
    convention, version 1, stated in its `docs/formats.md` §5, an SDF written to it
    carrying `sdf.version` = `1` in `GridMeta::extra` (its ADR-0039). The key's constant,
    `brodo::meta::SDF_KEY`, is unreleased, after v0.4.0. Moving the pin repoints the
    reference to the convention, and a test shows stampo's SDF meets it.
  - Unreleased too, and breaking for stampo when the pin passes it: `GridMeta` and
    brodo's error enums become `#[non_exhaustive]`, `GridMeta` built by `GridMeta::new`;
    `slice-png` off by default (its ADR-0035, ADR-0036).
- **Unresolved problems**:
  - An error brodo raises while a node's grid is built does not name the node
    (ARCHITECTURE.md §7): no test makes brodo fail there yet.
  - A profile that crosses itself is not refused, and its distances are then not exact.
  - A graph carries no unit (ADR-0019, u2): one written in millimetres and evaluated in
    metres is a thousand times larger, with no error.
  - The golden images were made on aarch64-apple-darwin; std's sine and cosine may round
    otherwise on x86_64-unknown-linux-gnu and change a pixel there (ADR-0017).
- **Since the last retrospective** (PLANNING.md §7; at most 5 lines):
  - The expression plan wrote expressions back fully parenthesized, which nests past the
    reader's own limits: the fuzzer found it in seconds. Now written back as read.
  - A planned break of the evaluator scaled both shapes it compared alike, so could not
    fail: replaced by one reading only scalars wrongly.
  - The difference's plan worked out that a box of ±12 less a cylinder of radius 6 had
    tiles meeting tiles; the test's count of them, 0, showed neither had: enlarged.
- **Units since the last retrospective**: 5 (at most 5)

## 2. Milestones

Every milestone closes with a retrospective and refactoring (PLANNING.md §7) and a fuzz
round with no finding (TESTING.md T6), before its version is set (TESTING.md V2).

### M0 — The smallest graph to an SDF

- [x] Nodes: cylinder, extrusion, revolution, circular pattern, union
- [x] Canonical serialization and the graph hash (ARCHITECTURE.md §4.4); with the first
      reading of a serialized graph, `stampo-param` joins `UNTRUSTED_INPUT` in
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

- [ ] Nodes: curves, distributions, the meridional map, thickening, solids of revolution,
      sweeps
- [x] STL output
- [x] Minimum wall thickness check
- [x] The source-node field (ARCHITECTURE.md §5.2)
- [x] Templates (ARCHITECTURE.md §4.2)
- [ ] Retrospective and refactoring (PLANNING.md §7)
- [ ] The input boundary reviewed (TESTING.md T10, ADR-0024)
- [ ] Every fuzz target 900 s with no finding (TESTING.md T6)
- [ ] **Accepted when** the example impeller with curved blades and a volute casing are
      written as templates, and output as SDF and STL

### M2 — B-rep and STEP

- [ ] Spike: truck's loft of blade surfaces and its STEP output, time-boxed to about two
      weeks (answers Q2)
- [ ] Spike: truck's reading of STEP, in a time box of its own after writing's two weeks
      (ADR-0018). It measures whether representative files, under licences S1 allows,
      are read; whether their triangulation is closed (no holes, one orientation); and
      whether each face's name is kept
- [ ] `stampo-brep`, by whichever means Q2's ADR chose; it joins `LAYERS` in
      `scripts/audit/project.py`
- [ ] Retrospective and refactoring (PLANNING.md §7)
- [ ] The input boundary reviewed (TESTING.md T10, ADR-0024)
- [ ] Every fuzz target 900 s with no finding (TESTING.md T6)
- [ ] STEP reading in `stampo-brep` (ADR-0018): a B-rep, and its triangulation grouped by
      face, in `stampo-brep`'s own mesh type; `stampo-brep` joins `UNTRUSTED_INPUT`, with a fuzz target per way it reads (TESTING.md T6)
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
- Hermite data beside the SDF (ADR-0020); waits on brodo's public format and a raised pin

## 3. Open questions and spikes

Each question is answered by a spike's measurement and an ADR, never in passing by an
implementation (PLANNING.md §2).

| # | Question | Current proposal | Answered by |
| :--- | :--- | :--- | :--- |
| Q2 | How is the B-rep built, and STEP written and read? | truck, if the spike passes; otherwise an external process (such as OpenCASCADE) exchanging files, reading as well as writing (ADR-0018) | the truck spikes (M2) |
| Q3 | After which operations is the SDF redistanced? | a policy per kind of operation | a spike, before offset and smoothing |

Q1 (where stampo lives) is answered: its own repository (ADR-0011); Q4 (the expression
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
