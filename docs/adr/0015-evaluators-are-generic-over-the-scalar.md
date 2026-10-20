# ADR-0015: Evaluators are generic over the scalar

- **Status**: Amended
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

## Amendment (2026-10-21)

The bound `T: Float` was to be `num_traits::Float`, on the claim that dual-number crates
implement it. Measured against the documentation of num-dual 0.15.1 (docs.rs, 2026-10-21),
its `Dual<T>` implements `Num`, `Signed`, `Zero`, `One`, `FromPrimitive` and `FloatConst`
from num-traits, but not `Float`. The human decided:

- The bound is stampo's own trait `Scalar`, holding only the operations evaluators use,
  implemented for `f32` and `f64`. A dual type gains an implementation when sensitivities
  come, which the orphan rule allows for a foreign type.
- num-traits is not a dependency.
