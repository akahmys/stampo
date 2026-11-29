# An estimate of a solid's mass properties' error

Q22d (ROADMAP.md §3, ADR-0047 item 3), run 2026-11-29 against stampino at the commit
`OUTPUT.txt` names, patched by `copy.patch`, which adds `stampino::mass` as the unit had it
then. The owner chose, after the unit's test found the difference at twice the voxel under
the error, to measure a factor on it, then, after that factor's first measure, to add the
solid moved off the lattice. It reads no code from outside the repository. Every figure
below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q22d-estimate/run.sh >> spikes/q22d-estimate/OUTPUT.txt 2>&1
```

## The question

ADR-0047 asks a result to carry an estimate of its error at least the error on every
reference. Which estimate, and by what factor k?

## The estimates and the rule, set before measuring

- **E1**: |X(h) − X(2h)|, X the volume, the centroid or the inertia tensor (Frobenius).
- **E2**: E1 or the spread from the solid moved by half a voxel along each axis, its
  centroid moved back, the larger.
- **E3**: E2 or the spread from it moved by (¼, ½, ¾) of a voxel, the larger.

Measured on the unit's fixtures (`crates/stampino/tests/mass.rs` in `copy.patch`'s tree,
copied whole): the cylinder, the sphere, the torus, the hollow cylinder, `boss`, `L`, a box
along the axes and turned, plates of 0.5 to 8 voxels at 1/50 along the axes and turned, each
against its closed form by the parallel-axis theorem; at the placements (0, 0, 0), (½, ½, ½)
and (0.0371, 0.0529, 0.0613) of a voxel, and voxels of 1/25, 1/50 and 1/100 of the largest
dimension.

**The rule**: each estimate's k is the largest ratio of error to estimate over those runs,
times one and a half, up to the next half, the largest over the three quantities; then
checked at a fourth placement (`CHECK` in `src/main.rs`), not measured, every run's ratio at
most k.

## Findings

| Estimate | Volume | Centroid | Inertia | k | Check: the largest ratio |
| :--- | ---: | ---: | ---: | ---: | :--- |
| E1 | 18641346.4670 | 4.5608 | 5.8393 | 27962020.0 | 8.8966, 0.7719, 4.2679 |
| E2 | 3.1457 | 3.5556 | 3.1850 | 5.5 | 1.2276, 0.7719, 1.5028 |
| E3 | 1.8587 | 1.2603 | 3.1850 | 5.0 | 1.2276, 0.6889, 1.2315 |

The largest ratio of error to estimate, per quantity, and the check at the fourth
placement; no run there passes its k.

- **E1 fails**: on the box along the axes at 1/25 on the lattice, the volume at h and at 2h
  agree while the error does not, a ratio of 18641346.4670. Along the axes the error turns
  on where the faces and edges fall on the lattice, which h and 2h set apart; on the box
  turned the ratio stays near a third at every size and placement (the `fit E1 box turned`
  lines), as an error falling as h² gives.
- **E2** takes the lattice's part: its worst, 3.5556 on the sphere's centroid at 1/25 and
  3.1850 on the cylinder's inertia at 1/100, gives k 5.5, and the check's worst is 1.5028.
- **E3** lowers the volume's and the centroid's worst, not the inertia's, so its k is 5.0
  against E2's 5.5, at a third evaluation at h.

**Chosen**: E2, with k 5.5. Both pass the check by a margin of over three; E2 takes one
evaluation at h fewer.

## What it did not measure

- Placements past four, turns but one, and voxels past 1/100.
- Shapes outside the fixtures; M1 is the unit's test's.
- Times: none is quoted; E2 takes the evaluation at h twice and one at 2h.
