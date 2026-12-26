# ADR-0036: A shell is hollowed by the distance to its mesh

- **Status**: Amended
- **Date**: 2026-11-09, rewritten 2026-11-23, amended 2026-11-29

## Context

M4 adds a shell node: a solid hollowed to a closed wall of a thickness t (ROADMAP.md §2).
ADR-0035 left its field to the unit's plan. A wall is max(e, −e − t), e the solid's
signed distance; stampino's φ is that distance outside a solid but not always inside:
within a union it is min(a, b), shallower than the depth near a seam, and a blend's or a
thickening's φ is no distance either.

The plan's probe (2026-11-09) hollowed an L made as the union of two boxes, 10 by 3 and 8
high, to t = 1, against the same L as one extruded polygon, whose φ is exact inside, at
every voxel inside it:

| Field | Voxel 0.5 | Voxel 0.25 |
| :--- | ---: | ---: |
| (a) from φ: max(φ, −φ − t) | 0.5000 off | 0.4660 |
| (b) φ within the band, the mesh's distance past it, as `offset` | 0.5000 | 0.2589 |
| (c) the distance to the zero set's `surface_nets` mesh throughout | 0.1768 | 0.0884 |

(a) and (b) are off by however much shallower φ is, whatever t; (c) by the mesh cutting a
sharp edge, about 0.35 of a voxel. An inward offset from the mesh took 0.508 s on M3's
bracket at a voxel of 0.5 and t = 2, 0.975 s at t = 30, and 0.171 s on M1's impeller at
a voxel of 1, in a release build.

## Decision

The human decided (2026-11-09), each the proposal put:

1. **The wall from the mesh, (c).** Inside the solid its value is max(d, −d − t), d the
   signed distance to the solid's zero set as `surface_nets` meshes it, within the band as
   past it; over (a), cheaper and exact where φ is, but up to 0.5 thicker at a union's
   seam here.
2. **No openings.** A shell is closed; a hole is a difference with another solid. Naming
   a face to open is Q17's question of naming.
3. **No Hermite data** for a graph holding a shell (`EvalError::NoHermite`), until its
   unit, as a blend's.
4. **A crossing's differences hold each shell in its region** (2026-11-23, the owner
   deciding on Q25). Where a field is found numerically a crossing's normal is the whole
   field's central differences (ADR-0020); a shell's wall there took the solid's φ outside
   it and the mesh's distance inside, so that an outer crossing's differences reached the
   mesh's distance and its normal lay up to 0.936 rad off the solid's, every one off on a
   blade hollowed at a voxel of 0.25 (`spikes/q25-shell-normal`). The differences now take
   each shell as it is at the crossing: its wall where its inner surface decides there,
   its solid's φ elsewhere. The owner chose differencing the solid's φ alone; measured on
   a blade through a shell's cavity it took the cavity's crossings to `NoNormal`, and the
   owner then chose the region held, which gave the solid's φ's bits on every hollowed
   fixture and HEAD's on the cavity, a sheet's shell and a cylinder's. A wall about a
   voxel thick, whose mesh lies past t/2 from the solid's surface, had its inner surface
   decide some outer crossings, 24 of 181 on a blade 0.6 thick at a voxel of 0.5 and 6 of
   2958 on a scroll, which the owner first recorded as a limit; the fifth decision removed
   it.
5. **The solid within a thousandth of t of its surface** (2026-11-23, the owner deciding on
   Q26). Where the mesh lay past t/2 inside the solid's surface the wall jumped there, from
   φ to −d − t; the bisection settled on the jump and the inner surface decided it, its
   normal into the cavity: a gyroid's sheet hollowed to 0.2 at a voxel of 0.5 was refused
   as `NoNormal`, 258 crossings so, Schwarz's D 46, and the sheets' and Q25's outer normals
   lay off (`spikes/q26-sheet-shell-normal`). The shell now takes the solid's value and term
   within a thousandth of t inside its surface, the mesh's distance deeper, the inner
   surface's place unchanged. The owner chose a fix at the root; the solid's φ within t/2,
   measured first, failed a union's seam, φ there shallower than the depth, and grew the
   gyroid's `NoNormal`; a thousandth left no crossing `NoNormal` or off, changed no wall's
   value but 34 voxels by 4.8 × 10⁻⁴ at most among six shells, and passed the suite.
6. **One foot search** (2026-11-23, the owner deciding on Q27). The inner surface's foot
   was found by a search of its own beside the TPMS sheet's: whole moves, a stop relative
   to the distance, 20 moves and a check that the foot's direction lie within 10⁻⁶ rad of
   the surface's normal, the amendment's (iv) below. `foot.rs` now holds one, the sheet's:
   half moves, a stop of 10⁻¹² of a length its caller gives, the period or the search's
   reach, and 200 moves, no check, a foot taken only once settled, which lies along the
   normal. Used for both, it kept every figure of both, HEAD's Hermite data to the bit on
   three sheets and three shells; the shell's search lost feet on the sheets and turned
   their normals up to 0.242 rad (`spikes/q27-foot-search`). The amendment's 20 moves and
   its check are no longer used.

## Consequences

- Outside the solid the shell keeps the solid's φ: the mesh cuts a convex edge too, and
  its distance there was found up to about 0.1 off a cylinder's and the L's while the unit
  was written, where φ is exact. The regions within t and the band of the solid's leaves
  are made leaves, its tiles farther in left to the background, the cavity; the grid is
  `pentola`'s since 2026-12-27 (ADR-0060).
- A point is decided by the solid where d ≥ −t/2, by the shell past it, the inner surface.
- The inner surface's regions are counted against the budget, as many as the box of the
  shapes the solid reaches holds.
- The thickness is scaled with the shell's placement.
- A shell has no B-rep (ADR-0013, ADR-0035).

## Amendment (2026-11-10, the shell's Hermite data)

Planned and approved by the human (2026-11-09), the second unit of Hermite data for M4's
nodes, after the blend's (ADR-0035, amended). `EvalError::NoHermite` is gone.

- **The outer surface is the solid's.** Where d ≥ −t/2 a crossing's value, gradient and
  group are the solid's own; its fraction is the wall's, the solid's φ there.
- **The inner surface's normal from its foot, (iv).** The human chose it over (i), the
  direction from the mesh's nearest point q, which carries the mesh's error into every
  normal. q is projected onto the solid's surface by four
  Newton steps on the solid's own φ and gradient, then moved along the surface towards the
  point p's foot, each move followed by as many steps, up to 20 and until a move would
  turn p − s by less than 10⁻¹²; the normal is p − s, s the foot reached, where it lies
  within 10⁻⁶ rad of the surface's normal at s, and p − q otherwise, as at a concave edge,
  whose foot is an edge the moves do not settle on, or where the solid's gradient is none,
  a field found numerically, or zero (the review of 2026-11-09, its #8).
- **Its own group.** The inner surface's crossings are named `shell<node>:inner` after the
  shell's path, as the human chose: the solid has no face there.
- **The mesh kept.** Evaluation keeps the shell's mesh where Hermite data is asked for, as
  a TPMS's sheet, and the wall's sources reuse the inner flags its values found, one
  search for each voxel (the review's #10).

The human removed two further conditions on a foot (2026-11-10), each measured never to
decide one: that it lie within half a voxel of the mesh's nearest point's distance, and
that |φ| there be below 10⁻⁹. Neither changed a normal among 30 shells at a voxel of 0.25:
an L, a cross and a step of boxes, a box less a cylinder, two cylinders and a slab 2.6
thick, at three moves off the lattice and t = 1, and the slab, the L and the hole at
t = 1.25 and 2. The 0.179 rad that had first called for the former was the test's
before its normals were checked only where the exact one is steady.

Measured as it was written (2026-11-10, `tests/hermite_shell.rs`), against the exact
distance e by its closed form at a voxel of 0.25 and t = 1, each solid moved off the
lattice:

- A cylinder of radius 5, 8 high: outer crossings within 10⁻⁶ of the exact wall's
  fraction and normal; inner normals within 3.65e-8 rad.
- The L of two boxes, 6 high: inner crossings within 0.09 of e = −t, the mesh's error;
  inner normals within 0.0590 rad where the exact gradient turns less than 0.05 within
  that error either way; the plan's 0.0768 was at lattice points. Within that error of a
  crease, where the offsets of a concave edge and a face meet, a crossing may lie on
  either side and take either side's normal, up to 90° off at the place it was found.

The point field clamps the wall to the band at each step as the grid does. Since clamping
commutes with every join at the band and wider (ADR-0035), no value at the root changes
without it: a break removing it is not caught, and none is kept.

## Amendment (2026-11-29, Hermite-QEF surface, Unit Q30-2)

Under ADR-0045, `Shell(S, t)` moved from `surface_nets` to the shared Hermite-QEF Dual
Contouring surface `qef::dc_mesh` built from the operand's `Hermite` data, evaluated as
`max(d_QEF(S), −d_QEF(S) − t)` both outside and inside the solid (`d_QEF` signed by the
operand's φ, preserving sign as `−EPSILON` when `solid < 0` and `distance == 0`):

- **Sharp-feature accuracy**: on the L union of two boxes at `h = 0.25` (`tests/shell.rs`),
  maximum SDF error dropped from `0.0884` to `2.69e-8` (`f32` rounding); on M4's housing
  box (`tests/acceptance_m4.rs`, `h = 0.5`), edge error dropped from `0.1450` to `5.31e-8`;
  on the hollowed cylinder (`h = 0.25`), error dropped to `1.64e-3` (O(h²)). Inner Hermite
  crossings on the L union dropped from `0.0884` / `0.0590 rad` to `7.15e-9` / `0.0 rad`,
  and on the cylinder to `1.71e-3` / `3.33e-8 rad`.
- **Q25 and Q26 retained by measurement**: ADR-0045 expected both workarounds to become
  unnecessary, but measurement on the prototype corrected that claim:
  - removing Q25 (`phi_held`) failed `a_shell_of_a_blade_crosses_outside_where_the_blade_does`
    on `387` of `420` outer crossings, because on a curved numerical field `∂S_QEF` lies O(h²)
    from `{φ = 0}` so `d_QEF` jumps by `2·dist` across `{φ = 0}` and breaks central
    differences;
  - removing Q26 (`SOLID_LAYER = 1e-3`) failed `a_thin_shell_of_a_blade_crosses_outside_where_the_blade_does`
    with `NoNormal`, because on a sub-voxel feature (`0.6` thick at `h = 0.5`, `t = 0.2`)
    `∂S_QEF` can still lie more than `t/2` from `{φ = 0}`.
  `Side::Solid` now applies only within `−SOLID_LAYER·t ≤ solid < 0` (the outside uses
  `d_QEF`), and Q25's `phi_held` remains in place.
- **Inner normal at settled foot**: because `qef::dc_mesh` places flat caps at machine
  precision, an inner offset face can lie on a lattice plane where `p − s` retains `~1e-16`
  tangential noise from `foot::foot`'s stopping tolerance (`1e-12`), causing `pointing` to
  reject the normal as `NoNormal` on `a_blade_through_a_shell_s_cavity_keeps_its_normals`
  and `a_pattern_or_a_move_of_a_shell_crosses_where_its_copies_do`. At a settled foot `s`,
  `inner_normal` now takes `−∇φ(s)` directly (falling back to `p − s` when the gradient is
  not finite or zero).
