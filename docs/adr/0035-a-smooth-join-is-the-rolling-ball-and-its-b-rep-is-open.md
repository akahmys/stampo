# ADR-0035: A smooth join is the rolling ball, and its B-rep is left open

- **Status**: Amended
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

## Amendment (2026-11-09, the blend node)

Planned and approved by the human (2026-11-09), the first unit of the smooth joins:

- **One node**, `Node::Blend`: an operation (union, difference, intersection), two
  operands and a radius, which a parameter may give; over three kinds of node, or a radius
  on the hard Booleans, which would make `has_brep` depend on a value and change their
  format. Its radius is scaled with its placement, as its operands' distances are.
- **No Lipschitz constant.** Decision 1's classification by √2·R does not arise: a blend
  is a join of grids (`csg.rs`), whose topology comes from its operands' leaves and tiles,
  not from its value at a region's centre. The round union is never above the smaller
  value and is it where the other is at least r away, and the difference and the
  intersection never below the larger, so the hard Boolean's edits hold. Round was chosen
  for its radius, which this leaves as it was.
- **The band, decision 2 corrected.** The round union differs from the smaller value only
  where both operands are within r, and gives one operand's value where the other is
  farther; so clamping to any c ≥ r commutes with it, and its operands need a band of
  max(band, ⌈r/h⌉) voxels, not band + ⌈r/h⌉, a blend among another's operands no more.
  Every round case of the Q13 spike needed at most that (61 of 72 exactly, 11 fewer). The
  human chose it (2026-11-09), when the unit found it, over the sum first approved. The
  whole graph is evaluated at max(band, ⌈r·s/h⌉ for each blend) and narrowed once at the
  root; over a band per instance, narrowed at each join.
- **No Hermite data** for a graph holding a blend (`EvalError::NoHermite`), until its unit:
  the pointwise field matches the grid bit for bit because clamping commutes with min and
  max, which a blend's own field would have to keep.

Measured as it was written (2026-11-09): every voxel of the three pairs of Q13's spike,
joined three ways by radii of 0.75 and 3 at a voxel of 0.25 and a band of 3, of a blend of
a blend and of a blend scaled by 2, matches the closed form within 2.383e-6, at most
9.749e-8 off. A chain of 99 999 blends, as many nodes as the reader accepts, took 7.40 s in
the dev profile (`tests/blend_chain.rs`), the same chain of hard unions 7.448 s in a probe.

## Amendment (2026-11-09, the blend's Hermite data)

Planned and approved by the human (2026-11-09), Hermite data split into a unit for blends
and one for shells, the blends' first:

- **Its own group.** Where both of the round union's operands lie within the radius, the
  rolling ball decides a crossing, and its group is the blend's own,
  `blend<node>:fillet`; over the nearer operand's face, whose normal, the fallback where a
  gradient is wrong, would point elsewhere. Elsewhere a blend decides as its hard Boolean.
- **Its gradient made a unit.** The round join's gradient is a unit only where the
  operands' gradients are at right angles; it is the normal of the join's level set, so it
  is made a unit and only its direction checked, as a thickening's, with no fallback.
- **The point field as the grids.** Each shape's value is clamped to the band the grids
  were evaluated at, max(band, ⌈r·s/h⌉), a blend's computed in `f64` from its operands'
  `f32` and clamped so too, the root's to the band: the SDF's value at a voxel's centre,
  bit for bit, for blends of each operation, nested, scaled and among a union's operands.

Measured as it was written (2026-11-09): against the closed form, Q13's beams joined by
0.75 crossed within 5.925e-8 of each edge's fraction, their normals within 1.382e-7 rad;
their hard union, the comparison's own case, within 2.861e-8 and 0.

## Amendment (2026-11-17, M4's acceptance)

M4's acceptance writes a housing as SDF and STL and has its STEP refused: a box hollowed
to a wall of 2, a boss joined by the round union of 2 and a hole taken out by the round
difference of 1 (`crates/stampino/tests/acceptance_m4.rs`). At a voxel of 0.5 its SDF is
the closed form's within 8.4 × 10⁻⁸ but near the box's edges, where the shell's distance
from the solid's mesh is 0.1450 off at most (2026-11-17). The human decided (2026-11-17)
that a fillet on the SDF is a round join, so that M4 adds no node of its own for it.
