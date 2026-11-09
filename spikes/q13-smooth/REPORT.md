# Q13: how fast does a smooth join change, and does arris fillet and shell stampino's solids?

The spike of ROADMAP.md §3, Q13, run 2026-11-09 against stampino at ec5b7cc and arris 0.9.1
(its licence on `deny.toml`'s allow-list, ADR-0007), its default feature `serde` left out
as the workspace has it, in the release profile, each part through
`scripts/audit/timed.py --wait`. Its plan was approved by the human in the session.
OpenCASCADE 7.9.3 was run as a program, DRAWEXE, its source never read (AGENTS.md S1).
Every figure below is printed in [OUTPUT.txt](OUTPUT.txt).

## Summary

**The quadratic smooth minimum changes no faster than the distance; the round one up to
√2 times as fast.** Over three pairs of solids, three operations, four radii k and two
bands, the quadratic join's steepest step between voxels was 1.000 and the most L any
leaf-sized region needed 0.946, as for the hard minimum: the band's classification holds
unchanged (ADR-0016). The round join's steepest step was 1.414, and one case, the discs'
union at k = 3 and a band of 3, misclassified 2 regions (8 voxels) at L = 1, needing
1.012: it holds only with its Lipschitz constant declared, as a thickening's is (ADR-0028).

**A smooth join's operands must be held to band + ⌈k/h⌉ voxels.** Joined from grids at the
result's band, the quadratic join was off by up to k/4 at the voxels near the seam
(1.875e-1 at k = 0.75), the round one by up to 9.320e-1 at k = 3; with each operand
evaluated at a band B′ of band + ⌈k/h⌉ voxels no voxel was off in any case. The quadratic
join needed all of it in some case, the round one at most one voxel less.

**The round join is the rolling ball; the quadratic is not.** Between the planes x = 0 and
y = 0 the round join's zero set is the circle of radius k to 4.441e-16, and crosses the
diagonal where the rolling ball does, 0.292893 at k = 1. The quadratic join crosses at k/4,
0.250000, and lies off the ball's arc by up to 4.289e-2 at k = 1, about 4 % of k.

**arris fillets analytic edges and shells analytic solids; it builds nothing on NURBS
faces.** Each result it made OpenCASCADE read as valid, of the volume of its own `blend` or
sharp offset to the six figures printed, `bcut` either way leaving 0. It refused:

- every seam, an edge between a face and itself (`TangentChain`), so a cylinder's and a
  cone's fillet is of their two circles;
- every edge between two NURBS faces (`Unsupported`), so on the blade and M1's scroll it
  filleted only edges to a plane, and the torus and sphere, of NURBS faces of revolution,
  nothing;
- some corners where filleted edges meet (`VertexBlend`): the ell's 18 edges and the
  bracket's body 1's 14 together, each of which it filleted alone, and which OpenCASCADE's
  `blend` filleted together, to 11.5438 and 8295.73;
- the blade's edges at r = 0.1 and 0.02 as too large for the face (`TooLarge`), or the
  others' kinds;
- a shell of any solid with a NURBS face (`NoExactOffset`), where OpenCASCADE's offset also
  made nothing, for the torus, the sphere, the blade and the scroll alike.

On the blade it spent 1486.354 s refusing 84 edges at r = 0.1, the slowest 244.759 s.

## How

`q13-smooth joins` builds each pair's solids as stampino graphs with a closed-form
distance each: the beams, two boxes crossing; the discs, two cylinders overlapping; and a
box against a cylinder. Voxel h = 0.25, k of 0.25, 0.75, 1.5 and 3, bands of 1 and 3. For
each join, operation, k and band it prints:

1. **The L needed.** Over the leaf-sized regions of 8 voxels, centre c, reach
   R = 3.5·√3·h, the closed-form join at c and at each voxel: a region whose |φ(c)| is past
   the band yet holding a voxel within it is misclassified by any L up to
   (|φ(c)| − band·h)/R (ADR-0028's measure). The most such L is the case's need, the
   regions and voxels misclassified at L = 1 counted; the steepest change between voxels a
   step apart along an axis is printed beside it.
2. **The band the operands need.** Each operand evaluated by stampino at a band of B′
   voxels, joined voxel by voxel from the grids, clamped to the result's band, and compared
   at every voxel with the closed form clamped so, to 10 times the operands' own most error
   (2.383e-6). B′ is tried from the band upward, and the first with no voxel off is the
   need.

The hard minimum and maximum run first as the control, whose need is known: L at most 1,
B′ the band. They gave both.

`q13-smooth corner` prints, for the half-spaces x < 0 and y < 0 joined, where each join's
zero set crosses the diagonal and leaves y = 0, and how far from 0 the join is on the
rolling ball's arc.

`q13-smooth brep <dir>` builds each solid with `stampino_brep::brep`: a cube of side 10, a
cylinder of radius 5 and height 10, a cone of radii 5 and 2 and height 8, a torus 6/2, a
sphere of radius 5, an L extruded 2 (one concave edge), M3's golden bracket's ten solids,
tests/occt.rs's blade and M1's outer scroll. For each it fillets every edge alone, then the
edges made alone together, and shells the solid closed, and opened at one face where the
case names a point on it, writing each result as STEP. `check.tcl` reads them in DRAWEXE,
prints `checkshape` and `vprops`, makes OpenCASCADE's own: `blend` of the edges nearest
the midpoints arris's edges had, and the sharp offset (`offsetparameter … c i`,
`offsetload`, `offsetperform`) that arris's shell is, and `bcut` either way.

## Measured

| Join | Most L needed | Steepest step | Misclassified at L = 1 | Most B′ needed less band + ⌈k/h⌉ |
| :--- | ---: | ---: | :--- | ---: |
| hard | 0.946 | 1.000 | 0 | 0 |
| quadratic | 0.946 | 1.000 | 0 | 0 |
| round | 1.012 | 1.414 | 2 regions (8 voxels) | −1 |

The 162 cases took 11.07 s in all, at a load of 1.37 over 1 minute and 3.98 over 5 at the
start.

| Corner, k = 1 | Crosses the diagonal at | Most \|join\| on the ball's arc |
| :--- | ---: | ---: |
| quadratic | 0.250000 | 4.289e-2 |
| round | 0.292893 | 1.110e-16 |
| rolling ball | 0.292893 | |

| Solid | Fillet, edges made alone | Together | OpenCASCADE's `blend` | Shell closed | Open |
| :--- | :--- | ---: | ---: | ---: | ---: |
| cube | 12 of 12, r 1 | 975.587014 | 975.587 | 488.000000 | 424.000000 |
| cylinder | 2 of 3 | 772.516703 | 772.517 | 383.274304 | 333.008821 |
| cone | 2 of 3 | 312.050982 | 312.051 | 120.638372 | 116.812306 |
| torus | 0 of 8 | | | refused | |
| sphere | 0 of 5 | | | refused | |
| ell | 18 of 18, r 0.25 | refused | 11.5438 | 6.624000 | 5.952000 |
| bracket 0, the plate | 12 of 12 | 14310.348056 | 14310.3 | 5584.000000 | |
| bracket 1 | 14 of 15 | refused | 8295.73 | 2104.281661 | |
| bracket 2 to 7, the pins | 2 of 3 each | 152.482596 | 152.483 | 116.317887 | |
| bracket 8, 9, tori | 0 of 8 | | | refused | |
| blade | 0 of 84, r 0.1 and 0.02 | | | refused | |
| scroll | 22 of 72, r 0.5 | 86760.213208 | 86760.2 | refused | |

Every arris result was valid to `checkshape`, its volume OpenCASCADE's to the figures
printed, `bcut` either way 0. On analytic solids each solid's fillets and shells took
0.112 s at most. On the scroll, filleting the 72 edges alone took 122.096 s, the slowest 6.447 s, and
the 22 together 117.028 s; on the blade, 1486.354 s at r = 0.1 and 254.387 s at r = 0.02.
The whole run took 2097.69 s and 343244800 bytes at most, at a load of 2.21 and 3.70 at the
start; OpenCASCADE's check 679.89 s.

## What it leaves open

- **Which join.** The quadratic one needs nothing of the band's classification but is not
  a fillet's radius; the round one is, and needs L = √2 declared (its gradient is a sum of
  two unit gradients weighted by a unit vector, at most √2 long).
- **How the operands' band is widened.** B′ = band + ⌈k/h⌉ costs voxels and regions
  growing with k/h, against the budget (ARCHITECTURE.md §5.1).
- **What a B-rep fillet would fillet.** The spike filleted a single solid's edges, not the
  seam a union leaves between two operands, which is what a smooth join would be on the
  B-rep; nor did it compare a B-rep shell with the SDF's. A shell's SDF is the solid less
  its inward offset, which rounds where the solid's concave edges are, where arris's shell
  joins sharp: on the ell they would differ, by an amount not measured.
- **How a graph names an edge.** Not measured; the check named each by a point near it.
