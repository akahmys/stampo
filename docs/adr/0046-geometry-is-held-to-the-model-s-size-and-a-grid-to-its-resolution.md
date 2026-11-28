# ADR-0046: Computed geometry is held to the model's size, a grid's values to f32, and a grid's shapes to its resolution

- **Status**: Accepted
- **Date**: 2026-11-29

## Context

Q30's spikes (`spikes/q30-distance` to `spikes/q30e-seams`, 2026-11-28 and 2026-11-29) set
distances against a bound of 0.646 voxels (ADR-0032) that a mesh's own error near a box's
edges passes, 1.1547 voxels, and found no promise of precision stated for stampino's
outputs. The owner asked what the kernel should promise, and decided on 2026-11-29 after
the errors measured so far: φ shown to be the distance within 1.9984014443252818e-15 voxels
(`spikes/q30c-stages`), a curve's nearest point within 3.863e-10 (`spikes/q29d-torus-cost`),
a crossing's fraction bisected to f32's spacing, a grid's values rounded to f32, and a
`surface_nets` mesh off a box's edge by 1.1547 voxels (`spikes/q30-distance`).

## Decision

The owner decided (2026-11-29), of two tiers and three forms put:

1. **Geometry computed in f64 is held to the model's box's diagonal times 10⁻⁹**: Hermite
   data's crossings and normals, a nearest point, a B-rep's geometry. The bound is relative
   to the model's size, so that it holds in any unit and at any scale.
2. **A grid's stored values are held to f32's rounding**, a relative error of about 6·10⁻⁸
   of the value, not to the bound of item 1.
3. **A sign that cannot be decided is P3's** (ADR-0044 item 6): left unjudged by a test's
   reference.
4. **What a grid's resolution decides states its error by the resolution**, its constants
   measured: a mesh's shape, a volume by voxels, thin walls' places.

Not taken: a bound in the model's unit (10⁻⁶ of it), which a grid's f32 values cannot hold
at a coarse voxel, and a bound relative to the voxel, which means nothing to a B-rep.

## Consequences

- **Not measured yet**: whether every path of item 1 holds its bound; each is measured
  before a test relies on it, Q30f first.
- **A test of geometry computed in f64** sets its bound from item 1, the model's diagonal
  times 10⁻⁹, or states why a larger one is the measured error of a reference.
- ADR-0045 is not rewritten by this record; its topic, the queries, stays its own.
