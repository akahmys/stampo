# ADR-0059: A beam lattice's struts are listed once a region, within its whole cube's reach

- **Status**: Accepted
- **Date**: 2026-12-20

## Context

M6 adds a beam lattice node: its unit cells and a law of strut radius, SDF only
(ROADMAP.md §2). What many struts cost to evaluate, and how they are found at a point,
was Q15, answered by `spikes/q15-lattice` (2026-12-20, at `1d65a44`), its plan approved
by the owner with three choices of the node's shape: the radius a law of the fraction
along z of the body's box, the cells simple cubic and body-centred first (the octet
measured only), and each strut a capsule, so that nodes close round.

Built today from existing nodes, a strut a cylinder placed by a transform and a lattice
linear patterns of a cell's union, each strut is an instance with a grid of its own:
41.727 s of CPU, 23.03 s of it the system's, and 3321364480 B for 4096 cells of 8
struts at h 0.2; a law of radius cannot be written.

The spike rasterized a lattice's own field, the capsules' least less the radius at the
point, cut by a body by the larger, through the product's classification of leaf-sized
regions and `csg::join`'s intersection, its struts found three ways: every strut at every
point (B, the reference for bits), each region's struts listed once from the cells its
reach meets (C), and the cells' struts at every point (D). Its rule, set before measuring:
C and D keep B's bits; a mode's CPU per leaf voxel grows less than twice between sizes ten
times apart, under 4 GB; of those passing, the least CPU at the largest size.

- C and D kept B's grids bit for bit on seven fixtures (struts along and across the axes,
  twelve at a node, the lattice off the voxels, two gradings, a spherical body) at h 0.2
  and 0.1; B lay within half an f32 ulp of the band of a reference worked out apart. A list
  cut short on purpose was found on twelve of the fourteen; not on the steep grading, whose
  reach is wider by its Lipschitz constant.
- B's CPU per leaf voxel grew 2.5833 to 6.9669 µs from 8 to 125 cells, failing the rule.
  C's fell from 0.0667 to 0.0455 µs from 64 to 8000 cells, D's stayed about 1.6203: **the
  rule took C**.

The owner asked what C left open, and two concerns were measured the same day. A point
query off the voxel centres (a face's name, a sensitivity) takes the list of the region
holding it; a point at a region's corner lies 4√3 voxels from its centre, past the 3.5√3
C's reach allows for, and C differed from B within the band at 5049 of 53554 such points
(`bcc`, h 0.1). **C′**, the same lists kept within the reach of the region's whole cube,
kept B's bits within the band at every point of 28 runs, random and at corners, and B's
grids, at 0.0547 µs per leaf voxel at 8000 cells, its lists 112106112 B of 1228980224 B
resident. C′ was chosen after measuring, from the cause read; its bits are confirmed on
the random points it was not chosen from.

## Decision

1. **A beam lattice's field** is the least, over its struts, of the distance to a strut's
   segment, less the radius at the point: a law of the point's fraction along z of the
   body's box, constant past it. Each strut is a capsule. The lattice, on the origin, is
   cut by the solid it takes, its field the larger of the two. Its Lipschitz constant is
   1 + |dr/dz|, from the law, not declared by the user. It is SDF only (ADR-0013).
2. **Its struts are found once a leaf-sized region**: the struts of the cells meeting the
   box of a reach about the region's centre, kept within the reach. The reach is the band,
   the region's whole cube's farthest point, 4√3 voxels, scaled by the Lipschitz constant,
   and the largest radius. One list serves the region's voxels, its crossings and any point
   query within it; no second lookup is kept (PLANNING.md §2 item 4). A point with no strut
   in reach is valued at the reach.
3. **A point's value is exact within the band alone**, its sign everywhere: past the band
   the list holds no more than the band needs, and the value is no distance.

Not taken: every strut at every point, whose cost grows with the struts; the cells' struts
recomputed at every point, 1.6203 µs per leaf voxel against C′'s 0.0547; today's nodes,
a grid an instance; C's narrower reach, wrong at points off the voxel centres.

## Consequences

- A lattice's cost follows its body's leaves, not its struts: at coarse voxels it fills
  its body's band (every region a leaf at h 0.2 for struts of 0.4 in cells of 4), and its
  budget is to be counted from the boxes of the shapes the body reaches, as a TPMS's is
  (ARCHITECTURE.md §5.1), set by the node's plan.
- The lists cost memory beside the grids, 112106112 B at 8000 cells against 287965184 B
  for the lattice's leaf values alone; the reach uses the largest radius everywhere, a
  margin the steep grading showed unspent, which a radius taken near the region would
  narrow, not measured.
- Crossings take most of the time where Hermite data is asked: 1.183 s of 1.328 s on the
  octet at 729 cells.
- Not measured, so not claimed: the product's Hermite data and meshes on a lattice; a
  lattice placed by a transform; laws of radius other than along z; sizes past 8000 cells;
  point queries past 64 cells.

## Done so far

- Q15's spike, `spikes/q15-lattice` (2026-12-20).
