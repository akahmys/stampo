# Nested shells' time

Q36 (ROADMAP.md §3), from M9's input boundary review's finding F4 (ADR-0043), its plan
approved by the owner in the session (2026-12-03). It ran against the base commit 83b8d9b,
copied three times by `run.sh`: as it is, with candidate A's patch (`a.patch`), with
candidate B's (`b.patch`). Run it again from the repository's root:

    sh spikes/q36-nested-shells/run.sh >> spikes/q36-nested-shells/OUTPUT.txt 2>&1

It reads no code from outside the repository.

## The question

A box hollowed k times, each shell of the one before, takes a time growing about as k²
(`xtask boundary s2`). Can it grow about as k, the bits unchanged, and by which of two
candidates?

## Where the time goes, before measuring

macOS `sample` of `s2 8` (M9's review, 2026-12-02) puts most of the time in
`grid::offset::Nearest::nearest`, called from `Pointwise::join` under `hermite::Asked`'s
`signs` and `make`. Each level's grid needs its operand's Hermite data, found point by
point; a point's value walks down through every shell below, each searching its mesh. So
level k pays for k − 1 levels at every point, and the levels together pay about k²/2.

## The candidates

- **A**: a shell's solid's φ taken from the solid's grid, interpolated, where it lies 2h or
  more from 0 and from the solid layer's floor (−`SOLID_LAYER`·t), so that it decides the
  wall's side as the point's own φ would for a field of slope at most 2/√3; the walk
  then leaves out the steps below. Only a value's walk does so; a walk with a gradient
  takes every step.
- **B**: outside the solid, the mesh searched within the band, not the thickness and the
  band; the wall there is the distance alone.

## The rule for deciding, set before measuring

1. **Bits**: each fixture's grid and Hermite data (signs, crossings' fractions, normals and
   groups) equal to the base's, bit for bit; any difference counted and its size shown.
   The base is run twice first, to show that it agrees with itself.
2. **Time**: a box of 100 hollowed to 2, at h 1, without Hermite data: 16 levels within 20
   times one level's time, and within 10 s.
3. **The gate** passes with the patch applied.

A candidate meeting all three, the faster if both do, goes to an ADR; if neither does, C,
`Shell::MOST_NESTED` lowered, is put to the owner.

## The fixtures

Each with Hermite data, each printing what it exercises (`OUTPUT.txt`, "The bits"):

| Fixture | What it exercises |
| :--- | :--- |
| `nested` | a box of 30 off the lattice hollowed 4 times to 2, at h 0.5 |
| `seam` | a union of two boxes of 10, its seam, hollowed to 1 then 0.5: 170 crossings within h of both boxes' surfaces |
| `blade` | Q25's thicker blade, a thickening's numerical field, hollowed to 0.5 then 0.2 |
| `thin` | Q25's thinner blade hollowed twice to 0.2 at h 0.25, walls thinner than A's margin |
| `sheet` | Q26's gyroid sheet, its surface meshed, hollowed twice to 0.2 |

## Findings

**Bits.** On all five fixtures the base agrees with itself, and A and B each agree with the
base: every grid value, sign and crossing equal, none on one side only (sixty comparisons
in `OUTPUT.txt`, each "0 fields differing"). A's grid path was taken on every fixture:
2242516 of 11220162 shell steps on `nested`, 88914 of 544069 on `seam`, 10964 of 71453 on
`blade`, 15964 of 164250 on `thin`, 10410 of 422424 on `sheet`.

**Time**, a box of 100 hollowed 1, 2, 4, 8 and 16 times:

| Levels | Base | A | B |
| ---: | ---: | ---: | ---: |
| 1 | 0.63 s | 0.64 s | 0.60 s |
| 2 | 3.48 s | 4.36 s | 3.21 s |
| 4 | 11.35 s | 16.67 s | 10.56 s |
| 8 | 39.34 s | 60.58 s | 36.40 s |
| 16 | 145.93 s | 234.98 s | 134.25 s |

With Hermite data at 8 levels: base 47.96 s, A 75.48 s, B 44.44 s. Each started on a quiet
machine (`timed.py`'s load lines in `OUTPUT.txt`).

Neither candidate meets rule 2: at 16 levels each takes far more than 10 s, and each time
nearly quadruples from one doubling of the levels to the next, as the base's does. A is
slower than the base. Its grid path is taken at 16650765 of 541502565 shell steps at 16
levels: in this fixture each level's solid is a wall of 2, the margin's own width at h 1,
so a point within the wall is never far enough from both of its solid's thresholds, and A
pays for the interpolation and walks down anyway. B saves a part of each search, the same
part at every level. Rule 3 was not run, rules 1 and 2 already deciding.

**What the rule chose**: neither A nor B. By the rule set before measuring, C goes to the
owner.

## What it did not measure

- A way of taking a lower level's sign from its Hermite data, where a value's point lies
  on a lattice edge, or any other mechanism than A and B: the plan measured those two.
- The release profile: every time is the dev profile's, the workspace's, as the probe's are.
- Graphs whose levels have walls much thicker than 2h, where A's grid path would be taken
  more often; A's margin is not a bound shown to hold for every field (its slope assumed).
