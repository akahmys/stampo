# ∂φ/∂p by a dual number in p

Q38 (M8), its plan approved by the owner in the session (2026-12-05): p is a `Parameter`
node, the sensitivity is taken at a point first, fields valued from a mesh are refused, and
a spike measures the mechanism before the code. The owner split the question the same day:
a scroll's angles and centre z and a loft's sections' `at`, which reach φ through a nearest
point's search, are Q38b's. It reads no code from outside the repository.

Run at `d4f64ce`: `sh spikes/q38-sensitivity/run.sh >> spikes/q38-sensitivity/OUTPUT.txt 2>&1`.

## The question

How is ∂φ/∂p carried through a graph's evaluation, how close is it to a difference of the
field, how does it behave where terms tie, and what does it cost?

## The mechanism measured

`sensitivity.patch`, applied to a copy of the base commit:

- `stampino-param`: the graph is seeded with one parameter (`Graph::set_seed`), and
  `Graph::tangent` gives ∂/∂p of any value: a number's 0, the seed's 1, another
  parameter's 0, a formula's by forward differentiation of its expression
  (`Expression::tangent`, every function's derivative, min and max one-sided).
- `stampino`: a dual number `Sens` (value, ∂/∂p) implements `Scalar`, compared by its value
  and then its tangent. `Scalar::constant(value, tangent)` gives a shape's constant,
  `from_f64` for every other type, so that the f64 and point-dual paths are unchanged.
  Each place a graph's number enters the field carries its tangent beside it: a cylinder's
  radius and ends, an extrusion's ends (polygon or curve), a transform's turn, mirror,
  translation and scale (the tangent of `Affine::of` taken by the same formula in `Sens`,
  `Affine::then` by the product rule, a placement's key holding its tangents' bits), a
  linear pattern's step, and a blend's radius or a chamfer's distances times the
  placement's scale. A placed shape's value is s·φ(G⁻¹p) in `Sens`; a closed-form field
  takes the local point and its constants in `Sens`, a curve's extrusion its plane
  distance's gradient, the lifted normal. A field found numerically (a thickening, a
  scroll, a sweep) gives zero where its local point does not move and is refused where it
  does; a TPMS's sheet, a shell's wall and an offset's or a redistanced blend operand's
  surface are refused (`EvalError::NotDifferentiable`). The point is evaluated with every
  step taken (`Pointwise::sensitivity`).

The patch touches 10 files, 642 lines added and 28 removed (`run.sh` counts them). The
patched crates' unit tests pass, 37 and 38.

## The rule, set before measuring

- The reference is the central difference of the field at p ± δ, δ = 1e-4, the graph built
  again at each value; its error is its value at δ less its value at δ/2, accepted up to
  1e-6, the reference mended past it.
- On the smooth fixtures, the bound for M8's test is twice the most |dual − difference at
  δ/2|, provided it lies above the reference's error.
- At a tie, the dual is set against the one-sided difference towards a larger p. If it
  matches on every tie fixture, the one-sided convention is taken; if not, a tie is
  refused by a typed error.
- The cost: the field, and the field with its derivative, at 10^6 and 10^7 points of one
  fixture, by `timed.py`.

## The fixtures

Each prints the figure showing it exercises its property (`OUTPUT.txt`): a cylinder's side
less its end, worked out in the spike apart from the code; or a join's operands' values
and φ less the smaller of them.

| Fixture | p in | Its property, as printed |
| :--- | :--- | :--- |
| cylinder radius | a radius | side less end positive at its three points |
| cylinder top | z_max | negative at two points; the third past the rim, outside both |
| rim tie, radius / top | a radius / z_max | side less end 0.000e0 at each of three points |
| extrusion top, curve extrusion top | z_max | the top decides |
| formula radius | r = 2p + sin p | through a formula |
| moved, turned, scaled | a translation, an angle about (1, 2, 3), a scale | |
| nested transforms | an inner angle and an outer scale 1 + p/2 | composed |
| linear pattern | a step | copy 2 moved by 2p |
| union tie | a first operand's radius | a less b 0.000e0 |
| difference, intersection | the second's z_max, the first's radius | the operand that decides |
| blend radius, blend with an operand moved | the radius, a translation | φ less the smaller -3.649e-2 and -2.491e-3 |
| chamfer distance | c | φ less the smaller -2.476e-1 and -2.783e-2 |
| thickening Lipschitz | its declared constant, no value | |
| shell thickness, blend redistanced | | refused |

Three fixtures were corrected after a first run showed them not exercising their property,
before the run quoted: the chamfer's points lay where an operand decided, two of `moved`'s
where the cylinder's end decided, no motion in x reaching them, and one of each rim tie's
off the tie.

## Findings

- **Smooth fixtures**: the most |dual − central difference at δ/2| is 1.983e-8, the most
  reference error 5.952e-8, within the 1e-6 accepted. Twice the first, 3.967e-8, does
  **not** lie above the reference's error (`bound above the reference error: false`): by
  the rule as set, no bound is chosen. The difference is the reference's own error, its
  δ² term: the reference mended by Richardson's extrapolation from δ, δ/2 and δ/4 has an
  error of at most 2.146e-11, and the dual lies within 2.143e-11 of it on every point.
- **Ties**: on all seven tie points (two rim fixtures, three points each, and the union's),
  the dual matches the one-sided difference towards a larger p, the most error 2.110e-12;
  the difference towards a smaller p differs on all seven (-1.000000000002 against 0 on
  the radius's rim, -0.999999999998 against 0 on the top's; 0 against -1 on the union's).
  By the
  rule, the one-sided convention is taken: ∂φ/∂p at a tie is its derivative towards a
  larger p.
- **Refused**: the shell and the redistanced blend operand are refused by name, 2 of 2.
- **Zero by construction**: the thickening's declared Lipschitz constant gives a dual of
  zero, and its differences zero.
- **Cost**: in the dev profile, the field alone at 10^6 and 10^7 points took 0.12 s and
  0.84 s, with its derivative 0.15 s and 1.46 s, the largest resident memory 329580544 and
  409649152 bytes at 10^7; the load 2.18 3.41 2.91 at the start of each, within T13's
  thresholds (`timed.py --wait` ran each). Between the two sizes the derivative's time grew by more
  than the field's: carrying it costs less than the field's own time again per point, in
  this fixture.

## What it answers

The dual carried beside the graph's numbers gives ∂φ/∂p within the reference's error on
every smooth fixture, takes the derivative towards a larger p at a tie, and refuses what a
mesh values. The rule set no bound: M8's test needs a reference whose error lies below the
dual's, which Richardson's extrapolation from three steps gives here. The decision goes to
the ADR, the owner deciding.

## What it did not measure

- A scroll's angles and centre z, a loft's `at`: Q38b.
- A sweep's, a scroll's or a thickening's field moved by p (a transform over it): refused
  in the patch, its gradient not had in closed form; Q38b's with them.
- A revolution: its polygon's vertices are no values, so p cannot reach it; a curve's
  control points likewise.
- A circular pattern: its count is whole, its angles fixed.
- An offset, an opening, a closing, a TPMS: valued from a mesh, refused like a shell, not
  run as fixtures.
- The fixtures at the base commit alone: the base has no point evaluation in its public
  API; the patched crates' unit tests passing, and the f64 path's code unchanged by the
  patch but for the tangents beside it, stand for it, which no comparison of bits checks.
- The release profile; the cost on a graph of many steps, the fixture timed having five
  nodes (`blend_moved`).
