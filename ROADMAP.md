# Roadmap

Where the work is, what is next, and what is still open. Rules are in the phase documents;
the design is in [ARCHITECTURE.md](ARCHITECTURE.md).

## 1. Status

Overwritten at the end of every unit of work (PLANNING.md §1), but for the two
retrospective entries, which grow until a retrospective empties them (PLANNING.md §7).
History is in git.

- **Done**: writing's fourth unit's third part (M2, W4c; ADR-0030, amended): a closed curve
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
- **Next**: the twelfth retrospective, five units since the last (PLANNING.md §7); then
  writing's fifth unit (M2, W5), the scroll, M1's volute. M1's impeller's blades and hub,
  a thickening and a revolution along the axis, are written already.
  - A revolution leaving the axis at a cone's apex is refused, not built: truck writes the
    apex's faces with a point for an edge, and OpenCASCADE reads them short (ADR-0030). The
  representability flags moved to M3, with the first SDF-only node (ADR-0013).
  - The Lipschitz constant's scaling is shown needed by no test: with L = 1 nine blades
    misclassified nothing (ADR-0028).
- **brodo** (checked 2026-10-28): pinned at its tag v0.5.0, commit `67a037c`, closing its
  P4, as it asks its users (its ADR-0040, ADR-0005); its `HEAD`, `90342e7`, untagged, adds
  only its ADR-0043, on what a test holds code to; `fa72208` before it added to
  what follows fixes to its Hermite check (a point past the `i32` range read as the
  background, a tile's faces checked at the cost of the nodes beside them) and to its
  readers' limits, and less memory and time with the same output (its CHANGELOG,
  Unreleased), none read as breaking stampino: not measured. Its `HEAD` of 2026-10-27,
  `b2cf92c`, held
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
  - A B-rep's check of a pattern's count against the limit, which keeps the walk's stack
    within it, is shown by no test: the count of solids refuses the same patterns after.
    A break removing both builds 1025 solids, 4.8 GB at most (2026-10-28).
  - `thin_walls` at 0.6 reports 7 voxels on one of the M1 impeller's trailing edges, 1.0
    thick by design (measured 2026-10-26, ADR-0025): the cause, voxel sampling at the
    blade's end or the thickening's inexact distance (ADR-0028), is not shown.
  - A graph carries no unit (ADR-0019, u2): one written in millimetres and evaluated in
    metres is a thousand times larger, with no error.
  - The golden images were made on aarch64-apple-darwin; std's sine and cosine may round
    otherwise on x86_64-unknown-linux-gnu and change a pixel there (ADR-0017).
- **Since the last retrospective** (PLANNING.md §7; at most 5 lines):
  - A break naming copies in reverse passed the test of each name's face: it checked the
    text against `face_names`, not the names against the copies' angles; the copies' test
    now checks their names.
  - A test held two checks of the limit, so a break's failure could not be told from the
    other's; it was split in two.
  - The limit's breaks ran 2000 solids, 9.0 GB at most, unforeseen and not first run
    smaller (PLANNING.md §6, 8); now 1025, 4.8 GB.
  - Two of W4a's break specs were wrong: one moved the disc to z_max but swept it up,
    not down; one expected a point past the ends, its height worked out in centimetres,
    not the millimetres the test checks. Both corrected and run again.
  - W4b's cone break failed at the face count, not the closure it was meant for; the
    closure is now checked first. T1's box let a profile not scaled pass; its corners too.
    W4c's specs named unit tests without their module path, so three breaks read as
    passing; one's waste the compiler removed. Named in full, wasted for real, run again.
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
- [ ] `stampino-brep`, writing with truck (ADR-0030), a unit for each kind of root:
  - [x] W1: a thickening of a ruled surface; `stampino-brep` in `LAYERS`, truck's two
        advisory exceptions and CoreFoundation (ADR-0005)
  - [x] W2: the circular pattern and the union, as solids apart
  - [x] W3: the composite
  - [x] W4a: the cylinder, exact (ADR-0030)
  - [x] W4b: a polygon's extrusion and revolution, exact (ADR-0030)
  - [x] W4c: curve profiles, exact (ADR-0030)
  - [ ] W5: the scroll; a difference needs a Boolean, put to the owner then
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
