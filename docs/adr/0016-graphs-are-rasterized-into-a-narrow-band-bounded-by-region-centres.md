# ADR-0016: Graphs are rasterized into a narrow band bounded by region centres

- **Status**: Accepted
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

## Consequences

Any node whose φ is a true SDF is rasterized by the same code. A node whose φ is not (an
implicit function whose Lipschitz constant exceeds 1, ARCHITECTURE.md §5.1) needs its
bound scaled before it can use it.
