# Where φ is shown to be the distance, and at what cost

Q30c (ROADMAP.md §3, Q30; ADR-0045's rewrite), run 2026-11-29 against stampino at the
commit `OUTPUT.txt` names, its plan approved by the owner in the session. It reads no code
from outside the repository but arris 0.9.1's, a dependency under the MIT or the Apache licence, to answer
one question. Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q30c-stages/run.sh >> spikes/q30c-stages/OUTPUT.txt 2>&1
```

## The question

Q30b (`spikes/q30b-nearest`, not kept) found a nearest boundary point at every voxel of the
band too slow, M3's bracket at 0.5 taking 2570 s on four placements. φ, joined by min and
max from terms each a distance, is at most the distance in magnitude: where φ can be shown
to equal it, no search is needed. At what share of the band is it shown, and at what cost?

## The stages, set before measuring

At each leaf voxel's centre p within the band, φ is shown to be the distance:

1. **by the other terms' values**: the deciding term is a distance (Lipschitz constant 1,
   in closed form) and every other shape's own value exceeds its magnitude, so that the
   ball of that radius about p keeps every other term's sign, and the deciding term's
   nearest point lies on the boundary;
2. **by a witness**: elsewhere, that nearest point, one projection, lies on the boundary as
   seen from p (Q30b's test along the line, the axes and the diagonals).

What neither shows is **hidden**, the nearest point inside another operand, or **no
distance**, a thickening, a scroll, a blend's fillet or a shell's inner surface deciding.

**The rule**: the stages are taken if what neither shows is at most 5% of the band on every
fixture and their time at most twice evaluation's on M1 and M3.

## What it found

**Shown and not**, of the band at three placements (on, moved half a voxel, off):

| Fixture | Voxels | By values | By witness | Hidden | No distance |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `stack` at 0.25 | 28442 | 87.845% | 1.674% | 10.481% | 0.000% |
| `edge` | 21165 | 98.899% | 1.101% | 0.000% | 0.000% |
| `flush` | 50327 | 97.932% | 0.525% | 1.544% | 0.000% |
| `coplanar` | 17997 | 30.172% | 69.828% | 0.000% | 0.000% |
| `ring` | 18588 | 86.029% | 3.497% | 10.474% | 0.000% |
| `boss` | 41423 | 96.302% | 0.087% | 3.612% | 0.000% |
| `m3` at 0.5 | 228844 | 86.380% | 8.892% | 4.728% | 0.000% |
| `m1` at 1 | 69861 | 68.768% | 1.471% | 0.940% | 28.820% |

**Shown, against the exact distance** where the solid is one box (`stack`, `coplanar`,
`ring`): none off past 10⁻⁹ of a voxel, the largest 1.9984014443252818e-15.

**Time**, alone and with the stages, three rounds each: M1 at 1 evaluated in 0.66 to 0.68 s
real (38093935874 to 38098045101 instructions retired), with the stages 19.35 to 19.37 s
(232426796423 to 232443697095); M3 at 0.5 in 0.03 to 0.05 s (2015846064 to 2043415136),
with the stages 0.43 to 0.46 s (11254013085 to 11292385074). The stages run on one thread,
evaluation on all; and the program takes every other shape's own value again at each
voxel, which the join had already taken.

**arris.** `Surface::project` gives a point's nearest point on an untrimmed plane,
cylinder, cone, sphere, torus or NURBS surface, `Curve::project` on a curve; no projection
onto a trimmed face or a body was found, which a nearest boundary point by the B-rep needs.

## What the rule chose

**Not taken.** What neither stage shows passes 5% on `stack` and `ring` (10.481% and
10.474%, hidden at their seams) and on `m1` (28.820% no distance, its blades thickenings,
and 0.940% hidden); and the stages' instructions are about six times evaluation's on M1.

Where they show φ, they are right: no shown value is off the exact distance. And what they
leave is where Q30 found φ failing, seams and the terms that are no distance.

## What it did not measure

- The stages' cost with the values the join already took, on every thread; this program's
  cost is an upper bound.
- How what is hidden or no distance would be found: a search, the nearest point on a
  B-rep's trimmed faces, or a branch-and-bound.
- A blend, a TPMS sheet or a shell among the fixtures.
