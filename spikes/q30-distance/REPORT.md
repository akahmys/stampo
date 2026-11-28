# Where φ is no distance, and the mesh's distance in its place

Q30 (ROADMAP.md §3), run 2026-11-28 against stampino at the commit `OUTPUT.txt` names, its
plan approved by the owner in the session. From outside the repository it takes
parry3d-f64 0.31.1 (the Apache License, its manifest's licence and its 69 crates' checked before
anything of it was read), for comparison alone. Every figure below is in `OUTPUT.txt`, one
run of:

```bash
sh spikes/q30-distance/run.sh >> spikes/q30-distance/OUTPUT.txt 2>&1
```

## The question

Where operands meet, φ is no distance: a union's inside, max(a, b) of a difference's
outside. Which paths take it for one, and how is a distance found there?

The paths, found by a search for what makes a value and for what takes it
(`git grep` over `crates/*/src/*.rs` at `d8e8808`): `offset.rs`'s `offset`, `opening` and
`closing`, φ − r within the band; `shell.rs`'s `hollow`, the solid's φ for its outer layer
and outside; `thickness.rs`'s `thin_walls`, the depth −φ; and blends, which take their
operands' φ for distances in `csg.rs` and `point.rs`. Blends are not measured (the owner,
2026-11-28): their operands' φ is taken while the graph is evaluated, where no mesh is.

## The modes and the rule, set before measuring

- **0**: `HEAD`.
- **1**: on each path, the distance to the zero set's `surface_nets` mesh, signed by φ, in
  place of φ within the band as past it (`Nearest`, ADR-0032's filling).
- **2**: φ where it lies within ADR-0032's bound of that distance, Q3's error of the mesh's
  distance near the surface, in voxels (`copy.patch`'s `MESH_ERROR`), the distance elsewhere.

Each path's counts are its own, so that each mode is measured on each path apart.

The bed is Q29b's, its references as Q29b mended them: eight fixtures at ten placements and
their voxels. Each path's output is set against R, the same solid with no meeting faces,
under the same mode, as voxels whose sign differs; and where R is one box (`stack`, `ring`,
`row`, `coplanar`), against the box's exact distance at every leaf voxel's centre within the
band less a voxel, as the largest error in voxels and the count past that bound.

**The rule**: a mode is taken for a path if it leaves no sign differing from R on any
fixture at any placement, but those traced to the reference's error, and its error against
the exact distance is within that bound (ADR-0032's on the mesh's distance near the
surface). Its time on M1's impeller at 1 is reported; its cost is the owner's to weigh.

## What it found

**`Nearest` against parry3d-f64.** On every fixture's mesh at h 0.25 the largest difference
is 6.966649479522857e-15 (`m3`, 936320 points), elsewhere 5.551115123125783e-16 or less.
Points whose φ lies within the band yet whose distance to the mesh is past twice the band
are φ's failure itself: 64 on `stack`, the farthest 1.875 from the mesh, and 22388 on `m3`,
the farthest 6.625.

**Signs differing from R** (runs failing, voxels), at `HEAD` and under 1 and 2:

| Fixture, path | 0 | 1 | 2 |
| :--- | :--- | :--- | :--- |
| `m3` offset in | 122 runs, 470381 | 70 runs, 3080 | 120 runs, 13248 |
| `m3` opening | 131 runs, 48321 | 74 runs, 1279 | 126 runs, 7031 |
| `m3` shell sign | 76 runs, 18783 | 74 runs, 3312 | 75 runs, 3360 |
| `m3` closing | 0 runs, 0 | 50 runs, 402 | 0 runs, 0 |
| `m3` offset out | 0 runs, 0 | 44 runs, 448 | 0 runs, 0 |
| `stack` offset in | 30 runs, 6601 | 4 runs, 16 | 25 runs, 321 |
| `stack` opening | 30 runs, 2792 | 13 runs, 38 | 24 runs, 384 |
| `ring` offset in | 29 runs, 3561 | 6 runs, 16 | 25 runs, 314 |
| `ring` opening | 29 runs, 4120 | 16 runs, 71 | 24 runs, 454 |
| `boss` offset in | 30 runs, 2283 | 9 runs, 33 | 25 runs, 235 |
| `flush` offset out | 29 runs, 741 | 5 runs, 32 | 15 runs, 96 |
| `flush` closing | 25 runs, 578 | 7 runs, 32 | 20 runs, 84 |
| `row` thin walls fewer | 10 runs, 19 | 9 runs, 16 | 10 runs, 19 |

Over the control placements, faces off the lattice: offset in 336997 at `HEAD`, 1706 under
1, 10233 under 2; opening 32287, 1028, 5161; shell sign 1470 under all three. The seam's
middle is parted by the inward offset on `m3` in 123 runs at `HEAD`, none under 1, 2 under 2.

**Error against the exact distance**, the largest in voxels, `stack`:

| Path | 0 | 1 | 2 |
| :--- | :--- | :--- | :--- |
| offset in | 3.7994 | 0.7887 | 1.0000 |
| offset out | 1.3950 | 1.1547 | 1.1547 |
| closing | 0.7887 | 1.5577 | 1.3333 |
| opening | 2.2088 | 1.3497 | 1.3214 |

`ring`'s are alike (offset in 3.7994, 0.7887, 1.0000); `coplanar`'s outward offset is
1.1547 under all three.

**Time**, M1's impeller at 1 evaluated, offset inwards and opened: 0.70 to 1.00 s real at
`HEAD` (47822047021 to 47836019130 instructions retired), 0.73 to 0.75 s under 1
(52363923008 to 52370381545), 0.73 s under 2. It is not the same work: the inward offset
has 290 leaves at `HEAD`, 286 under 1 and 289 under 2.

## What the rule chose

**No mode.** Under every mode, `HEAD` among them, the error against the exact distance
passes the bound: a single box's outward offset is off by 1.1547 under all three, the
mesh's distance past the band (`Band::Redistanced`, `HEAD`'s own) cutting its edges and
corners. ADR-0032's bound was measured on a cylinder, a union, a difference and two blades,
none with a box's edges; the rule's bound lies below the mesh's own error there. And mode 1,
which parts no seam, makes signs differ where `HEAD`'s did not: `m3`'s closing and outward
offset, 402 and 448.

Mode 1 moves the failure, not removes it: from where operands meet, by thousands of voxels
(`m3`'s inward offset 470381 to 3080), to the mesh's own error near edges, by hundreds.

## What it did not measure

- **R's own error.** R's path under each mode was set against the root's, not against the
  exact distance; part of the counts under 1 and 2 may be both sides' mesh error, which no
  trace here separates.
- **Blends** (the owner, 2026-11-28).
- **A mesh finer than the voxel**, or a reference other than `surface_nets`', which would
  part the mesh's error from φ's.
- The shell's paths but its grid's; Hermite data of a shell or an offset.
