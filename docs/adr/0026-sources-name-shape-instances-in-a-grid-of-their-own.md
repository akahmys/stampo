# ADR-0026: Sources name shape instances, in a grid of their own

- **Status**: Accepted
- **Date**: 2026-10-24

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
- A voxel in a leaf whose value is clamped to the band's named a shape when rasterized
  alone and nothing after a union. `Source::Beyond` is defined as such a voxel: no
  shape's surface is near; `source_at` reads the SDF's value first.

## Consequences

Keeping sources doubles the topology edits and adds four bytes a voxel; `evaluate` pays
neither. If brodo's `Grid` gains a way to edit several fields at once, the second grid can
become a second field.
