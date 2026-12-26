# ADR-0049: Dual Contouring with a QEF repairs self-intersections locally toward the cell mass point

- **Status**: Accepted
- **Date**: 2026-11-30, amended 2026-12-26

## Context

M7 (ROADMAP.md §2) calls for a public Hermite-derived Dual Contouring mesher that preserves
sharp edges while producing a closed mesh on M1's parts. Q16 asked whether Dual Contouring
with a QEF on stampino's Hermite data is closed and free of self-intersection on M1's parts.

The Q16 spike (`spikes/q16-dc-qef/REPORT.md`, 2026-11-30) measured `surface_nets`,
cell-clamped QEF (`[0, 1]³`) and ADR-0045's relaxed QEF (`RELAXED_LIMIT = 0.5`, `qef.rs`)
on M1's parts (`m1_radial_impeller` and `m1_volute` at `h = 1.0`), M3's `m3_bracket` and
M4's `m4_housing` (`h = 0.5`), sharp-edge fixtures (`box_off`, `box_rot`, `cyl_off`) and
thin/saddle cases (`tpms_gyroid`, `shell_thin06`):

- All three meshers were closed and consistently oriented (`boundary = 0`, `flipped = 0`) on
  every fixture, and QEF produced fewer non-manifold edges/vertices than `surface_nets` in
  every case (`72` vs `88` on `m1_impeller`, `8` vs `20` on `m1_volute`, `6` vs `8` on
  `m3_bracket`, `0` vs `40` on `tpms_gyroid`).
- QEF preserved sharp edges and corners far better than `surface_nets` (`3.39e-8` vs `0.321`
  on `box_off`, `2.26e-8` vs `0.310` on `box_rot`, `1.54e-3` vs `0.261` on `cyl_off`).
- However, both QEF modes produced self-intersecting and degenerate triangles even when
  clamped to `[0, 1]³` (`1189` / `1594` on `m1_impeller`, `2724` / `4820` on `m1_volute`,
  `70` / `86` on `m3_bracket`, `32` / `32` on `m4_housing`, `20` / `54` on `box_rot`),
  whereas `surface_nets` produced `0` on all five.

The Q16b spike (`spikes/q16b-dc-repair/REPORT.md`, 2026-11-30) then tested eight vertex
placement and repair modes on the same nine fixtures:

- Placing every cell vertex at its Hermite crossings' `mass_point` produced `0`
  self-intersections and `0` degenerate triangles across all nine fixtures, confirming that
  the dual-grid Hermite topology is intrinsically intersection-free.
- Best quad-diagonal selection (`diag`) alone eliminated all `32` self-intersections on
  `m4_housing` and cut `m1_volute` from `4820` to `1587` and `box_rot` from `54` to `6`.
- Combining `diag` with bounded local relaxation (`diag_local_relax`: damping only vertices
  of self-intersecting or degenerate triangles halfway toward `mass_point`, up to `8`
  passes) achieved `boundary = 0`, `flipped = 0`, `degen = 0` and `si_total = 0` on all
  nine fixtures in `0` to `2` passes (`0.00%` to `8.98%` of vertices moved), keeping exact
  sharp corners on `box_off` (`3.42e-8`) and `box_rot` (`2.14e-8`), `1.54e-3` rim error on
  `cyl_off`, and adding `0.04` to `0.17` s to full-pipeline release times.

## Decision

Accepted by the owner on 2026-11-30:

1. **Public API**: `stampino::dual_contouring(sdf: &Sdf) -> Result<Mesh, EvalError>` builds
   a sharp-feature-preserving triangle mesh from `sdf.hermite`, returning
   `EvalError::NoHermite` when `sdf.hermite` is `None`. `surface_nets(&sdf)` remains as the
   fast SDF-only mesher requiring no Hermite data.
2. **Algorithm (`diag_local_relax`)**:
   - Each dual cell solves the 3×3 QEF with `qef.rs`'s shared solver (`EIGEN_THRESHOLD = 1e-2`,
     `RELAXED_LIMIT = 0.5`, `RELAXED_RMS = 1e-3`) while retaining its Hermite crossings'
     `mass_point`.
   - Each dual quad is split along whichever diagonal (`(q0, q2)` vs `(q1, q3)`) maximizes
     the unit-normal dot product of its two triangles (rejecting degenerate splits).
   - Bounded local repair (at most `8` passes) detects degenerate triangles (`area < 1e-18`)
     and self-intersecting triangle pairs via a spatial hash grid (deduplicating candidate
     pairs without a global pair `HashSet`), damps only incident vertices halfway toward
     `mass_point` (snapping to `mass_point` on the final pass), and stops as soon as zero
     defects remain.
3. **Internal `qef::dc_mesh` stays unchanged**: ADR-0045's Euclidean distance and surface
   area paths (`redistance`, `Offset`, `Shell`, `Blend`, `thin_walls`, `thickness_field`,
   `surface_area`) keep `qef::dc_mesh` directly without the repair pass, since they do not
   require self-intersection freedom.
4. **Known limit**: single-vertex-per-cell Dual Contouring can still emit non-manifold edges
   and pinch vertices on sub-voxel thin features or saddles (fewer than `surface_nets` on
   every measured fixture). Manifold vertex splitting is deferred unless a downstream
   consumer requires strict 2-manifoldness.

## Consequences

- Q16 left ROADMAP.md §3, and M7's Q16 spike item was checked off.
- `dual_contouring` (`qef.rs`, `repair.rs`, `tests/dual_contouring.rs`) and `ARCHITECTURE.md`
  §5.1 landed on 2026-11-30, using a flat sorted spatial grid with canonical-cell pair
  deduplication (zero global pair `HashSet`, `68059136` bytes peak RSS on
  `tests/dual_contouring.rs`).
- Both meshes are `pentola::contour`'s since 2026-12-26 (ADR-0060), which took the algorithm
  of item 2 with its constants: `repair.rs` and the solver of `qef.rs` are gone, and
  `qef::dc_mesh` (item 3) asks for the mesh without the repair. pentola's repair works in
  voxels, not world units, so its tolerances are relative to the voxel, and a few quads take
  the other diagonal, 12 of the bracket's and 6 of the housing's (`spikes/q39c-pentola311`).
