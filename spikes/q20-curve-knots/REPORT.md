# Q20: the search along a curve with its knots far from zero

The spike of the whole review's first listed item (ROADMAP.md §1), run 2026-11-22 against
stampino at 45fd126's tree with a8bccbc's tests, its plan approved by the owner in the
session. It reads no code from outside the repository.

## The question

ADR-0012's amendment of 2026-11-12 recorded that with a curve's knots shifted by 6 × 10⁵ and
past, the search for a point's nearest point on the curve does not converge,
`EvalError::NotConverged`. Its tolerance in the parameter is absolute, 10⁻¹⁰
(`curve::Search::DEFAULT`), and the golden-section search stops when its bracket is no
wider. Is that the cause, and which of three options is taken:

- **A**: the tolerance the larger of 10⁻¹⁰ and two ulps of the parameter;
- **B**: knots whose ulp passes half the tolerance, |k| ≥ 2¹⁸, refused when the curve is
  added;
- **C**: left as it is, `NotConverged` documented.

## The rule for deciding, set before measuring

A is taken if, with it, at every shift measured the SDF and the Hermite data are made, every
voxel is the closed form's distance within the 2 × 10⁻⁶ `crates/stampino/tests/sphere.rs`
holds, and the outputs at a shift of 0 and of M1's parts are the same bits. Otherwise B is
recommended. C is the baseline.

## How

`q20-curve-knots` builds `sphere.rs`'s cylinder, of its radius `THIN`, from z = −5 to 5 as a polyline
meeting the axis along two spans, its seam on the axis and off it, and a square of side 4
extruded from −2 to 2 as a closed curve, which meets no axis, with each curve's knots
shifted by 0, 2.5 × 10⁵, 3 × 10⁵, 4.5 × 10⁵, 6 × 10⁵, 10⁶ and 10⁷. Through stampino's own
`evaluate` it counts the cylinder's voxels from −14 to 14 off its distance by more than
2 × 10⁻⁶, and its crossings off its surface by 10⁻⁵ or more or with a normal more than
10⁻⁶ off; the square's voxels off the same square extruded from a polygon. Each grid's
frozen bytes are hashed, so that two builds are compared by their output.

It ran twice, each through `scripts/audit/timed.py`: on the repository's code, then on a
copy made by `git archive HEAD` with A in `crates/stampino/src/curve.rs`, a function
`tolerance_at(search, u)` used by the golden-section search's two stops and by the knots
taken at a corner. `OUTPUT.txt` holds the two runs in turn, each headed by a line naming
it. The copy's whole test suite, `cargo test --workspace`, ran after.

```bash
cd spikes/q20-curve-knots && cargo build && cd ../..
python3 scripts/audit/timed.py --wait spikes/q20-curve-knots/target/debug/q20-curve-knots
```

## Findings

- **The cause is the tolerance.** On the present code every case at 6 × 10⁵, 10⁶ and 10⁷ is
  refused, "not converged within 200 steps", where the parameter's ulp,
  `1.1641532182693481e-10` and `1.862645149230957e-9`, passes 10⁻¹⁰; every case at 4.5 × 10⁵
  and below, ulp `5.820766091346741e-11` at most, is made, no voxel off, no crossing off.
- **A makes every case at every shift**, the cylinder each way and the square: no voxel
  past 2 × 10⁻⁶, the largest difference `2.9802322e-8`, no crossing off the surface and no
  normal off.
- **A keeps the bits where the tolerance was wider than two ulps**: at shifts 0 and
  2.5 × 10⁵ the grids hash as before, and so do those at 6 × 10⁵ and 10⁶ as the present
  code's at 0. At 3 × 10⁵ and 4.5 × 10⁵, where two ulps pass 10⁻¹⁰, the cylinder's grid
  changes by `2.9802322e-8` at most, within the bound, and its crossings number 646, as at
  0, against 638 before. The square, meeting no axis, keeps its bits everywhere.
- **The copy's test suite passed whole, none failing**, the golden images and the golden
  graph among it; the tests ignored without DRAWEXE or kept for a version did not run.
- Each run took about a second: 0.78 s on the present code, 1.13 s with A.

By the rule, **A is taken**.

## Not measured

- Curves of a degree above 1, and the laws' search, which share `golden`, were not run
  shifted.
- The tests ignored at the push stage, DRAWEXE's and the version's, did not run on the
  copy.
- Why the number of crossings varies with the shift on the present code (634, 638 and 646)
  while the grid's bits do not was not looked into.
