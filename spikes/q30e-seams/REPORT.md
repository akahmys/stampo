# A union's seams: the distance by its terms

Q30e (ROADMAP.md §3, Q30), run 2026-11-29 against stampino at the commit `OUTPUT.txt` names,
its plan approved by the owner in the session and changed once before it ran (below). It
reads no code from outside the repository. Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q30e-seams/run.sh >> spikes/q30e-seams/OUTPUT.txt 2>&1
```

## The question

Q30d (`spikes/q30d-processing`) found what φ leaves unshown in one place: inside a union
near its seams, where the deciding term's nearest point is hidden in another operand. Can
the distance there be found to the model's box's diagonal times 10⁻⁹, and at what cost?

## The method and the rule, set before measuring

**Method 1**, by the terms, at every such point (`stampino::q30e::by_terms`): each shape
near enough's own nearest point, one projection; where hidden, the nearest point on its
meeting curve with each other such shape, by Newton's method on both constraints and a
move along the curve; and the point three meet at; the nearest of those on the boundary,
as Q30c's test sees it. Measured at three stages: the own points alone, and the curves,
and the vertices.

**The references**, made apart: a box's exact distance where the union is one box
(`stack`, `ring`); for `boss`, a box with a cylinder on it, the least distance to the
boundary's parts worked out by hand (the box's bottom and sides, its top less the disc,
the cylinder's side and top). On M3's bracket and M1's impeller, where none is had, the
search (Q30b's first stage) and a mesh at an eighth of the voxel.

**The rule**: method 1 is taken if on `stack`, `ring` and `boss` every point lies within
the tolerance of the exact distance, on `m3` it agrees with the search within it, no point
is left unfound, and its time is at most evaluation's.

**Changed before it ran, the owner approving**: a branch-and-bound by φ's intervals was to
be the second method; on a seam a face two operands share has φ zero without a change of
sign, which intervals of φ cannot tell from the boundary, so that it would refine along
the whole face. The references above took its place, and `m3` is held to the search alone.

## What it found

| Fixture | Points | Own points | And curves | And vertices |
| :--- | :--- | :--- | :--- | :--- |
| `stack` at 0.25, three placements | 2981 | 0 found | 0 found | 0 found |
| `ring` | 1947 | 0 found | 0 found | 0 found |
| `boss` | 1496 | 0 found | 0 found | 0 found |
| `m3` at 0.5 | 10000 | 384 found | 5726 found | 5726 found |
| `m1` at 1 | 657 | 0 found | 0 found | 0 found |

On `m3`, of 1298 points both method 1 and the search found, 914 lie past the tolerance,
the largest 1.8505923858261202e1 apart; at 1324 the fine mesh lies nearer than method 1's
point past its own error, by 1.9592861789309428e1 at most. What method 1 found there lies
on the boundary but is not the nearest.

## Why, and what the rule chose

**Not taken.** On `stack`, a point inside near the face its two boxes share: each box's own
nearest point is that face, hidden in the other box; the nearest boundary point lies on
another face of the same box, its side, which a box's distance, the nearest point of its
whole surface, never offers. The two boxes' meeting curve is the shared face itself, their
gradients parallel, and Newton's method finds nothing there. A shape's field gives one
nearest point; a seam's distance needs each of its faces apart.

So the distance at a union's seams needs the faces as faces: a B-rep's trimmed faces, or
each shape's own faces as bounded surfaces, whose nearest points are then compared.

No time is measured: the rule fails on what is found first.

## What it did not measure

- The nearest point by each shape's faces taken apart, or by a B-rep's trimmed faces, which
  arris does not project onto (`spikes/q30c-stages`).
- A blend, a TPMS sheet, a scroll or a shell.
