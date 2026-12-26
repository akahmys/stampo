# ADR-0053: Grid operations sit in a module of `stampino` that names nothing outside it, ready to move to brodo

- **Status**: Accepted
- **Date**: 2026-12-02, rewritten 2026-12-25

## Context

`stampino` holds two kinds of code in one flat `src/`: evaluating a shape graph (instances,
placement, rasterizing, the pointwise evaluator, Hermite data from the shapes, sources,
face names, the shapes' fields) and operating on what evaluation gives, brodo's grids,
Hermite data and meshes (Booleans, offsets and shells, meshing, mesh repair, measurements).
The second is what a sparse-volume library's tools are, and the owner means to move it to
brodo in time. Nothing now keeps it apart from the first but habit.

Measured on 2026-12-02 (`use` lines of `crates/stampino/src/*.rs`): `csg`, `layers`,
`mesh`, `qef`, `repair`, `offset`, `shell`, `thickness`, `voids`, `mass`, `stl`, `vector`
and `scalar`, 3,560 of the crate's 11,940 lines (`wc -l`), use `stampino_param` only in
`csg`'s `Blend::of(graph, …)`, `qef::redistance`, `thickness::{thin_walls,
thickness_field}`, `mass::estimated` and test modules, and of the rest of the crate only
`error::EvalError`, `Sdf` and `Settings`: of `Settings`, `voxel_size`, `voxel_to_world`,
`band_width` and `max_regions`; of `EvalError`'s variants, 11 in their production code
(`MeshTooLarge`, `OffsetOverBudget`, `NoHermite`, `NoVolume`, `SourcesApart`,
`InvalidSetting`, `UnsupportedTile`, `Analysis`, `Field`, `NotFinite`, `Tree`).

The move itself was weighed and not taken now. Of the 89 commits touching
`crates/stampino/src`, 6 touched only these modules and 42 touched them and the rest
(`git log`, 2026-12-02; `error.rs`, `settings.rs` and `lib.rs` counted with the rest);
of the last 40, 3 and 23. In brodo, every such change would wait on a brodo release, and
`Layers`, `Nearest`, `dc_mesh`, `Dual` and their kin would become brodo's public API
while their shape is still changing.

## Decision

- The graph-free modules move to `crates/stampino/src/grid/`: `csg`, `layers`, `mesh`,
  `qef`, `repair`, `offset`, `shell`, `thickness`, `voids`, `mass`, `stl`, `vector` and
  `scalar`. Their public paths stay by `pub use` in `lib.rs`, so no user's code changes.
- `grid/` is written as brodo would hold it. Its production code, each file up to its
  `#[cfg(test)]` module, names no `crate::` path outside `crate::grid`, no `super::` past
  it, and of the crates `stampino`'s manifest names `brodo`, brodo's `pentola` and `colino`,
  and `thiserror` alone. Test modules may build graphs. The two were added on 2026-12-25,
  ADR-0060 having handed operations over to `pentola`, whose meshes are `colino`'s.
- It has its own error, `grid::OpError`, holding the ten variants its code raises, each
  like `EvalError`'s of the same name, which `EvalError` takes variant for variant by
  `From`, so that a user matches what they matched before; its own parameters,
  `grid::Lattice` (voxel size, band width and most regions, the voxel-to-world transform
  worked out from them), which `Settings::lattice` gives; and a blend's operation as its
  own `csg::Hard`, which `stampino_param::BlendOperation` is mapped to outside it. Its
  functions take brodo's types (`Grid`, `Hermite`) and a transform in place of `Sdf`.
- What takes a graph, the settings or an `Sdf` stays outside, calling `grid/`: `evaluate`'s
  joins and a Boolean's kind (`Boolean::of`, now `boolean` in `lib.rs`); and the public
  modules `mass`, `mesh`, `stl`, `thickness` and `voids` and the root's `redistance` and
  `dual_contouring`, each its signature unchanged, its types re-exported from `grid/`.
  `scalar` and `vector` are re-exported whole.
- The rule is CODING.md Rule 23, enforced by a check in `scripts/audit/source.py` reading
  production code with its strings and comments blanked, the module and the crates it may
  name set in `scripts/audit/project.py`'s `SEALED`.

## Consequences

The boundary is held by the audit, and the public API does not change. After the move
`grid/` holds 3,521 lines of the crate's 12,279 (`wc -l`, 2026-12-02), the error and the
lattice among them; the crate grew by 339 lines, the wrappers' six files holding 323,
most of them the doc comments the public functions keep. Moving `grid/` to
brodo later is moving files, their tests and their PROVENANCE.md rows, and replacing
`crate::grid` by `brodo`'s path; when is decided by the count of commits touching `grid/`
alone, in an ADR of its own, which also moves "The sparse volume data structure itself"
in ARCHITECTURE.md §1 to cover them. Until then, a grid module needing more of the graph
side fails the gate: the need is met by passing the value in. Comments in `grid/` naming
stampino's ADRs and sections are rewritten at the move, which this ADR does not check.
The move and the rule land as two commits, the move first, since a change to a rule
stages nothing under `crates/*/src/` (`commit_msg_check.py` item 9); both were measured
with the whole gate on a copy of the tree, one after the other, before acceptance.

## Done so far

- The move: `grid/`, its `OpError` and `Lattice`, the wrappers outside it, PROVENANCE.md's
  rows and ARCHITECTURE.md §5 (2026-12-02).
- Rule 23 and its check in `scripts/audit/source.py`, its known-answer cases in
  `selftest.py`, shown to fire by three breaks: a `crate::` path, a `super::` from the
  module's root and `stampino_param` (2026-12-02).
- The gate's step running `source.py` names the rules it holds, AUDITING.md §1's row for
  it, 23 among them (2026-12-02).
- `grid/voids.rs`, the Booleans of `grid/csg.rs` and the moments of `grid/mass.rs` gone,
  `pentola`'s in their place, called by `voids.rs`, `csg::join` and `mass.rs`; a blend's
  formulas and the area stay (2026-12-25, ADR-0060).
- `grid/repair.rs`, `grid/mass.rs` and the solver of `grid/qef.rs` gone, `pentola`'s in
  their place, called by `qef::dc_mesh`, `qef::repaired_mesh` and `mass.rs` (2026-12-26,
  ADR-0060).
- The mesh search of `grid/nearest.rs`, the grids of `grid/offset.rs` and `grid/shell.rs`
  and `grid/qef.rs`'s redistancing gone, `pentola`'s in their place, called by those files;
  a point's value and gradient stay (2026-12-27, ADR-0060).
- `pentola` and `colino` allowed (2026-12-25), measured on a copy of the tree moved to
  brodo 3.1.0: the whole gate passed with them, and without them the check failed on
  `grid/error.rs` and `grid/voids.rs`, each naming `pentola`.
