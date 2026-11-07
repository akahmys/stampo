# Roadmap

Where the work is, what is next, and what is still open. Rules are in the phase documents;
the design is in [ARCHITECTURE.md](ARCHITECTURE.md).

## 1. Status

Overwritten at the end of every unit of work (PLANNING.md §1), but for the two
retrospective entries, which grow until a retrospective empties them (PLANNING.md §7).
History is in git.

- **Done**: the phase documents restated, the second of five units of refactoring
  (ADR-0001, amended), their meaning unchanged: PLANNING.md §1's commit step, §3 and §5
  one rule to an item, §5's seventeen; `edit_all.py`'s rule in PLANNING.md §8;
  `break_once.py` described in AUDITING.md alone, the time and memory limits in TESTING.md
  §4 alone; TESTING.md's rules in order. Corrected to what the code does: AGENTS.md's claim
  that `documents.py` checks rule 1, and ARCHITECTURE.md's Booleans, shown by the operands'
  closed forms, not a reference implementation; a rejected alternative and a pointer to M2
  removed from it. Documents only.
- **Next**, in this order, set by the owner (2026-11-08); each unit planned and approved
  on its own (PLANNING.md §5):
  1. The rest of the refactoring: the ADRs' statuses and ADR-0030's title, `documents.py` failing an amended ADR not marked
     so; the audit scripts' shared helpers; `stampino`'s `lib.rs` split by job, with small
     helpers. No behaviour changes.
  2. The twenty-second retrospective (PLANNING.md §7).
  3. What comes next from M3 and later (§2), the owner's to choose.
  The unresolved problems below are watched, not worked. The fusion is in no version yet:
  V2 raises MINOR only as a milestone closes.
- **brodo** (checked 2026-11-08): pinned at its tag v0.7.0, commit `4ad81fb`, the pin held
  there by the owner (2026-11-02). Its latest tag is v0.9.0 (2026-11-04); its `HEAD`
  `5500233`, past it for its P9, changes its CI and mutation run alone since `d4ef64a`.
  What bears on stampino when the pin rises (its CHANGELOG):
  - v0.8.1 fixes a topology edit removing a leaf and merging its region into an upper
    tile; stampino removes leaves (`layers.rs`), and pinned at v0.8.1 with `vdb` on a copy,
    its gate's 228 tests passed, the golden images among them (2026-11-02, ADR-0031).
  - v0.8.2 changes a slice image where a tile's voxel meets a leaf's (`slice::render`), not
    measured on stampino's golden images.
  - v0.9.0 breaks every user: the frozen layout, the cache and archive profiles and Hermite
    data at version 2, which an earlier release's reader refuses, its
    crossings held sparsely, `Crossings` built by `Crossings::builder`, its three dense
    fields gone, which `crates/stampino/src/hermite.rs` fills today;
    `vdb::from_bytes` taking a limit.
  - Unreleased, breaking every user: Hermite data at version 3 and the SDF convention at
    version 2, their keys moved under `brodo.` (`brodo.hermite.version`,
    `brodo.sdf.version`), bearing on stampino's Hermite data and SDF key.
  Its `piatto` is held: not built until a user asks for a viewer or grids too large for VTK
  and `.vdb` must be looked at (its ROADMAP B-021, ADR-0018).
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
  - Check found passing without checking: nothing held §1 a snapshot, and its Done entry
    grew to 394 lines, 52 units chained by "Before it," (2026-11-08).
- **Units since the last retrospective**: 2 (at most 5)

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
implementation (PLANNING.md §2). An answered question, and the spike that answered it, is
in its ADR ([docs/adr/README.md](docs/adr/README.md)); Q5, a question of scope, is in §4.

| # | Question | Current proposal | Answered by |
| :--- | :--- | :--- | :--- |
| Q9 | Were brodo to hold a grid finer in places, which it does not (the owner, 2026-11-04): where does stampino refine, and how are the band, the budget, Hermite data and sources held across levels? | stampino chooses where, knowing the exact shapes (a wall thinner than k·h, a small radius, a node's own choice), the same input refining the same places | a spike once brodo's form for it is known, not before (AGENTS.md, principle 3) |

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
