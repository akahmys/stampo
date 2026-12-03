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

**What it chose:** none. The spreads are 14.20 (S), 8.32 (P), 20.30 (C) and 14.20 (E).

## Findings

1. **The write, not the build.** Every fitted fixture builds in at most 0.24 and writes in
   up to 22.83 (CPU, seconds). The time is arris's integration of each face's flux (the
   profile of `w2 1000`, `out/f3/findings.md`). The volute is the exception: it builds in
   23.41 and writes in 1.15 more. Its build is not F3's and was not profiled.
2. **Linear in surfaces within a kind.** Ten times the size gives these write ratios:

   | fixture | write | S |
   | :--- | ---: | ---: |
   | `w2` | 10.04 | 10.00 |
   | `l2` | 9.95 | 10.00 |
   | `sc` | 9.91 | 10.00 |
   | `w1` | 10.63 | 10.62 |
   | `wc` | 8.40 | 12.60 |

   Nothing grows faster than the surfaces.
3. **A surface's degree sets its cost.** Per surface (ms), for degrees 1 × 3 and 3 × 3:

   | fixture | degrees | per surface |
   | :--- | :--- | ---: |
   | sweeps and lofts of polygons | 1 × 3 | 7.4 to 7.5 |
   | scroll | 1 × 3 | 22.1 |
   | blade | 3 × 3 | 62.4 |
   | M1's impeller | 3 × 3 | 62.3 |
   | circle swept | 3 × 3 | 70.0 and 105.0 |
   | circle lofted | 3 × 3 | 66.7 |

   The cells add a little on top.
4. **A model fitted after measuring.** The model is a fixed cost per surface by its
   degrees, plus a cost per knot cell, fitted by least squares on the relative error:

   | term | cost (ms) | weight in knot cells |
   | :--- | ---: | ---: |
   | a surface of 1 × 3 | 6.27 | 50 |
   | a surface of 3 × 3 | 49.00 | 389 |
   | a knot cell | 0.1259 | 1 |

   On the fourteen fixtures it was fitted on, measured over modelled lies from 0.90 to
   1.21 (spread 1.34). On five fixtures held out it lies from 0.94 to 1.14:

   | fixture | measured over modelled |
   | :--- | ---: |
   | `w2 300` | 1.05 |
   | `w1 100` | 1.14 |
   | `wc 20` | 1.05 |
   | `l2 300` | 0.94 |
   | `sc 60` | 1.04 |

   The rule did not name this model before measuring. It is a finding for the owner's
   decision, not the rule's choice.
5. **Limits by the model**, with its largest ratio (1.21) as the margin:

   | write held to (seconds) | weight in knot cells |
   | ---: | ---: |
   | 5 | 32729 |
   | 30 | 196372 |
   | 60 | 392743 |

   M1's impeller writes in 18.37 and weighs 294 surfaces of 3 × 3 plus 30800 cells, over
   32729. So the limit for 5 seconds refuses the product's own part.

## What stampino could do, by the model (none measured)

- **Count before building:** a limit on the model's weight, counted by stampino before
  building, as `MAX_POINTS` is now.
- **Fewer surfaces:** a surface's fixed cost is 50 or 389 cells' weight. A sweep's or a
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
