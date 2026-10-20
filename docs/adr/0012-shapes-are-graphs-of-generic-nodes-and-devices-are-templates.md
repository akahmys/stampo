# ADR-0012: Shapes are graphs of generic nodes, and devices are templates

- **Status**: Amended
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

## Amendment (2026-10-21)

The first node needed a representation of nodes and graphs. The human decided:

- The node kinds are one closed `enum Node`, so that adding a kind breaks every `match`
  that does not handle it. Trait objects were rejected: they make canonical serialization
  and determinism harder.
- A graph is an append-only `Vec<Node>` named by `NodeId(u32)`; a node refers only to
  nodes added before it, so a graph is acyclic by construction and walked without
  recursion. A lookup by an unknown id is an error, since `stampo-param` will read
  untrusted input.
- The cylinder lies on the z axis, given by its radius and its range in z, since M0 has no
  frame node. Dimensions are `f64` literals until scalar nodes exist, when they gain
  references to parameters.

## Amendment (2026-10-21, extrusion)

The extrusion needed a profile, and M0's node list holds no curve. The human decided:

- An extrusion holds its profile, a closed polygon in the xy plane, as dimensions are held
  as literals until scalar nodes exist; it refers to a curve node when curves exist. A
  profile node of its own, with a check of operand kinds, and dedicated plane shapes were
  rejected for M0.
- Inside is the even-odd rule. A profile is checked for three vertices or more, finite
  coordinates and no edge of length zero, but not for crossing itself: that check is
  quadratic in the vertices, a way to exhaust an evaluation once graphs are untrusted.
