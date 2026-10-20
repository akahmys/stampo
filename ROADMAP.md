# Roadmap

Where the work is, what is next, and what is still open. Rules are in the phase documents;
the design is in [ARCHITECTURE.md](ARCHITECTURE.md).

## 1. Status

Overwritten at the end of every unit of work (PLANNING.md §1). History is in git.

- **Done**: the revolution: `Node::Revolution`, a profile in the (ρ, z) half-plane with
  ρ ≥ 0, its checks shared with the extrusion's; its distance is the profile's in the
  half-plane through the point, edges on the axis left out, which the cylinder's reference
  showed. Checked as a cylinder and as a ring, and in the determinism test.
- **Next**: M0's example impeller from a shape graph, and its first golden cross-section
  (TESTING.md T7), planned first (PLANNING.md §5); then M0's retrospective.
- **Unresolved problems**: the number of regions an evaluation considers, and the copies of
  a pattern, have no limit: a large node at a small voxel size, or a large count,
  allocates without bound, before any error. A limit in
  `Settings` is a decision for the human, needed before `stampo-param` reads untrusted
  graphs. `evaluate` returns no `GridMeta`, since that needs a unit the graph does not
  carry; `Settings::voxel_to_world` gives its transform. A profile that crosses itself is
  not refused, and its distances are then not exact. The determinism test takes 8 s in
  debug (2026-10-21), and grows with each node added to it.

## 2. Milestones

Every milestone closes with a retrospective and refactoring (PLANNING.md §7) and a fuzz
round with no finding (TESTING.md T6), before its version is set (TESTING.md V2).

### M0 — The smallest graph to an SDF

- [ ] Nodes: cylinder, extrusion, revolution, circular pattern, union
- [ ] Canonical serialization and the graph hash (ARCHITECTURE.md §4.4); with the first
      reading of a serialized graph, `stampo-param` joins `UNTRUSTED_INPUT` in
      `scripts/audit/project.py`, with its fuzz target (TESTING.md T6)
- [ ] SDF evaluation of the graph into a brodo `Grid`
- [ ] The smallest version of the interface (ARCHITECTURE.md §7)
- [ ] The first golden image (TESTING.md §1, T7)
- [ ] Retrospective and refactoring (PLANNING.md §7)
- [ ] Every fuzz target 900 s with no finding (TESTING.md T6)
- [ ] **Accepted when** the SDF of the example impeller (cylindrical blades in a circular
      pattern) is generated from a shape graph, and checked in a cross-section PNG

### M1 — Templates, curved blades, STL

- [ ] Nodes: curves, distributions, the meridional map, thickening, solids of revolution,
      sweeps
- [ ] STL output
- [ ] Minimum wall thickness check
- [ ] Representability flags (ARCHITECTURE.md §4.3)
- [ ] The source-node field (ARCHITECTURE.md §5.2)
- [ ] Templates (ARCHITECTURE.md §4.2)
- [ ] Retrospective and refactoring (PLANNING.md §7)
- [ ] Every fuzz target 900 s with no finding (TESTING.md T6)
- [ ] **Accepted when** the example impeller with curved blades and a volute casing are
      written as templates, and output as SDF and STL

### M2 — B-rep and STEP

- [ ] Spike: truck's loft of blade surfaces and its STEP output, time-boxed to about two
      weeks (answers Q2)
- [ ] `stampo-brep`, by whichever means Q2's ADR chose; it joins `LAYERS` in
      `scripts/audit/project.py`
- [ ] Retrospective and refactoring (PLANNING.md §7)
- [ ] Every fuzz target 900 s with no finding (TESTING.md T6)
- [ ] **Accepted when** STEP is written, or the decision to switch to an external process
      is recorded in an ADR

### M3 and later — By users' requests

Prioritized by what users ask for; each becomes a milestone of its own when chosen.

- Offset and smoothing (redistancing, Q3)
- TPMS and lattices
- Casting constraints: draft angle, cores
- Dual Contouring with a QEF
- Shape sensitivities by dual numbers (ARCHITECTURE.md §4.5)
- `show()` (ARCHITECTURE.md §5.3); needs `piatto` in brodo

## 3. Open questions and spikes

Each question is answered by a spike's measurement and an ADR, never in passing by an
implementation (PLANNING.md §2).

| # | Question | Current proposal | Answered by |
| :--- | :--- | :--- | :--- |
| Q2 | How is the B-rep built? | truck, if the spike passes; otherwise an external process (such as OpenCASCADE) exchanging files | the truck spike (M2) |
| Q3 | After which operations is the SDF redistanced? | a policy per kind of operation | a spike, before offset and smoothing |

Q1 (where stampo lives) is answered: its own repository (ADR-0011). Q4 and Q5 are questions
of scope, not measurement, and are in §4.

| Spike | What | Answers |
| :--- | :--- | :--- |

## 4. Administrative items still open

Decisions of scope for the human, each recorded in an ADR when made.

- **Q4**: what the expression language of scalar nodes covers. Proposed: arithmetic and
  basic functions only. Needed before the expression node.
- **Q5**: when the `rhai` escape hatch (ARCHITECTURE.md §4.6) arrives. Proposed: after 1.0.

## 5. Releases

Each version, per TESTING.md V2 and V3.

| Version | Date | Milestones closed |
| :--- | :--- | :--- |
