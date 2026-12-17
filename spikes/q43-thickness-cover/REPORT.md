# The wall thickness field's cover of the voxels at a wall's faces

Q43 (ROADMAP.md §3), run against stampo at the commit `OUTPUT.txt` names, patched by
`copy.patch`, its plan approved by the owner in the session (2026-12-17). It reads no code
from outside the repository. Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q43-thickness-cover/run.sh >> spikes/q43-thickness-cover/OUTPUT.txt 2>&1
```

## The question

Q42 found that `thickness_field` reads inside voxels at a wall's face at about nothing, at
every voxel and on both of M1's parts: no discrete medial ball covers them, and the field
gives such a voxel twice its own depth (ARCHITECTURE.md §5.1). The owner took it for a
defect, mended first (2026-12-17). How does the field give those voxels the wall's
thickness, without reading a thin wall as the thick part it meets?

## The candidates and the rule, set before measuring

**The candidates**, each from one depth grid and one set of medial balls, the field's own
(`copy.patch`, `src/main.rs`):

- **A**: the field as it is; its bits are checked against `thickness_field`'s on every
  fixture.
- **B**: a ball covers a voxel within its radius and a voxel, |p − m| ≤ r + h; its value
  stays 2r.
- **C**: each ball corrected across the medial surface. At medial voxel m of depth d,
  n = (m − q(m))/d, q(m) its nearest point on the Hermite-QEF surface; over its 26
  neighbours m′ inside whose own nearest point lies on the other side (n · n′ < 0),
  r* = max(d, (d + d′ + (m′ − m) · n)/2), the centre moved to m + (r* − d)·n. On a slab it
  gives the wall's half thickness wherever a neighbour lies across.
- **B+C**: both.

**The fixtures**, each against a closed form, every wall 3 thick:

- discs of radius 12 (slabs), their axis along z, at π/8 (slab22) and π/4 (slab45) from it in x, and along
  (1, 2, 3): the wall's angle against the lattice;
- a tube about z, radii 8 to 11: a curved wall, every angle about its axis;
- a disc of radius 30 on a hub of radius 10, 12 thick, along (1, 2, 3) (the junction): a
  thin wall meeting a thick part. A ball inside the solid with radius over half the disc's
  thickness reaches into the disc at most that half from the hub, so at 3 from the hub
  the largest inscribed sphere is the disc's; its points lie 3 to 27 from the axis, and
  three nearer (10.5 to 12.5) are printed, not judged;
- M1's casing and impeller at Q42's points, against Q42's reference, the zero set.

Each at h 2, 1, 0.5 and 0.25 (1.5 to 12 voxels across), M1's at Q42's h, each on the
lattice and moved off it by `OFF`. At each point, the value at the voxel holding it (the
middle), and the least and largest over the inside voxels holding the points of its normal
between its faces (across), each against the reference.

**The rule**:

1. The reference is the closed form on the fixtures and the zero set on M1's parts.
2. A candidate is taken where, on every fixture and M1's part whose thinnest wall is 3
   voxels across or more, in both placements, every point's middle and every inside voxel
   across its wall lie within 10 % of the reference, the junction's judged points among
   them. Of those taken, the fewest changes: A, then B, then C, then B+C.
3. Where none is taken, the finding goes to the owner, nothing chosen. Walls under 3 voxels
   across are reported, not judged.

**Measured beside it**: each stage's CPU, by the process's own count (`getrusage`); and
for `thin_walls`, which reads a medial voxel's depth, at the medial ball nearest each
point, twice its depth and twice C's radius against the reference.

## Findings

Each run started on a quiet machine (`timed:` lines); figures in the dev profile. A is
`thickness_field`'s field bit for bit on every fixture, each h and placement (`the same
bits: true`, none false).

**Points past 10 %, of those judged** (on the lattice, then off it; walls 3 voxels across
or more):

| Fixture | h | A | B | C | B+C |
| :--- | ---: | :---: | :---: | :---: | :---: |
| Slabs, four angles | 1 to 0.25 | up to 7 of 7 | 0 but slab0's 7 of 7 at h 1 and 0.5, its middle short | up to 5 of 7, on slab22 | 0 |
| Tube | 1 | 8, 5 of 12 | 0, 0 | 8, 2 | 0, 0 |
| Tube | 0.5 | 4, 6 | 4, 4 | 4, 4 | 4, 2 |
| Tube | 0.25 | 4, 4 | 4, 2 | 4, 2 | 4, 2 |
| Junction | 1 to 0.25 | up to 18 of 20 | 0 | up to 9 of 20 | 0 |
| Casing | 0.5 | 20, 18 of 20 | 3, 3 | 18, 18 | 3, 2 |
| Casing | 0.25 | 13, 9 | 1, 0 | 13, 9 | 1, 0 |

- **B+C** holds every slab and the junction at every h, its middle exact on the slabs
  (`0.0000e0`), and the junction's disc read at most +2.4993e-2 over its thickness: no
  thick part read into the thin wall at 3 from it. It fails the tube at h 0.5 and 0.25 and
  the casing at h 0.5 and at h 0.25 on the lattice: at the tube's points along the
  lattice's axes (0°, 90°, 180°, 270°), a voxel at a face is read −9.1669e-1 at h 0.25 on
  the lattice while the middle is within +1.9855e-3; on the casing, at 180° (along −x),
  flats 5 and 17, a voxel across is read −9.4730e-1 at h 0.25 on the lattice.
- **B** alone leaves a slab along the lattice short at its middle by the medial voxel's
  offset, −3.3333e-1 at h 1 and −1.6667e-1 at h 0.5 on slab0, and fails the tube and the
  casing where B+C does.
- **C** alone leaves the voxels at a face uncovered across the lattice (slab22, the
  junction off the lattice), as A does, its corrected balls short of reaching them
  sideways.
- **C over-reads M1's walls**: at the medial ball nearest each point, twice C's radius is
  off by 2.8123e-2 on the casing at h 0.25 on the lattice where twice the depth is off by
  1.1180e-2, and the middle by up to +3.5817e-2 (A's +3.0939e-3); on the impeller at h 1,
  B+C reads up to +2.3147e-1. On the slabs, the tube and the junction twice C's radius is
  within 3.9692e-2 from h 1 and within 8.3776e-3 from h 0.5.
- **thin_walls's depth**, at the medial ball nearest each point: twice it is short by up to
  3.3333e-1 on slab0 at h 1, 1.6667e-1 at h 0.5 and 8.3333e-2 at h 0.25, a third, a sixth
  and a twelfth of the wall: half a voxel each side. Twice C's radius there is exact.
- **The cost**: C's correction took 10.2 s and 10.3 s of CPU on the casing at h 0.25 beside
  the depths' 54.9 s and 57.0 s, and 7.1 s on the impeller at h 0.5 beside 439.8 s;
  stamping, 0.1 s at most for any candidate. The whole impeller run took 178.79 s real and
  1188.86 s user; its largest resident memory 95010816 bytes, the casing's 687144960.

**Where B+C fails**, only along the lattice's axes: the tube's points at 0°, 90°, 180° and
270°, the casing's at 180°. In a dry run before the one recorded, the tube at h 0.5 on the
lattice had no medial voxel within half a voxel of the line at 0°, the ring of deepest
voxels broken where it runs along a lattice axis, the nearest ball about 1.5 aside. That is
read from that run's debugging output, not printed in `OUTPUT.txt`: **unverified**, and
the failures it would leave unexplained are not counted.

**What the rule chose**: nothing. No candidate holds every judged fixture: B+C fails the
tube at h 0.5 and 0.25 and the casing at h 0.5 and 0.25; B fails slab0 besides; A and C fail
most. By rule 3 the finding goes to the owner. The impeller is judged at no h measured, its
blades 1.21 and 2.42 voxels across.

**The owner's decision** (2026-12-17): a spike more, Q43b (ROADMAP.md §3), from B+C: the
cause along the lattice's axes and C's over-reading of M1's walls measured first, then a
medial set taken otherwise weighed with it.

## What it did not measure

- Why B+C leaves voxels along the lattice's axes uncovered, measured rather than read from
  a dry run's debugging output; and a remedy for it (a medial set taken otherwise than as
  the 26 neighbours' maxima, a margin wider than a voxel), none tried.
- Why C over-reads M1's walls and not the fixtures.
- Its candidates in `thin_walls` itself: its depth and C's radius are set against the
  reference here, at the ball nearest each point, not as `thin_walls` reports them.
- The impeller at h 0.25.
