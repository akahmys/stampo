# stampo's grid operations against pentola's

Q39 (ROADMAP.md §3), run against stampo at `0a46f6c` and brodo v3.0.0 (`6816626`, its
licence on `deny.toml`'s allow-list), its plan approved by the owner in the session
(2026-12-23). Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q39-pentola/run.sh >> spikes/q39-pentola/OUTPUT.txt 2>&1
```

Four earlier runs are kept. `OUTPUT-1.txt` timed voids on a solid holding none; they are now
timed on one hollowed. `OUTPUT-2.txt` ran two of stampo's suites at once, and one test of
stampo's own code failed, `reading_is_refused_before_or_without_opencascade`: both suites
write one file in the tests' scratch directory. Repeated apart from `run.sh`, it failed in
none of 200 runs alone and in 11 of 400 run two at once; the suites now run one after the
other. `OUTPUT-3.txt` is the run this report was first written from (`596b5a7`): it set
stampo's mass against pentola's integral over a mesh alone, missing that pentola, given no
Hermite data, sums voxels' shares as stampo does, and concluded that mass stays in stampo.
The owner's question brought it out; that comparison is added, and the conclusion corrected.
`OUTPUT-4.txt` added it while holding stampo's SDF beside pentola's copy, which counted one
SDF twice in pentola's memory. No figure of accuracy, bits or names changed between the runs.

## The question

Which of `grid/`'s operations does stampo hand to brodo's `pentola`, which took them from it
and changed them; what stays; which bits change; and what is brodo asked to change first?

## The copies

- `stampo.patch` ports a copy of stampo to 3.0.0 and switches each operation to pentola's at
  run time (`crates/stampo/src/q39.rs`), so that the graph's own path reaches it.
- `brodo.patch` changes a copy of brodo: the nearest-point search opened (`Near`) and
  bounded by a distance (`nearest_within`), offsets and shells taking such a search
  (`offset_from`, `shell_from`), Dual Contouring without its repair (`Options`) and carrying
  its crossings' groups. Its Booleans, voids and mass are 3.0.0's own, unpatched. colino's
  and pentola's unit tests pass on it.

The search's bound was added after a first measurement: without it an offset outwards took
longer than stampo's, a time this report does not quote.

## The rule, set before measuring

| Operation | Handed over when |
| :--- | :--- |
| Booleans, blends, chamfers | the SDF's and Hermite data's bits are the same |
| Closed voids | their count, volume and bounds are the same |
| Mass properties | the largest error on Q22's shapes and M1's impeller is under today's |
| Offsets, shells | the error against closed forms is no more than today's, no voxel on the wrong side |
| Dual Contouring | every triangle's name is its crossing's |
| All | time and memory within 1.1 times today's; growth read between sizes ten times apart |

Time compares pentola's operation with stampo's on the same operands and the same regions
made, each in a process of its own.

## Findings

**brodo 3.0.0 itself** changes no bit: stampo's own code gives on it what it gives on 1.4.0,
on nine of `xtask bits`' graphs, and on M1's, M3's and M4's parts with their Hermite data.
The whole suite passes on it.

**Booleans, blends, chamfers and voids**: 94 of 94 fixtures the same, bit for bit, and the
five parts, M6's filled part without Hermite data, which stampo refuses it. Voids' count,
volume and bounds are the same, those of shells and across tiles among them. The suite
passes with both switched.

Their time depends on who checks the operands. pentola's join alone takes stampo's time; with
each operand checked and the second copied for it, as the switch does inside a graph, more:

| Operation, a run | stampo | pentola, operands held as its `Sdf` | pentola, through the switch |
| :--- | :--- | :--- | :--- |
| union | 2.631 ms | 2.693 ms | 3.698 ms |
| difference | 1.749 ms | 1.813 ms | 2.793 ms |
| intersection | 1.311 ms | 1.316 ms | 2.331 ms |
| union with a round | 3.215 ms | 2.981 ms | 3.985 ms |

Memory follows it: 44 MB, 44 MB and 59 MB for the union. So the rule is met where stampo
holds pentola's `Sdf` from join to join, and not where it converts at each. Voids, on a
hollowed solid, take 29.328 ms against 29.925 ms, and 135 MB each.

**Mass properties**: pentola has two means. Given no Hermite data it sums each voxel's share,
as stampo does. Over 216 cases of Q22's shapes the volume and the centroid came out the
same, 0.0e0 apart, and the inertia at most 2.2e-16 of its trace apart; on M1's impeller at
both voxels nothing differed. It takes 4.031 ms against stampo's 4.100 ms, and 56 MB against
55 MB, where its operand is held as its `Sdf`; copied and checked at each call, 4.798 ms and
65 MB, past the rule's 1.1. Its error is thus today's: no more, though not under it, as the
rule's words ask.

Given Hermite data it integrates Dual Contouring's repaired mesh. The largest relative
errors, `share` being today's and pentola's without Hermite data:

| Shapes | Mean | Volume | Centroid | Inertia |
| :--- | :--- | :--- | :--- | :--- |
| Solids at 1/50 and 1/100 | share | 2.8205e-3 | 2.2385e-4 | 7.1883e-3 |
| | repaired mesh | 2.1597e-3 | 3.4865e-5 | 2.5262e-3 |
| | unrepaired mesh | 2.0155e-3 | 3.4564e-5 | 2.3929e-3 |
| Plates of 2 voxels and more | share | 4.3200e-2 | 1.0635e-3 | 1.0575e-1 |
| | repaired mesh | 1.9182e-3 | 2.4814e-4 | 4.4192e-3 |
| Plates of 1 voxel to 2 | share | 8.2698e-2 | 5.3983e-3 | 2.0112e-1 |
| | repaired mesh | 2.3246e-1 | 1.6989e-3 | 2.4993e-1 |
| M1's impeller, h 1 | share | 2.6149e-3 | 2.6422e-4 | 3.0260e-3 |
| | repaired mesh | 2.3633e-3 | 2.7980e-4 | 2.2372e-3 |
| M1's impeller, h 0.5 | share | 5.1007e-4 | 5.4779e-5 | 7.3641e-4 |
| | repaired mesh | 4.3708e-4 | 4.5726e-5 | 5.0830e-4 |

The mesh is nearer where walls span two voxels, by over ten times on plates, but for M1's
centroid at h 1, and loses a wall thinner than that. Under one voxel neither holds: the mesh finds nothing, an error of
1.0000e0 in volume, and the shares err by up to 3.8672e0. The rule, read over all of Q22's
shapes, is not met by the mesh. Nor is its time: 188.956 ms by the unrepaired mesh and
464.121 ms by the repaired, with 235 MB and 836 MB.

Two things pentola does not give as stampo does: the estimate of the error, which evaluates
the graph again (`mass::estimated`), and the surface's area, which it measures on the
repaired mesh and stampo on the unrepaired one.

**Offsets and shells**: 252 cases, seven solids at three placements and two voxels, six
operations each, every voxel in the band set against its closed form.

- From the unrepaired mesh pentola's worst error exceeds stampo's by 1e-6 voxels in 0 of 252
  cases, their means and wrong-side counts the same.
- From the repaired mesh, which 3.0.0 always takes, it does in 42 of 252, all turned. A
  turned box opened at h 0.5 errs by 8.4742e-2 voxels against 1.7489e-7, and closed by
  1.8575e-1 against 2.7121e-2. Over all turned cases its worst is the smaller, 2.8106e-1
  against 3.2538e-1.
- "No voxel on the wrong side" is met by neither: both leave 884 of 53149824 voxels there on
  the turned solids, the farthest 9.3404e-2 of a voxel from the surface, where the mesh
  parts from a curved face. pentola's are as many as stampo's.
- The suite, with offsets and searches switched and the mesh unrepaired, fails 9 tests, each
  asking for the sources pentola does not keep (`evaluate_with_sources`, dropped by the
  owner). With the mesh repaired it fails 7 more, on distances and thickness.
- **A sign lost in pentola**: a voxel inside whose centre lies on the mesh, φ −1e-8 or
  −1.0000001e-9 there, comes out −0.0, read as outside. stampo gives the least value below
  zero. No case of the 252 meets it.

Their time, the mesh unrepaired and the search bounded, is about half stampo's, and their
memory about a fifth more, **past the rule's 1.1**:

| Operation, a run | stampo | pentola |
| :--- | :--- | :--- |
| Offset outwards | 1277.410 ms, 176 MB | 555.626 ms, 214 MB |
| Offset inwards | 1018.346 ms, 174 MB | 530.430 ms, 203 MB |
| Shell | 785.342 ms, 176 MB | 477.273 ms, 217 MB |
| A box of 20 voxels inwards by a quarter | 0.0072 s, 7 MB | 0.0108 s, 8 MB |
| A box of 200 voxels inwards by a quarter | 17.9198 s, 236 MB | 0.8714 s, 286 MB |

pentola's tree holds every triangle's three corners beside its nodes, by its source; that
this is the memory's difference is unverified. From the box of 20 to that of 200 the leaves
grow from 64 to 6928, a hundredfold; pentola's time grows by less than that, stampo's by
over two thousand times. The plan suspected `grown`, which finds the regions to make leaves:
it takes 0.3624 s of the larger, a small part of it. The small box is
one run of a few milliseconds, and pentola's is the slower there.

**Dual Contouring**, patched to carry groups: 84028 of 84028 triangles of M3's bracket named
as their crossings, 34448 of 34448 of M1's impeller and 80320 of 80320 of M4's housing,
repaired or not. Unrepaired, the triangles are stampo's and the vertices at most 1.005e-14
voxels apart. Repaired, M3's and M4's triangles differ from stampo's.

## What the rule chose

| Operation | Outcome |
| :--- | :--- |
| Booleans, blends, chamfers | handed over, where stampo holds pentola's `Sdf` between joins |
| Closed voids | handed over |
| Volume, centroid, inertia | handed over, called without Hermite data, where stampo holds pentola's `Sdf`: today's method and error, so that stampo keeps no second copy of it. Not by the mesh: thin walls lost, and the time |
| The mass's error estimate | kept: it evaluates the graph |
| Surface area | kept until pentola measures an unrepaired mesh |
| Offsets, shells, nearest points | two clauses not met: memory about a fifth more, and voxels on the wrong side, stampo's own; the errors and the time are. For the owner to decide, once brodo bounds and opens the search and offers the unrepaired mesh |
| Dual Contouring | handed over once brodo carries the groups |

## What it did not measure

- Wall thickness, redistancing, facets, visibility and STL's writing, which stay as they are.
- The estimate of the mass's error (ADR-0047) made from a mesh.
- Offsets and shells of solids past seven simple ones, but for the suite's.
- A sensitivity's dual numbers through pentola, which holds none.
- The time and memory of Dual Contouring alone.
- Operands off stampo's lattice, which pentola takes and stampo never makes.
