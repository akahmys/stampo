# ADR-0012: Shapes are graphs of generic nodes, and devices are templates

- **Status**: Accepted
- **Date**: 2026-10-20

## Context

A node per device part (an impeller node) puts one user's knowledge into the engine and
multiplies nodes with every device.

## Decision

- Every node is generic: scalars, curves, distributions, frames and maps, surfaces, solids,
  patterns, and SDF-only nodes (ARCHITECTURE.md §4.1).
- A device part is a template: a composite node whose subgraph of generic nodes the user's
  procedure builds. stampo provides only defining, expanding and passing parameters to it.
- A generic node is added only when a template cannot express the shape.

## Consequences

Adding a device is adding a template, outside stampo. A device-specific node is a non-goal.
