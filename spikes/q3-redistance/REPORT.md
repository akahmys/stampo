# Q3: after which operations is the SDF redistanced?

The spike of ROADMAP.md §3 (Q3), run 2026-11-05 against stampino at 257dc07. Its plan was
approved by the human in the session, smoothing taken as a morphological opening and
closing. It reads no code from outside the repository. Every figure below is printed by
`q3-redistance shapes` or `q3-redistance cost`, whose timed runs are `OUTPUT.txt`; distances
are in voxels.

## Summary

**Inside the band, φ as evaluated is close enough to the distance that an offset there needs
no redistancing.** An offset by r is where φ − r crosses zero. For |r| up to 2 voxels it lies
within 0.617 of the true distance r on every shape here. The worst cases are the difference
at +2 (0.617) and the thickening at +2 (0.611).

**First-order fast sweeping is worse than φ inside the band, and its error grows with
distance.**
- At +1 on the cylinder it lies 0.505 off against the closed form, where φ lies 0.060 off.
- At +8 it is off by 0.731 to 1.286 on the five shapes.

**The distance to the zero set's own mesh is better far off and worse close in.**
- At +8 it is off by 0.253 to 0.505, and at −8 or −4 by 0.017 to 0.364.
- At +0.5 it is off by up to 0.646.

**An opening or a closing needs redistancing between its two offsets.** Without it, the
second offset undoes the first exactly.

The human chose (ADR-0032) to keep φ in the band and to fill past it with the distance to
the mesh. The two were measured apart; the shape they make together was not measured
(**unverified**).

## How

`q3-redistance` builds each shape as a graph and evaluates it with stampino's `evaluate`, at
the default band of 3 (R3 of ADR-0023). It copies the result into a dense box with 13 voxels
of margin.

**The reference.** The true signed distance is taken from the same graph evaluated at a
quarter of the voxel and meshed by stampino's `surface_nets`. A point's distance is the
distance to its nearest triangle, found by ring search over cubes of 4 voxels, and its sign is
the fine grid's sign at the nearest fine voxel. On the cylinder the reference lies within
0.175 of the closed form at the voxels within 9 of the surface (p99 0.100). Differences
below about 0.175 are not resolved.

**The variants** compared at each offset r of ±0.5, 1, 2, 4 and 8:

- **as evaluated**: φ − r, only while |r| < 3, the band;
- **kept**: φ redistanced by first-order fast sweeping.
  - The voxels with a face neighbour across the zero set keep |φ|.
  - Every other voxel takes the Godunov upwind update from its least neighbour along each
    axis.
  - The sweeps run in the 8 diagonal orders until a round changes nothing.
  - The update is the standard one, taken from a search summary. Zhao's paper (Math.
    Comp. 74, 2005) could not be fetched, so the update is **unverified** against it.
- **gradient**: the same, the interface voxels started at |φ|/|∇φ|;
- **meshed**: within 10 voxels of the surface, the distance to the coarse grid's own
  `surface_nets` mesh, signed by φ; beyond that, kept.

The error at an offset is |d − r| at each linear zero crossing of the variant's value
minus r between face neighbours.

**Closing and opening by r** are each two offsets, the variant redistanced between them. A
closing's surface is compared with the original shape's.

**The cost** mode evaluates M1's impeller at 1 and 0.5 mm. It redistances its dense box and
grows its topology with brodo's `morphology::dilate` (`Connectivity::Six`) by 4, 8 and
16 voxels.

## Results

### The band

|φ − d| at the voxels within the band, the largest:

| Shape (h) | Inside | Outside |
| :--- | ---: | ---: |
| cylinder r 10, z ±5 (0.5) | 0.175 | 0.118 |
| union: the cylinder and a bar (0.5) | 0.546 | 0.144 |
| difference: a plate less a hole (0.5) | 0.001 | 1.122 |
| thickening: M1's law, L 3 (0.25) | 0.380 | 0.266 |
| scroll of `scroll.rs`, L 4 (0.5) | 0.413 | 0.312 |

- **The cylinder:** φ equals the closed form at every voxel of the band (most 0.000), so
  its 0.175 is the reference's own error.
- **The difference:** its outside, max(a, −b), is not a distance near the hole's rim.

### Offsets

The largest error at each offset, for a selection of rows; `shapes` prints every one. An
offset past the band has no figure as evaluated.

| Shape | r | as evaluated | kept | meshed |
| :--- | ---: | ---: | ---: | ---: |
| cylinder | −2 | 0.153 | 0.322 | 0.162 |
| cylinder | −0.5 | 0.005 | 0.051 | 0.338 |
| cylinder | +0.5 | 0.093 | 0.345 | 0.455 |
| cylinder | +2 | 0.102 | 0.484 | 0.427 |
| cylinder | +4 | — | 0.637 | 0.398 |
| cylinder | +8 | — | 0.792 | 0.383 |
| union | +2 | 0.161 | 0.797 | 0.427 |
| union | +8 | — | 1.286 | 0.441 |
| difference | +2 | 0.617 | 0.797 | 0.427 |
| difference | +8 | — | 1.286 | 0.441 |
| thickening | −1 | 0.417 | 0.398 | 0.367 |
| thickening | +2 | 0.611 | 0.371 | 0.260 |
| thickening | +8 | — | 0.731 | 0.253 |
| scroll | +2 | 0.143 | 0.605 | 0.570 |
| scroll | −8 | — | 0.541 | 0.276 |
| scroll | +8 | — | 0.869 | 0.505 |

**The cylinder against its closed form**, in place of the reference:

| r | as evaluated | kept | meshed |
| ---: | ---: | ---: | ---: |
| +1 | 0.060 | 0.505 | 0.462 |
| +4 | — | 0.727 | 0.487 |
| +8 | — | 0.878 | 0.472 |

**The gradient start** is no better than kept far off (+8: 0.747 to 1.281 against 0.731 to
1.286), and worse close in: at −0.5 on the cylinder, 0.174 against 0.051.

**Sweeps until a round changes nothing**, kept then gradient:

| Shape | Sweeps |
| :--- | :--- |
| cylinder | 24, 48 |
| union | 48, 48 |
| difference | 24, 40 |
| thickening | 40, 72 |
| scroll | 80, 80 |
| M1's impeller, 1 mm | 48 |
| M1's impeller, 0.5 mm | 56 |

### Closing and opening

Voxels whose sign changes, and the closing's surface against the original's distance:

| Shape | Closing by 2 | its surface | Opening by 2 | Closing by 4 | its surface | Opening by 4 |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| cylinder | 112 | 0.500 | 616 | 544 | 0.679 | 1952 |
| union | 136 | 0.500 | 960 | 684 | 0.775 | 2588 |
| difference | 48 | 0.500 | 1864 | 696 | 0.591 | 4080 |
| thickening | 460 | 0.501 | 1160 | 2310 | 3.862 | 12478 |
| scroll | 672 | 0.545 | 1060 | 1496 | 1.193 | 3222 |

- **The cylinder** is convex, so its closing should leave it as it is. Its 0.500 and
  0.679 are what redistancing costs.
- **On the other shapes** a closing rightly fills what is concave. How much of their figures
  is error and how much is that filling is not separated (**unverified**).

### Growing the topology

M1's impeller, `dilate` by k voxels:

| h | Leaves | k = 4 | k = 8 | k = 16 |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 345 | 850 | 850 | 1412 |
| 0.5 | 1701 | 3194 | 3194 | 4611 |

k = 4 and k = 8 give the same leaves. A leaf is 8 voxels wide, so both reach one ring of
leaves.

### Time

In the release profile, timed by `scripts/audit/timed.py` (2026-11-06). The cost mode
started at a load of 1.00 3.90 6.32; the shapes mode at 1.08 3.99 6.63, its own threads
taking the load to 11.23 by its end.

| Shape | Voxels | Sweeping (kept) | The mesh's distance within 10 voxels |
| :--- | ---: | ---: | ---: |
| cylinder | 200 376 | 26.88 ms | 592.69 ms |
| union | 261 096 | 81.27 ms | 861.57 ms |
| difference | 281 048 | 39.58 ms | 1.03 s |
| thickening | 437 400 | 124.24 ms | 828.90 ms |
| scroll | 1 575 000 | 926.14 ms | 3.77 s |

The mesh's distance here is a ring search over binned triangles, written for the spike;
a faster form of it is not measured.

M1's impeller:

| h | Evaluated | Dense box | Sweeping | `dilate` k = 4, 8, 16 |
| ---: | ---: | ---: | ---: | :--- |
| 1 | 613.73 ms | 415 732 voxels, 48 sweeps | 127.58 ms | 840.33 µs, 780.75 µs, 2.07 ms |
| 0.5 | 1.50 s | 1 660 608 voxels, 56 sweeps | 563.30 ms | 3.62, 3.48, 8.61 ms |

The whole cost mode took 2.93 s and 83 MB; the shapes mode 151.11 s and 256 MB.

## What is not measured

- A higher-order sweep, or the distance to a mesh finer than the grid's own.
- The band and the mesh's distance joined at the band's edge, as ADR-0032 has them.
- How a closing's figures split between error and the concave regions it fills.
