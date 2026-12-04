# Roadmap

Where the work is, what is next, and what is still open. Rules are in the phase documents;
the design is in [ARCHITECTURE.md](ARCHITECTURE.md).

## 1. Status

Overwritten at the end of every unit of work (PLANNING.md §1), but for the two
retrospective entries, which grow until a retrospective empties them (PLANNING.md §7).
History is in git.

- **Done**: M9's acceptance (2026-12-04), bounds set before measuring, in
  `tests/acceptance_m9.rs` of `stampino` and `stampino-brep`: a ruled surface between a
  `Curve3d::through` helix and itself moved up 2, thickened by 1, its field 7.45e-9 off (bound 1e-5); a circle of
  radius 0.6 swept along a helix through 17 uneven points, its field f32-equal on 7,559
  voxels, crossings' fractions 5.95e-8 and normals 6.3e-8 rad off (1e-6, 1e-5), its mesh
  closed within 0.093 voxels (0.25), its B-rep passing arris's fast check, sides 2.99e-7
  mm off (1e-4) and volume 2.31e-7 off Pappus's (1e-6); a loft of radius 1 to 2, crossings
  1.78e-8 mm off (1e-4), mesh 0.043 voxels, its B-rep passing arris's full check, sides
  1.08e-15 mm and volume 2.08e-7 off. The sweep's full check took 322 s, past a test
  binary's 80 s of CPU; its volume stands for it (the owner, 2026-12-04). `Chamfer`'s
  clause is `tests/chamfer.rs`'s (ADR-0054); the fuzz round is 186c277's, no reader
  changed since. Six breaks found by the tests. Next: M9's version (0.8.0), its plan
  approved first.
- **Next**, set by the owner (2026-11-30, reordered by general shape-kernel priority):
  M5's core measurements first (B-rep mass properties and surface area, closed voids, wall
  thickness field, and M5's second half on `Offset`/`Opening`/`Closing`/`Shell`), then M7
  (Q16 and public QEF Dual Contouring mesher), then M9 (3D curves, sweeps, lofts, chamfers),
  then Q17 (blend/shell B-rep spike), then M8 (shape sensitivities by dual numbers), then
  M5's process-specific DFM measurements (face slope, Q14 visibility), then M6 (Q15 beam
  lattices). Before it, set by the owner (2026-11-29, after Q30f and ADR-0045's rewrite): Q30's redesign
  units in order (Q30-2 `Node::Shell`, Q30-3 `Node::Offset`/`Opening`/`Closing`, Q30-4
  `thin_walls`), ahead of M5's remaining first half (Q22b surface area) and second half. Offsets, openings, closings and
  shells become operations on the graph, the public API changing as it must; the model's
  box's diagonal times 10⁻⁹ holds f64's geometry (Hermite data's crossings and normals, a
  nearest point, a B-rep's geometry), a grid's stored values are held to f32's rounding, and
  a sign is P3's where it cannot be decided; a mesh's shape, distance-derived solids
  (ADR-0045) and a volume by voxels state their error by the resolution. Until the redesign
  a union's seams' error is a known limit (§1), the measurements of an offset's and a
  shell's results carrying it. This replaces the
  owner's order of the same day, Q30's redesign ahead of M5. Before it, set by the owner
  (2026-11-22), in place of M3 to M8 in order (2026-11-08):
  stampino's end is a general shape kernel, a pump's needs first while a general kernel's
  basics are kept, and it goes ahead of the owner's other projects. The order: the review
  of the whole, unnarrowed, the graph's unit (ADR-0019's u1) first among its remaining
  items, since mass properties scale by the cube to the fifth of a length; M5, its mass
  properties first; Q17's spike; M9; M7; then M6 and M8 (§2). Within the review, set by
  the owner (2026-11-25): after Q28's fix and the named mesh's edges in parallel, a
  rework of the whole code, its plan approved first, then the review's remaining items.
  Behaviour and the public API may change, so it is done as ordinary units, each change
  tested (TESTING.md) and one that breaks a user in CHANGELOG.md, not as PLANNING.md §7
  item 2's refactoring; it weighs first that no handling is ad hoc, and second whether
  each part of the work can run in parallel. Before it, set by the owner
  (2026-11-08): M3 to M8 in order (§2), each milestone in a
  session of its own, each unit planned and approved on its own (PLANNING.md §5), each
  unit's plan approved by the owner before it starts (the owner, 2026-11-18). Next, M4b
  closed (0.7.0) and its retrospective on brodo's audit practices held, a review of the
  whole, code, documents and rules, which
  goes past the review's items to a verification of the project of its own, its method
  planned and approved first (the owner, 2026-11-09). Its method, approved (2026-11-21):
  first a short retrospective on the five lines below; then a register of every claim
  README.md, ARCHITECTURE.md, CHANGELOG.md and TESTING.md make, each set against a test
  that could fail, a claim with none tested against a reference made apart or taken out;
  then the items below, a unit each, a spike first where the item is open; then the code
  read crate by crate, by a subagent given the code alone as well as by the session, each
  finding a test failing before its fix; then the documents against measurement and the
  rules enforced by nothing, about twenty units, each planned and approved. The items'
  order, set by the owner (2026-11-22): the curve's search, the blend's tie, a thickening's
  law where its field jumps, a blade's quarter, the 47 pairings, the TPMS's and the shell's
  foot, `layers.rs`'s sources grid, the test helpers, a point's field by its boxes, the
  superseded ADRs, the last with the documents. It takes in: a point's field
  evaluating only the shapes whose box holds it, for Hermite data and a named mesh, by a
  spike and an ADR (the owner, 2026-11-21); the 47 pairings of an
  operand node, a kind of field and an output that no test checks (`docs/templates/plan.md`
  item 10, ADR-0023), in three units by output, done but a shell's two Hermite pairings
  (2026-11-23); then two findings of theirs, a unit each, a spike on the cause first and a
  test failing before the fix, a shell's two Hermite pairings with them (the owner,
  2026-11-23): a shell's outer normal for an operand found numerically, and a sheet's
  shell reaching `NoNormal`, both done: the first by holding each shell's region in a
  crossing's differences (Q25), the second, and the first's limit on a wall about a voxel
  thick, by the shell being its solid within a thousandth of t of its surface (Q26), both
  ADR-0036 (the owner, 2026-11-23); the
  TPMS's foot and the shell's, one search since Q27 (2026-11-23); the test helpers written in
  several suites, gathered where alike (2026-11-24); the present-tense documents and the code citing a
  superseded ADR, ARCHITECTURE.md ADR-0024 five times, each kept for its measurements or
  moved to its successor (2026-11-22); a scroll's
  curve search, not narrowed by its slope as a ruled surface's is, a scroll whose law
  varies not measured (Q23, ADR-0020, amended 2026-11-22), with a numerically found shape's normal by central differences
  near a point where its field is once differentiable and not twice, a fillet's edge or a
  tie, off by the order of their step (Q21, ADR-0020, amended 2026-11-22); whether brodo's `Grid::replace` and `Grid::from_parts` leave
  `layers.rs`'s sources grid matched by Morton order unneeded: they do, done (2026-11-24,
  ADR-0026).
  The unresolved problems below are watched, not worked.
- **brodo** (checked 2026-12-04 again, its tags, remote `HEAD` and crates.io): 1.4.0 from
  crates.io (published 2026-11-18, the latest, none yanked), `brodo = "1"`, Cargo.lock
  holding it, raised from 1.2.0 at the owner's word (2026-11-18); its tag v1.4.0, commit
  `f0a9c44`, the crate's `src` the tag's `crates/brodo/src` (`diff -r`). Its remote `HEAD`,
  `c1fff5f` (2026-11-19), adds to the tag four commits of documents only, P13 closed, P14
  set and B-031 (a field's frames over time in one file) decided not now, none bearing on
  stampino. Its remote `HEAD` since, `9dd0cdc` (2026-11-21), unreleased: a node's child
  found by a table of counts, random access in less than half its time and an upper node
  1 KiB larger (issue 19), which a release would bring to stampino's lookups unadapted;
  colino's signs found for the band's leaves alone (issue 18); two records. Its remote
  `HEAD` since, `a67dd36` (2026-11-26), unreleased: `gather` and `gather_wide` copying a
  leaf's rows as runs (issue 21) and colino's signs, walks and candidates repeating less
  work (issue 22), neither called by stampino (`git grep` over `crates/*/src`). Its remote
  `HEAD` since, `b4a5b5d` (2026-11-26), unreleased: parity's line crossings shared along a
  leaf's lines (issue 23), in colino alone, which stampino does not depend on. Its remote
  `HEAD` since, `7019770` (2026-11-27), unreleased: an archive at a path read one entry at
  a time (issue 24), in `archive.rs` and `quantise.rs`, neither called by stampino
  (`git grep` over `crates/*/src`). Its remote `HEAD` since, `0181c78` (2026-11-30),
  unreleased: Antigravity PreToolUse hooks only, nothing bearing on stampino. Its remote
  `HEAD` since, `1ccf1e0` (2026-12-02), unreleased: `analysis::label` finding each
  leaf's components from a mask on rayon's threads, its labels and their numbering those
  of before by its own test (issue 25), which a release would bring to `voids.rs`'s
  `closed_voids` unadapted. Its remote `HEAD` since, `b7db000` (2026-12-04), unreleased:
  `analysis.rs` and `archive.rs` cut into files by role, their public items re-exported
  where they were (P14's refactoring); the Euler characteristic, morphology and `.vdb`
  benchmarked and sped up (issue 26), and colino's winding number (issue 27), none called
  by stampino (`git grep` over `crates/*/src`). A proposal bears on it (its ADR-0063, not
  decided): labelling, flood fill, the Euler characteristic and morphology moved to a crate
  of their own in brodo 2.0, which would take `analysis::label` from `grid/voids.rs`.
  1.1.0 to 1.4.0 add without breaking, no format version changing (their CHANGELOG).
  Reached by what stampino calls, its tests passing unchanged: `cache.rs`'s writing put
  in one function for `cache::Writer`, and `topology.rs`'s remap rebuilt for
  `Remap::between` (1.3.0). Used by `voids.rs` (M5 closed voids, ADR-0048): `Labels::leaf`,
  `tile` and `outside` (1.4.0) and `analysis::label` no longer refusing leaves spread far
  apart (1.3.0). Bearing on later work, not used yet: `Remap::between` and
  `Topology::union` (1.3.0), for the review's check of `layers.rs`. The rest is behind
  the `archive` and `vdb` features stampino leaves off (1.3.1's fix among it), or in
  colino and mestolo. The repository is public. What its releases
  since v0.7.0 changed for stampino (its CHANGELOG), adapted to by `hermite.rs`,
  `error.rs` and six tests, the values the same bits (ADR-0016, ADR-0020):
  - v0.8.1 fixes a topology edit removing a leaf and merging its region into an upper
    tile; stampino removes leaves (`layers.rs`), its values unchanged.
  - v0.8.2 changes a slice image where a tile's voxel meets a leaf's (`slice::render`);
    the golden images keep their pixels.
  - v0.9.0 and v1.0.0: the frozen layout and the cache file at version 2, Hermite data at
    version 3, its crossings sparse, and the SDF convention at version 2, keys under
    `brodo.`; nothing earlier is read (its CHANGELOG 1.0.0).
  Its `piatto` is held: not built until a user asks for a viewer or grids too large for VTK
  and `.vdb` must be looked at (its ROADMAP B-021, ADR-0018).
- **Unresolved problems**:
  - Hermite data's work at a crossing, unchanged by its parallel walk: the field evaluated
    at each step of the bisection, the steps whose reach holds the point (ADR-0020,
    amended 2026-11-25), a shell's nearest triangle searched at each (ADR-0024, amended
    2026-11-17 and 2026-11-18). A named mesh's work at a quad is the same, its leaves in
    parallel.
  - The rework's findings, ad hoc handling and work left on one thread, each a unit to
    come ([docs/review/rework.md](docs/review/rework.md)).
  - A field changing more than the band over √3/2 times as fast as the distance, 3.46 at a
    band of 3, may give a tile's neighbouring corner the other sign, by the bound worked
    out, which brodo's Hermite rule 9 refuses: none built; H4's three changed no sign.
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
  - The golden images were made on aarch64-apple-darwin; std's sine and cosine may round
    otherwise on x86_64-unknown-linux-gnu and change a pixel there (ADR-0017).
  - arris refuses to fuse solids crossing one another, 56 of M1's blades or two scrolls
    (`OpError::Internal`, a degenerate section), which are then written apart (ADR-0030).
  - A shell's wall thinner than the voxel may vanish: the gyroid hollowed to 0.1 at a voxel
    of 0.5 has no crossing, and nothing says so (2026-11-23, Q26).
  - Shells nested k deep cost about k²/2 levels' searches, each point of a level's operand
    walking every shell below it: a box of 100 hollowed to 2 at h = 1 took 0.63 s for 1 and
    145.93 s for 16 in the dev profile (`spikes/q36-nested-shells`, 2026-12-03). Accepted
    within `Shell::MOST_NESTED` (ADR-0043, M9's F4); a way costing once each level, its
    bits kept, is not known, a lower level's sign from its Hermite data on a lattice edge
    unmeasured.
  - The other searches over every span at each point, unmeasured since a path's was
    narrowed (ADR-0050): a profile curve's nearest point (`curve::nearest`), a thickening's
    or a scroll's surface (`surface.rs`), and a revolution's meridian off its axis.
  - arris's volume (`mass_properties`) of M1's impeller, its blades' faces fitted through 29
    points across, took 197 s of M2's parts' 252.2 s of CPU, the volute's 10.5 s, its
    check 0.02 s (2026-12-04, ADR-0040); the parts' binary is within 16 % of its 300 s.
  - A row of 10 000 cubes hollowed (`xtask boundary s3 10000`) took 28.38 s and 3.46 GB at
    the retrospective (2026-12-03), 9.66 s and 1.81 GB when last reviewed (2026-11-18,
    ADR-0024), near the probe's 4 GB; the probe fails on it (ADR-0043) until it is fixed or
    its figure raised, its cause unmeasured.
  - A sample within rounding of a face and not on it, or within 3.863e-10 of a torus whose
    curve's nearest point is searched, has its sign taken by f64, which a test leaves
    unjudged (ADR-0044 item 6): M3's bracket has 25 such SDF samples and 17072 of Hermite
    data's in Q29b's bed at `HEAD` (2026-11-28). `tests/ties.rs` holds neither `m3` nor
    `row`, whose step 0.3 is no dyadic rational, their references needing exact arithmetic.
- **Since the last retrospective** (PLANNING.md §7; at most 5 lines):
- **Units since the last retrospective**: 1 (at most 5)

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

### Done after M2, in no milestone

- [x] Offset and smoothing: `offset`, `closing` and `opening` on an SDF (ADR-0032, amended)
- [x] TPMS: the node, the representability type and Hermite data (ADR-0033)
- [x] Hermite data beside the SDF (ADR-0020), in four units, H1 to H4

### M3 to M9 — A general kernel's basics, set by the owner (2026-11-08, 2026-11-22)

M3 to M4b in order (2026-11-08), then M5, M9, M7, M6 and M8 (2026-11-22); each unit planned and approved on its own (PLANNING.md §5), each milestone
worked in a session of its own. Scaling is uniform only. Blends, shells and lattices are
SDF only (ARCHITECTURE.md §4.3) until a spike shows arris builds their B-rep. Every
milestone ends as M0 to M2 did: its retrospective and refactoring (PLANNING.md §7), the
input boundary reviewed (TESTING.md T10, ADR-0024), every fuzz target 900 s with no finding
(TESTING.md T6), and its version (TESTING.md V2).

### M3 — Placement and the Boolean intersection

- [x] Spike: arris's `common` and `transform` on stampino's solids (answers Q11;
      `spikes/q11-arris-common`)
- [x] The intersection, max(a, b): grids, Hermite data, sources and B-rep
- [x] Instances placed by a rigid transform, not an angle about z (answers Q12)
- [x] A transform node: translation, rotation about any axis, mirror, uniform scale
- [x] Linear and grid patterns
- [x] Primitives built from existing nodes: box, torus, cone (a sphere waits on Q17)
- [x] Spike: a curve profile meeting the axis, its poles evaluated and built (answers
      Q17; `spikes/q17-pole`), put into M3 by the owner (2026-11-09)
- [x] A curve profile meeting the axis along one run, and the sphere (ADR-0012)
- [x] Retrospective and refactoring (PLANNING.md §7)
- [x] The input boundary reviewed (TESTING.md T10, ADR-0024)
- [x] Every fuzz target 900 s with no finding (TESTING.md T6)
- [x] **Accepted when** a part placed by translations and rotations about other axes than
      z, an intersection and a linear pattern among its nodes, is written as SDF, STL and
      STEP

### M4 — Blends, shells and fillets

- [x] Spike: how fast a smooth minimum changes against the distance, and arris's `fillet`
      and `shell` on stampino's solids (answers Q13, ADR-0035)
- [x] Smooth union, difference and intersection, of a given radius: `Node::Blend`, the
      round join, its operands at max(band, ⌈r·s/h⌉) voxels (ADR-0035, amended)
- [x] A blend's Hermite data: its field at a point, bit for bit the grid's (ADR-0035)
- [x] A shell's Hermite data: its inner surface's normal from its foot on the solid's
      surface (ADR-0036, amended)
- [x] A shell node: the solid hollowed to a given wall, closed (ADR-0036)
- [x] Fillets on the SDF by the smooth joins; no B-rep for either in M4 (Q17)
- [x] Retrospective and refactoring (PLANNING.md §7)
- [x] The input boundary reviewed (TESTING.md T10, ADR-0024)
- [x] Every fuzz target 900 s with no finding (TESTING.md T6)
- [x] **Accepted when** a blended and hollowed part is written as SDF and STL, its STEP
      refused (ADR-0035)

### M4a — A curve through given points, set by the owner (2026-11-19)

- [x] Spike: the parameters' rule and the bounds on an arc and a cubic (answers Q18,
      ADR-0037)
- [x] The interpolation in `stampino-param`, `fit.rs` calling it with its bits kept
- [x] `Curve::through`, a plane curve at chord length
- [x] `Law::through`, a law at its abscissae
- [x] Retrospective and refactoring (PLANNING.md §7)
- [x] The input boundary reviewed (TESTING.md T10, ADR-0024)
- [x] Every fuzz target 900 s with no finding (TESTING.md T6)
- [x] **Accepted when** points on an arc and a cubic's values give a curve and a law within
      ADR-0037's bounds

### M4b — A mesh named by faces, set by the owner (2026-11-19)

- [x] Spike: three rules naming a triangle where faces meet, and the B-rep's faces read
      back against the SDF's (answers Q19, ADR-0038)
- [x] A mesh whose triangles are named by R1, each face's mesh written as binary STL
- [x] The B-rep's faces written under the SDF's names, pieces of one face sharing it
- [x] Retrospective and refactoring (PLANNING.md §7)
- [x] The input boundary reviewed (TESTING.md T10, ADR-0024)
- [x] Every fuzz target 900 s with no finding (TESTING.md T6)
- [x] **Accepted when** shapes whose faces are known give each named face's area within a
      bound measured first, and a STEP read back names its faces as the mesh does

### M5 — Measurements for making

Each process's rules and thresholds stay the user's (ADR-0011, amended). Mass properties
come first, for strength and output estimates, which stay the user's (the owner,
2026-11-22). In two halves (the owner, 2026-11-29): the first, a solid's own measurements,
ahead of Q30f, since they take its sign and zero set alone; the second, those of an
offset's, an opening's, a closing's and a shell's results, after Q30's redesign, which
those take. Which half each of the slope, the view, the voids and the thickness field joins
is the first half's plan's to propose.

**The first half**

- [x] Spike: mass properties from the SDF, a closed mesh by the divergence theorem against
      voxels' occupancy and a smoothed delta, each against analytic references (a cylinder,
      a sphere, a torus, a hollow cylinder) at voxels of 1/12.5 to 1/100 of the size, its
      order of convergence measured (`spikes/q22-mass`; M1 against arris,
      `spikes/q22c-m1-reference`; ADR-0047)
- [x] Volume, centroid and inertia tensor from the SDF by occupancy weighted by φ, for
      every shape, the SDF-only ones among them, the density the user's, each with an
      estimate of its error: within the error the resolution states, its constants
      measured, the estimate at least the error on every reference; shapes without thin
      walls within 0.5 % for volume and mass, 0.5 % of the size for the centroid and 1 % for
      inertia at a voxel of 1/50 of the largest dimension (ADR-0047)
- [x] Spike: surface area, by the weighted volume's derivative along φ's threshold, one-sided
      and two-sided, and by arris where a B-rep exists, against Q22's references, within 1 %
      at 1/50 or its order and constant stated (`spikes/q22b-area`, ADR-0047)
- [x] Surface area from the SDF, by what Q22b chooses (`surface_area(&sdf)`, `qef::dc_mesh`,
      ADR-0047)
- [x] The same from the B-rep by arris's `mass_properties`, where a shape has one, set
      against the SDF's within those bounds (`Brep::mass_properties`, `Brep::surface_area`,
      ADR-0047)
- [ ] The slope of faces against a given direction (a draft angle, an overhang)
- [ ] Whether a region is seen from a given direction (parting, cores; answers Q14)
- [x] Closed voids, by brodo's `analysis::label` (`closed_voids(&sdf)`, ADR-0048)
- [x] A field of wall thickness, without `thin_walls`'s limit of twice the band
      (`thickness_field`, `ThicknessField`, ADR-0025, ADR-0045)
- [ ] **Accepted when** M1's parts are measured by each, against references worked out
      apart from the code

**The second half**

- [x] The measurements of an offset's, an opening's, a closing's and a shell's results,
      within the first half's bounds, after Q30's redesign (`tests/m5_{offset,opening,closing,shell}.rs`)

### M7 — Dual Contouring with a QEF

- [x] Spike: the mesh's manifoldness and self-intersection against `surface_nets`
      (answers Q16; `spikes/q16-dc-qef`, `spikes/q16b-dc-repair`, ADR-0049)
- [x] A mesher from Hermite data (`dual_contouring(&sdf)`, ADR-0049)
- [x] **Accepted when** M1's parts are meshed with their sharp edges kept, the mesh closed

### M9 — Curves in space, sweeps, lofts and chamfers, set by the owner (2026-11-22)

After M7 (reordered by the owner, 2026-11-30); plan approved by the owner (2026-11-30):
`Curve3d` as `Kind::Path` (ADR-0050), `Sweep` (SDF + B-rep, optional scale/twist `Law`),
`Loft` (SDF + B-rep), and `Chamfer` (CSG join, SDF-only, counterpart of `Blend`, symmetric
`c` and asymmetric `(c1, c2)` considered).

- [x] A curve in space (`Curve3d`, `Node::Curve3d` producing `Kind::Path`, ADR-0050)
- [x] Spike: a sweep's moving frame, SDF evaluation, Hermite data and B-rep fitting
      (answers Q33; `spikes/q33-sweep-frame`, ADR-0051)
- [x] A sweep along a `Kind::Path`, with optional scale and twist laws: its SDF (ADR-0051)
- [x] A sweep's B-rep, its sides fitted between the path's and laws' knots (ADR-0051)
- [x] Spike: a loft's section correspondence, interpolation, SDF evaluation and B-rep fitting
      (answers Q34; `spikes/q34-loft`, ADR-0052)
- [x] A loft through several sections (SDF and B-rep)
- [x] Spike: a chamfer's distance, field, band, Hermite data and mesh
      (answers Q35; `spikes/q35-chamfer`, ADR-0054)
- [x] A chamfer (CSG join node, SDF-only, ADR-0054)
- [x] Retrospective and refactoring (PLANNING.md §7)
- [x] The input boundary reviewed (TESTING.md T10, ADR-0024): three findings, each fixed
      in a unit of its own (ADR-0043)
- [x] A chain of chamfers or blends of cubes on the lattice evaluated, not refused as
      `NoNormal` (`xtask boundary c2 8`, `b2 16`; ADR-0035)
- [x] A sweep's field searching only the spans of its path near a point (`w1 256`;
      ADR-0050)
- [x] A sweep's and a loft's B-rep: its STEP write's time accepted within the present
      limits, 1024 blades in 2697.77 s (Q37, ADR-0043)
- [x] Shells nested along a path: their time, about k²/2 levels' searches, accepted
      within `Shell::MOST_NESTED` (Q36, ADR-0043)
- [x] Every fuzz target 900 s with no finding (TESTING.md T6)
- [x] **Accepted when** `Curve3d` (including `through`) works as `Kind::Path` in `Ruled` and
      `Sweep`, `Sweep` and `Loft` output SDF, Hermite, STL and STEP within their spikes'
      bounds against analytic or reference shapes, `Chamfer` bevels unions, differences and
      intersections with sharp bevel edges preserved by `dual_contouring`, and the gate and
      fuzz targets pass

### M8 — Shape sensitivities by dual numbers

- [ ] ∂φ/∂p for a parameter p, in the public API (ARCHITECTURE.md §4.5, ADR-0015)
- [ ] **Accepted when** a sensitivity matches a finite difference of the SDF within a bound
      measured first

### M6 — Lattices

- [ ] Spike: the cost of evaluating many struts (answers Q15)
- [ ] A beam lattice node: its unit cells and a law of strut radius, SDF only
- [ ] **Accepted when** a part filled with a graded lattice is written as SDF and STL

## 3. Open questions and spikes

Each question is answered by a spike's measurement and an ADR, never in passing by an
implementation (PLANNING.md §2). An answered question, and the spike that answered it, is
in its ADR ([docs/adr/README.md](docs/adr/README.md)); Q5, a question of scope, is in §4.

| # | Question | Current proposal | Answered by |
| :--- | :--- | :--- | :--- |
| Q14 | How is a region seen from a direction found on a sparse grid, and at what cost? | a sweep along the direction over the topology | a spike before M5's visibility |
| Q15 | What does a lattice of many struts cost to evaluate, and how are they binned? | struts binned by leaf-sized cells | a spike before M6 |
| Q17 | How is a smooth join's and a shell's B-rep made: a union's seam filleted by arris, which refuses NURBS pairs and some corners; a B-rep shell agreeing with the SDF's where the solid has a concave edge; and how a graph names an edge? | none yet (ADR-0035) | a spike before their B-rep is planned |
| Q24 | How many points across does a blade's B-rep take for its faces to lie within 10⁻⁴ of its zero set, the distance growing with its skew past `tests/write.rs`'s 0.906? | 29 for every blade (ADR-0030) | a spike before a blade skewed past 0.906 is built |
| Q9 | Were brodo to hold a grid finer in places, which it does not (the owner, 2026-11-04): where does stampino refine, and how are the band, the budget, Hermite data and sources held across levels? | stampino chooses where, knowing the exact shapes (a wall thinner than k·h, a small radius, a node's own choice), the same input refining the same places | a spike once brodo's form for it is known, not before (AGENTS.md, principle 3) |

## 4. Administrative items still open

Decisions of scope for the human, each recorded in an ADR when made.

- **Q5**: when the `rhai` escape hatch (ARCHITECTURE.md §4.6) arrives. Proposed: after 1.0.
- **Before 1.0**, for its plan, set by the owner (2026-11-21), neither needed now:
  mutation testing (brodo's TESTING.md T11 and `mutants.py`), hours long, its range and
  when it runs written within the machine's limit of one heavy computation at a time;
  and the public API's compatibility checked between versions (brodo's V9 and
  `semver.py`, cargo-semver-checks).

## 5. Releases

Each version, per TESTING.md V2 and V3.

| Version | Date | Milestones closed |
| :--- | :--- | :--- |
| 0.1.0 | 2026-10-24 | M0 |
| 0.2.0 | 2026-10-26 | M1 |
| 0.3.0 | 2026-11-02 | M2 |
| 0.4.0 | 2026-11-09 | M3 |
| 0.5.0 | 2026-11-19 | M4 |
| 0.6.0 | 2026-11-19 | M4a |
| 0.7.0 | 2026-11-21 | M4b |
