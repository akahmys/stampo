# ADR-0017: Patterns turn their operands down to the shapes rasterized

- **Status**: Amended
- **Date**: 2026-10-21

## Context

A circular pattern needs its operand's solid turned about the z axis once per copy. The
operand may itself be a union, evaluated by joining grids (ADR-0016, ARCHITECTURE.md
§5.1), so it has no signed distance of its own to evaluate at a turned point.

## Decision

- What is evaluated is an instance: a node and an angle about z. A pattern of `count`
  copies is the union of its operand at the angles angle + 2πk/`count`; a union passes its
  angle to its operands; a cylinder or an extrusion is rasterized with its distance taken at
  the point turned back, φ(R(−θ)p), in its box turned, the box of its turned corners in xy.
- Copies are joined by the union of grids already in place: no second way of joining.
- An angle is an `f64` in radians, and angles of nested patterns add, since turns about one
  axis commute. Instances are shared by the node and the angle's bits; one angle reached by
  two sums that round apart is evaluated twice, correctly.
- The angle's sine and cosine are std's, so the same binary gives the same bits
  (ADR-0014); other targets may round them otherwise.
- Rejected: turning a grid and interpolating it, which changes the values; folding the
  angle into one sector, which overestimates the distance wherever another copy is nearer;
  a pointwise evaluation of the subgraph beneath a pattern, a second way of joining.

## Consequences

Turning is exact, and each copy is evaluated only within its own band. A copy count has no
upper bound yet, as the number of regions has none (ROADMAP.md §1).

## Amendment (2026-10-22)

ADR-0020 adds a pointwise evaluator of the whole graph, for Hermite data alone, by an
exception to PLANNING.md §2, item 4 that it states. The SDF is still joined as grids, as
here.
