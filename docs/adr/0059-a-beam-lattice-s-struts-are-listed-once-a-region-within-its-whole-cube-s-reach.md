# ADR-0059: A beam lattice's struts are listed once a region, within its whole cube's reach

- **Status**: Accepted
- **Date**: 2026-12-20, rewritten 2026-12-20 and 2026-12-23

## Context

M6 adds a beam lattice node: its unit cells and a law of strut radius, SDF only
(ROADMAP.md §2). What many struts cost to evaluate, and how they are found at a point,
was Q15, answered by `spikes/q15-lattice` (2026-12-20, at `1d65a44`), its plan approved
by the owner with three choices of the node's shape: the radius a law of the fraction
along z of the body's box, the cells simple cubic and body-centred first (the octet
measured only), and each strut a capsule, so that nodes close round.

The node's plan found the body's box, as the product finds it, grown by the band, so that a
law read over it would change with the voxel; the spike's body had been a box whose own
extent it took. The owner chose (2026-12-20) the law read at the point's z itself, its
weights all one so that its control values bound its slope, a lattice placed by a
transform or a pattern refused, and a point query through one refused until a unit
measures it. The plan found too that a region's list grows as the cube of its reach over
the cell's edge, so that a cell small beside the reach, a large radius or a steep law
would list struts past any memory, uncounted.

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
   segment, less the radius at the point: a law read at the point's z, constant past its
   first and last knots. Each strut is a capsule. The lattice, its cells' corners on the
   multiples of its size, is cut by the solid it takes, its field the larger of the two.
   Its Lipschitz constant is 1 and the bound on the law's slope, the largest of
   p (vᵢ₊₁ − vᵢ) / (tᵢ₊ₚ₊₁ − tᵢ₊₁) in size, which a law of weights all one keeps under;
   a law with another weight, or whose bound is past the largest float, is refused
   (`Requirement::BoundedSlope`), and no graph takes one with a knot repeated past its degree
   (ADR-0012, amended 2026-12-29). It is SDF only (ADR-0013).
2. **Its struts are found once a leaf-sized region**: the struts of the cells meeting the
   box of a reach about the region's centre, kept within the reach. The reach is the band,
   the region's whole cube's farthest point, 4√3 voxels, scaled by the Lipschitz constant,
   and the largest radius. One list serves the region's voxels, its crossings and any point
   query within it; no second lookup is kept (PLANNING.md §2 item 4). A point with no strut
   in reach is valued at the reach.
3. **A point's value is exact within the band alone**, its sign everywhere: past the band
   the list holds no more than the band needs, and the value is no distance.
4. **Its budget counts its lists before any is made**: its leaves, its body's regions, and
   a region for every 32 struts its lists may hold, (⌊2·reach / size⌋ + 3)³ cells' struts a
   region, a leaf's values taking 2 KiB and a strut 48 bytes.
5. **What is not measured is refused**: a lattice placed by a transform or a pattern's copy
   (`EvalError::PlacedLattice`), and a point of a field through one, for Hermite data, a
   face's name or a sensitivity (`EvalError::LatticePoint`), before any grid is made, a
   shell or another solid made from the lattice's points refused so too (ADR-0043, M6's
   review, 2026-12-23).

Not taken: every strut at every point, whose cost grows with the struts; the cells' struts
recomputed at every point, 1.6203 µs per leaf voxel against C′'s 0.0547; today's nodes,
a grid an instance; C's narrower reach, wrong at points off the voxel centres; the law
over the body's box, which changes with the voxel, or over a range the node would hold; a
slope declared by the user; struts listed with no count.

## Consequences

- A lattice's cost follows its body's leaves, not its struts: at coarse voxels it fills
  its body's band (every region a leaf at h 0.2 for struts of 0.4 in cells of 4). Its
  lists' count makes a lattice dear in the budget where its cell is small beside the
  reach: 6966 regions for a body of 216 at h 0.5 with cells of 4, about 1.9·10¹⁰ struts
  for cells of 0.05 there, refused at once.
- While point queries are refused, the reach's 4√3 over the 3.5√3 a voxel centre needs is
  a margin no test can tell.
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
- `Node::Lattice`, `stampo::lattice`, `Law::slope_bound` and the refusals; `tests/lattice.rs`,
  at a voxel of 0.2 in a cube of 7.5 off the lattice, five laws on both cells: every voxel
  of the cube's regions the larger of the cube's value and every strut's, bit for bit, and
  its source; the bound on each law's slope above its sampled slope and within twice it;
  `tests/operand_kinds.rs`, a lattice in a blade and in a shell bit for bit;
  `tests/budget.rs`, its regions and lists counted (2026-12-20).
- M6's acceptance, `tests/acceptance_m6.rs`: a box's wall of 2 filled with a body-centred
  lattice of cells of 8, its radius 0.8 to 1.6, at a voxel of 0.5: its SDF its parts worked
  out bit for bit, its STL closed and its volume within 1.5e-4; its STEP refused, naming the
  lattice (2026-12-22).
