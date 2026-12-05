# ∂φ/∂p through a nearest point's search

Q38b (M8), its plan approved by the owner in the session (2026-12-05), a field found
numerically moved by p included at the owner's word. It reads no code from outside the
repository; the envelope theorem and the implicit function theorem it relies on are
mathematics, from no code.

Run at `23c2f6b`: `sh spikes/q38b-search/run.sh >> spikes/q38b-search/OUTPUT.txt 2>&1`.

## The question

How is ∂φ/∂p carried through a nearest point's search: a scroll's angles and centre z, a
loft's sections' `at`, a field found numerically moved by p? How close is it to a
difference of the field, how does it behave at a tie, and what does it cost?

## The mechanism measured

`search.patch`, applied after Q38's `sensitivity.patch` (ADR-0055's mechanism) to a copy of
the base commit:

- **A scroll**: its `place` taken in `Sens`, the start and end angles and the centre's z
  carrying their tangents, t = α/Δ and the excess over the ends with them, its laws read at
  t carrying its tangent (de Boor's algorithm at a dual parameter). A polygon profile's
  distance by its own formula; a curve's by its outward normal at its nearest point, which
  does not move: n·q̇, the envelope theorem's derivative.
- **A loft's `at`**: the path's nearest point does not depend on `at`, so t holds still; the
  neighbours and the blend's fraction are taken in `Sens`, each section's `at` carrying its
  tangent. A polygon's vertices are blended in `Sens`; a curve's tangent is
  n·(q̇ − Ċ(u*)), Ċ the curve's own motion at its nearest parameter u*, its homogeneous
  point linear in the two sections'.
- **A field found numerically moved by p**: the point carries its tangent into the field. A
  search's foot is found in `f64` as the field finds it; its tangent is the implicit
  function's, −g_p/g_u of the condition g(u) = (P(u) − x)·P′(u) = 0 (a surface's:
  (S − x)·S_t at the nearest s), g_p and g_u each taken by evaluating g in `Sens` with p or
  u seeded. At an end of an open path or of t's range, where the search stops, the foot
  carries none. The sweep's frame, carried from its fixed stations, its laws and its
  profile's distance are then taken in `Sens` at the foot.
- **Two modes**: the foot **as found**, and **polished** by one Newton step on its
  condition before the dual takes its tangent, the step's g′ taken in `Sens`: a curve
  profile's normal taken at the polished parameter, a path's and a surface's foot moved to
  it. The field's own value, by its `f64` path, is unchanged by either.
- **Refused**: a path on a meridional map (`EvalError::NotDifferentiable`, `path on a
  map`), its point not had at a dual parameter; a flat foot, g_u zero, by name too (none met).

The patch touches 10 files, 760 lines added and 15 removed (`run.sh` counts them). The
patched crates' unit tests pass, 37 and 38.

## The rule, set before measuring

- The reference is Richardson's extrapolation of the difference of the field from δ, δ/2
  and δ/4, δ = 1e-4: central on a smooth fixture, one-sided towards a larger p at a tie;
  the searches at a tolerance of 1e-14. Its error is the larger of its disagreement with
  the same extrapolation from 2δ, δ and δ/2, and with it at a tolerance of 1e-13; it is
  accepted up to 1e-9, the reference mended past it, never the rule raised.
- A group (the scroll, the loft, a field moved) is carried if on every point the dual lies
  within 1e-8 of the reference; else its kind stays refused.
- At a tie, the dual is set against the one-sided reference towards a larger p, and the
  difference towards a smaller p printed beside it.
- The cost: the field, and the field with its derivative in each mode, at 10^5 and 10^6
  points of the moved sweep, by `timed.py`; reported, no threshold.

## The fixtures

Each prints the figure showing it exercises its property (`OUTPUT.txt`): a scroll's angle
past its start against its range, worked out in the program from the point; a path's
nearest fraction, or a surface's nearest (s, t), at the point moved back by the inverse of
the fixture's transform, the inverse checked by valuing the shape p does not move there
against the moved one (most 0.000e0 on each).

| Fixture | p in | Its property, as printed |
| :--- | :--- | :--- |
| scroll, from | the start angle, a polygon | within (alpha 1.720000, 2.300000), past the end (4.320000), before the start (6.083185), the range 4.000000 |
| scroll, to | the end angle, a curve | within, past the end, before the start |
| scroll, centre z | the centre's z, a curve | within, past the end |
| scroll, full turn | the centre's z, a polygon, from 0 to 2π | the range 6.283185: no ends |
| scroll tie, nearer end | the end angle | alpha less range less alpha 0.000e0, an end's excess deciding (phi 0.295520207 below zero) |
| scroll tie, range's end | the end angle, the laws varying | alpha less range 0.000e0, outside the profile |
| loft, polygon sections | the middle square's `at`, 0.37 | fractions 0.210000 and 0.290000 before it, 0.610000 and 0.830000 after, 1.000000 past the end |
| loft, curve sections | the middle circle's `at`, 0.43, rational | fractions 0.176902 and 0.358473 before it, 0.697759 and 0.869366 after |
| sweep moved | a translation, the bent sweep scaled and twisted | fraction 0.000000 past its start; three within |
| sweep scaled, a knot | a scale, a cubic path with a knot at 0.5 | one foot at the knot (0.500000) |
| sweep turned, straight | an angle about z, a straight path | within |
| scroll turned | an angle about x | within and past the end |
| loft turned | an angle about z | within |
| thickening moved | a translation, a ruled surface between two cubics in space | (s, t) inside (0.487985, 0.365542), s at 1.000000, t at 1.000000 |
| thickening on a map moved | a translation | refused |

A first run found the reference of a field moved by p wrong beyond its rule, and one
thickening point's dual wrong, before the run quoted; both are reported below.

## Findings

- **As found**, the dual is carried for the loft alone: the scroll lies within 4.494e-8 of
  the reference and a field moved within 3.559e-7, both past 1e-8; the loft within 6.514e-9.
  The cause, measured by the other mode: a search by the distance's value finds its foot
  only to about the square root of the rounding, so that a curve's normal there, and a
  sweep's frame at its path's foot, are that far off; the field's value, at its minimum,
  is not.
- **Polished**, every group is carried: the scroll within 1.019e-10, the loft within
  9.285e-12, a field moved within 4.516e-10; the reference's error at most 1.392e-10,
  1.129e-11 and 1.751e-10. The dual's value then differs from the field's by at most
  2.062e-9, the field's own value unchanged.
- **The reference mended**: a sweep's field found by its own path's foot moves by that
  foot's error at first order, its nearest point not minimizing the field, so that its
  differences carried it: the reference by the field's own feet had an error of up to
  2.836e-5 on the fields moved, against 1.392e-10 and 8.999e-12 on the scroll's and the
  loft's own numbers, where the point does not move. The reference was mended by refining
  the field's path foot by Newton steps to convergence, the reference's alone.
- **A surface's end**: a thickening's search stopped within its tolerance of t = 1 where
  the end itself was nearest, and the implicit function's tangent was taken there; the
  patch takes an end as near as the point found for it, as a sweep's place does, and the
  point past t = 1 then lies within 1.685e-11.
- **Ties**: on the four tie points the dual matches the one-sided reference towards a larger
  p within 1.234e-11; towards a smaller p the differences differ (-0.955340183031 against 0
  at the nearer end; -0.000557487612 and -0.000666834428 against 2.391666666667 and
  2.463648684503 at the range's end).
- **Refused**: the thickening on a map, by name, 1 of 1.
- **Cost**: in the dev profile, the moved sweep's field alone at 10^5 and 10^6 points took
  0.47 s and 3.44 s; with its derivative, the foot as found, 0.53 s and 4.18 s; polished,
  0.53 s and 4.20 s; the largest resident memory 38486016, 46481408 and 46579712 bytes at
  10^6. The load at the start of each was within T13's thresholds, the first at 1.51 3.81
  6.66 (`timed.py --wait` ran each). The derivative cost about a fifth more than the field
  at 10^6 points in this fixture, the polish nothing measurable.

## What it answers

A search's foot carries ∂/∂p by the implicit function's tangent of its condition, each
part taken by the dual with one of p and u seeded, and the dual through it is within the
reference on every point, at a tie one-sided towards a larger p, provided the foot is
polished by one Newton step before its tangent is taken. Unpolished, the foot a search by
value finds is too coarse for the derivative, though not for the value. The decision goes
to the ADR, the owner deciding.

## What it did not measure

- A path on a meridional map (`OnMap`), a thickening's usual path: refused, its point not
  had at a dual parameter, which goes through the map's own search for the meridian's
  parameter.
- A loft's section's `at` at a tie: the foot's fraction is found only within the search's
  tolerance, never exactly a section's, so no point was placed on one.
- The scroll's excess at its clamp of a right angle: its derivative is zero on both sides,
  and the excess decided at no point placed there.
- A closed path, a sweep's foot at a station of its frame, a foot where g_u is zero.
- A curve profile's foot at a corner, where the polish keeps the foot's own pseudo-normal.
- The release profile; the cost on other fixtures than the moved sweep.
