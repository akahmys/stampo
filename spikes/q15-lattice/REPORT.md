# What a beam lattice of many struts costs, and how its struts are found at a point

Q15 (ROADMAP.md §3), run against stampo at the commit `OUTPUT.txt` names, `1d65a44`,
patched by `copy.patch`, which adds the hidden module `lattice_spike`; its plan approved
by the owner in the session (2026-12-20), and extended by the owner's word the same day by
a point query's field and the lists' memory. It reads no code from outside the repository.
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
  region's reach meets and kept within it of the region's centre, the reach the band and
  the farthest voxel centre, 3.5√3 voxels, scaled by the Lipschitz constant, and the
  largest radius.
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

## Added after the first report, by the owner's word

The owner asked what concerns C leaves; two were measured (2026-12-20):

- **A point query** (a face's name, a sensitivity, any field at a point off the voxel
  centres) takes the list of the region holding the point. A point at a region's corner
  lies 4√3 voxels from its centre, past the 3.5√3 C's reach allows for, so a strut it
  needs may be left out. Measured at 100000 points of a Halton sequence over the body's
  box grown by a cell, and at as many moved to their regions' corners (`points`,
  `corners`), each field unclamped against B's. A fifth mode answers it:
  **C′** (`Cube`), C's lists kept within the reach of the region's whole cube, 4√3 voxels.
  C′ is chosen after measuring, from the cause read; its rule is C's.
- **The lists' memory** apart from the grids' leaf values (the `bytes` lines).

## Findings

Each timed run started on a quiet machine, by its `timed:` line, at a load of 1.56 to
2.49 over one minute; the release profile.

**Bits.** C, D and C′ keep B's topology and every value on all seven fixtures at h 0.2
and 0.1, 42 comparisons. B lies within half an f32 ulp of the band of the reference at
every lattice voxel, its largest difference 2.964e-8 (`graded`, h 0.2). The break is
found on twelve of the fourteen: at h 0.2 `bcc` differs at 3264 of 175616 values and `sc`
loses leaves (335 / 275); at h 0.1 every fixture but `steep` loses leaves. It is not found
on `steep`, at either h: its reach is wider by its Lipschitz constant, and the cut leaves
what its values need. So the lists hold a margin there that a constant radius does not.

**Growth** (`bcc`, h 0.2; CPU per leaf voxel by the `cpu` line, memory the largest
resident):

| Mode | Cells | CPU | per leaf voxel | Lists | Memory |
| :--- | ---: | ---: | ---: | ---: | ---: |
| A | 64 | 0.783 s | 0.8855 µs | | 56868864 B |
| A | 729 | 7.537 s | 1.0649 µs | | 637861888 B |
| A | 4096 | 41.727 s | 1.1000 µs | | 3321364480 B |
| B | 8 | 0.454 s | 2.5833 µs | | 7569408 B |
| B | 125 | 9.788 s | 6.9669 µs | | 28147712 B |
| C | 64 | 0.059 s | 0.0667 µs | 1010304 B | 20480000 B |
| C | 729 | 0.369 s | 0.0522 µs | 7855392 B | 123813888 B |
| C | 8000 | 3.276 s | 0.0455 µs | 80264832 B | 1165131776 B |
| C′ | 64 | 0.108 s | 0.1225 µs | 1369728 B | 21397504 B |
| C′ | 729 | 0.440 s | 0.0621 µs | 11033472 B | 129974272 B |
| C′ | 8000 | 3.938 s | 0.0547 µs | 112106112 B | 1228980224 B |
| D | 64 | 1.605 s | 1.8145 µs | | 20004864 B |
| D | 729 | 12.064 s | 1.7045 µs | | 116195328 B |
| D | 8000 | 116.650 s | 1.6203 µs | | 1080754176 B |

B's CPU per leaf voxel at 125 cells is more than twice that at 8 (6.9669 against 2.5833
µs): it grows with the struts and fails rule 2. C, C′ and D stay within twice, each under
4 GB. A stays within twice too, at thirteen to twenty times C's at the same cells, and it
costs a grid an instance: 3321364480 B for 4096 cells, its 32768 struts, more than twice
C's 1165131776 B for 8000 cells and 64000 struts. **Rule 3 takes C**: 0.0455 µs per leaf
voxel at 8000 cells against D's 1.6203, which recomputes at every point the cells C lists
once a region. C′ costs 0.0547, its struts tested a voxel 16.1 against C's 11.4.

At 8000 cells the leaf values take 61472768 B for the body and 287965184 B each for the
lattice and the cut; C's lists 80264832 B and C′'s 112106112 B, a part of the 1165131776 B
and 1228980224 B resident.

**A point query** (64 cells; points within the band of B's value, those of them differing
from B by bits, at random points then at corners):

| Fixture | h | C, random | C, corners | C′, random | C′, corners |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `bcc` | 0.1 | 12 of 44924 | 5049 of 53554 | 0 of 44924 | 0 of 53554 |
| `bcc-off` | 0.1 | 1 of 44922 | 2842 of 53554 | 0 of 44922 | 0 of 53554 |
| `sphere` | 0.1 | 12 of 44924 | 5049 of 53554 | 0 of 44924 | 0 of 53554 |

Every other fixture and h has none differing within the band by C or C′ (`OUTPUT.txt`'s
`points` lines; `sphere`'s points ignore the body, its lattice `bcc`'s). C′ keeps B's bits
within the band at every point of the 28 runs; no point by C or C′ takes the other
sign from B's. Past the band, both may differ from B: the lists hold what the band needs,
and a point with no strut in reach is valued at the reach. At `sc`, h 0.1, 26105 of 39845
points beyond the classifying limit differ by C′, the largest 1.073e0, and 16705 are
valued below B's, by the reach. A point query is exact within the band alone, by C′.

**r/h** (`bcc`, 64 cells): C's CPU per leaf voxel is 0.1907 µs at h 0.4, 0.0667 at 0.2,
0.0392 at 0.1 and 0.0310 at 0.05; its struts tested a voxel, 57.5, 11.7, 3.5 and 2.0. D's is
3.7087, 1.8145, 1.1169 and 0.7016 µs. The lattice's leaves are every body region at h 0.4
and 0.2, 8960 of 10640 at 0.1 and 33280 of 64000 at 0.05: at coarse voxels a lattice
fills its body's band, and its cost follows the body's volume, not its struts.

**Every fixture, crossings bisected** (729 cells, h 0.2; each edge between neighbouring
voxel centres in a leaf where the sign changes, bisected 52 times on the mode's field, as
Hermite data's crossings would be, not through the product's Hermite data):

| Fixture | Crossings | C: crossings, total | C′: crossings, total | D: CPU |
| :--- | ---: | ---: | ---: | ---: |
| `sc` | 753600 | 0.144 s, 0.205 s | 0.144 s, 0.221 s | 26.625 s |
| `bcc` | 1339509 | 0.294 s, 0.379 s | 0.332 s, 0.421 s | 128.346 s |
| `oct` | 2588670 | 1.047 s, 1.187 s | 1.183 s, 1.328 s | 820.862 s |
| `bcc-off` | 1440209 | 0.317 s, 0.422 s | 0.352 s, 0.459 s | 134.095 s |
| `graded` | 1518955 | 0.460 s, 0.581 s | 0.479 s, 0.579 s | 160.476 s |
| `steep` | 1248789 | 0.572 s, 0.696 s | 0.679 s, 0.814 s | 178.037 s |
| `sphere` | 744741 | 0.164 s, 2.166 s | 0.181 s, 2.147 s | 78.099 s |

With crossings asked, they take most of C's time; `oct`, twelve struts at a node, the
most, 11.052 s of CPU by C and 12.432 s by C′. `sphere`'s body takes most of its total,
the sphere's own cost (ROADMAP.md §1). The largest slope between neighbouring voxels
within the band lies under the declared constant on every fixture: 1.2165 against 1.4000
on `steep`, 0.8333 against 1.0168 on `graded`.

**Earlier runs.** The first (`OUTPUT-1.txt`) stopped at `sc`, h 0.1, D: a voxel at a
cell's centre had no strut within its reach, the least of none infinite, which the
product refuses (`NotFinite`). It led the patch to value a point with no strut within its
reach at the reach (`Lattice::at`'s `far`), at or past the band and the classifying limit,
as a strut left out leaves it; C's lists can be empty alike. The second (`OUTPUT-2.txt`)
is the first report's, before C′, the point queries and the lists' memory were added; its
figures agree with these within the runs' spread. A third, with C′ and the point queries,
was run again whole, its B having started at the load's limit, which `reports.py` refuses;
nothing in it changed the patch, the fixtures or the rule, and it is not kept.

## What it did not measure

- The product's Hermite data on a lattice (its normals, its QEF mesh), a lattice's sources,
  and how a lattice node's regions count against the budget: here they are the body's.
- A list's reach narrowed by the radius near the region rather than the largest; the
  margin `steep`'s break shows unspent is not measured.
- A lattice placed by a transform, a radius by any law but linear in z, joints other than
  a capsule's round end, struts thinner than h 0.4 for a radius of 0.4.
- Sizes past 8000 cells, and a point query at more than 64 cells.
- A meshed lattice's quality (surface nets, Dual Contouring), and whether A's cylinders
  would match a lattice's capsules.
