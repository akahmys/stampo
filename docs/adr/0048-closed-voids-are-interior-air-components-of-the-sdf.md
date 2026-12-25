# ADR-0048: Closed voids are 6-connected interior air components of the SDF

- **Status**: Accepted
- **Date**: 2026-11-30, rewritten 2026-12-25

## Context

Manufacturing processes (powder-bed fusion, stereolithography, casting) trap powder, resin or
cores inside enclosed cavities that have no path to the exterior. M5 requires detecting such
closed voids from an SDF using brodo's `analysis::label` (ROADMAP.md §2), which brodo
2.0.0 moved to its `pentola`; stampo followed with brodo 3.1.0, and took `pentola::voids`,
which finds and counts them by this record's rules, in place of its own (2026-12-25,
ADR-0060).

In a narrow-band SDF, air regions have `φ ≥ 0` (the background holds `+band > 0`, and zero is
never stored, ADR-0044 item 1). A cavity wider than twice the narrow band has unallocated
background blocks in its deep interior, which `analysis::label` already groups into
uniform empty units connected to the surrounding boundary leaves.

## Decision

1. **`stampino::closed_voids(&sdf)` labels all air voxels, tiles and empty regions (`φ ≥ 0`)
   under 6-connectivity (`pentola::analysis::Connectivity::Six`)** and returns every component
   that does not reach the unbounded exterior (`!labels.reaches_outside(label)`), ordered
   deterministically by component number.
2. **6-connectivity is chosen over 26-connectivity** because air regions meeting only along an
   edge or corner are sealed across voxel faces; fluid or powder cannot drain through a
   zero-area diagonal contact.
3. **Each `Void` reports `voxels`, `volume` (`voxels · h³`), world-space `bounds`, and an
   interior representative `point`.** Voxels in enclosed unallocated background `LEAF_EDGE³`
   blocks inside each void's bounding box are counted alongside leaf voxels and tiles so large
   cavities (wider than twice the narrow band) report their full volume.
4. **Resolution limit (ADR-0046 item 4):** features thinner than one voxel `h` (a pin-hole
   drain or a sub-voxel cavity) are not resolved at that voxel size, and `volume` carries a
   ±½h boundary uncertainty.

Not taken: 26-connectivity for air, or counting only allocated leaf voxels (which would
under-report cavities deeper than the narrow band).

## Consequences

- `closed_voids(&sdf)` works on every SDF, including `SdfOnly` shapes (`Node::Shell`,
  `Node::Tpms`, `Node::Offset`) and cavities larger than the narrow band, with no extra
  evaluation.
- `EvalError::Analysis` is added to propagate the labelling's errors, `pentola`'s
  `error::AnalysisError` since brodo 3.1.0.
