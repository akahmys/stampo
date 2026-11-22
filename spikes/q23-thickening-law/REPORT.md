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

## The cause, measured (the same day, the fix's plan approved)

A thickening's face gives no normal, so a crossing's is always the field's central
differences, of 10⁻³ of a voxel. The rule set before measuring: the nearest point's t* is
the cause if the normals' error grows as the step shrinks and t*'s scatter accounts for it.

- **(b) t*'s scatter.** `tstar.rs` sets `surface::Ruled::nearest`'s t, by `Search::DEFAULT`,
  against the reference's at every crossing: its median `8.533683759637256e-10` and largest
  `6.505547212043439e-9` (linear 0.2 to 2.0); τ′·δt/2 over the step comes to
  `2.341996996335638e-5` at most at a voxel of 0.25, the order of the normals' error.
- **(a) the step.** On copies whose central differences step 10⁻⁴ and 10⁻² of a voxel,
  every crossing checked, one voxel in 1000: at 10⁻⁴ a varying law's worst is
  `1.0923431269365507e-4` rad, five to seven times 10⁻³'s, and a constant law's
  `5.575503985246929e-8` rad; at 10⁻² a varying law's lie from `9.83802829823881e-6` to
  `7.883343392971868e-5` rad, as a constant law's do, from `9.164735054346614e-6` to
  `3.836565774519391e-5`, the differences' own error there, one case `9.343804386982466e-3`
  rad, not looked into.
- The probes took 10.53 s, 643.04 s and 645.06 s.

So the error grows as the step shrinks, though by five to seven times for ten, and t*'s
scatter, about 10⁻⁹ in t, multiplied by the law's slope, accounts for it: **the cause is
t*'s precision**, the golden-section search's on a squared distance, flat at its least.

## The fix, measured (the same day, the owner choosing to narrow t* by its slope)

The ruled surface's search narrows t* where its squared distance's slope changes sign. Its
first prototype halved the error and stopped there, and two findings followed, each by a
probe kept here: the reference's own nearest point had been as imprecise, its t placed by
values alone, and is now narrowed by its slope too (`main.rs`), so that the figures above,
taken before, mix its scatter in; and the worst normals lay where t* was exact
(`outliers.rs`), the error growing as the step shrank, with the paths' points smooth in t
(`paths.rs`): the prototype's guard, keeping a narrowed t* only when its squared distance was
no larger, refused it at a flat minimum's rounding. Kept unless larger by more than a
thousand times a float's precision, on every case, against the narrowed reference: no voxel
missed or of the wrong sign, every crossing on the definition's zero, no gradient past 2,
and the varying laws' worst normal `8.126257779858324e-7` rad (bent, k 0.3, h 0.5) against
a constant law's `4.0288286908256607e-7` rad, within ten times; the run took 779.51 s.

## Not measured

- Every voxel: one in 20 of the box.
- The scroll's law, and M1's impeller, whose shapes the record of 2026-11-13 may have been.
- Why fewer crossings pass the reference's smoothness test with a varying law.
