# The lattice moved off the faces two operands share (withdrawn)

Q29 (ROADMAP.md §3), as first asked, run 2026-11-27 against stampino at fb9c22b, its plan
approved by the owner in the session. It reads no code from outside the repository but
brodo 1.4.0's, MIT or Apache-2.0. Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q29-lattice-position/run.sh >> spikes/q29-lattice-position/OUTPUT.txt 2>&1
```

**Withdrawn.** Its rule chose nothing, and the question it asked was the wrong one: moving
the samples off a tie of the joins avoids the tie and defines nothing there. The owner
restated Q29 (2026-11-27) as how a sample's sign and a crossing's face and normal are
defined at a tie; this spike is kept as that question's first measurement.

## The question, as first asked

M3's bracket refused its Hermite data (`NoNormal`) at a voxel of 0.5, found while measuring
R2c. Its plate's top, z = 3, is the bottom of the upright and of the six bosses: where a
sample lies on that face, the union's value there is zero, the minimum of two zeros, though
the point lies inside, and it counts as outside. HEAD's lattice holds points at i·h and
(i + ½)·h, which a dimension in round numbers meets. Moved by θ voxels along each axis, at
which θ is every such failure gone, at no cost?

## The rule for deciding, set before measuring

- **The measures**: F1, Hermite data refused; F2, M3's samples whose sign is wrong against
  its operands as closed sets, written apart from the code (`in_bracket`), a point inside
  only when its six neighbours 10⁻⁶·h away are, the margin's own error the samples whose
  side differs at 10⁻⁷·h (`unsure`); F3, the tests failing once their fixtures are taken
  back onto the lattice, `hermite_shell.rs`'s and `hermite_blend.rs`'s move set to none;
  Z, the samples whose φ is exactly zero; D, the least distance in voxels from a lattice
  point to a plane face along an axis.
- **The fixtures**: M3, M4 and M1's volute at fourteen voxels from 0.25 to 3, F2 for M3
  alone; Q28's eighteen fixtures, each at its voxel; the whole suite of `stampino`.
- **Eligible**: a θ with F1, F2 and F3 none on every fixture. Among those, the largest
  least D, a θ not a binary fraction on a tie. Its cost: M1's impeller's Hermite data at 1
  in release, θ's median time at most HEAD's and a twentieth. Z none, a refusal of an
  exact zero is weighed.
- **θ**: 0, 2^-10, 0.6180339887498949 and 0.1180339887498949.

## How

`copy.patch` makes `stampino::q29`: θ from `Q29_SHIFT`, in `Settings`' corner, centre and
transform and in `raster.rs`'s two conversions from a world bound to a voxel, the only
places of 27 found by `git grep -nE "voxel_size\(\)|\.centre\(|\.corner\(|voxel_to_world|region_centre" crates/stampino/src`
that place a lattice point rather than take a length; and a count of the samples whose φ
is exactly zero, the SDF's and Hermite data's. The tests' own lattice points take θ too,
and `Q29_ON_LATTICE` and `Q29_TEST_SHIFT` set the two tests' fixture move. With θ 0 and
the fixtures as they are, the whole suite passes.

## What it found

- **HEAD's lattice, θ 0.** M3 refuses its Hermite data at 7 of the 14 voxels, at
  0.250000 among them and at 3.000000, `NoNormal` at nodes 2 and 0; its SDF has 2076 wrong
  signs of 865652 at 0.400000, 420 at 0.857143, 200 at 1.200000 and 96 at 2.000000, a
  surface inside the solid; at 1.000000 its Hermite data is made and 423 of its 105938
  signs are wrong, silently. The reference's margin changes no side: `(0 unsure)` on every
  line. M4 and M1's volute are made at every voxel. A face lying on the lattice gives exact
  zeros at every fixture, as many as 112365 of M3's Hermite samples at 0.250000.
- **Moved, at each θ but 0**: no refusal, no wrong sign and no exact zero on any of the 42
  lines, nor among Q28's eighteen fixtures. D's least is 0.000977 for 2^-10 and 0.006923
  for both golden fractions, whose lattices are the same points, corner and centre swapped.
- **Written and read back** by brodo at each θ, the transform carrying θ·h: the same bytes,
  the same SDF, the Hermite set found and checked.
- **The cost**: M1's impeller's Hermite data at HEAD took 13.20, 12.46 and 12.46 s, CPU
  118.18 to 118.87 s; moved, 8.60 to 9.04 s, CPU 82.11 to 83.17 s. Why it is faster is
  **unverified**: a crossing on a lattice point is bisected toward a fraction of zero,
  where an f32's spacing is finest.
- **F3, the rule's undoing.** Back on the lattice, two tests fail at θ 0, two at 2^-10 and
  at 0.6180339887498949, one at 0.1180339887498949. At θ 0, their fixtures moved by −θ·h
  alike along each axis, the same tests fail, at 0.15450849718747373 with the same text:
  a move alike along the axes leaves a plane x − y = c, a box's two faces as near, where
  it was, so θ alike along the axes is no general position. Moved unlike, the blends pass
  twice of three and the hollowed union fails, its inner normal 0.18871053532534565 rad
  off at one move and an inner crossing at e = −0.9042724933404632 at another, past the
  test's bounds: those bounds were measured at the one placement the two tests set, and
  hold there. The blends' reference gradient by central differences is no unit across a
  tie, as at −1.0252098603391602 of a normal's z.

## What it decides

Nothing by its rule: no θ has F3 none. What the figures show instead: at a tie of the
joins (two operands' faces meeting, an edge of an operand, a box's two faces as near) the
code's sign, face and normal are those of one point, `φ < 0`, the nearest face, the chosen
term's gradient, and none is defined there; HEAD's lattice lands on such ties, a moved one
lands on fewer and never on none, and the tests hold at the placement they were measured
at. The restated Q29 asks for the definition.

## What it did not measure

Planes not along an axis, voxels outside the fourteen, `faces_at` at a user's point, the
B-rep, and which of the code's normal and the blends' reference is right where they differ.
The tests failing at a moved θ with their fixtures as they are, the golden pixels and the
lattice's own unit tests among them, were not sorted into a reference's position and a
change.
