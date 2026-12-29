# ADR-0055: A sensitivity is a dual number in p carried beside the graph's numbers, one-sided at a tie

- **Status**: Accepted
- **Date**: 2026-12-05, rewritten 2026-12-29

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

Q38b (`spikes/q38b-search`), a field found numerically moved by p included at the owner's
word, patched a copy of `23c2f6b` with Q38's patch and its own. A search's foot was found
in f64 as the field finds it, and its tangent by p taken as the implicit function's of the
condition the foot meets, −g_p/g_u, each part by evaluating g in `Sens` with p or the
foot's parameter seeded; at an end of an open path or of a surface's range, where the
search stops, the foot carried none. A scroll's `place` was taken in `Sens`; a curve
profile's distance by its normal at a foot that does not move (the envelope's derivative);
a loft's sections' blend in `Sens`, a moving curve's own motion at its foot subtracted.
Set against Richardson's extrapolation from δ, δ/2 and δ/4 with the searches at a
tolerance of 1e-14, accepted to an error of 1e-9 and a dual within 1e-8, the foot **as
found** carried the loft alone (`6.514e-9`); the scroll (`4.494e-8`) and the fields moved
(`3.559e-7`) did not, a search by value finding its foot only to about the root of the
rounding, too coarse for a normal or a frame though not for the value. With the foot
**polished** by one Newton step on its condition first, all three lay within `4.516e-10`,
the reference's error at most `1.751e-10`; the four tie points matched the one-sided
reference towards a larger p within `1.234e-11`. The fields moved needed their reference
mended, their own path foot moving their value at first order (an error of `2.836e-5`),
by refining that foot to convergence in the reference alone. A path on a meridional map
was refused by name. At 10^6 points of the moved sweep in the dev profile, the field took
3.44 s and with its derivative 4.20 s, polished.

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
- **What does not move carries nothing**: an operand of a formula whose tangent is zero adds
  none, however steep the function is there (2026-12-29). Taken as a product with the
  derivative, zero times an infinite one, a radius p + √k at k = 0 had no number for its
  derivative by p, and a formula of k alone was said to be reached by p. A power is flat where
  it is constant (0ⁿ by n above 0, x⁰ by x), a min or max passes over an operand that is no
  number as its value does, and a quotient's, an arctangent's and an arcsine's derivatives are
  taken without a square that leaves the range of f64 or loses the last places. On 155 684
  random formulas of two names, 17 730 gained a finite tangent and 960 finite ones that the
  differences of the values contradicted agree with them; none that agreed was lost.
- **A search's foot carries the implicit function's tangent** of the condition it meets,
  g(u) = 0, −g_p/g_u, g_p and g_u each taken by evaluating g in the dual type with p or u
  seeded: a path's nearest point, (P(u) − x)·P′(u) = 0; a ruled surface's, (S − x)·S_t = 0
  at the nearest s. The foot is first **polished by one Newton step** on its condition, g′
  taken the same way, and the dual's every step is then taken at it: a sweep's frame from
  its stations, its laws, a scroll's `place`, a loft's sections' blend. A curve profile's
  distance takes the outward normal at its polished foot, n·q̇, less the curve's own
  motion there where a loft's sections move it. A foot at an end where the search stops
  carries no tangent. The field's own value, by its f64 path, is not changed.
- **Near a sweep's station**, within 1e-6 of the stations' spacing, the normal carried
  from it keeps the reflections' value and takes the rotation-minimizing frame's tangent,
  −(r·ṫ)·t: the reflections' step is all but zero there and their tangent lost to
  rounding, turning the normal about the tangent where it should not turn.
- **What p cannot be carried through is refused**, never answered as zero:
  `EvalError::NotDifferentiable`, naming the node and its kind, where p reaches a shell's
  wall, an offset's, an opening's or a closing's surface, a TPMS's sheet, a blend's or a
  chamfer's redistanced operand, a path on a meridional map, or a foot whose g_u is zero;
  where a scalar a shape takes a number from has a tangent that is not finite, as √p's at
  p = 0, which was answered as no number (2026-12-29), even where that number, a Lipschitz
  constant declared, does not reach φ;
  p reaching it through any of its operands as well as its own numbers. Such a part that p
  reaches by none of them takes its value with a tangent of zero.
- **The first public form is at points**: the field and its derivative at given points of
  a graph's root, every step taken, as the pointwise field evaluates; a grid of
  sensitivities is not offered yet. A point with a coordinate not finite is refused by
  its place before anything is evaluated, by `sensitivity` and by `faces_at`, the other
  function answering at given points, both of which answered one, a moved sweep's value
  0.0 at it and a cylinder's face named at it. Both evaluate the root's grid, which the
  pointwise field never reads, only where a part valued from a mesh is reached, to keep
  its mesh, the budgets checked first as evaluation checks them: one point of 10 000
  cylinders took 3.85 s and 2.23 GB with the whole grid, 0.24 s and 0.03 GB without, and
  a crossing profile, a shape past brodo's coordinates and one past the budget were
  refused alike either way (M8's review's third finding, 2026-12-10). The meshes kept and the
  field are read from one walk, its places holding the tangents, since a part's mesh is found
  by its place (ADR-0017, 2026-12-27).
- **M8's test sets the dual against Richardson's extrapolation** of central differences
  from three steps, δ, δ/2 and δ/4, one-sided at a tie, a field found numerically valued
  for it with its path's foot refined to convergence; its bound is measured by the
  implementation's plan on its own fixtures and lies above that reference's error there.

## Consequences

A placement's key holds its tangents' bits beside its value's, so that two placements equal
in value and not in tangent are kept apart. Evaluating with a derivative costs about one
more field's time per point in Q38's fixture; a graph of many steps and the release
profile were not measured. Not measured by Q38: a revolution and a curve's control points,
which are no values and so are not reached by p; a circular pattern, its count whole; an
offset, an opening, a closing and a TPMS as fixtures; the base commit's own values, which
it has no public point evaluation to give, the patched f64 path standing for them.

A thickening on a meridional map, a blade's usual form, stays refused: its path's point at
a dual parameter goes through the map's own search for the meridian's parameter, which
Q38b did not carry. The polish cost nothing measurable in Q38b's fixture, and the derivative
about a fifth of the field's time. Not measured by Q38b: a loft's section's `at` at a tie,
the foot's fraction found only within the search's tolerance; a closed path; a foot at a
curve profile's corner, where the polish keeps the foot's own pseudo-normal; a foot whose
g_u is zero; the release profile. The corner was wrong: the distance past it changes along the
way from it to the point, which the unit of ADR-0012's amendment of 2026-12-27 took instead of
the pseudo-normal.

A foot near a sweep's station was measured by M8's input boundary review (ADR-0043): the
reflections' tangent lay 5.373e-5 off the reference 2e-15 from a knot that is a station,
3.206e-7 at 1e-14 and 1.921e-8 at 1e-13, and within the reference's own error from 1e-11
out. With the station's rule, every point from the station to 1e-4 off it lies within
3.0e-11, but 2.211e-10 at 1e-6, its reference's error 2.523e-10; the rule's reach there is
1.5625e-8, and from 1e-10 out to it the two tangents' derivatives differ by at most 2e-14
(2026-12-10).

## Done so far

- `stampino::sensitivity` and `Sensitivity`, `stampino_param::Tangents` by
  `Graph::tangents`, the dual `Sens`, the tangents carried through shapes' constants,
  placements, patterns and joins' lengths, and `EvalError::NotDifferentiable`, a search's
  foot refused for now; `tests/sensitivity.rs`, 22 fixtures within 1e-10 of Richardson's
  extrapolation at a voxel of 0.25 (2026-12-05).
- A search's foot carried by its polished implicit tangent (`sens.rs`, `curve.rs`, `law.rs`,
  `path.rs`, `surface.rs`, `scroll.rs`, `sweep.rs`, `sdf.rs`, `field.rs`, `point.rs`):
  scrolls' angles and centre z, lofts' sections' `at`, and moved numeric shapes, with paths
  on a meridional map and flat feet refused by name; 15 searched fixtures in
  `tests/sensitivity.rs` within 1e-9 of 3-step Richardson extrapolation (at most 4.378e-10
  off, reference error at most 1.751e-10), refined without globals (2026-12-07).
- A sweep's frame near a station by the rotation-minimizing frame's tangent (`sweep.rs`),
  the knotted sweep's fixture holding two points 2e-15 and 1e-14 off its station
  (2026-12-10).
- `EvalError::PointNotFinite`, from `sensitivity` and `faces_at` alike (`lib.rs`,
  `named.rs`), tested by NaN and both infinities on each axis in `tests/sensitivity.rs`
  and `tests/named.rs` (2026-12-10).
- The grid evaluated only where a mesh is kept (`kept_meshes`, `lib.rs`), a TPMS's sheet
  naming the faces at points in `tests/named.rs` (2026-12-10).
