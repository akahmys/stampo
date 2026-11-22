# More points across a blade's quarter

The whole review's item on a blade's quarter (ROADMAP.md §1), run 2026-11-22 against
stampino at the commit `OUTPUT.txt` names, its plan approved by the owner in the session.
It reads no code from outside the repository.

## The question

A thickening's B-rep fits its faces through `ACROSS` × 33 points of its zero set
(`crates/stampino-brep/src/blade.rs`), its quarters of tube and sphere through a quarter of
them. At 17 across, a skewed blade's corners lie off the zero set by more than the
10⁻⁴ every other face is held within, and `tests/write.rs` held its skewed blades within
10⁻³ (ADR-0030, amended 2026-11-15). How many points across bring them within 10⁻⁴, and at
what cost?

## The rule for deciding, set before measuring

The smallest `ACROSS` of 17, 21, 25, 29 and 33 (less one, a multiple of 4) at which both of
`tests/write.rs`'s skewed blades lie within 10⁻⁴, provided M1's impeller's B-rep takes at
most twice its present time and its points stay within the limit of 2²⁰; otherwise the
owner is shown the figures.

## How

`quarter-points` builds `tests/write.rs`'s blade and its two skewed blades, with the
parameters its tests give `blade` and `skewed_blade`, and measures their faces' distance from the zero
set as `tests/write.rs`'s `farthest` does, at 9 × 9 points of each face by stampino's
nearest point; then it reads M1's impeller from its golden graph and times its B-rep, and
counts its faces and STEP text's bytes. It is built against a copy of the workspace
(`git archive HEAD`) whose `blade.rs` sets `ACROSS`, once for each.

```bash
cd spikes/quarter-points && cargo build && cd ../..
python3 scripts/audit/timed.py --wait spikes/quarter-points/target/debug/quarter-points
```

## Findings

- **The distance falls as the fourth power of the points' spacing**: from 17 to 33 across,
  the spacing halved, the worse skewed blade's from `5.686945491418793e-4` to
  `2.7282592919286586e-5`, the unskewed blade's from `6.0592877762943864e-5` to
  `3.5432496885423603e-6`. Nothing but the fit's spacing shows, and the measure's own error
  lies below the last.
- **A skew multiplies the distance and keeps its order**: the worse skewed blade's is some
  eight to nine times the unskewed blade's at every count, the other some twice.
- **Both skewed blades lie within 10⁻⁴ from 25 across**: `2.1423311375001752e-5` and
  `9.88543034433631e-5`, the second within 10⁻⁴ by a hundredth of it; at 29,
  `1.0840290007751996e-5` and `4.839087981289847e-5`.
- **M1's B-rep takes little longer, its STEP text grows with its points**: 82 ms at 17,
  87 ms at 25, 93 ms at 29, 99 ms at 33; 3587344 bytes at 17, 5366103 at 25, 6434219 at 29,
  7342237 at 33. Its 299 faces and the limit on points are not reached.

By the rule, 25. **The owner chose 29** (2026-11-22): at 25 the worse skewed blade is within
10⁻⁴ by a hundredth of it, so that a harmless change could fail the test; at 29 by about
half, M1's B-rep taking some tenth longer and its STEP text some fifth larger than at 25.

## Not measured

- A blade skewed past `tests/write.rs`'s: the distance grows with the skew, so no count of
  points across holds every blade within 10⁻⁴.
- The distance between the 9 × 9 points of each face.
- The time of M1's B-rep more than once.
