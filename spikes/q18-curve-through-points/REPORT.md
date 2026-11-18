# Q18: how is a curve through given points made, its parameters by which rule?

The spike of ROADMAP.md §3, Q18, run 2026-11-19 against stampino at 8375840, in the release
profile. Its plan was approved by the human in the session: global cubic B-spline
interpolation, exact at the points, its knots by averaging the parameters, solved densely
by Gauss–Jordan elimination with partial pivoting, which is `crates/stampino-brep/src/fit.rs`
generalised from the parameters i/(n − 1) to given ones; a plane curve's parameters by one
of three rules, uniform, chord length or centripetal (the square root of the chord's), and
a law's by its abscissae. Each curve and law is evaluated by stampino's own `curve::point`,
`curve::tangent` and `law::value`. Nothing from outside the repository was read. Every
figure below is printed in [OUTPUT.txt](OUTPUT.txt), the run timed by
`scripts/audit/timed.py`.

## Summary

- **The rule set before measuring picks chord length.** Of the three, chord length alone
  never turns the other way on the convex arcs, at every spacing; uniform and centripetal
  wiggle wherever the spacing is uneven.
- **A3's bound, 1e-3 of the radius, was set without measuring, and fails.** With nine
  points on 270°, every rule is 3.133e-3 from the circle even at even spacing, and chord
  length is 1.486e-2 on the ramp; at 17 points on the ramp it is 1.221e-3. It holds for
  every rule at 33 points, and for chord length at 17 points save the ramp. The bound is
  the owner's to set again; it is not loosened here.
- **A law reproduces a cubic, A2.** Through a cubic's values at its abscissae, the
  abscissae its parameters, a law is within 1.38e-15 of the cubic's largest value at every
  spacing and from 4 to 33 points, against a bound of 1e-9.
- **A graph y = f(x) is a law's, not a plane curve's.** Through points of y = x³ − x,
  chord length is up to 5.251e-1 from the graph at 9 points, and centripetal up to
  2.295e-1. Uniform, which is exact there at even spacing (7.666e-15), wiggles at
  uneven spacing. As a law of x, the same data is a cubic reproduced (A2).
- **The generalisation keeps fit.rs's bits.** Given fit.rs's parameters i/(n − 1), its
  knots are fit.rs's to the bit for 2 to 130 points (129 of 129). Uniform parameters as
  summed steps equal i/(n − 1) to the bit too.
- **No system was singular**, for 2 to 256 points with neighbouring steps in a ratio up to
  10⁶. The smallest leading value falls about as the ratio's square: 3.921e-12 at 10⁶,
  just above the 10⁻¹² below which fit.rs calls a system singular.
- **Pivoting is needed.** Without it, the control points move by 2.665e-15 at a ratio of 4,
  9.557e-5 at 10⁴ and 7.075e1 at 10⁶.
- **The time:** one solve at 256 points, the readers' limit on a curve's control points,
  takes 2.364 ms, the best of 20.
- **The whole run:** 8.34 s, its largest resident memory 5750784 bytes.

## Cases

| Case | Points | Reference | A bound set before measuring |
| :--- | :--- | :--- | :--- |
| C | 9, 17, 33 on the unit circle's arc from 0° to 270° | \| \|P\| − 1 \| at 20 000 samples | A3: 1e-3, and no change of the turn's sign |
| P | 9, 17, 33 on y = x³ − x, x from −1.5 to 1.5 | the distance to the graph, at 601 abscissae narrowed by golden-section search | none (not in the plan) |
| L | 4, 5, 9, 17, 33 values of x³ − 2x² + 0.5x + 1, x from −1 to 2 | the cubic at 1001 abscissae | A2: 1e-9 of the largest value |
| S | 2 to 256 parameters | the system's leading values, solved with pivoting and without | none |

The spacings:
- **even**
- **alt 1:4:** steps alternating 1 and 4.
- **ramp 1..4:** steps rising evenly from 1 to 4, their neighbours' ratio at most 1.43.
- **cluster 1|10:** steps of 1 over the first half and 10 over the second, past A3's ratio.

The turn's sign is that of the cross product of tangents at neighbouring samples, a
change counted where it is above 1e-12 of their lengths' product. The comparisons' own
error, on curves that are exact, is 2.220e-16 for `Curve::circle` and 4.441e-16 for
`Law::linear`. At the points, every curve and every law is within 4.44e-16 of its points'
extent or largest value (A1).

## Measured: the circle

Each cell gives the deviation from the circle, then the changes of the turn's sign, where
a convex arc has none.

| Spacing | n | uniform | chord | centripetal |
| :--- | ---: | :--- | :--- | :--- |
| even | 9 | 3.133e-3, 0 | 3.133e-3, 0 | 3.133e-3, 0 |
| even | 17 | 2.083e-4, 0 | 2.083e-4, 0 | 2.083e-4, 0 |
| even | 33 | 1.322e-5, 0 | 1.322e-5, 0 | 1.322e-5, 0 |
| alt 1:4 | 9 | 1.751e-1, 7 | 7.039e-3, 0 | 1.327e-1, 1 |
| alt 1:4 | 17 | 5.090e-2, 15 | 4.754e-4, 0 | 3.967e-2, 1 |
| alt 1:4 | 33 | 1.354e-2, 31 | 3.038e-5, 0 | 1.039e-2, 7 |
| ramp 1..4 | 9 | 7.486e-3, 0 | 1.486e-2, 0 | 1.145e-2, 0 |
| ramp 1..4 | 17 | 8.988e-4, 0 | 1.221e-3, 0 | 1.097e-3, 0 |
| ramp 1..4 | 33 | 7.092e-5, 0 | 8.284e-5, 0 | 7.934e-5, 0 |
| cluster 1\|10 | 9 | 6.583e-2, 3 | 2.820e-2, 0 | 6.447e-2, 2 |
| cluster 1\|10 | 17 | 1.613e-2, 4 | 2.170e-3, 0 | 1.593e-2, 2 |
| cluster 1\|10 | 33 | 4.010e-3, 4 | 1.428e-4, 0 | 3.969e-3, 2 |

## Measured: the cubic's graph

Each cell gives the deviation from the graph, then the changes of the turn's sign, where
the graph has 1.

| Spacing | n | uniform | chord | centripetal |
| :--- | ---: | :--- | :--- | :--- |
| even | 9 | 7.666e-15, 1 | 2.471e-1, 3 | 2.783e-2, 3 |
| even | 33 | 7.666e-15, 1 | 1.113e-4, 1 | 3.607e-5, 1 |
| alt 1:4 | 9 | 1.423e-1, 8 | 3.028e-1, 3 | 2.295e-1, 2 |
| alt 1:4 | 33 | 9.842e-2, 32 | 4.519e-4, 1 | 9.452e-3, 28 |
| ramp 1..4 | 9 | 8.001e-3, 1 | 4.917e-1, 3 | 1.335e-1, 1 |
| cluster 1\|10 | 9 | 9.744e-2, 4 | 5.251e-1, 1 | 1.626e-1, 4 |

The rest of the cases are in OUTPUT.txt.

## Not measured

- **End tangents and closed curves**, which the approved plan leaves out of the first
  version.
- **Space curves**, which the plan leaves to `OnMap`.
- **Points whose neighbouring steps differ by more than 10⁶.** At 10⁶, the smallest leading
  value is within a factor of 4 of the threshold.
- **Whether the averaged knots make the system regular for any increasing parameters**
  (the Schoenberg–Whitney condition). It is held here only by the cases run.
