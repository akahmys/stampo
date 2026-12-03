# Q37: what a fitted B-rep costs to write as STEP, and what predicts it

Answers Q37 (ROADMAP.md §3), M9's third finding (F3, ADR-0043). Run against abf5b5c:

    sh spikes/q37-step-write-cost/run.sh >> spikes/q37-step-write-cost/OUTPUT.txt 2>&1

Every figure below is printed in `OUTPUT.txt`. The times are CPU times in seconds, dev
profile, each process run by `timed.py --wait`. The tables give their unit in the heading.

## The rule, as set before measuring

The rule was set in `out/f3/plan.md`, approved by the owner on 2026-12-03 with arris left
unchanged.

**The measure:** the CPU of building the B-rep and writing it (`write`), less building it
alone (`build`).

**The candidate counts:**
- S: the B-spline surfaces;
- P: their control points;
- C: their knot cells, (distinct u knots − 1) × (distinct v knots − 1);
- E: the edges bounding their faces.

All are read from the STEP text. A count is chosen if its cost per unit has a spread
(largest over smallest, across every fixture) of at most 3. Its limit is a time divided by
its largest cost per unit, for 5, 30 and 60 seconds (D1 left to the owner).

**What it chose:** none. The spreads are 14.18 (S), 8.39 (P), 20.46 (C) and 14.18 (E).

## Findings

1. **The write, not the build.** Every fitted fixture builds in at most 0.24 and writes in
   up to 22.93 (CPU, seconds). The time is arris's integration of each face's flux (the
   profile of `w2 1000`, `out/f3/findings.md`). The volute is the exception: it builds in
   23.70 and writes in 0.98 more. Its build is not F3's and was not profiled.
2. **Linear in surfaces within a kind.** Ten times the size gives these write ratios:

   | fixture | write | S |
   | :--- | ---: | ---: |
   | `w2` | 10.18 | 10.00 |
   | `l2` | 10.01 | 10.00 |
   | `sc` | 9.96 | 10.00 |
   | `w1` | 10.59 | 10.62 |
   | `wc` | 8.48 | 12.60 |

   Nothing grows faster than the surfaces.
3. **A surface's degree sets its cost.** Per surface (ms), for degrees 1 × 3 and 3 × 3:

   | fixture | degrees | per surface |
   | :--- | :--- | ---: |
   | sweeps and lofts of polygons | 1 × 3 | 7.3 to 7.6 |
   | scroll | 1 × 3 | 21.6 and 21.7 |
   | blade | 3 × 3 | 61.9 |
   | M1's impeller | 3 × 3 | 61.6 |
   | circle swept | 3 × 3 | 69.3 and 103.0 |
   | circle lofted | 3 × 3 | 66.7 |

   The cells add a little on top.
4. **A model fitted after measuring.** The model is a fixed cost per surface by its
   degrees, plus a cost per knot cell, fitted by least squares on the relative error:

   | term | cost (ms) | weight in knot cells |
   | :--- | ---: | ---: |
   | a surface of 1 × 3 | 6.28 | 53 |
   | a surface of 3 × 3 | 49.72 | 423 |
   | a knot cell | 0.1175 | 1 |

   On the fourteen fixtures it was fitted on, measured over modelled lies from 0.92 to
   1.20 (spread 1.31). On five fixtures held out it lies from 0.94 to 1.14:

   | fixture | measured over modelled |
   | :--- | ---: |
   | `w2 300` | 1.06 |
   | `w1 100` | 1.14 |
   | `wc 20` | 1.06 |
   | `l2 300` | 0.94 |
   | `sc 60` | 1.07 |

   The rule did not name this model before measuring. It is a finding for the owner's
   decision, not the rule's choice.
5. **Limits by the model**, with its largest ratio (1.20) as the margin:

   | write held to (seconds) | weight in knot cells |
   | ---: | ---: |
   | 5 | 35552 |
   | 30 | 213312 |
   | 60 | 426625 |

   M1's impeller writes in 18.17 and weighs 294 surfaces of 3 × 3 plus 30800 cells, over
   35552. So the limit for 5 seconds refuses the product's own part.
6. **The heaviest writes the present limits admit** are copies of one shape, since
   `counted()` takes a node's points once and its faces once a copy. Each was written once,
   after the fit (`## limits`):

   | copies | write (CPU, seconds) | memory (bytes) |
   | :--- | ---: | ---: |
   | 31 blades | 81.78 | 148602880 |
   | 124 blades | 325.01 | 540557312 |
   | 1024 blades (`MAX_SOLIDS`) | 2697.77 | 4715380736 |
   | 31 circles swept | 160.91 | 443088896 |
   | 124 circles swept | 643.63 | 1763590144 |

   Time grows as the copies, about 4 times for 4 times as many, and so does memory. A
   blade costs what the model gives it, 42 surfaces of 3 × 3 and 4400 cells. 992 circles
   swept, `MAX_FACES` at 66 faces a copy, were not run: by 124's, about 86 minutes and
   14 GB. 1024 blades took 1556 seconds when ADR-0030 measured them (2026-10-31); now
   they take about 45 minutes and more memory than the probe's 4 GB.

## What stampino could do, by the model (none measured)

- **Count before building:** a limit on the model's weight, counted by stampino before
  building, as `MAX_POINTS` is now.
- **Fewer surfaces:** a surface's fixed cost is 53 or 423 cells' weight. A sweep's or a
  loft's side is one surface for each piece of its path, between breaks. One surface
  across the pieces would replace a fixed cost per piece by cells. For `w1 256` that would
  be 4 surfaces for 1020. It changes the B-rep's faces (ADR-0051), which is a decision of
  its own.
- **Lower degrees:** a 3 × 3 surface costs about 8 times a 1 × 3 one. A polygon profile is
  already of degree 1 across; a curve profile is not.
- **Exact surfaces:** a plane or a cylinder where a piece is straight and untwisted. Their
  write cost was not measured here.

## Not measured

- Faces made by a difference or an intersection of fitted shapes.
- Surfaces of degrees other than 1 × 3 and 3 × 3.
- The release profile, beyond `w2` (`out/f3/findings.md`).
- What any of the changes above would cost to make, or keep, in accuracy.
- Whether the model holds past the sizes run, the largest being `w2 1000` and `l2 1000`.
