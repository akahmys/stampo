# ADR-0017: Patterns turn their operands down to the shapes rasterized

- **Status**: Amended
- **Date**: 2026-10-21

## Context

A circular pattern needs its operand's solid turned about the z axis once per copy. The
operand may itself be a union, evaluated by joining grids (ADR-0016, ARCHITECTURE.md
§5.1), so it has no signed distance of its own to evaluate at a turned point.

## Decision

- What is evaluated is an instance: a node and an angle about z. A pattern of `count`
  copies is the union of its operand at the angles angle + 2πk/`count`; a union passes its
  angle to its operands; a cylinder or an extrusion is rasterized with its distance taken at
  the point turned back, φ(R(−θ)p), in its box turned, the box of its turned corners in xy.
- Copies are joined by the union of grids already in place: no second way of joining.
- An angle is an `f64` in radians, and angles of nested patterns add, since turns about one
  axis commute. Instances are shared by the node and the angle's bits; one angle reached by
  two sums that round apart is evaluated twice, correctly.
- The angle's sine and cosine are std's, so the same binary gives the same bits
  (ADR-0014); other targets may round them otherwise.
- Rejected: turning a grid and interpolating it, which changes the values; folding the
  angle into one sector, which overestimates the distance wherever another copy is nearer;
  a pointwise evaluation of the subgraph beneath a pattern, a second way of joining.

## Consequences

Turning is exact, and each copy is evaluated only within its own band. A copy count has no
upper bound yet, as the number of regions has none (ROADMAP.md §1).

## Amendment (2026-10-22)

ADR-0020 adds a pointwise evaluator of the whole graph, for Hermite data alone, by an
exception to PLANNING.md §2, item 4 that it states. The SDF is still joined as grids, as
here.

## Amendment (2026-11-08, Q12: instances placed by a rigid transform)

M3 places instances by any rigid transform and a uniform scale, not by an angle about z
alone (ROADMAP.md Q12). Q12's spike (`spikes/q12-placement/REPORT.md`, 2026-11-08) copied
the instance walk with its key replaced, and walked M1's graphs, fixtures with transforms,
and the budget's 2^22 instances.

1. **An instance is a node, an angle about z and a general part**, the placement
   G · Rz(α): a pattern's copy adds to α as here, by `copy_angle`; a transform T makes
   G · Rz(α) · T the new G, α zero. Where no transform is reached, G is the identity and
   every angle, copy number and voxel is made as before (verified, the report: M1's
   impeller and volute numbered as today). One matrix composed in the walk's order was
   rejected: it renumbered 6 of the impeller's 8 paths, renaming their faces, and differed
   from today's turn in its bits.
2. **G is kept once in a table, the key holding its row's number**: a key of the node, α's
   bits and a 32-bit number walked the 2^22 instances holding 521502720 bytes where the
   copies were a pattern's, where a key holding the matrix held 2139291648, past the gate's
   2 GB (verified, the report).
3. **The rows are held to a limit of their own, 2^20**, the memory it holds measured in
   the instances' unit, since each copy passing a transform adds one: 2^22 such rows held
   1884307456 bytes, near the gate's 2 GB before any grid is made (verified, the report).
4. **A placement reached two ways stays two instances**, as an angle reached by two sums
   does here, evaluated twice, correctly: the spike found no key that merges every one (a
   third turn about (1, 1, 1) three times is not the identity in its bits). A transform's
   turn about z is G's, not α's; whether it should add to α is the transform node's unit to
   plan.
5. **Not measured**, and so not relied on: a voxel's value under a G not the identity, and
   a release build.

The human accepted this amendment on 2026-11-08.

## Amendment (2026-11-08, the transform)

M3 built the placement above with a transform node.

1. **One node, `Transform`**, of one solid: a positive scale about the origin, a mirror in
   a plane through the origin if it has one, a turn about an axis through the origin, and
   a move, in that order, p ↦ t + R · M · (s · p), each value a number or a scalar. Four
   nodes, one for each, were rejected: one node fixes the order a part is placed in.
2. **A field placed by a scale is s · φ(G⁻¹p)**, its Lipschitz constant unchanged; its box
   is placed with the band taken off and put back, since a scale under one would narrow
   it.
3. **A TPMS placed by a transform is refused** (`EvalError::TransformedSheet`): its
   period's scale and its sheet's mesh placed were not measured.
4. **A source kept its node and angle** (`Source::Shape`), and `Sourced::placement_at`
   gave the whole placement, a field added to `Source` rejected, as it broke a user's
   `match`; both went with the sources' grid (ADR-0060).
5. **The rows are held to 2^20** (`EvalError::TooManyPlacements`): a pattern of 2^20 + 1
   copies of a transform was refused in 1.23 s holding 646152192 bytes, the test's whole
   run in the dev profile (`scripts/audit/timed.py`, 2026-11-08).

The human accepted this amendment on 2026-11-08. Its item 3, and the box of its item 2,
were replaced on 2026-12-27 (below).

## Amendment (2026-11-08, the linear pattern)

1. **One node, `LinearPattern`**, of one solid, a step and a count, copy k moved by k
   times the step; a grid is a linear pattern of a linear pattern. A `GridPattern` was
   rejected: it would double the node's handling for what nesting gives.
2. **A copy is placed as a transform places it**, G · Rz(α) · T(k · step), each copy's row
   in the table of the amendment above, taken in the copies' order in a B-rep's walk as in
   evaluation's, so that copies number alike. The product k · step, not a sum of k steps:
   six steps of 10.3 summed round to 61.8, where 6 × 10.3 is 61.800000000000004, so that a
   sum would place copies apart from where k says.
3. **The step's length is above zero**, so that each copy's row is its own and the rows'
   limit bounds the copies; a reader holds the count to `ReadLimits::pattern_copies`, as a
   circular pattern's.

The human accepted this amendment on 2026-11-08.

## Amendment (2026-12-27, one placement)

The rework's R4 (`docs/review/rework.md`) took what placed a thing in more than one way.

1. **The angle beside the general part stays**, by Q12's measurement above.
2. **A box is placed one way**: a shape's own box, its eight corners placed, grown by the
   band. A turn about z alone had turned the box already grown, a larger one. Of ten
   shapes at thirteen placements, a voxel of 0.5, both builds evaluated 120 pairs: 115 were
   the same, and five, a block turned by a pattern of five copies in each, lost 4 leaves
   holding the background's value alone, all else the same. A cross-section draws such a leaf
   apart from no value: `impeller_axial.png` lost four blocks of 128 pixels in all, its other
   pixels and images the same.
3. **A transform's map is one formula in dual numbers**, its tangents with it, where the
   tangents had a second. At 140 000 points a sensitivity changed by at most 8.882e-15, no
   value.
4. **A TPMS is placed as a shape is**, item 3 of the transform's amendment undone: its field at
   the point mapped back, its thickness times the scale, meshed at the lattice's voxel in
   place. Two copies of a sheet scaled by 1.28, mirrored and turned about three axes keep the
   unplaced sheet's bounds, 0.06 mm of the wall and the value (`tests/tpms.rs`). A beam lattice
   placed stays refused (ADR-0059).

Nine whole evaluations, M1's impeller, M3's bracket and patterns of 100 000 copies among
them, took 0.944 to 1.024 times what the build before took, the two in turn, release profile
(`timed.py`, 2026-12-27, loads 2.12 and 3.82 at the start, 12.61 and 9.37 at the end); the
plan's bound was 1.1. The human approved the plan, `impeller_axial.png` replaced with it, on
2026-12-27.

## Amendment (2026-12-27, one walk)

The rework's R5 (`docs/review/rework.md`) took a graph's instances, which one evaluation had
walked five times and a B-rep by a second function, kept in step by a comment.

1. **`Placements::parts` alone says what a node's parts are and where**, a circular pattern's
   copies one at a time, to both crates.
2. **An evaluation walks once** (`Walked`), and the budget, the band, the grid, the meshes
   kept, the field at a point and the names read that walk's parts. A row of the table is a
   place in the walk that made it: `sensitivity` kept its meshes by a walk without tangents
   and looked them up by one with, so that two transforms alike but for their tangents, one
   row to the first and two to the second, moved every row after them: an offset beside them
   was refused by `UnknownNode`, and a gyroid, taken for one with no sheet, gave its body's
   value, −1.324 for 0.160 (`tests/sensitivity.rs`, run on the code before).
3. **A B-rep's walk stays its own**, stopping at a difference or an intersection and naming
   the nearest pattern, but takes the parts in their order, the first operand first, where it
   took the last first. The solids of one shape at one angle are ordered by their rows, so
   that their order in a STEP file is the operands': of 74 shapes, 6 changed, M3's bracket
   among them, their faces' names the same set and their files as long.

Every bit of ten shapes at thirteen placements and of M1's impeller and volute, M3's bracket
and M4's housing was as before. Six evaluations took 0.968 to
1.016 times what they had, the two in turn, release profile (`timed.py`, 2026-12-27, loads
2.10 and 3.68 at the start, 5.50 and 4.30 at the end). The walk holds every instance's parts:
a million copies refused past the default budget held 1.67 GB, 1.45 before. The human approved the plan, the
solids' order and the API's breaks with it, on 2026-12-27.
