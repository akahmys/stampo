# ADR-0035: A smooth join is the rolling ball, and its B-rep is left open

- **Status**: Accepted
- **Date**: 2026-11-09

## Context

M4 adds smooth unions, differences and intersections of a radius k, a shell node and
fillets (ROADMAP.md §2). Three things were open (Q13): which smooth minimum, given that a
region is classified by φ at its centre against the band and the reach R, which holds only
for a field changing no faster than its declared constant (ADR-0016, ADR-0028); how far
past the band a join's operands must be known, since the Booleans join grids at the same
band voxel by voxel (ARCHITECTURE.md §5.1); and whether arris 0.9.1's `fillet` and `shell`
give the B-rep of such a part.

The Q13 spike (`spikes/q13-smooth/REPORT.md`, 2026-11-09) measured, over three pairs of
solids, three operations, k from 0.25 to 3 at a voxel of 0.25 and bands of 1 and 3:

- the quadratic smooth minimum, min(a, b) − k·s²/4 with s = max(k − |a − b|, 0)/k, changes
  no faster than the distance (steepest step 1.000, the most L any region needed 0.946, as
  the hard minimum's), but is not the rolling ball: at k = 1 it crosses a right corner's
  diagonal at 0.250000 against the ball's 0.292893;
- the round join, max(k, min(a, b)) − |(max(k − a, 0), max(k − b, 0))|, is the rolling
  ball between two planes to 1.110e-16, and changes up to √2 times as fast (steepest step
  1.414); one case misclassified 2 regions at L = 1, needing 1.012;
- either join, its operands evaluated at a band of band + ⌈k/h⌉ voxels, was exact at every
  voxel of every case; at the result's own band it was off by up to k/4 and more near the
  seam;
- arris fillets edges between planes, cylinders and cones and shells solids of them, each
  result valid to OpenCASCADE and of the volume of its own; it refuses seams, edges between
  two NURBS faces, some corners where filleted edges meet, and a shell of any solid with a
  NURBS face, and took 1486.354 s to refuse the blade's 84 edges. A union's seam was not
  filleted, nor a B-rep shell compared with the SDF's, which differ where the solid has a
  concave edge (**unverified**).

## Decision

The human decided (2026-11-09), each the proposal put:

1. **A smooth join is the round one, its Lipschitz constant √2 declared** and its regions
   classified with √2·R, as a thickening's are (ADR-0028), so that its radius is the rolling
   ball's. Over the quadratic one, which needs no constant but whose radius is not the one
   given.
2. **A smooth join's operands are evaluated at a band of band + ⌈k/h⌉ voxels**, their
   regions counted against the budget. Over holding k to at most band·h, which would keep
   radii within three voxels by default.
3. **A smooth join and a shell have no B-rep in M4**: a graph holding one is SDF only, and
   its STEP is refused as a TPMS's is (ADR-0013). How their B-rep is made, a union's seam
   filleted, a B-rep shell agreeing with the SDF's and how a graph names an edge, is Q17.

## Consequences

Q13 leaves ROADMAP.md §3, and Q17 enters it. M4's acceptance writes its blended and
hollowed part as SDF and STL; its STEP is refused.

Left to each unit's plan:

- **√2 as a bound.** The round join's gradient is a unit vector's weighting of two unit
  gradients, at most √2 long where both operands are within k, and its operands' own where
  not; the spike measured 1.414 at most, and the unit's test holds the bound.
- **A thickening joined smoothly**, whose own L multiplies the join's: not measured.
- **The shell node's field**, and where it differs from a B-rep shell: not measured.
