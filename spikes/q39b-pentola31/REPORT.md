# Offsets, shells, the nearest point and Dual Contouring against pentola 3.1.0's

Q39 (ROADMAP.md §3), measured again as ADR-0060 item 7 asks, against stampo at `d4619e5` and
`pentola` 3.1.0 as released on crates.io (its licence on `deny.toml`'s allow-list),
its plan approved by the owner in the session (2026-12-26). Every figure below is in
`OUTPUT.txt`, one run of:

```bash
sh spikes/q39b-pentola31/run.sh >> spikes/q39b-pentola31/OUTPUT.txt 2>&1
```

## The question

Does stampo hand its Dual Contouring, its area, its offsets, its shells and its search for a
mesh's nearest point to 3.1.0 as it is, and does pentola's `solid::Solid` serve in place of
stampo's own Hermite data? With them, two problems ROADMAP.md named: whether openings and
closings err at a radius under a third of a voxel, and why an offset is refused for want of a
normal.

`stampo.patch` switches each operation inside a copy of stampo at run time
(`crates/stampo/src/q39b.rs`), so that the graph's own path reaches it.

## The rule, set before measuring

| Operation | Handed over when |
| :--- | :--- |
| Dual Contouring, area | the triangles are in the crossings' order, the area within 1e-12 of itself, time and memory within 1.1 times stampo's |
| Offsets, shells, nearest point | the errors are no more than stampo's, and `xtask boundary s3 10000` stays under the boundary's 4 GB and 60 s (`scripts/audit/boundary.py`) |
| `solid::Solid` | no more crossings than stampo's have a normal over 0.1 rad from the closed form's |

## What it chose

| Operation | Rule | Handed over |
| :--- | :--- | :--- |
| Dual Contouring, area | met | yes |
| Offsets, shells, nearest point | errors met, memory not: 4545576960 B | not on 3.1.0 |
| `solid::Solid` | not met, in 19 of 252 cases | no |

## Findings

**Accuracy.** Over 252 cases, 7 solids in 3 placements at 2 voxels under 6 operations,
pentola was worse than stampo by over a millionth of a voxel in none, with as many voxels on
the wrong side. A fault of a hundredth of a voxel put into its offsets made it worse in 110
of 126 cases at a voxel of 1 and 117 of 126 at 0.5, so the comparison sees one. Offsets and
shells of M1's impeller and volute, M3's bracket and M4's housing lay at most 1.490e-8 voxels
from stampo's. So did a blend's operand redistanced, a gyroid cut by a torus, a union
redistanced and its thickness, at 0; the same fault showed in each. The gyroid's thin walls
were 620 voxels by both.

**A point at the search's cap.** `Nearest::within` finds a point as far as its cap; stampo's
search finds none there. Taken as it is, 88 of 40160 normals of M4's housing at 0.5 turned, by
up to 0.898 rad: the shell's reach is met exactly on one layer of voxels, where its blend
then takes another gradient. With such a point left out, as the switch now does, no normal
differs. A handing over leaves it out. Both searches are exact: against every triangle in
turn, at 55550 points of three parts, neither was over 1.266e-14 voxels off.

**The boundary's largest row**, 10000 cubes hollowed, `xtask boundary s3 10000`:

| | Time | Peak memory |
| :--- | :--- | :--- |
| stampo | 12.67 s | 3487727616 B |
| pentola's Dual Contouring alone | 12.37 s | 3570778112 B |
| all of pentola's | 15.46 s | 4545576960 B |

By pentola's pieces called one after the other, each given up once used, the peak was
2305654784 B with the operand evaluated, 3234054144 B with its mesh of 7680000 triangles
made, 4004085760 B with the search over it, and 4342841344 B at the end: past 4 GB still. The
search took 13.9324 s to reach from the mesh's 8.0324 s.

**Whole routes** through the graph, a box at a voxel of 1, its operand's evaluation counted:

| Route | stampo | pentola |
| :--- | :--- | :--- |
| 60, outwards 4.3 | 0.1697 s, 27983872 B | 0.0764 s, 33079296 B |
| 60, shell 2.3 | 0.1125 s, 23445504 B | 0.0712 s, 29622272 B |
| 60, opening 3 | 0.3241 s, 28295168 B | 0.1586 s, 36077568 B |
| 60, closing 3 | 0.4307 s, 35553280 B | 0.1843 s, 43991040 B |
| 200, outwards 4.3 | 1.8773 s, 234733568 B | 0.8865 s, 302022656 B |
| 200, inwards 50 | 17.2571 s, 220266496 B | 1.1158 s, 285556736 B |
| 200, shell 2.3 | 1.0014 s, 203898880 B | 0.8140 s, 289521664 B |

pentola is faster in each and larger in each, the shell of 200 by over two fifths, where Q39
had measured a fifth. With its Dual Contouring alone each route took stampo's time and
memory to within a twentieth, or less.

**Dual Contouring and the area.** On the four parts the area was the same to 3.8e-16 of
itself, and every facet had the area of the two triangles in its place; set against the next
facet's, 7680 of 17224 did, so the check sees an order changed. The repaired meshes had as
many triangles, their vertices at most 1.00e-14 voxels apart; 12 quads of the bracket and 6
of the housing were split on their other diagonal, and none had other corners.

| A run | stampo | pentola |
| :--- | :--- | :--- |
| the impeller's area, at 1 | 9.730 ms | 9.524 ms |
| the impeller's repaired mesh | 34.857 ms | 33.740 ms |
| the housing's area, at 0.5 | 21.679 ms | 21.836 ms |
| the housing's repaired mesh | 49.629 ms | 49.659 ms |

**`solid::Solid`.** Its SDF has `offset`'s and `shell`'s bits; its normals are worse. At a
voxel of 1, 4731 of its 275734 lay over 0.1 rad off against stampo's 2941, and at 0.5, 455 of
1179576 against 319. The most were on a torus's shells, 209 to 324 a case at a voxel of 1
where stampo had none, stampo taking the normal at the foot on the solid's own surface. On
the cylinder below, 4 of 20490 normals point into the solid.

**The ways of its API.** `offset_from`, `shell_from`, `Solid::offset` and `Solid::shell` give
`offset`'s and `shell`'s bits, and `within` gives `nearest`'s point, at 31744 of 31744
voxels. Without Hermite data `offset` measures from surface nets: 1.131e-1 voxels off on a
turned torus against 5.868e-2. Left out: `opening` and `closing`, which are two offsets, and
stampo's Hermite data needs what the first made; distances from the repaired mesh, which Q39
found worse in 42 of 252 cases.

**A small radius.** A box in 3 placements opened and closed by 12 radii from 0.05 of a voxel
to 3: stampo's worst error and pentola's lay at most 1.1e-9 voxels apart in all 72 cases, so
stampo holds no error 3.1.0 is free of. One stands out in both: the turned box opened by 0.3
of a voxel errs by 3.026e-1 voxels.

**The normal refused.** The offset cylinder's radius, 6, passes through lattice points, as at
(−6, 0), where the crossing's edge runs along the surface. There the normal's part along the
edge is −7.156e-9 of it, over `AXIS_SNAP`, 1e-12, so it reads as pointing the wrong way. Of
120 cylinders, 6 radii offset by 4 distances at 5 voxels, 6 were refused so. With the snap at
an `f32`'s rounding, `f32::EPSILON`, none was, and as many normals as before, 1008, lay over
0.1 rad off. The size suggests the `f32` in which Hermite data holds the operand's normals;
that it is the cause has not been worked out exactly.

## What it did not measure

- Whether that snap changes another fixture's bits, or passes the gate.
- stampo's test suite under the switch, and its bits with pentola's Dual Contouring.
- Why the turned box opened by 0.3 of a voxel errs so.
- How the memory divides within pentola's search and mesh.
- Parts' offsets against closed forms: they have none, and are set against stampo's alone.
