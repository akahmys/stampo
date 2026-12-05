# ADR-0055: A sensitivity is a dual number in p carried beside the graph's numbers, one-sided at a tie

- **Status**: Accepted
- **Date**: 2026-12-05

## Context

M8 gives ∂φ/∂p, a shape's sensitivity to a design parameter p (ADR-0015). The owner set its
scope (2026-12-05): p is a `Parameter` node, the sensitivity is taken at a point first, and
a field valued from a mesh is refused. A scroll's angles and centre z and a loft's
sections' `at`, which reach φ through a nearest point's search, were split off to Q38b the
same day.

Q38 (`spikes/q38-sensitivity`) patched a copy of `d4f64ce`: the graph gave each value's
tangent by p, a formula's by forward differentiation of its expression, and a dual type
`Sens` (value, ∂/∂p), ordered by its value and then its tangent, carried it through
shapes' constants, placements, a linear pattern's step and a blend's or chamfer's lengths.
Set against central differences of the field at p ± δ, δ = 1e-4, on 16 smooth fixtures,
the dual lay within `1.983e-8`, below the difference's own error, `5.952e-8`: by the rule
set before measuring, twice the first did not lie above the second, so no bound was
chosen. The difference mended by Richardson's extrapolation from δ, δ/2 and δ/4 had an
error of at most `2.146e-11`, and the dual lay within `2.143e-11` of it on every point. On
seven points where two terms tie, the dual matched the one-sided difference towards a
larger p within `2.110e-12` and the one towards a smaller p on none. A shell and a
redistanced blend operand were refused by name. At 10^7 points of a blend in the dev
profile, the field took 0.84 s and the field with its derivative 1.46 s.

## Decision

- **One parameter, a dual beside each number.** ∂φ/∂p is taken for one `Parameter` node
  at a time, by forward mode: each value the graph gives the evaluator is read with its
  tangent by p, a number's 0, p's 1, another parameter's 0, a formula's by its expression
  differentiated. Each place a value enters the field (a shape's constant, a transform's
  turn, mirror, translation and scale, a pattern's step, a join's lengths) keeps its
  tangent beside it; the f64 and point-dual paths take the value alone, so their bits are
  unchanged. The parameter is an argument of the evaluation, not state held by the graph:
  the spike's `Graph::set_seed` is not taken, a graph's value and hash staying what they
  are.
- **The dual type** is stampino's own, (value, ∂/∂p), implementing `Scalar`; a shape's
  constant enters by `Scalar::constant(value, tangent)`, `from_f64` for every other type.
- **A tie is one-sided towards a larger p**: the dual is ordered by its value, then by its
  tangent, so that a min, a max, an absolute value and a hypotenuse of tied terms take the
  derivative towards a larger p, as Q38 measured; a formula's `min`, `max` and `abs`
  likewise.
- **What p cannot be carried through is refused**, never answered as zero:
  `EvalError::NotDifferentiable`, naming the node and its kind, where p reaches a shell's
  wall, an offset's, an opening's or a closing's surface, a TPMS's sheet, a blend's or a
  chamfer's redistanced operand, a field found numerically moved by p, or a number whose
  tangent is not carried (a scroll's angles and centre z, a loft's `at`, until Q38b), p
  reaching it through any of its operands as well as its own numbers. Such a part that p
  reaches by none of them takes its value with a tangent of zero.
- **The first public form is at points**: the field and its derivative at given points of
  a graph's root, every step taken, as the pointwise field evaluates; a grid of
  sensitivities is not offered yet.
- **M8's test sets the dual against Richardson's extrapolation** of central differences
  from three steps, δ, δ/2 and δ/4, one-sided at a tie; its bound is measured by the
  implementation's plan on its own fixtures and lies above that reference's error there.

## Consequences

A placement's key holds its tangents' bits beside its value's, so that two placements equal
in value and not in tangent are kept apart. Evaluating with a derivative costs about one
more field's time per point in Q38's fixture; a graph of many steps and the release
profile were not measured. Not measured by Q38: a revolution and a curve's control points,
which are no values and so are not reached by p; a circular pattern, its count whole; an
offset, an opening, a closing and a TPMS as fixtures; the base commit's own values, which
it has no public point evaluation to give, the patched f64 path standing for them.
