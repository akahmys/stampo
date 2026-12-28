# The nearest point on a curve, none missed

Q50: can the search for a curve's nearest point be guaranteed to miss none, and at what cost?
Measured before the whole review's R7 (`docs/review/rework.md`) against stampo at `61a900e`,
the plan approved by the owner in the session. R7 had asked which tolerances depend on the unit
of length; a trial found that nearly settled and the misses the larger fault, and the owner
approved the change of question. Every figure below is in `OUTPUT.txt`. Run it again:

```bash
sh spikes/r7-nearest/run.sh >> spikes/r7-nearest/OUTPUT.txt 2>&1
```

`OUTPUT-1.txt` is the first run. Its times failed the rule on two lofts, which led to a change
in the prototype of B: see "Time". `OUTPUT-2.txt` is the second, after it, its reference a Python
script, which CODING.md L4 keeps out of a spike; written again in Rust for `OUTPUT.txt`, it gave
the same figures on every line.

## The ways compared

`stampo.patch` puts them in the product's code, chosen by a mode.

| | |
| :--- | :--- |
| A | today: 16 samples a span, then a golden section about each low one |
| B | the sign of the distance's slope, a polynomial on each span, by its Bernstein coefficients |
| C | A with samples by the degree and the weights, 16 to 4096 a span |
| D | A with 1024 samples a span, for comparison only |

**How B misses none.** A polynomial has no more zeros inside a span than its Bernstein
coefficients have changes of sign (Descartes' rule). With no change the nearest point is an
end; with one, from falling to rising, it is that zero, found by Newton's steps kept within a
bracket; with more, the span is halved. A span or a piece whose control points' box is farther
than the best found is left out.

**Its limit.** The changes of sign of two halves add to no more than the whole's, so at most
half of the coefficients' count of pieces is halved at each level, (3p − 1)/2 at a degree p,
and a piece is halved 52 times at most. A coefficient smaller than its own rounding counts as
no sign. That keeps the limit true in f64: the count is then the least of any coefficients
within the rounding, and those halve as exact ones do.

**The reference** (`src/reference.rs`) is worked out in exact integers from the numbers as stored,
the zeros put apart by Descartes' rule and halved. On circles, whose distance is known, all
ways agree with it. Halved 48, 64 or 80 times it gives the same totals.

## The rule, set before measuring

B is chosen when all hold:

1. its distance is within 1e-9 of the curve's size of the exact one at every point;
2. on curves of degree 3 or less with even weights it has nearly today's values, within 1e-9;
3. it takes at most 1.1 times today's time on M1's, M3's and M4's parts, and 1.5 on single
   shapes;
4. its halvings have a limit that can be proved.

If 3 alone fails, a mixture of A and B is judged by the same rule; else the owner decides. C is
never chosen by the rule, having no guarantee.

## What it chose

| | |
| :--- | :--- |
| 1. exact | met: 0 of 58 480 points past 1e-9, the worst 2.8e-12 |
| 2. today's values on plain cubics | **not met as written**: at 599 of 37 564 points A itself is past 1e-9 of the exact distance, and B is not |
| 3. time | met after the prototype was mended, 0.997 at most on single shapes and 0.998 on the parts; not met in the first run |
| 4. a limit | met |

Rule 2 was written taking today's values on plain cubics for right. They are, on the shapes
measured whole; the 599 points are about curves with spans down to a millionth of the rest, or
of 300 points in space. So the rule does not choose B by itself, and the owner decides.

## Findings

**Misses, against the exact distance.** Degrees 1, 2, 3, 5, 12 and 25, weights even and spread
to 10, 100 and 1000 either way, eight families of curve (open, closed, points unevenly apart,
cusps, spans short to a millionth, knots not clamped, symmetric, 300 points), in the plane and
in space, asked about them, far, on them, just off, at knots and at centres of curvature:

| 20 916 points | past 1e-9 | past 1e-5 | not run | the worst, over the curve's size |
| :--- | ---: | ---: | ---: | ---: |
| A | 958 | 385 | 0 | 7.3e-1 |
| B | 0 | 0 | 0 | 2.8e-12 |
| C | 788 | 40 | 997 | 3.5e-3 |
| D | 761 | 44 | 997 | 1.5e-1 |

More samples do not end the misses: 1024 a span still miss by 1.5e-1. C and D were not run on
unclamped knots at degrees 12 and 25, where they took seconds a point.

Plain cubics, 37 564 points: A 599 past 1e-9 and 20 past 1e-5, the worst 3.9e-5; B none, the
worst 2.7e-12.

**Closed profiles, extruded**, 20 of a kind, voxels of 0.25 set against the exact distance:
A is wrong at 26 of 145 920, by up to 3.1e-2 of the profile's size: 21 at degree 25 with
weights to 10 either way, 2 at degree 25 with even weights, 3 on cubics with weights to 100
either way, none on plain cubics nor at degree 12. B, C and D are wrong at none. Nothing tells
the user.

**Whole solids.** B's values are D's on every one, to the bit but on sweeps and lofts, there
within 6.0e-8. A's are not on profiles of degree 25 or 12 with uneven weights: 516 values of a
turned one, by up to 1.5e-1, 114 of a scroll's, by up to 2.8e-1, 33 of an extruded one, 32 of a
loft, 22 of a sweep, 16 of one closed on the axis. No sign was wrong on these, no crossing
gained or lost, no name changed.

**What B changes in ordinary shapes.** On plain cubics, circles, blades and M1's, M3's and
M4's parts the SDF's bits are A's, but on sweeps and lofts, there within 6.0e-8. Hermite
crossings turn by at most 1.6e-7. M3's bracket has 82 of 10402 crossings unlike, moved by up
to 1.7e-4 along their edges; A against D there has 82 too.

**Work.** The most pieces of one span was 57, the deepest halving 24; none ended by its width.

**Each part of B taken out alone** (1298 points, none past 1e-9 in any):

| | the worst |
| :--- | ---: |
| whole | 1.2e-13 |
| without the stop at a flat piece | 1.2e-13 |
| without the rounding of a coefficient | 9.2e-14 |
| without either | 9.2e-14 |
| without leaving out by the box | 1.2e-13 |

The flat stop earns nothing here and can go. The rounding's need was shown by no fixture; it
stays for the limit's proof, which rests on it. The box saves time alone, and Newton's steps
save time against halving.

## Time

**The first run failed the rule**: `loft:ring,3,1,1` took nearly twice and `loft:circle`
about two and a half times A's time (`OUTPUT-1.txt`). A loft blends a new section at each point, and the prototype worked
out the coefficients of every span of it, those its box leaves out too. Now a span's are worked
out when it is first searched, and the binomials once. The method, its limits and the rule are
as they were; the errors of all three runs are the same.

The SDF and its Hermite data together, the best of 3, each way's time over A's, A measured twice
to show the noise. Shapes at a voxel of 0.25:

| | A | A again | B | C |
| :--- | ---: | ---: | ---: | ---: |
| extrude:ring,3,1,1 | 0.048 s | 0.985 | 0.723 | 0.976 |
| extrude:circle | 0.043 s | 0.994 | 0.917 | 1.013 |
| extrude:ring,25,10,2 | 0.130 s | 1.041 | 0.607 | 9.961 |
| pole:open,3,1,4 | 0.145 s | 0.994 | 0.827 | 0.980 |
| scroll:ring,3,1,1 | 0.579 s | 0.997 | 0.125 | 0.994 |
| scroll:circle | 0.247 s | 0.994 | 0.185 | 1.181 |
| sweep:ring,3,1,1 | 0.870 s | 0.991 | 0.128 | 0.960 |
| sweep:circle | 0.435 s | 0.962 | 0.181 | 1.101 |
| loft:ring,3,1,1 | 1.546 s | 0.995 | 0.669 | 0.989 |
| loft:circle | 0.662 s | 0.982 | 0.788 | 1.102 |
| loft:ring,25,10,2 | 5.041 s | 1.001 | 0.869 | 10.963 |
| blade:3d | 0.465 s | 0.978 | 0.983 | 0.993 |
| blade:map | 0.348 s | 1.008 | 0.997 | 1.001 |

Parts at a voxel of 1:

| | A | A again | B | C |
| :--- | ---: | ---: | ---: | ---: |
| M1's impeller | 9.576 s | 1.000 | 0.998 | 1.004 |
| M1's volute | 0.111 s | 0.983 | 0.984 | 0.993 |
| M3's bracket | 0.040 s | 0.997 | 0.861 | 1.040 |
| M4's housing | 0.116 s | 0.998 | 0.993 | 0.999 |

The runs took 277.10 s and 118.87 s, 13664256 B and 27099136 B at most, started at loads of
1.52 and 2.40. A search alone, ns a point, in the plane and in space:

| degree, weights | A | B | C |
| :--- | ---: | ---: | ---: |
| 3, even | 5695, 8608 | 842, 1107 | 5739, 8709 |
| 3, to 100 | 6217, 9119 | 1262, 1436 | 84725, 49837 |
| 25, even | 30141, 40685 | 8634, 11398 | 67958, 77484 |
| 25, to 10 | 33564, 40322 | 20849, 19822 | 414713, 433670 |
| 3, even, 300 points | 159808, 78287 | 19217, 7902 | 160016, 78110 |

## The searches along a path

A path on a map, and a ruled surface, are searched along by the same 16 samples, and there the
distance's slope is no polynomial of this kind. Only the misses were counted, 16 samples
against 512, blades at a voxel of half a unit, two of
a kind:

| the paths | values past 1e-5 | the worst | signs wrong |
| :--- | :--- | ---: | :--- |
| in space, degree 3 | none | | |
| in space, degree 12, even weights | 8 and 0 | 1.8e-2 | none |
| in space, degree 12, weights to 10 | 0 and 3 | 1.5e-2 | none |
| in space, degree 25, even weights | 15 and 49 | 6.1e-1 | none |
| in space, degree 25, weights to 10 | 39 and 241 | 1.5e0 | 7 and 15 |
| on a map, degrees 3 and 12 | none | | |
| on a map, degree 25, even weights | 0 and 53 | 4.3e-1 | none |
| on a map, degree 25, weights to 10 | 13 and 550 | 1.3e0 | 0 and 78 |

**These misses give wrong signs and lose crossings**, 172 in one alone on the last. On M1's
impeller no value was past 1e-5, but 1 of 17224 crossings had another face's name and a normal
1.4e0 away. The values of 128 samples agreed with 512's within 1.2e-7 everywhere, which is no
guarantee. B does not mend this: it is a question of its own (Q51).

## Lengths scaled by powers of two

Scaling by a power of two scales every rounding with it, so any change shows a tolerance that
is an absolute length.

- **Extrusions, turned shapes, scrolls, sweeps, lofts and blades**: the SDF and its Hermite
  data are the same bits from 2^-40 to 2^40.
- **Gyroids, offsets, shells, openings and blends**: normals turn by up to 5.4e-1, at 2^-20 and
  below or at 2^20 and above. The cause is `ON_FACE` in `foot.rs`, set against 1 + |x|. Set
  against |x| and the gradient's length instead, none turns past 1e-6, 6.0e-8 at most.
- **B-reps**: the same faces and volume from 2^-16 to 2^16; the blade is refused at 2^-20 and
  2^20, the others at 2^-30. With shapes of about 10 mm that is from about a tenth of a micrometre to hundreds
  of metres.

## The existing tests and the probe

By B every test of the workspace passes but one, `a_search_given_too_few_steps_says_so`, which
expects a refusal of a search given 2 steps: B has no such limit. The input boundary's probe
(`scripts/audit/boundary.py`) passes by A and by B, 41 cases, each ending alike.

## Not measured

- The searches along a path against an exact reference, or how to mend them.
- C and D on unclamped knots at degrees 12 and 25 (997 points).
- B on curves of more than 300 points, but for the probe's cases.
- A fixture that needs the rounding of a coefficient: none was found.
- B's sensitivities, but by the workspace's tests.
- Profiles of a degree over 3 on the parts: M1's, M3's and M4's have none.
- What the golden files become. The product's change needs its own plan.
