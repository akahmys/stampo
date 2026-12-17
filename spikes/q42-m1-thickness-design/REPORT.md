# M1's parts' wall thickness field against their design

Q42 (ROADMAP.md §3), run against stampo at the commit `OUTPUT.txt` names, 429be47, the
field Q43b's D′ made (ADR-0025); its plan approved by the owner in the session
(2026-12-17), its run again on that field approved with the rule unchanged (2026-12-18).
It reads no code from outside the repository. Every figure below is in `OUTPUT.txt`, one
run of:

```bash
sh spikes/q42-m1-thickness-design/run.sh >> spikes/q42-m1-thickness-design/OUTPUT.txt 2>&1
```

## The question

M5's acceptance sets the thickness field against M1's design (ROADMAP.md §2).
`thickness_field` gives every inside voxel the diameter of the largest medial ball covering
it (ARCHITECTURE.md §5.1, ADR-0025, ADR-0045). Against the thickness M1's design gives its
walls, at which voxel does the field meet it, across a wall as well as at its middle, and
can a test take it within TESTING.md §4's 80 s of CPU?

## The design and the rule, set before measuring

**The design's thickness**, at points on walls' middles, taken two ways (`src/main.rs`):

- **Closed form**, from M1's template: the casing's walls lie between two regular 24-gons
  about one centre, circumradii s and s + 3, 3·cos(π/24) thick across a flat; a blade is
  the template's law τ(t) thick, a quadratic Bézier in t through its three control values
  (`impeller` in `src/main.rs`), t = ln(r/12)/ln(38/12) at radius r.
- **The zero set**: from the point, along the wall's normal both ways, the part's pointwise
  field φ (`stampo::sensitivity`'s value) walked and bisected to its crossings; their
  distance apart.

The points: the casing's at five angles of its turn, 60° to 300°, on four flats each,
facing out, up, down and between, away from its ends and its slot; the impeller's on two
blades at half their height, at radii 14 to 34.

**The field's figures**: `thickness_field` at each voxel asked, the part on the lattice and
moved off it by under a tenth of a voxel along each axis (`OFF`, the tests' own); at each
point, its value at the voxel holding the point, and the least and largest over the inside
voxels holding the points of its normal between the crossings; each against the zero set's
thickness. The casing at h 1, 0.5 and 0.25; the impeller at h 1 and 0.5.

**The rule**:

1. The zero set's thickness is the reference where it and the closed form agree within
   10⁻³ of it at every point. Past that, the point's reading of the template is mended,
   not the reference.
2. For each part, the voxel a test takes is the coarsest measured at which, in both
   placements, every point's middle voxel and every inside voxel across its wall lie within
   10 % of the reference, and both placements' fields together take at most 80 s of CPU,
   by the process's own count around each (`getrusage`).

   This clause first counted the whole run, the design's taking with it. A run before the
   first one recorded showed the impeller's design taking about a minute, a cost a test,
   holding the figures, does not pay; the clause was changed to the fields' CPU then, the
   other clauses unchanged.
3. Where no voxel measured meets it, the finding goes to the owner, nothing chosen; where a
   wall's middle meets it and its voxels across do not, that is reported as the field's,
   for the owner to decide whether it is a defect.

## The first run, and the owner's decision

The first run, on the field before D′ (ef3e5f9, its output in the commit 8bf3f4d), chose
nothing: on both parts and at every voxel, inside voxels at a wall's face that no medial
ball covered read about nothing. The owner took it for a defect of the field (2026-12-17),
mended by Q43 and Q43b (ADR-0025); this run measures the mended field by the same program
and rule. None of the first run's figures is quoted here.

## Findings

Each field's run started on a quiet machine (`timed:` lines). Times are the program's own,
in the dev profile; a field's CPU by `getrusage` around it.

**The design**: the closed form and the zero set agree within 8.167038e-11 on the casing
and 4.891615e-10 on the impeller. Rule 1 takes the zero set's thickness: the casing's
walls 2.974335 across a flat, the blades 1.209564 at radius 14 to 2.007132 at 22.

**The field against it** (relative errors; on the lattice, then off it):

| Part | h | Voxels across the thinnest wall | Middle, worst | Across, from … to | Field's CPU, each placement |
| :--- | ---: | ---: | ---: | :--- | ---: |
| Casing | 1 | 2.97 | 1.3907e-1, 1.3291e-1 | +4.9917e-2 to +1.3907e-1, +5.3668e-2 to +1.3291e-1 | 1.9 s, 1.9 s |
| Casing | 0.5 | 5.95 | 6.7571e-2, 6.9554e-2 | +2.2186e-2 to +6.7571e-2, +2.6435e-2 to +6.9554e-2 | 10.4 s, 10.5 s |
| Casing | 0.25 | 11.90 | 3.5817e-2, 3.5229e-2 | +1.6742e-3 to +3.5817e-2, +4.6496e-4 to +3.5229e-2 | 70.1 s, 71.1 s |
| Impeller | 1 | 1.21 | 2.3147e-1, 2.5864e-1 | +1.1177e-2 to +2.3147e-1, +1.0892e-2 to +2.5864e-1 | 107.3 s, 111.0 s |
| Impeller | 0.5 | 2.42 | 1.9942e-1, 1.9683e-1 | +2.8926e-3 to +2.0408e-1, +2.9317e-3 to +2.0504e-1 | 437.3 s, 458.3 s |

- **No voxel reads short any more**: at every point, voxel and placement, the least inside
  voxel across a wall reads over the reference, by +4.6496e-4 at the least (the casing at
  h 0.25 off the lattice). The voxels at a face that the first run read about nothing are
  read the wall's thickness.
- **The casing** meets 10 % at h 0.5 and 0.25, across its walls as at their middles, in
  both placements: within 6.9554e-2 at h 0.5, within 3.5817e-2 at h 0.25. At h 1, three
  voxels across, it reads over by up to 1.3907e-1. Its fields at h 0.5 take 10.4 s and
  10.5 s of CPU; at h 0.25, 70.1 s and 71.1 s, past 80 s together.
- **The impeller** meets it at no voxel measured. At h 0.5 every point from radius 18 to 34
  lies within 10 % across its blade, within 6.8883e-2; at radius 14, where the blade is
  1.209564 thick, under two and a half voxels, both blades read over, up to +2.0504e-1
  across and +1.9942e-1 at the middle. At h 1 it is off by up to 2.5864e-1.

**The run's cost** (`timed.py`): the casing at h 0.25, both placements, 23.02 s real and
141.02 user, its largest resident memory 1087569920 bytes; the impeller at h 0.5, the
design's 56.8 s among it, 150.58 s real and 951.46 user, 95813632 bytes.

**What the rule chose**: for the casing, h 0.5, the coarsest voxel at which both placements
lie within 10 % at every point's middle and every inside voxel across, its fields taking
10.4 s and 10.5 s of CPU. For the impeller, nothing: no voxel measured meets it, and by
rule 3 the finding goes to the owner.

## What it did not measure

- The impeller at h 0.25: its field at h 0.5 took 437.3 s and 458.3 s of CPU, past rule 2's
  80 s at any voxel finer, so that no finer voxel could be taken (the plan, 2026-12-18).
- Why the impeller reads over at radius 14: the faces' angle there, which Q43b found makes
  D′'s correction read long where faces are not parallel, is read from Q43b, not measured
  here.
- Voxels away from the points' normals: the field is judged on the normals alone.
