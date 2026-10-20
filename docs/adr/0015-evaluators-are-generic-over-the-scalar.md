# ADR-0015: Evaluators are generic over the scalar

- **Status**: Accepted
- **Date**: 2026-10-20

## Context

Converting an adjoint sensitivity (a normal velocity) into a gradient in the design
parameters needs ∂φ/∂p, the shape's sensitivity to each parameter.

## Decision

- Evaluators are written generic over the scalar (`T: Float`). Evaluated with dual numbers,
  they give ∂φ/∂p by forward-mode automatic differentiation.
- A graph that uses a script (`rhai`) is excluded from differentiation, as from caching and
  comparison.

## Consequences

The sensitivities themselves come in M3 or later (ROADMAP.md).
