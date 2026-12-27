# ADR-0054: A chamfer cuts at its distance from the other face, as a node of its own

- **Status**: Accepted
- **Date**: 2026-12-02

## Context

M9 adds a chamfer, a CSG join with SDF output only, the counterpart of `Blend` (ADR-0035),
symmetric `c` and asymmetric `(c1, c2)` considered (ROADMAP.md, M9). Q35
(`spikes/q35-chamfer`) wrote every chamfer in a union's form, union(a, b) =
min(a, b, (a + b − c·k)/√2), and measured three meanings of `c`: `distance` from the other
face (k = 1), `setback` along each face from the edge (k = sin α, Onshape's) and `offset`
faces (k = 1 + cos α, SOLIDWORKS's Offset Face). The CAD help read did not settle which a
drawing means; drafting standards were not read, their text sold.

Q35's part 1 found `distance` within every bound: its field takes no gradient, so its zero
set moved by `1.192e-8` with a grid's gradients (f32's rounding) and by none where an
operand's gradient jumps, and its band is (1 + 1/√2)·c at every angle; its length along a
face is c / sin α, `1.154701`·c at 60° and 120°. `setback` moved by `1.081e-4` at h 0.25 and
stepped by `7.920520e-4` past an operand's own edge; `offset` by `4.314e-4` and
`3.817612e-3`, all past the 10⁻⁴ its rule allowed. Its part 2 ran `distance` alone through
the product, by patching `Blend`'s round join: on an L, a slot, a slab at 60° and 120° and
a tilted cut of a cylinder, Hermite data matched the reference to f32's rounding, and
`dual_contouring` kept each bevel edge clear of corners within `0.0992` of a voxel.

## Decision

- `c` is the distance of the bevel's edge from the other face, the owner's choice after
  part 1 (2026-12-02). Its length along a face is c / sin α for a wedge of angle α, `c`
  only at 90°; documentation states this.
- `Node::Chamfer(Chamfer)` (`Role::Joined(Joined::Chamfer)`, `has_brep() == false`) holds
  a `BlendOperation`, two operands and two distances, `c1` and `c2`, each finite and
  positive; `Chamfer::new(operation, a, b, c)` sets both to `c`. `c1` is the bevel edge's
  distance from `b`'s face on `a`'s, `c2` from `a`'s on `b`'s. A node of its own rather
  than a kind on `Blend` was the owner's choice (2026-12-02), so that a graph tells a round
  from a bevel and `Blend`'s canonical form is unchanged. Canonical serialization adds
  `"Chamfer"` within `FORMAT = 4`.
- The union's field is min(a, b, β), β = (c1·a + c2·b − c1·c2) / √(c1² + c2²), zero
  at (a, b) = (0, c1) and (c2, 0), the distance to the plane through the two edges when
  the faces meet at 90°; for `c1 = c2 = c`
  it is Q35's (a + b − c)/√2. The difference and the intersection are the same of negated
  distances, as a blend's. Asymmetric distances were the owner's choice (2026-12-02); Q35
  measured none, so their bounds are measured by the implementation's tests, not assumed.
- Its operands are needed to c1·c2 / (c1 + c2 − √(c1² + c2²)), (1 + 1/√2)·c when
  symmetric, the band at which clamping them commutes with the chamfer (Q35: `1.71` of `c`
  measured in steps of a hundredth); `band::widened` takes it as it takes a blend's radius.
- Everything else is a blend's: operands redistanced by ADR-0035's structural choice, the
  grid join and the pointwise field (`f64` and duals) by the same paths with the bevel in
  the round join's place, Hermite normals by its operands' feet (ADR-0020), and crossings on the
  bevel in a group of their own, `chamfer<node>:bevel`.

## Consequences

`Chamfer` and `Blend` share their paths in `grid::csg` and `point`, differing in the third
term and its band. |∇φ| reaches `1.224745` at 120° under the symmetric field (ADR-0045:
φ defines the sign and the zero set). One vertex per cell leaves `dual_contouring`'s
vertices up to `0.2690` of a voxel off where a bevel ends against a third face beside an
operand's own edge, and `0.1750` where it joins an operand's convex edge and corner (Q35);
the M9 acceptance's sharp bevel edges are judged clear of corners. `setback`, a user's
length along a face, is not offered: it needs the operands' gradients where the grid join
and the pointwise field take values alone, and moved past 10⁻⁴ where they are found on a
grid. Not measured by Q35: asymmetric distances, angles but 60°, 90° and 120° on planes,
nested chamfers, a chamfer of a blend, and the time a chamfer costs against a blend's.

## Done so far

- `Node::Chamfer` (`Chamfer::new`, `Chamfer::asymmetric`, `Joined::Chamfer`), its checks,
  canonical serialization and `read_graph` seed and dictionary; in `stampino` the grid
  join's `Join::Bevel`, its band by `Join::reach`, the pointwise field and Hermite data's
  `chamfer<node>:bevel`, the blend's and the chamfer's operands redistanced by one test,
  `Joined::smooth`; `tests/chamfer.rs`, against the reference on Q35's four fixtures, two
  with distances apart and one wider than the band: every leaf voxel within `5.96e-8`,
  fractions within `5.94e-8`, normals within `1.31e-7` rad (2026-12-02).
- The M9 acceptance's bevel edges: `dual_contouring`'s mesh of each fixture closed, its
  bevel's edge vertices clear of corners within `0.0992` of a voxel of the zero set
  (`0.0700` on planes), every vertex within `0.2081` (2026-12-02).
