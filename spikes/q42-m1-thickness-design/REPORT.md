# M1's parts' wall thickness field against their design

Q42 (ROADMAP.md §3), run against stampo at the commit `OUTPUT.txt` names, its plan approved
by the owner in the session (2026-12-17). It reads no code from outside the repository.
Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q42-m1-thickness-design/run.sh >> spikes/q42-m1-thickness-design/OUTPUT.txt 2>&1
```

## The question

M5's acceptance sets the thickness field against M1's design (ROADMAP.md §2).
`thickness_field` gives every inside voxel the diameter of the largest medial ball covering
it (ARCHITECTURE.md §5.1, ADR-0025, ADR-0045); no document bounds its error, and the tests
hold it at one point each, within one and a half to two voxels. Against the thickness M1's
design gives its walls, at which voxel does the field meet it, across a wall as well as at
its middle, and can a test take it within TESTING.md §4's 80 s of CPU?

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
   one recorded, on the casing and the impeller at h 1, showed the impeller's design taking
   about a minute, a cost a test, holding the figures, does not pay; the clause was changed
   to the fields' CPU then, the other clauses unchanged. That run's other figures are not
   quoted here.
3. Where no voxel measured meets it, the finding goes to the owner, nothing chosen; where a
   wall's middle meets it and its voxels across do not, that is reported as the field's,
   for the owner to decide whether it is a defect.

## Findings

Each run started on a quiet machine (`timed:` lines). Times are the program's own, in the
dev profile; a field's CPU by `getrusage` around it.

**The design**: the closed form and the zero set agree within 8.167038e-11 on the casing
and 4.891615e-10 on the impeller. Rule 1 takes the zero set's thickness: the casing's
walls 2.974335 across a flat, the blades 1.209564 to 2.007132 at the radii taken.

**The field against it** (relative errors; on the lattice, then off it):

| Part | h | Voxels across the thinnest wall | Middle, worst | Across, least | Field's CPU, each placement |
| :--- | ---: | ---: | ---: | ---: | ---: |
| Casing | 1 | 2.97 | 3.5430e-1, 3.2715e-1 | −9.7910e-1, −9.9367e-1 | 1.7 s, 1.8 s |
| Casing | 0.5 | 5.95 | 1.6792e-1, 1.5448e-1 | −9.9742e-1, −9.9052e-1 | 9.0 s, 9.2 s |
| Casing | 0.25 | 11.90 | 3.0939e-3, 2.9498e-3 | −9.9982e-1, −9.9843e-1 | 61.9 s, 62.3 s |
| Impeller | 1 | 1.21 | 5.7795e-1, 6.2485e-1 | −8.8597e-1, −8.7094e-1 | 107.6 s, 110.9 s |
| Impeller | 0.5 | 2.42 | 1.7390e-1, 1.9749e-1 | −9.8631e-1, −9.8842e-1 | 439.4 s, 461.8 s |

- **At a wall's middle** the field meets 10 % only on the casing at h 0.25, twelve voxels
  across its walls, within 3.0939e-3 there; at h 0.5, six across, it is off by up to
  1.6792e-1. Its two placements' fields there take 61.9 s and 62.3 s of CPU, past 80 s
  together. The impeller meets it at no voxel measured: at h 0.5, under two and a half
  voxels across its thinnest blade, it is off by up to 1.9749e-1.
- **Across a wall**, at every voxel and on both parts, some inside voxel reads nearly
  nothing: on the casing at h 0.25, a wall 2.974335 thick has a voxel read 0.0005
  (−9.9982e-1). These are voxels at the wall's surface that no medial ball covers, read at
  their own depth's double, as the field's definition gives where none covers
  (ARCHITECTURE.md §5.1). At h 0.25 it is so on 13 of the casing's 20 walls on the lattice
  and 9 off it, on the flats lying across the lattice (2, 5, 17) more than on the one near
  its axis (0): a medial voxel lies off the wall's middle by up to half a voxel, its ball
  short of one face by twice that, and on a wall lying across the lattice no other medial
  ball reaches that face's voxels.

**What the rule chose**: nothing. No voxel measured meets rule 2 on either part, the
voxels across failing it at every voxel; by rule 3, the casing's middle meets it at h 0.25
and its voxels across do not, which is reported as the field's, for the owner to decide
whether it is a defect.

**The owner's decision** (2026-12-17): a defect of the field, mended before M5's acceptance
takes the field. How is Q43's (ROADMAP.md §3), measured by a spike of its own; Q42 is
measured again on the field Q43 chooses, and the two are recorded together in ADR-0025,
the field's ADR, rewritten.

## What it did not measure

- The impeller at h 0.25: its field at h 0.5 took 439.4 s of CPU.
- Which voxels fall short in all, beyond the points' normals; how far from the surface
  they lie, measured rather than read from the definition.
- A remedy: none was tried.
