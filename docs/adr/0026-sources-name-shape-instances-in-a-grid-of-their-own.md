# ADR-0026: Sources name shape instances, in a grid of their own

- **Status**: Superseded by ADR-0060
- **Date**: 2026-10-24, rewritten 2026-11-24, superseded 2026-12-25

## Context

ARCHITECTURE.md §5.2 asked for a field naming, at each point, the node that decides the
shape there. What it names, how it is held, which operand wins a tie, and what names a
point no shape decides were open.

## Decision

The human decided, from the plan:

- A source is a shape instance, its node and its turn about z, so that a pattern's copies
  are told apart, as ADR-0020 groups Hermite data by copy. Faces within a node wait for
  Hermite data.
- A union takes the source of the operand whose value is strictly smaller; on a tie, the
  earlier operand's, so that the field does not depend on rounding at a seam.
- The sources are asked for by `evaluate_with_sources`, apart from `evaluate`, so that
  `Sdf` gains no optional part and the SDF is the same bit for bit.

Measured while building it:

- The plan put the sources in a second field on the SDF's topology. brodo's `Grid` is
  made empty and edited by a closure that does not hand out its remap (its public API at
  the pinned `rev`), so a second field cannot follow its edits. The sources are a
  `Grid<u32>` of their own, edited with the same edits; brodo numbers leaves in the
  Morton order of their origins, so the two match leaf for leaf, which is checked.
  brodo 1.3.0 gave `Grid::from_parts` and `Grid::replace`, and the review of the whole
  asked whether that order was still needed (the owner, 2026-11-18). It was not
  (2026-11-24): the sources grid is made on the SDF's topology, each edit is committed
  once and its remap given to both, and the two hold one topology, which a test shows
  through a union, a difference, a blend's band, a shell and a TPMS, the leaf and tile
  counts' check gone. M1's impeller with sources at a voxel of 0.5 took 2.953 to 3.252 s
  and about 45 MB, as before, 2.896 to 3.210 s.
- A voxel in a leaf whose value is clamped to the band's named a shape when rasterized
  alone and nothing after a union. `Source::Beyond` is defined as such a voxel: no
  shape's surface is near; `source_at` reads the SDF's value first.

## Consequences

Keeping sources adds four bytes a voxel and the remap of a second field, its topology
edited once with the SDF's since 2026-11-24; `evaluate` pays neither.
