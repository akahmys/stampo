# ADR-0053: Grid operations sit in a module of `stampino` that names nothing outside it, ready to move to brodo

- **Status**: Proposed
- **Date**: 2026-12-02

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
  `#[cfg(test)]` module, names no `crate::` path outside `crate::grid`, no
  `stampino_param`, and no crate but `std`, `brodo` and `thiserror`. Test modules may build
  graphs.
- It has its own error, `grid::GridError`, holding the variants its code raises, and
  `EvalError` wraps it by `From`; its own parameters, `grid::Lattice` (voxel size, the
  voxel-to-world transform, band width and most regions), which `Settings` gives. Its
  functions take brodo's types (`Grid`, `GridMeta`, `Hermite`) in place of `Sdf`.
- What takes a graph or an `Sdf` stays on the graph side, calling `grid/`: `evaluate`'s
  joins, `redistance`, `thin_walls`, `thickness_field`, `mass::estimated`, and the public
  `mass_properties`, `surface_area`, `surface_nets`, `dual_contouring` and `closed_voids`
  as they are now. `Blend::of` takes the blend's operation and radius in place of the graph.
- The rule is CODING.md Rule 23, enforced by a check in `scripts/audit/source.py` reading
  production code as Rules 2, 15 and 19 do, the module and the crates it may name set in
  `scripts/audit/project.py`.

## Consequences

The boundary is held by the audit, and the public API does not change. Moving `grid/` to
brodo later is moving files, their tests and their PROVENANCE.md rows, and replacing
`crate::grid` by `brodo`'s path; when is decided by the count of commits touching `grid/`
alone, in an ADR of its own, which also moves "The sparse volume data structure itself"
in ARCHITECTURE.md §1 to cover them. Until then, a grid module needing more of the graph
side fails the gate: the need is met by passing the value in. Comments in `grid/` naming
stampino's ADRs and sections are rewritten at the move, which this ADR does not check.
Before acceptance, the move and the check are measured with the whole gate on a copy of
the tree (`scripts/audit/copy_gate.py`), and the check is shown to fire once
(TESTING.md T3).
