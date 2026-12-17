# Why B+C leaves a wall's faces uncovered along the lattice's axes, and a medial set taken otherwise

Q43b (ROADMAP.md §3), run against stampo at the commit `OUTPUT.txt` names, patched by
`copy.patch` (Q43's patch and Q43b's stages), its plan approved by the owner in the
session (2026-12-17). It reads no code from outside the repository. Every figure below is
in `OUTPUT.txt`, one run of:

```bash
sh spikes/q43b-thickness-medial/run.sh >> spikes/q43b-thickness-medial/OUTPUT.txt 2>&1
```

## The question

Q43 (`spikes/q43-thickness-cover`) found no candidate meeting its rule. Its best, B+C,
left voxels at a face uncovered on the tube and M1's casing at the points along the
lattice's axes, and its correction C read M1's walls thicker than their depth did. The
owner chose a spike more from B+C (2026-12-17): the two causes measured first, then a
medial set taken otherwise weighed with it.

## The causes measured, and the candidates and the rule, set before measuring

**The causes**, reported and not judged:

1. **The cover along the lattice's axes**: at each inside voxel across a judged point's
   wall read past 10 %, how far the nearest ball of the candidate whose 2r lies within
   10 % of the reference falls short of reaching it, |p − c| − (r + h); and at each point,
   how many of its normal's voxels are medial (the 26 neighbours' deepest) and the
   distance from its normal between its faces to the nearest medial voxel. A voxel read
   short at a point whose normal holds a medial voxel is one a break of the medial set
   does not explain, and is counted.
2. **C's reading of M1's walls**: at the 26 neighbours' ball nearest each point, twice its
   depth and twice C's radius against the reference, and the angle ∠(n, −n′) of the
   neighbour m′ that set C's radius: whether its nearest point lies on the face across
   (near 0°) or on another face.

**The candidates**, each from one depth grid, every ball covering within its radius and a
voxel, |p − c| ≤ r + h, its value 2r (`copy.patch`, `src/main.rs`):

- **B+C**: Q43's, the base: the 26 neighbours' deepest voxels, each corrected across the
  medial surface as Q43's C (n = (m − q(m))/d, over the inside neighbours with n · n′ < 0,
  r* = max(d, (d + d′ + (m′ − m) · n)/2), the centre moved to m + (r* − d) n).
- **D**: the medial set widened: the 26 neighbours' deepest voxels and every inside voxel
  with an inside neighbour whose nearest point lies on the other side (n · n′ < 0), each
  corrected as C.
- **D′**: as D, its set and its correction over n · n′ < −0.5 only, the faces within 60° of
  facing each other: against cause 2 being the correction taking another face.

**The fixtures**, Q43's: slabs 3 thick at four angles to the lattice, a tube 3 thick, a
disc 3 thick on a hub 12 thick (the junction), M1's casing and impeller against Q42's
zero sets; at h 2, 1, 0.5 and 0.25, M1's at Q42's h, each on the lattice and moved off it.
The measure, Q43's: at each point, the value at the voxel holding it (the middle), and
the least and largest over the inside voxels its normal crosses between its faces
(across), against the reference.

**The rule**, Q43's:

1. The reference is the closed form on the fixtures and the zero set on M1's parts.
2. A candidate is taken where, on every fixture and M1's part whose thinnest wall is 3
   voxels across or more, in both placements, every judged point's middle and every inside
   voxel across its wall lie within 10 % of the reference. Of those taken, the fewest
   changes: B+C, then D, then D′.
3. Where none is taken, the finding goes to the owner, nothing chosen. Walls under 3 voxels
   across, the impeller's blades, are reported, not judged.

**Measured beside it**: each stage's CPU, by the process's own count (`getrusage`), and
each set's count of balls; and for `thin_walls`, which reads a medial voxel's depth, at
the ball nearest each point, twice its depth and twice each candidate's radius against
the reference, compared only.

## Findings

Each run started at a load of about 2 (`timed:` lines); figures in the dev profile. The 26
neighbours' balls, stamped as the field stamps them, are `thickness_field`'s field bit for
bit on every fixture, each h and placement (`the same bits: true`, none false), and B+C's
figures are Q43's.

**Points past 10 %, of those judged** (on the lattice, then off it; walls 3 voxels across
or more: the fixtures at h 1, 0.5 and 0.25, the casing at h 0.5 and 0.25):

| Fixture | h | B+C | D | D′ |
| :--- | ---: | :---: | :---: | :---: |
| Slabs, four angles | 1 to 0.25 | 0 | 0 | 0 |
| Tube | 1 | 0, 0 | 0, 0 | 0, 0 |
| Tube | 0.5 | 4, 2 | 0, 0 | 0, 0 |
| Tube | 0.25 | 4, 2 | 0, 0 | 0, 0 |
| Junction | 1 | 0, 0 | 6, 7 | 0, 0 |
| Junction | 0.5 | 0, 0 | 1, 2 | 0, 0 |
| Junction | 0.25 | 0, 0 | 0, 0 | 0, 0 |
| Casing | 0.5 | 3, 2 | 0, 0 | 0, 0 |
| Casing | 0.25 | 1, 0 | 0, 0 | 0, 0 |

**Cause 1, B+C's cover along the lattice's axes: a break in the medial set.** Every voxel
B+C reads short lies at a point whose normal's voxels hold no 26 neighbours' medial voxel:
20 and 10 voxels on the tube at h 0.5, 20 and 6 at h 0.25, 14 and 13 on the casing at
h 0.5, 1 at h 0.25 on the lattice, each `0 of them` at a point whose normal holds one. None
is left unexplained. The break is where the wall runs along a lattice axis: on the tube at
h 0.25 on the lattice the nearest medial voxel lies 6.5192 voxels from the normal at 0° and
90°, and 0.8102 at 30°; on the casing at 180°, 3.5165 voxels at flat 5 and 4.1812 at flat
17. Why the maxima leave the axis is read from the geometry, not measured: along an axis no
voxel centre lies on the wall's middle, and one beside it may have a deeper neighbour
aside. Widened by the voxels whose neighbour lies across, the set holds the middle: D′'s nearest
voxel lies 0.7071 voxels from the tube's normal at 0° and 0.6256 from the casing's at 180°
flat 5. A margin of a voxel does not reach a ball that far off: B+C's nearest ball within
10 % falls short of the casing's voxel read −9.4730e-1 by +0.3796 voxels.

**Cause 2, C's reading of M1's walls: faces not parallel, not another face.** At the 26
neighbours' ball nearest each point, twice C's radius lies over the reference by more than
twice the depth lies off it at 7 and 8 of the casing's points at h 1, 7 and 7 at h 0.5, 3
and 3 at h 0.25, at none set by a neighbour past 60°: the widest angle ∠(n, −n′) is
15.31°, 15.03° and 15.01°, the casing's flats meeting at 15°. A neighbour's nearest point
lies on the face across, on its next flat, and the correction, taking the faces as
parallel, reads long. On the slabs and the junction, whose faces are parallel, the widest
is 0.02° (the junction at h 0.25); on the tube, its normals turning about its axis, 11.52°
at h 1 off the lattice; on the impeller 11.07°. The guess before measuring,
another face taken across a corner, is not C's cause; it is D's: on the junction D reads
the thin disc +3.1103e-1 at h 1 on the lattice from a ball whose radius a neighbour at
66.36° set, beside the hub, and +1.2538e-1 at h 0.5 off it from one at 89.91°, beside
the disc's rim. D′'s bound leaves those out.

**What D′ reads**: within 3.9692e-2 on the tube, 9.7184e-2 at most on the junction (h 1
off the lattice, near the bound), 6.9554e-2 on the casing at h 0.5 and 3.5817e-2 at h
0.25, every voxel across over the reference rather than under it; the slabs exact but for
7.9473e-8. At h 2, 1.5 voxels across, not judged, it fails as B+C does on the oblique slab
on the lattice (7 of 7) and the junction on it (20 of 20).

**thin_walls's depth**, at the ball nearest each point: twice the depth is off by up to
3.3333e-1 on slab0 at h 1, twice D′'s radius by 0.0000e0; on the casing at h 0.25 on the
lattice, 1.1180e-2, C's 2.8123e-2, D′'s 8.1953e-4.

**The cost**: D′'s set holds 605963 balls on the casing at h 0.25 on the lattice, against
13586 of the 26 neighbours'. There the depths took 54.9 s of CPU, the normals 35.4 s, D′'s
set 9.8 s, its correction 2.5 s and its stamping 1.2 s, against C's correction's 10.2 s;
on the impeller at h 0.5 the depths 445.4 s and the normals 1.5 s. The casing's run took
67.58 s real and 320.83 s user, its largest resident memory 1629339648 bytes, the normals
held for every inside voxel; the impeller's 182.45 s real and 1215.03 s user, 136871936
bytes.

**What the rule chose**: D′. B+C fails the tube at h 0.5 and 0.25 and the casing at h 0.5
and 0.25; D fails the junction at h 1 and 0.5; D′ holds every judged fixture and the casing
in both placements. The impeller is judged at no h measured, its blades 1.21 and 2.42
voxels across.

**Dry runs**: before the run recorded, after the rule was set, the program ran on the tube
and the casing at h 0.5; none of their figures is quoted.

## What it did not measure

- D′ in `thickness_field` itself, through the product's path: its normals held for every
  inside voxel, as here, or found otherwise, and the memory that takes.
- D′ in `thin_walls`: its radius is set against the reference here, at the ball nearest
  each point, not as `thin_walls` reports a wall.
- The over-reading at faces meeting at a small angle, the casing's 15°: D′ keeps it, under
  the bound at the h measured; a correction for faces not parallel, none tried.
- The impeller at h 0.25, and any part whose walls run under 3 voxels across.
