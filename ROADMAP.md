# Roadmap

Where the work is, what is next, and what is still open. Rules are in the phase documents;
the design is in [ARCHITECTURE.md](ARCHITECTURE.md).

## 1. Status

Overwritten at the end of every unit of work (PLANNING.md §1), but for the two
retrospective entries, which grow until a retrospective empties them (PLANNING.md §7).
History is in git.

- **Done**: version 0.11.0, closing M6 (TESTING.md V2, 2026-12-23): a part filled with a
  graded lattice written as SDF and STL, its STEP refused (ADR-0059); its fuzz round with
  no finding, the first with the lattice's seed.
- **Next**, in the owner's order (2026-11-30), each unit's plan approved first
  (PLANNING.md §7):
  1. stampo moved to brodo 3.0.0 before the review goes on (the owner, 2026-12-23), with
     what ADR-0060 (Q39) hands over on it: Booleans, voids and mass, `evaluate_with_sources`
     and `Sourced` dropped. Offsets, shells and Dual Contouring follow the brodo release
     holding its issues 38 to 41, posted 2026-12-24, not yet labelled `owner-approved`.
  2. The whole review's remaining stages, by its method (the owner, 2026-11-21): the
     rework's units left, in [docs/review/rework.md](docs/review/rework.md)'s order (R1,
     R2 and R8a done); then the code read crate by crate, by a subagent given the code
     alone as well as by the session, each finding a test failing before its fix; then the
     documents against measurement and the rules enforced by nothing, about twenty units.
     `docs/review/` is removed when it closes.

  Standing, set by the owner: stampo's end is a general shape kernel, a pump's needs
  first while a general kernel's basics are kept, and it goes ahead of the owner's other
  projects (2026-11-22); each milestone is worked in a session of its own (2026-11-08);
  the rework may change behaviour and the public API, as ordinary units, each change tested
  and one that breaks a user in CHANGELOG.md, not as PLANNING.md §7 item 2's refactoring,
  weighing first that no handling is ad hoc and second what could run in parallel
  (2026-11-25). The unresolved problems below are watched, not worked.
- **brodo** (checked 2026-12-23 at 0.11.0, none released since 2026-12-18, its tags, remote `HEAD` and
  crates.io): Cargo.lock holds 1.4.0 (tag v1.4.0, `f0a9c44`), `brodo = "1"`, raised from
  1.2.0 at the owner's word (2026-11-18). Released since: 1.5.0 (tag `4d22b4a`, on
  crates.io 2026-12-08, none yanked), its time and memory alone, which
  `brodo = "1"` admits; 2.0.0 (tag `5e49eb5`, on crates.io 2026-12-11); 2.0.1 (tag
  `45dcc18`, 2026-12-12), a fix of colino's STL reading alone; and 3.0.0 (tag `6816626`,
  2026-12-16, the latest there, none yanked; the remote `HEAD` `7e1a392`, its roadmap
  past it, opening its P17 on Hermite data through `pentola`'s operations). 3.0.0 breaks stampo's calls besides: `cache::to_bytes`, `write` and
  `Writer::create` take a `cache::WriteOptions` and no count of entries, cache files
  written at format version 3; `cache::from_bytes` keeps its signature (its CHANGELOG, and
  `crates/brodo/src/cache/` at v3.0.0). 2.0.0 breaks stampo: `analysis`, `morphology` and `AnalysisError` moved to
  a crate of their own, `pentola`, which `voids.rs`'s `closed_voids` and the public
  `EvalError::Analysis` reach (a CHANGELOG break when followed); `pentola` also holds the
  level-set operations taken from stampo's `grid/` (its ADR-0064), which Q39 asks about.
  A copy of stampo built on 2.0.0 by three imports and `pentola` as a dependency passes
  its 556 tests run without `--ignored`, and its grid's and Hermite data's bits are 1.4.0's
  for `s1 2`, `b1 5` and `s3 100` at a voxel of 1 (`xtask bits`, 2026-12-11), 44 normal
  dependencies against 40.
  Followed only once 2.0.0 is on crates.io (the owner, 2026-12-11).
  1.1.0 to 1.4.0 add without breaking, no format version changing (their CHANGELOG).
  Reached by what stampo calls, its tests passing unchanged: `cache.rs`'s writing put
  in one function for `cache::Writer`, and `topology.rs`'s remap rebuilt for
  `Remap::between` (1.3.0). Used by `voids.rs` (M5 closed voids, ADR-0048): `Labels::leaf`,
  `tile` and `outside` (1.4.0) and `analysis::label` no longer refusing leaves spread far
  apart (1.3.0). Bearing on later work, not used yet: `Remap::between` and
  `Topology::union` (1.3.0), for the review's check of `layers.rs`. The rest is behind
  the `archive` and `vdb` features stampo leaves off, or in colino and mestolo.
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
    stampo checks it, and how, is the human's to decide.
  - `thin_walls` compares a medial voxel's depth, short of the wall's half thickness by
    the voxel's distance from the medial surface: a wall thicker than the minimum by less
    than twice that may be reported (`spikes/thin-walls`, ADR-0025): M1's impeller at
    1 mm, its blades 0.6 at their leading edges and 1.0 at their trailing edges by design,
    reports 24 voxels at 0.6 and 59 at 1.0, from radius 11.77 to 38.27, leading edge to
    trailing (2026-12-04, at `227a905`), 7 and 56 before the depth was the QEF mesh's
    (2026-10-26). How far the distance reaches, and whether the check allows for it, is the
    human's to decide.
  - The golden images were made on aarch64-apple-darwin; std's sine and cosine may round
    otherwise on x86_64-unknown-linux-gnu and change a pixel there (ADR-0017).
  - arris refuses to fuse solids crossing one another, 56 of M1's blades or two scrolls
    (`OpError::Internal`, a degenerate section), which are then written apart (ADR-0030).
  - A shell's wall thinner than about half the voxel is lost, and nothing says so: Q26's
    gyroid sheet at a voxel of 0.5 has 5870 crossings alone, 5074 hollowed to 0.1 or 0.2,
    9640 to 0.25 and 8008 to 0.4 (`spikes/q26-sheet-shell-normal` at `227a905`, the sheet
    alone and 0.25 by a copy of it given those cases, 2026-12-04); at 0.1 it had none before a shell's surface was taken by Hermite data and
    a QEF (2026-11-23). What the 5074 crossings bound is unmeasured.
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
    check 0.02 s (2026-12-04, ADR-0040); the parts' binary took 270.2 s at the
    retrospective of 2026-12-17 (`tests.py --version`), within 10 % of its 300 s.
  - A row of 10 000 cubes hollowed (`xtask boundary s3 10000`) takes 28.60 s and 3.53 GB
    (`boundary.py`, 2026-12-17), 9.95 s and 1.81 GB before a shell's surface was taken by
    Hermite data and a QEF (0803b60, ADR-0045); its figure is raised (ADR-0043), its memory
    within 0.47 GB of the probe's 4 GB stop.
  - A sample within rounding of a face and not on it, or within 3.863e-10 of a torus whose
    curve's nearest point is searched, has its sign taken by f64, which a test leaves
    unjudged (ADR-0044 item 6): M3's bracket has 25 such SDF samples and 17072 of Hermite
    data's in Q29b's bed at `f5e38cd` (2026-11-28), unmeasured since Hermite data's paths
    changed (Q30, M9), Q29b needing a patched copy. `tests/ties.rs` holds neither `m3` nor
    `row`, whose step 0.3 is no dyadic rational, their references needing exact arithmetic.
  - A sphere's nearest points on its revolved NURBS half circle dominate its time
    (`curve::blended`, `outward_off_axis`, `curve::minimum`, by `sample`, dev profile): the
    hollowed sphere's Hermite data 32.6 s of its 42.0 s, its thickness field 25.8 s
    (2026-12-05).
  - `stampo-brep`'s reader sets a STEP file's length against `ReadLimits::bytes`, then
    copies the file whole (`read.rs`'s `metadata`, then `fs::copy`): one that grows between
    the two is read past the limit, seen when two runs of `tests/read.rs` wrote one file at
    once (2026-12-23).
- **Since the last retrospective** (PLANNING.md §7; at most 5 lines):
  - M6's input boundary: M3's halving found to walk the knots still, unseen by M3's, M4a's
    and M9's reviews, no probe case holding a long law (2026-12-23).
  - Version 0.11.0, M6 closed (2026-12-23).
  - Q39's spike run five times: voids timed on a solid holding none, two suites at once
    writing one scratch file, then pentola's second way to mass missed (2026-12-23).
- **Units since the last retrospective**: 2 (at most 5)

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
- [x] `stampo-brep`, writing with truck, then arris (ADR-0030), a unit for each kind of root:
  - [x] W1: a thickening of a ruled surface; `stampo-brep` in `LAYERS`, truck's two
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
- [x] STEP reading in `stampo-brep` through OpenCASCADE run as a program (ADR-0018,
      ADR-0030): its triangulation grouped by face, in `stampo-brep`'s own mesh type; `stampo-brep` joins `UNTRUSTED_INPUT`, with a fuzz target per way it reads (TESTING.md T6)
- [x] **Accepted when** STEP is written by arris and read through OpenCASCADE run as a
      program (ADR-0030)

### Done after M2, in no milestone

- [x] Offset and smoothing: `offset`, `closing` and `opening` on an SDF (ADR-0032, amended)
- [x] TPMS: the node, the representability type and Hermite data (ADR-0033)
- [x] Hermite data beside the SDF (ADR-0020), in four units, H1 to H4

### M3 to M9 — A general kernel's basics, set by the owner (2026-11-08, 2026-11-22)

Those closed below by number, those open in §1's order of work. Scaling is uniform only. Blends, shells and lattices are
SDF only (ARCHITECTURE.md §4.3) until a spike shows arris builds their B-rep. Every
milestone ends as M0 to M2 did: its retrospective and refactoring (PLANNING.md §7), the
input boundary reviewed (TESTING.md T10, ADR-0024), every fuzz target 900 s with no finding
(TESTING.md T6), and its version (TESTING.md V2).

### M3 — Placement and the Boolean intersection

- [x] Spike: arris's `common` and `transform` on stampo's solids (answers Q11;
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
      and `shell` on stampo's solids (answers Q13, ADR-0035)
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
- [x] The interpolation in `stampo-param`, `fit.rs` calling it with its bits kept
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

p is a `Parameter` node, the sensitivity taken at a point first, a field valued from a mesh
refused (the owner, 2026-12-05).

- [x] Spike: ∂φ/∂p by a dual number in p carried beside the graph's numbers, against
      differences of the field, at ties, and its cost (`spikes/q38-sensitivity`, Q38)
- [x] Spike: ∂φ/∂p through a nearest point's search, a scroll's angles and centre z, a
      loft's sections' `at` and a field found numerically moved by p
      (`spikes/q38b-search`, Q38b, the owner splitting it from Q38, 2026-12-05)
- [x] ∂φ/∂p for a parameter p, in the public API (ARCHITECTURE.md §4.5, ADR-0015): at
      points, a search's foot refused (first unit, 2026-12-05); a search's foot carried
      (second unit, 2026-12-07)
- [x] Retrospective and refactoring (PLANNING.md §7)
- [x] The input boundary reviewed (TESTING.md T10, ADR-0024)
- [x] Every fuzz target 900 s with no finding (TESTING.md T6)
- [x] **Accepted when** a sensitivity matches a finite difference of the SDF within a bound
      measured first

### M5 — Measurements for making

Each process's rules and thresholds stay the user's (ADR-0011, amended). Mass properties
come first, for strength and output estimates, which stay the user's (the owner,
2026-11-22). In two halves (the owner, 2026-11-29): the first, a solid's own measurements,
ahead of Q30f, since they take its sign and zero set alone; the second, those of an
offset's, an opening's, a closing's and a shell's results, after Q30's redesign, which
those take. The slope and the view are left to the process measurements (§1, the owner,
2026-11-30).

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
- [x] Spike: the slope of faces from the SDF, the mesh's normals against Hermite data's, each
      against closed forms at 1/12.5 to 1/100 (answers Q40; `spikes/q40-slope`, ADR-0056)
- [x] The slope of faces against a given direction (a draft angle, an overhang):
      `facets(&sdf)`, `area_between` (ADR-0056)
- [x] Spike: whether a facet is seen from a direction, rays over the grid, a depth map and
      rays against the DC mesh, each against closed forms traced at 1/25 to 1/100 (answers
      Q14; `spikes/q14-visibility`, ADR-0057)
- [x] Whether a region is seen from a given direction (parting, cores): `Visibility`,
      `seen` (ADR-0057)
- [x] Closed voids, by brodo's `analysis::label` (`closed_voids(&sdf)`, ADR-0048)
- [x] A field of wall thickness, without `thin_walls`'s limit of twice the band
      (`thickness_field`, `ThicknessField`, ADR-0025, ADR-0045)
- [x] Spike: M1's casing's mass properties and both parts' areas against arris's B-rep, the
      reference's error by d and by twice its fitted points, the SDF's at four voxels each
      (answers Q41; `spikes/q41-m1-parts-reference`, ADR-0058)
- [x] Spikes: the thickness field's cover of a wall's faces, its medial balls widened and
      corrected across the wall (answers Q43 and Q43b; `spikes/q43-thickness-cover`,
      `spikes/q43b-thickness-medial`, ADR-0025)
- [x] Retrospective and refactoring (PLANNING.md §7)
- [x] The input boundary reviewed (TESTING.md T10, ADR-0024)
- [x] Every fuzz target 900 s with no finding (TESTING.md T6)
- [x] **Accepted when** M1's parts are measured by each, against references worked out
      apart from the code: the casing's mass properties and both parts' areas against
      arris (ADR-0058), closed voids and the thickness field against the design
      (ADR-0048, ADR-0025), the casing's slope and visibility against arris's
      tessellation (ADR-0056, ADR-0057), the impeller's reported, not judged (the owner,
      2026-12-19)

**The second half**

- [x] The measurements of an offset's, an opening's, a closing's and a shell's results,
      within the first half's bounds, after Q30's redesign (`tests/m5_{offset,opening,closing,shell}.rs`)

### M6 — Lattices

- [x] Spike: the cost of evaluating many struts, every strut at each point, a list a
      region and the cells' struts at each point (answers Q15; `spikes/q15-lattice`,
      ADR-0059)
- [x] A beam lattice node: its unit cells and a law of strut radius, SDF only
      (`Node::Lattice`, ADR-0059)
- [x] Retrospective and refactoring (PLANNING.md §7)
- [x] The input boundary reviewed (TESTING.md T10, ADR-0024)
- [x] Every fuzz target 900 s with no finding (TESTING.md T6)
- [x] **Accepted when** a part filled with a graded lattice is written as SDF and STL, its
      STEP refused (ADR-0059)

## 3. Open questions and spikes

Each question is answered by a spike's measurement and an ADR, never in passing by an
implementation (PLANNING.md §2). An answered question, and the spike that answered it, is
in its ADR ([docs/adr/README.md](docs/adr/README.md)); Q5, a question of scope, is in §4.

| # | Question | Current proposal | Answered by |
| :--- | :--- | :--- | :--- |
| Q44 | Against arris's B-rep, do M1's parts' slope and visibility hold ADR-0056's and ADR-0057's figures at h 1, within a test's CPU? | the casing, by the rule as amended by the owner (2026-12-19): levy1° on the lattice within 2.4e-2, off it within 7.026e-3; none hidden read seen; the impeller reported, not judged | `spikes/q44-m1-slope-visibility` (run 2026-12-19), ADR-0056 and ADR-0057 rewritten |
| Q45 | Which normal does a Hermite crossing take where a ridge between two faces lies on a lattice plane, M1's casing's at z = 4 reading their bisector, and how is a ridge's strip told to the user? | not set; the product unchanged by Q44 (the owner, 2026-12-19) | a spike |
| Q46 | How is a wall thickness field's time bounded on thick solids, a cube of 150 at h 1 taking 24.59 s and one of 200 past 60 s, each inside voxel set against every medial ball binned in its leaf, which the region budget does not count? | not set: M5's review (ADR-0043, 2026-12-20) | a spike |
| Q39 | Does stampo's `grid/` hand its level-set operations to brodo 2.0's `pentola`, which took them from it and changed them: Booleans splitting an upper node's tiles, Hermite data optional, a BVH's nearest search, a lattice's origin, a blend past the band refused rather than widened? What stays: the dual numbers (`Dual`, `Sens`), the sources grid, the joins the grid shares with the pointwise field (`grid/csg.rs`'s `round`, `bevel`, `blended`, bit for bit)? Which bits change? | the sources grid dropped (`evaluate_with_sources`, `Sourced`, ADR-0026), the faces named by the pointwise field alone (the owner, 2026-12-11); the duals kept in stampo. Measured against 3.0.0: Booleans, blends, chamfers and voids keep every bit; offsets and shells keep stampo's errors only from a mesh not repaired, which 3.0.0 does not offer, in about half the time and a fifth more memory; Dual Contouring needs the crossings' groups; mass without Hermite data is stampo's own sum, the same but for the inertia's rounding, and by the mesh loses walls under two voxels | `spikes/q39-pentola` (run 2026-12-23), ADR-0060 |
| Q24 | How many points across does a blade's B-rep take for its faces to lie within 10⁻⁴ of its zero set, the distance growing with its skew past `tests/write.rs`'s 0.906? | 29 for every blade (ADR-0030) | a spike before a blade skewed past 0.906 is built |
| Q9 | Were brodo to hold a grid finer in places, which it does not (the owner, 2026-11-04): where does stampo refine, and how are the band, the budget, Hermite data and sources held across levels? | stampo chooses where, knowing the exact shapes (a wall thinner than k·h, a small radius, a node's own choice), the same input refining the same places | a spike once brodo's form for it is known, not before (AGENTS.md, principle 3) |

## 4. Administrative items still open

Decisions of scope for the human, each recorded in an ADR when made.

- **Q5**: when the `rhai` escape hatch (ARCHITECTURE.md §4.6) arrives. Proposed: after 1.0.
- **Before 1.0**, for its plan, set by the owner (2026-11-21), neither needed now:
  mutation testing (brodo's TESTING.md T11 and `mutants.py`), hours long, its range and
  when it runs written within the machine's limit of one heavy computation at a time;
  and the public API's compatibility checked between versions (brodo's V9 and
  `semver.py`, cargo-semver-checks).
- **Held** by the owner (2026-12-04): moving parts of `grid/` that brodo could hold (its
  OpenVDB-tools-like operations) to brodo, and the criterion by which such a part counts
  as finished; neither planned until the owner takes it up. brodo 2.0.0 holds them in
  `pentola` (2026-12-11): whether stampo uses them is Q39.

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
| 0.8.0 | 2026-12-04 | M7, M9 |
| 0.9.0 | 2026-12-12 | M8 |
| 0.10.0 | 2026-12-20 | M5 |
| 0.11.0 | 2026-12-23 | M6 |
