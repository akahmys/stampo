# Q23: a thickening whose law varies

The spike of the whole review's item on a thickening's law (ROADMAP.md §1), run 2026-11-22
against stampino at the commit `OUTPUT.txt` names, its plan approved by the owner in the
session. It reads no code from outside the repository.

## The question

ROADMAP.md recorded, from 2026-11-13, "1325 of 17852" crossings of a thickening whose law
varies "with a gradient past 2 by central differences", where the field φ = d − τ(t*)/2
(ARCHITECTURE.md §4.1) may jump as the nearest point's t* does; which shape and how was not
kept. Does such a thickening give a wrong SDF, Hermite crossing or normal?

## The rule for deciding, set before measuring

A defect, and a fix planned, if any of: a voxel whose reference value lies within the band
but the grid holds the background or a tile (missed); a voxel of the wrong sign; a crossing
more than 10⁻⁵ from the reference's zero along its edge; or normals, where the reference is
smooth, worse than ten times the worst of a constant law's by the same measure. Otherwise
the steep gradient is recorded as the field's speed, no defect, and the item closed.

## How

`q23-thickening-law <n>` builds `crates/stampino/tests/hermite.rs`'s blade, the lines
θ = k·m′ on the discs at z = 0 and 3 ruled and thickened with hermite.rs's Lipschitz constant, for k
of 0.3 and 1 and four laws: constant 0.6, linear 0.2 to 1.2, linear 0.2 to 2.0, and bent
0.3, 1.2, 0.4; and evaluates it with Hermite data at voxels of 0.5 and 0.25. The reference
is the field's definition: the ruled surface sampled on a grid of 24 × 240 in (s, t), the
best sample's neighbourhood sampled 9 × 9 and halved 30 times, the surface's points and the
law's values taken from stampino (`surface::Ruled::point`, `law::value`), so that its
nearest point owes nothing to stampino's search. It checks every n-th voxel of a box about
the blade at its centre, and every crossing: the reference's zero on its edge by bisection,
and its normal against the reference's gradient by steps of 10⁻⁵, where steps of 10⁻⁵ and
10⁻³ agree within 10⁻⁵ rad; a crossing whose gradient passes 2 is checked for a jump of t*
within 10⁻³.

```bash
cd spikes/q23-thickening-law && cargo build && cd ../..
python3 scripts/audit/timed.py --wait spikes/q23-thickening-law/target/debug/q23-thickening-law 20
```

## Findings

- **No voxel is missed or of the wrong sign** in any of the 16 cases, every 20th voxel of
  the box checked.
- **Every crossing lies on the reference's zero**, within `5.460606189444661e-8` at worst
  (linear 0.2 to 2.0, k 1, h 0.25), far within 10⁻⁵; no crossing lacks a reference zero on
  its edge.
- **No crossing's gradient passes 2.** The record of 2026-11-13 is not reproduced on these
  shapes; which shape gave it is not known.
- **Normals, where the reference is smooth, are worse with a varying law by more than ten
  times**: a constant law's worst is `4.0288286908256607e-7` rad (k 1, h 0.5); a varying
  law's reaches `1.868308517525897e-5` rad (linear 0.2 to 2.0, k 0.3, h 0.25), some forty
  times more. Fewer crossings pass the smoothness test with a varying law, 34 to 396 of 250
  to 1738, against 170 to 1072 of 232 to 1224 with a constant one.
- The run took 728.99 s.

By the rule, **a defect: a varying law's normals are worse than ten times a constant law's**,
by up to `1.868308517525897e-5` rad. Its cause is not measured (docs/templates/spike.md
item 1), so the fix's plan starts by finding it.

## Not measured

- The cause of the normals' error.
- Every voxel: one in 20 of the box.
- The scroll's law, and M1's impeller, whose shapes the record of 2026-11-13 may have been.
- Why fewer crossings pass the reference's smoothness test with a varying law.
