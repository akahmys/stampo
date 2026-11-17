# The nearest triangle's search: how much faster, the same answer?

The spike of ADR-0024's amendment of 2026-11-17 (M4's review), F2, F3 and S3, run
2026-11-17 against stampino at fee6f51. Its plan was approved by the human in the session,
with V4, V5 and V6 added at the human's word. It reads no code from outside the repository.
The product's search is `crates/stampino/src/offset.rs`'s `Nearest`, which the shell, the
TPMS's sheet and `offset` share (ADR-0032, ADR-0033, ADR-0036).

## Summary

**V6 with cubes of a leaf, 8h, answers every point as the search does now, bit for bit,
and is 5 to 14 times as fast alone; in the product it halves a shell's time or better, and
passes every test unchanged.** It ends the search when the squared distance from the point to
the outside of the cubes searched is not below the best, and skips a cube, and then a
triangle, whose box lies no nearer than the best. The search now ends at ring k · side,
which is 0 at ring 0: it always searches the 27 cubes about the point, 1513 to 2133
triangles, where V6 tests 4 to 41.

- **Nothing faster keeps the answer.** A tree of the triangles' boxes (V5) is faster again,
  but where two triangles lie as near, at a box's edges and corners, it finds the other
  first: up to 5107 of 51 200 feet unlike the search's, the normal from them turned up to
  90°. Cubes of 4h or 2h change up to 1250 feet the same way.
- **The rest of a shell's cost is not the search.** 10 nested shells still take 6.62 s at
  h = 1 on a box of 100, and 100 pass 60 s (F2); a shell's Hermite data on a row of 1000
  cubes still passes 60 s (F3, F4); a box of 100 hollowed at h = 0.1 passes 60 s with either
  search, its time in brodo's lookups (`Mask::count_before`) and `surface_nets`.
- **Keeping each triangle's box costs memory**: the row of 10 000 cubes hollowed held
  2.03 GB with V6, past the gate's 2 GB, against 1.80 GB.

## How

`nearest-search <case> [V…]` builds a solid with `stampino::evaluate`, meshes it with
`surface_nets`, and asks every variant the same points at the reach a shell asks them at:
every leaf voxel inside the solid (`wall`), and points at sevenths of a voxel along x from
each voxel within a voxel of the surface (`near`), as a crossing's bisection does. Each
variant's time, triangles tested a search, and answers are set against V0's: the distance's
bits, the foot's bits, how far an unlike foot lies from V0's, and how far the direction from
it, a shell's inner normal, turns. A variant stops after 120 s, its answers compared as far
as it got. One thread, the dev profile, each case begun on a quiet machine (`timed.py
--wait`), its loads printed.

- **V0**: the search copied as it stands: cubes of 8h, ring k walked over all (2k+1)³ cubes.
- **V1**: ring k's cubes alone, in the same order.
- **V2**: V1, a triangle skipped when the squared distance to its box is not below the best.
- **V3**: V2 with cubes of 4h, 2h and h.
- **V4**: V2 started from the last point's answer, d₀ + |Δp| with a margin of 10⁻⁹, afresh at
  each leaf.
- **V5**: a tree of the triangles' boxes, split at the median of their centres along the
  longest side, at most 4 a leaf, nearer child first.
- **V6**: V2 with the end and the cubes skipped as above, cubes of 8h, 4h and 2h.

The cases: a cylinder of radius 30 at h = 0.5, reach 3.5 (`cylinder`); a row of 100 cubes
of 2, 3 apart, at h = 0.25, reach 1.25 (`row-100`); a box of 100 at h = 1, reach 4
(`box-1`) and 103 (`box-100`). [OUTPUT.txt](OUTPUT.txt) holds both passes, the first V0 to
V3, the second V0, V4, V5 and V6.

Then V6 8h was put into `offset.rs` on a copy of the workspace at fee6f51, every test of
the workspace run, and T10's cases timed with it as with the search before, in the same
runner (60 s and 4 GB at most); OUTPUT.txt holds those runs after the passes.

## Results

Seconds, one thread; V0, V4, V5 and V6 from the second pass, V1 to V3 from the first;
`>120` stopped there.

| Case, points | V0 | V1 | V2 | V3 4h | V3 2h | V4 | V5 | V6 8h | V6 4h | V6 2h |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| cylinder, wall | 93.10 | 89.75 | 49.12 | 40.78 | 93.50 | 49.71 | 5.36 | **19.30** | 18.53 | 48.96 |
| cylinder, near | >120 | >120 | 75.88 | 30.93 | 19.24 | 75.21 | 4.91 | **14.63** | 9.33 | 7.48 |
| row-100, wall | 12.46 | 12.28 | 6.22 | 3.76 | 2.47 | 6.25 | 0.58 | **1.20** | 1.00 | 0.87 |
| row-100, near | 113.33 | 110.97 | 57.03 | 27.99 | 13.94 | 57.42 | 3.92 | **8.25** | 8.01 | 5.98 |
| box-1, wall | 93.01 | 91.09 | 49.36 | 15.44 | 33.22 | 49.53 | 2.21 | **9.43** | 9.01 | 22.78 |
| box-1, near | >120 | >120 | 72.37 | 31.15 | 19.54 | 70.86 | 4.61 | **9.89** | 5.44 | 7.92 |
| box-100, wall | >120 | >120 | 71.48 | 64.67 | >120 | 69.86 | 3.74 | **29.94** | 30.08 | 99.15 |
| box-100, near | >120 | >120 | 72.39 | 30.72 | 19.24 | 71.46 | 4.61 | **10.63** | 5.49 | 7.97 |

Answers unlike V0's: no distance in any case. Feet: none for V1, V2, V4 and V6 8h; V3 4h,
2h and h 750, 1250 and 1800 of row-100's 51 200 wall points and 4 or 5 near; V6 4h and 2h
750 and 1250 wall and 5 near on row-100, none elsewhere; V5 30 to 5107 a set, up to 1.344e1
apart, the normal turned up to 90° on row-100 and both boxes, 1.140e0° on the cylinder. The
change V6 allows in theory, a cube skipped at a distance exactly the best, did not occur.

V6 8h in the product, every test: 341 passed, none failed, the golden images and hashes
unchanged. T10's cases, the search before, then V6 8h:

| Case | before | V6 8h |
| :--- | :--- | :--- |
| box of 100, wall 1 / 10 / 100 / 1000 | 1.32 / 2.79 / 10.13 / 10.71 s | 0.69 / 1.02 / 4.59 / 4.68 s |
| 2 / 10 / 100 nested shells | 2.25 / 10.20 s / >60 | 1.36 / 6.62 s / >60 |
| row of 100 / 1000 / 10 000 cubes hollowed | 0.37 / 3.49 / 36.39 s, 1.80 GB | 0.27 / 2.52 / 26.26 s, 2.03 GB |
| Hermite data, box, wall 1 / 10 / 100 | 6.65 s / >60 / 38.37 s | 1.62 / 14.54 / 8.53 s |
| Hermite data, row of 100 / 1000 cubes | 28.62 s / >60 | 6.73 s / >60 |
| box of 100, wall 1, h = 0.25 / 0.1 | 27.38 s / >60 | 14.11 s / >60 |

At h = 0.1 the search is not where the time goes: of 8456 samples in `shell::hollow`, 3729
were in `surface_nets`, and most of the rest in brodo's `Mask::count_before` under the grid's
lookups (macOS `sample`, 10 s, 2026-11-17; not kept in OUTPUT.txt, and no figure here a
decimal of it).

## The tree verified (the owner's word, 2026-11-17)

The owner allowed the tree's outputs to change, on the condition that its search be shown
right. Its plan was approved by the human in the session, after its holes were set out.

**The rule.** V5L and V6L answer the nearest triangle and, of those as near, the lowest
numbered, so that the order a search goes in decides nothing, and set it against a brute
force under the same rule, which needs no other search to be right.

**The bound.** A box, a tree's node or a cube or a triangle's own, is skipped only when
`lower` of its computed squared gap is above the best, never at it, so that a triangle as
near and lower numbered is still met. Each axis's gap is one correctly rounded subtraction
of exact coordinates, then squared and summed: the true squared gap is at least the computed
over 1 + γ₈ (γₙ = nu/(1 − nu), u the unit roundoff). `triangle`'s foot a + s·ab + t·ac, for
s and t on the triangle, is computed within 64·u·m of the exact point, m the mesh's largest
coordinate, by the roundings of the subtractions, products and sums that make it, so the
true distance to it is at least the true gap less that; and its squared distance is computed
within γ₈ of the square. The bound holds while the face branch's barycentrics lie on the
triangle, which rounding near a region's edge or a degenerate triangle could break:
`straying` counts it, at every triangle the brute force tests.

**Results.** On blocks of 50 consecutive points, 5000 to 5050 a set over the four cases'
sets, V0, V5L and V6L each answered every point as the brute force did, distance and foot;
`triangle` strayed 0 times and gave no NaN. Over every point of every set V5L and V6L agreed,
and each differed from V0 only on row-100, 750 feet of the wall's and 5 near, as near. The
blocks held 113 to 5000 points a set with two or more triangles as near; consecutive such
points took triangles of one plane as often by V0's choice as by the rule's in every set.
In one thread, V5L took 6.06 s on the cylinder's wall against V6L's 24.90 and V0's 94.41,
and 4.73 s on box-100's wall against 41.48 and V0 stopped at 120 s; V6L tested more
triangles than V6, 37 against 29 on the cylinder's wall, the bound keeping ties.

**In the product** (copies at 1806c86, the tree in `offset.rs`, built at each `Nearest::new`):
every test passed, 341, none failed, so that no test checks the feet among triangles as
near. The SDF and Hermite data written as brodo's cache bytes were compared with the search
at HEAD's: the box hollowed to 1 and the row of 100 cubes hollowed, 0 bytes unlike of 5043648
and of 2814848; a gyroid of period 4 in a cube of 20 at h = 0.25, 2139 bytes unlike of 9860992,
the TPMS's normals. V6 8h's were 0 bytes unlike in each. The tree was not faster than V6 8h
in the product, the time to build it at every shell outweighing its searches: 1.02 s against
0.68 hollowing the box to 1, 10.51 s against 6.70 for 10 nested shells, 38.64 s holding
2.30 GB against 25.74 s and 2.03 GB for the row of 10 000 cubes; faster only for the box's
Hermite data at a wall of 10, 6.63 s against 14.53.

**Against the plan's criteria**, set before measuring: the search shown right, met; only the
Hermite data's normals changed, met; twice V6's speed where the search dominates and within
2 GB, not met. The tree is not taken.

## Limits of this measurement

- The points stand for a shell's; the Hermite data's own bisection points were not
  recorded, and its gains are measured in the product alone.
- V4 was not combined with V6.
- The 2.03 GB is V6 with each triangle's box kept, 48 bytes a triangle; a box worked out
  from the vertices at each test was not measured.
- The "before" times of T10's cases are the review's runs; the box at h = 0.25 and 0.1
  before was timed on the review's copy, which counted its searches as it went.
- The TPMS and `offset` take the search too; their tests passed with V6, their times were
  not measured.
