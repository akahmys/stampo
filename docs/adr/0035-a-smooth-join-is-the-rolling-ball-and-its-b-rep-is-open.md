# ADR-0035: A smooth join is the rolling ball, and its B-rep is left open

- **Status**: Accepted
- **Date**: 2026-11-09, rewritten 2026-11-30, 2026-12-02 and 2026-12-05

## Context

M4 added smooth unions, differences and intersections of a radius `r` and fillets
(ROADMAP.md §2). The Q13 spike (`spikes/q13-smooth/REPORT.md`, 2026-11-09) measured the
quadratic smooth minimum against the round join
`max(r, min(a, b)) − |(max(r − a, 0), max(r − b, 0))|` across three solid pairs, three
operations and radii `0.25` to `3` at `h = 0.25`: the round join matched the rolling ball
between two planes to `1.110e-16` while the quadratic one crossed a right corner's diagonal at
`0.250000` instead of `0.292893`. Clamping to any `c ≥ r` commutes with the round join, so
operands needed a band of `max(band, ⌈r·s/h⌉)` voxels (narrowed once at the root) and no
region classification by Lipschitz constant. arris 0.9.1 refused NURBS fillets, seams and
some corners, leaving B-rep fillets and shells open (Q17).

Under ADR-0045 (2026-11-29), φ defines sign and zero set only, never Euclidean distance away
from the boundary. A probe on `39910a8` (2026-11-30) showed that reading raw φ in
`Node::Blend` gave a different shape when an operand was built as a union of two boxes instead
of one box (30 voxels of different sign at `r = 0.75`). The Q31 spike
(`spikes/q31-blend-distance/REPORT.md`, 2026-11-30) compared `current` (raw φ, option c),
`always_qef` (Hermite-QEF redistancing on every operand, option a) and `structural`
(Hermite-QEF only on operands that are not a single exact-distance primitive, option d):

- **Seam probe** (12 cases, on- and off-lattice, `h = 0.25`, `r` in `{0.75, 1.50}`): `current`
  had up to 30 sign disagreements (`1.728h`); both `always_qef` and `structural` had 0 sign
  disagreements and matched the single-box closed form within `7.957e-8` (`f32` rounding).
- **Existing Q13 pairs** (`tests/blend.rs`, 18 cases): `structural` was bit-identical to
  `current` (0 bit diffs, zero overhead); `always_qef` introduced up to `6.359e-3` (`0.0254h`)
  error and 16 sign disagreements on curved cylinders, exceeding `2.383e-6`.
- **Nested 3-box blend** (`h = 0.25`): `current` had 28 sign disagreements with a single box
  (inner blend's φ is not a distance) and 52 with a union; both `always_qef` and `structural`
  reduced both to 4 (`0.072h`, within the reference's `0.081h` discretisation).
- **Timings (`timed.py --wait`)**: on `m4_housing.json` (`h = 0.5`, `Shell` + 2 nested
  blends), `current` took `0.13` s, `always_qef` `1.29` s and `structural` `1.28` s.

## Decision

The owner decided on 2026-11-09 (Q13) and on 2026-11-30 (Q31, option d), rewriting this record
in place:

1. **Rolling-ball node**: `Node::Blend` joins two solids by union, difference or intersection
   using the round join formula in `f64`, with radius scaled by placement. The graph is
   evaluated at `max(band, ⌈r·s/h⌉)` and narrowed once at the root; its topology
   follows the hard Boolean's. A fillet on the SDF is a round join, not a separate node.
2. **Operand distances selected structurally (Q31 option d, PLANNING.md §2 item 4)**:
   - An operand whose subgraph is structurally a single exact-distance primitive (`Cylinder`,
     `Extrusion` or `Revolution`, wrapped only in `Transform` or `Composite`) supplies its
     analytic φ directly.
   - Every other solid operand (`Union`, `Difference`, `Intersection`, `CircularPattern`,
     `LinearPattern`, `Thickening`, `Scroll`, `Tpms`, `Blend`, `Shell`, `Offset`, `Opening`,
     `Closing`) is redistanced via its Hermite-QEF surface (`d_QEF`, ADR-0045) at the widened
     band before the rolling-ball join. The classifier matches every `Node` variant
     exhaustively (no wildcard), so any future node kind must be explicitly classified.
   - Two paths for one purpose (analytic φ vs `d_QEF`) were chosen over `always_qef` to keep
     single primitives exact and zero-overhead while eliminating seam and nesting defects.
3. **Hermite data**: where both operands lie within `r`, the rolling ball decides a crossing
   under group `blend<node>:fillet` with unit-normalized gradient; elsewhere the hard Boolean
   decides. The pointwise field uses the same per-operand distance choice as the grid.
   Where an operand is redistanced, the fillet's normal is taken by its operands' feet
   (ADR-0020), where it was the whole field's central differences, and its own gradient where
   those did not serve, the owner deciding (2026-12-02) after M9's input boundary review found
   chains of four blends or chamfers of cubes whose faces lie on the lattice refused with
   `NoNormal`, the differences at a crossing in a face's plane straddling the face
   (`xtask boundary b2 4`, `c2 4`; ADR-0043).
4. **No B-rep**: `Node::Blend`, `Node::Chamfer` (ADR-0054) and `Node::Shell` (ADR-0036) are
   `SdfOnly` (ADR-0013), by the rule approved with Q17's spike's plan (2026-12-05): a kind
   has a B-rep when arris builds every fixture of it, valid at `Level::Full` and to
   OpenCASCADE, each point on it within 1e-4 of the SDF's zero set (or ten times the
   SDF's own error) and its volume within ADR-0047's estimate. The spike
   (`spikes/q17-blend-shell/REPORT.md`, at `726994f`, arris 0.9.1 and 0.13.0 alike) found
   each kind failing so:
   - **Where it agrees**: arris's fillet and bevel of a seam at right angles between
     planes and cylinders, convex or concave, lay on the SDF's to `1.110e-15`, and its
     shell of a box and of a cylinder on the SDF's within the SDF's own error.
   - **Corners**: where seams meet an operand's edge arris mitres the fillets and the SDF
     rolls the ball around the edge, up to `9.314e-2` apart at `r = 1.037` (a bevel,
     `1.892e-1`).
   - **Angles**: the round join is the rolling ball, and the bevel the plane at `c` from
     each face, only where the operands' normals are 90° apart; at 60° and 120° arris's
     fillets lay `1.656e-1` and `2.159e-1` off the SDF's along their whole length, and
     arris refused the four seams together (`Blend(VertexBlend)`).
   - **NURBS**: a hub's cylinder's seams with a blade were refused, together and each
     alone, as between two NURBS surfaces; a sphere's shell as `Offset(NoExactOffset)`.
   - **Concave edges**: arris's shell joins its inner wall sharp behind a concave edge
     where the SDF's is rounded, `2.953e-1` apart at a thickness of `0.713`.

   A graph names a seam by its two faces' names: the edges between two operands' faces,
   by the names the product gives them, were the seams the operands' fields find on every
   fixture; the SDF names the new faces `blend#N:fillet`, `chamfer#N:bevel` and
   `shell#N:inner`. A B-rep for these kinds would need the SDF's joins and arris's to meet
   at corners, at every angle and on NURBS faces; neither was changed, and no question is
   open for it.

## Consequences

- Existing single-primitive blend tests (`tests/blend.rs`) stay bit-identical at their
  `2.383e-6` tolerance.
- Compound and nested blends satisfy ADR-0045 item 1 within QEF's resolution contract
  (`f32` rounding on resolved axis-aligned edges, `O(h²)` on smooth curved surfaces, `O(h)` on
  features thinner than `h` such as a blade tapering below `h`).
- `tests/acceptance_m4.rs` (`m4_housing.json`) has its reference updated in the implementation
  unit where the `Shell` and inner `Blend` operands are now redistanced (`sign_diffs = 0`,
  `max_diff = 0.500` in the band).
- Non-overlapping patterns are conservatively redistanced via QEF; curved shapes built as
  unions vs single primitives may differ by QEF's `O(h²)` discretisation (`~0.025h` at
  `h = 0.25`).
- Q31's quiet timings also closed ADR-0045's unmeasured gap (`m3` `redistance` `0.28` s; `m1`
  `redistance` `9.21` s, of which `8.97` s is `eval_hermite`).
- Implementation, `ARCHITECTURE.md` and `ROADMAP.md` §3 updates follow in the next unit.
