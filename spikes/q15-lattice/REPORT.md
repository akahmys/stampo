# What a beam lattice of many struts costs, and how its struts are found at a point

Q15 (ROADMAP.md §3), run against stampo at the commit `OUTPUT.txt` names, `1d65a44`,
patched by `copy.patch`, which adds the hidden module `lattice_spike`; its plan approved
by the owner in the session (2026-12-20). It reads no code from outside the repository.
Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q15-lattice/run.sh >> spikes/q15-lattice/OUTPUT.txt 2>&1
```

## The question

M6's lattice node needs a field over many struts. Built today from existing nodes, a
strut a cylinder turned and moved, a cell their union and the lattice linear patterns of
cells, each strut is an instance with a grid of its own, joined into the rest: its cost
grows with the struts, each costing a grid, and a law of radius over the part cannot be
written. The spike measures a lattice's own field, every strut a capsule (a segment's
distance less a radius), their least taken and cut by a body by the larger, with its
struts found three ways.

## The modes, the fixtures and the rule, set before measuring

**The modes** (`copy.patch`), each rasterized as `raster::rasterize` does over the body's
leaves and tiles, every leaf-sized region classified by the field at its centre against
the band and the reach scaled by the declared Lipschitz constant, then cut by the body by
`csg::join`'s intersection:

- **A**: today's nodes (`baseline`), cylinders with flat ends, for cost alone.
- **B** (`All`): every strut of the cells meeting the body's box at every point, the
  reference for bits.
- **C** (`Region`): each leaf-sized region's struts, listed once from the cells the
  region's reach meets and kept within it of the region's centre.
- **D** (`Periodic`): at each point, the struts of the cells its reach meets.

A strut farther than the reach leaves a voxel's value at the band and a region's class
unchanged, so C and D should keep B's bits; the spike measures whether they do. A
fourth mode, C's lists cut short of the reach on purpose (`Narrowed`), is the break the
comparison must find.

**The fixtures** (`src/main.rs`), each a property the answer may depend on, cells of 4 cut
by a box whose faces lie off the voxels' lattice:

| Fixture | Property |
| :--- | :--- |
| `sc` | struts along the axes, three a cell |
| `bcc` | struts across the axes, eight a cell |
| `oct` | twelve struts meeting at a node, 24 a cell |
| `bcc-off` | the lattice's origin off the voxels' lattice |
| `graded` | a radius linear in z over the body, a Lipschitz constant past 1 |
| `steep` | a radius changing over half a cell, a Lipschitz constant of 1.4000 |
| `sphere` | the body a sphere, its regions not a box |

The strut count is set by the cells (64, 729 and 8000, each ten times the one before or
more), r/h by h (h 0.4 to 0.05 for a radius of 0.4).

**The rule**:

1. C and D keep B's bits, its topology and every value, on every fixture at h 0.2 and
   0.1; B lies within half an f32 ulp of the band of a reference worked out apart in
   `src/main.rs` (its own struts, each strut's distance by its ends and the cross product,
   clamped), at every lattice voxel.
2. Between two sizes ten times apart or more, a mode's CPU, user and system, per leaf voxel
   at the larger lies within twice that at the smaller, its memory under 4 GB.
3. Of the modes passing both, the least CPU per leaf voxel at the largest size; within
   twice, D, which keeps no list.

## Findings

Each timed run started on a quiet machine, by its `timed:` line, at a load of 2.07 to
2.48 over one minute; the release profile.

**Bits.** C and D keep B's topology and every value on all seven fixtures at h 0.2 and
0.1, 28 comparisons. B lies within half an f32 ulp of the band of the reference at every
lattice voxel, its largest difference 2.964e-8 (`graded`, h 0.2). The break is found on
twelve of the fourteen: at h 0.2 `bcc` differs at 3264 of 175616 values and `sc` loses
leaves (335 / 275); at h 0.1 every fixture but `steep` loses leaves. It is not found on
`steep`, at either h: its reach is wider by its Lipschitz constant, and the cut leaves what
its values need. So the lists hold a margin there that a constant radius does not.

**Growth** (`bcc`, h 0.2; CPU per leaf voxel, by the `cpu` line):

| Mode | Cells | Leaves | CPU | per leaf voxel | Memory |
| :--- | ---: | ---: | ---: | ---: | ---: |
| A | 64 | 1728 | 0.775 s | 0.8764 µs | 56295424 B |
| A | 729 | 13824 | 7.474 s | 1.0560 µs | 638943232 B |
| A | 4096 | 74088 | 41.460 s | 1.0930 µs | 3330457600 B |
| B | 8 | 343 | 0.454 s | 2.5872 µs | 7536640 B |
| B | 125 | 2744 | 9.711 s | 6.9121 µs | 28082176 B |
| C | 64 | 1728 | 0.059 s | 0.0672 µs | 23461888 B |
| C | 729 | 13824 | 0.372 s | 0.0526 µs | 149995520 B |
| C | 8000 | 140608 | 3.297 s | 0.0458 µs | 1424015360 B |
| D | 64 | 1728 | 1.522 s | 1.7201 µs | 20119552 B |
| D | 729 | 13824 | 10.557 s | 1.4915 µs | 116244480 B |
| D | 8000 | 140608 | 96.614 s | 1.3420 µs | 1080737792 B |

B's CPU per leaf voxel at 125 cells is more than twice that at 8 (6.9121 against 2.5872
µs): it grows with the struts and fails rule 2. C and D fall as the lattice grows, each
under 4 GB. A's CPU per leaf voxel stays within twice too, but at thirteen to twenty times C's at the same cells, and it
costs a grid an instance: 3330457600 B for 4096 cells, its 32768 struts, more than twice
C's 1424015360 B for 8000 cells and 64000 struts, and 23.24 s of its 41.460 s of CPU in
the system (allocation). **Rule 3 takes C**: 0.0458 µs per leaf
voxel at 8000 cells against D's 1.3420, which recomputes at every point the cells C lists
once a region.

**r/h** (`bcc`, 64 cells): C's CPU per leaf voxel is 0.3213 µs at h 0.4, 0.0672 at 0.2,
0.0405 at 0.1 and 0.0307 at 0.05; its struts tested a voxel, 57.5, 11.7, 3.5 and 2.0. D's
is 3.4264, 1.7201, 1.0955 and 0.7355 µs. The lattice's leaves are every body region at h 0.4
and 0.2, 8960 of 10640 at 0.1 and 33280 of 64000 at 0.05: at coarse voxels a lattice fills
its body's band, and its cost follows the body's volume, not its struts.

**Every fixture, crossings bisected** (729 cells, h 0.2; each edge between neighbouring
voxel centres in a leaf where the sign changes, bisected 52 times on the mode's field, as
Hermite data's crossings would be, not through the product's Hermite data):

| Fixture | Struts tested a voxel (C) | Crossings | C: crossings, total | D: crossings, total |
| :--- | ---: | ---: | ---: | ---: |
| `sc` | 4.9 | 753600 | 0.145 s, 0.225 s | 2.590 s, 3.041 s |
| `bcc` | 11.3 | 1339509 | 0.295 s, 0.379 s | 11.455 s, 12.646 s |
| `oct` | 30.5 | 2588670 | 1.043 s, 1.181 s | 67.683 s, 71.587 s |
| `bcc-off` | 11.3 | 1440209 | 0.317 s, 0.401 s | 12.037 s, 13.403 s |
| `graded` | 19.6 | 1518955 | 0.461 s, 0.563 s | 12.565 s, 13.820 s |
| `steep` | 32.6 | 1248789 | 0.572 s, 0.699 s | 14.569 s, 16.529 s |
| `sphere` | 11.3 | 744741 | 0.164 s, 2.126 s | 5.774 s, 8.362 s |

With crossings asked, they take most of C's time; `oct`, twelve struts at a node, the
most, 11.060 s of CPU. `sphere`'s body takes 1.921 s of C's 2.126 s, the sphere's own cost
(ROADMAP.md §1). The largest slope between neighbouring voxels within the band lies under
the declared constant on every fixture: 1.2165 against 1.4000 on `steep`, 0.8333 against
1.0168 on `graded`.

**The first run** (`OUTPUT-1.txt`) stopped at `sc`, h 0.1, D: a voxel at a cell's centre
had no strut within its reach, the least of none infinite, which the product refuses
(`NotFinite`). It led the patch to value a point with no strut within its reach at the
reach (`Lattice::at`'s `far`), at or past the band and the classifying limit, as a strut
left out leaves it; C's lists can be empty alike. Its checks before the stop agree with
`OUTPUT.txt`'s.

## What it did not measure

- The product's Hermite data on a lattice (its normals, its QEF mesh), a lattice's sources,
  and how a lattice node's regions count against the budget: here they are the body's.
- A lattice placed by a transform, a radius by any law but linear in z, joints other than
  a capsule's round end, struts thinner than h 0.4 for a radius of 0.4.
- The memory C's lists take apart from the grids, and sizes past 8000 cells.
- A meshed lattice's quality (surface nets, Dual Contouring), and whether A's cylinders
  would match a lattice's capsules.
