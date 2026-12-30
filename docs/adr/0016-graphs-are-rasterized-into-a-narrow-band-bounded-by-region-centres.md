# ADR-0016: Graphs are rasterized into a narrow band bounded by region centres

- **Status**: Amended
- **Date**: 2026-10-21

## Context

The first evaluation, a cylinder into a brodo `Grid<f32>`, needed where a voxel is
sampled, what unit its value has, which settings an evaluation takes, and how to decide
which leaf-sized regions become leaves, tiles or the background without a rule for each
kind of node.

## Decision

- Voxel `i` is sampled at its centre, (i + ½)·h in world coordinates, as `colino` samples
  meshes, so that grids from both lie on one lattice. brodo's `GridMeta::new` maps voxel
  `i` to i·h, so the transform stampo gives carries the translation h/2.
- Values are world distances clamped to ±`band`·h, as `colino` writes them.
- Settings are the voxel size h (finite, positive) and the band's half-width in whole
  voxels (at least 1, 3 by default); anything else is a typed error naming the setting.
- A leaf-sized region is classified by φ(c) at its centre c and the distance R from c to
  its farthest sample: φ(c) ≤ −(band·h + R) is a tile inside, φ(c) ≥ band·h + R the
  background, anything else a leaf. Since a true SDF changes no faster than the distance,
  every sample of a tile or of the background is then clamped to the tile's or the
  background's value. A per-node classification was rejected: every node would need one.

## Amendment (2026-10-26, brodo's convention)

brodo made the narrow-band SDF's conventions public, version 1, in its `docs/formats.md`
§5 (its ADR-0039, v0.5.0): the transform takes voxel v to its corner, and v is sampled at
the image of v + ½, its centre. stampo's transform had carried the translation h/2, taking
v to its centre, so a reader of the convention would have seen stampo's shapes h/2 off
along each axis, though its values were sampled where the convention has them. The human
decided that stampo meets the convention: its transform takes v to its corner, as
`GridMeta::new` does, its grids carry `sdf.version` = `1`, and a mesh's vertices, found in
voxel indices, move by ½ before the transform. Values, frozen bytes and golden images did
not change. A test reads a cylinder's SDF by the convention alone, from its metadata and
grid: removing the key, or the translation brought back, failed it.

## Amendment (2026-10-26, formats read by their specification)

The h/2 had held since this record's first decision, which said the transform matched how
brodo's tools sample, a claim checked against stampo's own reading of a grid rather than
against a published convention. The human decided that each file format stampo writes for
another program has a test reading stampo's output by the format's published specification
alone, its comment naming the document, the section and the version or the date it was
read (TESTING.md T12): the SDF's in `tests/convention.rs`, binary STL's in `tests/mesh.rs`.
Enforced by nothing.

## Amendment (2026-11-08, brodo 1.0.0's convention)

brodo 1.0.0 states the convention at version 2, its key `brodo.sdf.version`, keys beginning
`brodo.` reserved to it, and no longer reads version 1's `sdf.version`; the convention is
otherwise version 1's (its CHANGELOG 1.0.0 and `docs/formats.md` §5 at v0.7.0 and v1.0.0,
compared 2026-11-08: **verified**). The owner decided to raise brodo to 1.0.0, from
crates.io (2026-11-08). stampino's grids carry `brodo.sdf.version` = `2`, from brodo's
`SDF_KEY` and `SDF_VERSION`; `tests/convention.rs` reads it by §5 at v1.0.0. stampino's own
keys, `stampino.graph_hash` and `stampino.format`, are fixed in its code, so no input puts a
reserved key in a grid's metadata.

## Amendment (2026-11-10, values not finite)

The review of 2026-11-09 found that a value not finite would pass the clamp to the band
and be written to the grid, where it holds no distance. None was found among the scrolls
and thickenings measured for ADR-0012's amendment of the same date. The human decided that
the evaluator refuses one, `EvalError::NotFinite`, where a shape's value at a voxel is
sampled: rasterizing a shape, a TPMS's sheet and its mid-surface's distance, a shell's
wall, and an offset. A Boolean or a blend joins two values already in the grid, finite and
within the band, by min, max and the length of a vector of two, with a radius finite and
positive, which gives a finite value; it is not checked.

**A voxel below 2⁻¹²⁶ is refused (2026-12-30)**, `EvalError::VoxelTooSmall`: the grid's distances
are `f32`, and below its least normal number they lose their digits and then their size. At a
voxel of 2⁻²⁰⁰ the grid held −2.25 × 10¹⁵ voxels, and no error was given.

## Consequences

Any node whose φ is a true SDF is rasterized by the same code. A node whose φ is not (an
implicit function whose Lipschitz constant exceeds 1, ARCHITECTURE.md §5.1) needs its
bound scaled before it can use it.
