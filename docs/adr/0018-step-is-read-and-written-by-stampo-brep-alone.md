# ADR-0018: STEP is read and written by stampo-brep alone

- **Status**: Accepted
- **Date**: 2026-10-22

## Context

M2 planned writing STEP from `stampo-brep` (ROADMAP.md, Q2). Reading STEP was not planned.
The owner decided that reading belongs with writing, so that the dependence on a B-rep
kernel (truck, or the external process Q2 falls back to) stays in one crate; on brodo's
side, `colino` takes no STEP.

Measured for this record (2026-10-22):

- `colino`'s public `Mesh` (brodo at the pinned `rev`, `crates/colino/src/mesh.rs`) holds
  vertices, triangles and the file's unit; no group per triangle. Since then (brodo's
  CHANGELOG, Unreleased, read 2026-10-24) it gains a group per triangle; option a1 was not
  revisited.
- crates.io lists `truck-stepio` 0.3.0 under Apache-2.0, described as reading and writing
  STEP. How well it reads is not measured; its source is not read yet.
- `UNTRUSTED_INPUT` in `scripts/audit/project.py` names crates, not modules.
- S1 covers data as well as code. `deny.toml`'s allow-list holds CC0-1.0 and the permissive
  software licences, and no CC-BY licence.
- What each STEP application protocol holds was not looked up: ISO 10303 is not public, and
  the licences of published EXPRESS schemas are not checked.

## Decision

The owner's:

- `stampo-brep` writes and reads STEP. No other stampo crate handles STEP, nor does
  `colino`.
- The first version of reading gives (1) a STEP file as `stampo-brep`'s B-rep, and (2) that
  B-rep triangulated, each triangle carrying a group naming the face, or the shell, it came
  from.
- Turning that mesh into an SDF is `colino`'s, and joining the two is the user's:
  ARCHITECTURE.md §1 is unchanged.
- Not in the first version: Booleans of B-reps, and combining a B-rep read with generated
  shapes as B-reps to write STEP again; they are considered when asked for.
- A STEP file is untrusted input: the crate that reads it joins `UNTRUSTED_INPUT` and has a
  fuzz target per way it reads (TESTING.md T6). What it cannot read is refused by a
  structured error naming the entity and its instance number.
- Q2's spike measures reading as well as writing. If writing moves to an external process,
  reading moves to the same one.

Open, for the owner to choose (chosen below, 2026-10-22):

**a. The mesh's type.**
- a1. `stampo-brep`'s own: vertices, triangles, and a group per triangle with the groups'
  names. `stampo-brep` still depends on `stampo-param` alone (ARCHITECTURE.md §2); the user
  copies it into `colino`'s `Mesh`.
- a2. `colino`'s `Mesh`. `stampo-brep` depends on `colino`: a new dependency (CODING.md
  Rule 20) and a change to the table of ARCHITECTURE.md §2. CODING.md Rule 11 orders the
  workspace's crates and does not refuse it, but ADR-0011's amendment ("stampo does not
  depend on `colino`") must say whether it means the crate or the project. Since `Mesh`
  holds no group, the groups are returned beside it, or `colino` gains them by its owner.

**b. A node for a B-rep read.**
- b1. None for now: `stampo-brep`'s API only.
- b2. A "B-rep input" node. Its SDF needs a mesh turned into an SDF, which ADR-0011's
  amendment gives to `colino` alone, so either `stampo` depends on `colino` (reversing that
  amendment) or the node is B-rep only: a second kind of representability, the converse of
  ADR-0013's SDF-only, which `stampo`'s evaluator refuses at compile time. For ADR-0014's
  hash, the node holds the file's bytes, or their hash, in its canonical serialization; a
  path alone would let the same hash name two shapes. `stampo-param` depends on `serde`
  alone, so the node holds bytes or a hash, never a parsed B-rep.

**c. What STEP is read.**
- c1. What the spike measures truck to read, the first version accepting that subset.
- c2. Application protocols (AP203, AP214, AP242) and entities the owner names before the
  spike, once their sources are checked under S1.

**d. Units.** A STEP file states its unit of length; a graph has none (ROADMAP.md §1).
- d1. The caller states the unit wanted; values are converted, and a unit not known is
  refused.
- d2. Values as the file has them, with the file's unit returned, as `colino`'s `Mesh` does.
- d3. Graphs gain a unit first, and values are converted to it.

**e. Which crate joins `UNTRUSTED_INPUT`.**
- e1. `stampo-brep` whole: CODING.md Rule 3 bans indexing in its writing as well.
- e2. Reading in a crate of its own under `stampo-brep`'s name, if "stampo-brep reads" allows
  it.

**f. Sample STEP files, which S1 covers.**
- f1. Only files under a licence on the allow-list (CC0-1.0, MIT and the like).
- f2. Files made for the tests, by hand; files made by `stampo-brep`'s own writing test
  reading only against that writing.
- f3. A data licence such as CC-BY added to the allow-list: a change of rule (ADR-0005,
  ADR-0007).

**g. The spike's time box**, about two weeks for writing alone.
- g1. Extended to hold reading.
- g2. Two weeks for writing, then a time box of its own for reading.

**Chosen** by the owner (2026-10-22): a1, `stampo-brep`'s own mesh type; b1, no node for
now; c1, the subset the spike measures truck to read; d1, values converted to the unit the
caller states (ADR-0019's r1); e1, `stampo-brep` whole joins `UNTRUSTED_INPUT`; f1 and f2,
sample files under allow-listed licences or made by hand; g2, writing's two weeks first,
then reading in a time box of its own.

## Amendment (2026-10-27, reading by OpenCASCADE)

Q2's reading spike measured truck reading 10 of 19 files as it should: it refuses every
face with a seam, reads no unit or placement and drops faces' names
(`spikes/q2-truck-read/REPORT.md`). Its corpus was files made for it, by OpenCASCADE, and
the writing spike's (f2). The owner decided that reading is OpenCASCADE's, run as an
external process, writing staying truck's (ADR-0030): c1, the subset truck reads, no longer
bounds reading. That a file read gives a B-rep beside its triangulation is left to
reading's plan, OpenCASCADE giving back each face's triangles and name.

## Amendment (2026-10-30, a triangulation alone)

Reading's first unit gives a file's triangulation, each triangle with its face and the
faces' names, and no B-rep: the first decision's (1) is revised (ADR-0030, amended).

## Amendment (2026-10-30, stampino-brep joins UNTRUSTED_INPUT)

As e1 chose, `stampino-brep` joined `UNTRUSTED_INPUT` (`scripts/audit/project.py`) in the
unit that fuzzes what it reads: `stampino_brep::take`, public for that, takes what DRAWEXE
gives back, and `fuzz/fuzz_targets/read_output.rs` feeds it any bytes, framed as DRAWEXE's
output and files, from three seeds of DRAWEXE's real output, a test keeping each accepted.
Measured (2026-10-30) with the whole gate on a copy of the tree with the change applied:
Rule 3 and the fuzzer's check pass, the writing's indexing removed first (R0); broken once
by a slice in `read.rs`, Rule 3 reports it. The target ran 60 s with no finding, 1 036 358
inputs, 0.51 GB at most, its corpus holding 4 inputs of 741 accepted.

## Consequences

Once accepted: ARCHITECTURE.md §2 and §6 say that `stampo-brep` reads STEP; ROADMAP.md's
M2 and Q2 carry reading; the crate chosen by e joins `UNTRUSTED_INPUT` when it is made.
Until then the design is unchanged.
