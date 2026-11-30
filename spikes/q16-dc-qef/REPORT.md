# QEF Dual Contouring: closedness, manifoldness, self-intersection and sharp edges

Q16 (ROADMAP.md §3, M7), run 2026-11-30 against stampino at commit `12ef35a`, its plan
approved by the owner in the session. It reads no code from outside the repository. Every
figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q16-dc-qef/run.sh >> spikes/q16-dc-qef/OUTPUT.txt 2>&1
```

## The question

ROADMAP.md §3 (Q16): *Is Dual Contouring with a QEF on stampino's Hermite data closed and
free of self-intersection on M1's parts?*

This spike compares three meshers through the product's own `stampino::evaluate` and
`stampino::write_stl` on a copy of `HEAD` (`git archive HEAD` with `qef_expose.patch`
exposing `qef.rs`'s solver directly):

- **`surface_nets`**: `stampino::surface_nets(&sdf)` (baseline).
- **`qef_clamped`**: `qef.rs`'s QEF solver with every cell vertex clamped to `[0, 1]³` (Q16's
  current proposal).
- **`qef_relaxed`**: `qef.rs`'s `dc_mesh` as-is (low-residual vertices kept up to half a cell
  outside `[0, 1]³`, ADR-0045).

## Decision rule (set before measuring)

Adopt `qef_clamped` or `qef_relaxed` directly for M7 (without topology repair) if it achieves
`boundary = 0`, `nm_e = 0`, `flipped = 0` and `si_total = 0` across Group 1 (M1, M3 and M4
parts) and Group 2 (sharp-edge fixtures), while cutting sharp-edge and corner errors to under
half of `surface_nets`. Otherwise, report counts and failure modes so the owner can decide
between a follow-up mitigation spike or documenting the limits.

**Outcome of the rule**: **neither `qef_clamped` nor `qef_relaxed` met `si_total = 0` or
`nm_e = 0` on M1's parts.** Both QEF modes are closed and consistently oriented
(`boundary = 0`, `flipped = 0`) on every fixture and preserve sharp edges far better than
`surface_nets`, and both produce fewer non-manifold edges/vertices than `surface_nets`.
However, even cell-clamped QEF produces `1189` self-intersecting triangle pairs on
`m1_impeller`, `2724` on `m1_volute`, `70` on `m3_bracket`, `32` on `m4_housing` and `20` on
`box_rot`, where `surface_nets` produces `0` on all five.

## Checker self-verification

Before measuring fixtures, the mesh topology and spatial-hash self-intersection checker was
verified on seven synthetic meshes (`OUTPUT.txt`):

- watertight unit cube: `cube_vol = 1.000000`, all defect counts `0`;
- cube missing one triangle: `open_b = 3`;
- cube with one inverted triangle: `flip_f = 3`;
- two tetrahedra sharing one apex: `pinch_nmv = 1`;
- two crossing disjoint triangles: `cross_sid = 1`;
- two triangles sharing one vertex with piercing opposite edge: `pierce_siv = 1`;
- two triangles sharing an edge folded coplanarly: `fold_sie = 1`.

## Findings

### Group 1: M1, M3 and M4 parts

Every mesh had `boundary = 0`, `flipped = 0`, positive `vol` and valid binary STL output.

| Part (`h`) | Mode | `tris` | `degen` | `nm_e` | `nm_v` | `si_total` (`si_d` / `si_v` / `si_e`) | `vol` |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `m1_impeller` (`1.00`) | `surface_nets` | `34300` | `0` | `88` | `110` | `0` (`0` / `0` / `0`) | `2.018000e4` |
| `m1_impeller` (`1.00`) | `qef_clamped` | `34448` | `20` | `72` | `80` | `1189` (`775` / `107` / `307`) | `2.040778e4` |
| `m1_impeller` (`1.00`) | `qef_relaxed` | `34448` | `4` | `72` | `80` | `1594` (`995` / `402` / `197`) | `2.040822e4` |
| `m1_volute` (`1.00`) | `surface_nets` | `82080` | `0` | `20` | `40` | `0` (`0` / `0` / `0`) | `3.983978e4` |
| `m1_volute` (`1.00`) | `qef_clamped` | `82036` | `4` | `8` | `16` | `2724` (`1398` / `918` / `408`) | `4.018611e4` |
| `m1_volute` (`1.00`) | `qef_relaxed` | `82036` | `4` | `8` | `16` | `4820` (`2658` / `2001` / `161`) | `4.020069e4` |
| `m3_bracket` (`0.50`) | `surface_nets` | `84368` | `0` | `8` | `16` | `0` (`0` / `0` / `0`) | `2.482665e4` |
| `m3_bracket` (`0.50`) | `qef_clamped` | `84028` | `9` | `6` | `12` | `70` (`37` / `20` / `13`) | `2.489481e4` |
| `m3_bracket` (`0.50`) | `qef_relaxed` | `84028` | `5` | `6` | `12` | `86` (`39` / `30` / `17`) | `2.489489e4` |
| `m4_housing` (`0.50`) | `surface_nets` | `80512` | `0` | `0` | `0` | `0` (`0` / `0` / `0`) | `1.014225e4` |
| `m4_housing` (`0.50`) | `qef_clamped` | `80320` | `0` | `0` | `0` | `32` (`8` / `16` / `8`) | `1.015301e4` |
| `m4_housing` (`0.50`) | `qef_relaxed` | `80320` | `0` | `0` | `0` | `32` (`8` / `16` / `8`) | `1.015302e4` |

### Group 2: Sharp-edge and corner accuracy (`h = 0.50`)

All nine meshes had `boundary = 0`, `flipped = 0` and `degen = 0`.

| Fixture | Mode | `nm_e` | `nm_v` | `si_total` | `max_surf` | `max_edge` | `max_corner` |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `box_off` | `surface_nets` | `0` | `0` | `0` | `2.300000e-1` | `3.214933e-1` | `4.625739e-1` |
| `box_off` | `qef_clamped` | `0` | `0` | `0` | `3.421950e-8` | `3.388565e-8` | `3.421950e-8` |
| `box_off` | `qef_relaxed` | `0` | `0` | `0` | `3.421950e-8` | `3.388565e-8` | `3.421950e-8` |
| `box_rot` | `surface_nets` | `1` | `2` | `0` | `2.076156e-1` | `3.104517e-1` | `4.267574e-1` |
| `box_rot` | `qef_clamped` | `1` | `2` | `20` | `3.542111e-2` | `1.138851e-1` | `7.528745e-2` |
| `box_rot` | `qef_relaxed` | `1` | `2` | `54` | `2.774144e-8` | `2.258790e-8` | `2.139628e-8` |
| `cyl_off` | `surface_nets` | `0` | `0` | `0` | `1.754640e-1` | `2.606463e-1` | — |
| `cyl_off` | `qef_clamped` | `0` | `0` | `0` | `9.301360e-3` | `1.983797e-2` | — |
| `cyl_off` | `qef_relaxed` | `0` | `0` | `0` | `9.301360e-3` | `1.536635e-3` | — |

### Group 3: Thin-wall and saddle stress cases (`h = 0.50`)

All six meshes had `boundary = 0`, `flipped = 0` and `degen = 0`.

| Fixture | Mode | `tris` | `nm_e` | `nm_v` | `si_total` (`si_d` / `si_v` / `si_e`) | `vol` |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `tpms_gyroid` | `surface_nets` | `8960` | `40` | `80` | `56` (`0` / `0` / `56`) | `2.892996e2` |
| `tpms_gyroid` | `qef_clamped` | `8304` | `0` | `0` | `0` (`0` / `0` / `0`) | `3.032224e2` |
| `tpms_gyroid` | `qef_relaxed` | `8304` | `0` | `0` | `4` (`2` / `1` / `1`) | `3.033550e2` |
| `shell_thin06` | `surface_nets` | `8544` | `0` | `0` | `0` (`0` / `0` / `0`) | `2.953869e2` |
| `shell_thin06` | `qef_clamped` | `8544` | `0` | `0` | `0` (`0` / `0` / `0`) | `3.185280e2` |
| `shell_thin06` | `qef_relaxed` | `8544` | `0` | `0` | `0` (`0` / `0` / `0`) | `3.185280e2` |

### Group 4: Mesher-only time and full-pipeline timings (`--release`)

Mesher-only time after `evaluate` (single in-process run, ms):

| Part (`h`) | `sn_ms` | `qef_clamped_ms` | `qef_relaxed_ms` |
| :--- | :--- | :--- | :--- |
| `m1_impeller` (`1.00`) | `9.317` | `9.952` | `9.923` |
| `m1_volute` (`1.00`) | `22.884` | `31.726` | `30.996` |
| `m3_bracket` (`0.50`) | `24.979` | `26.535` | `26.165` |
| `m4_housing` (`0.50`) | `19.919` | `22.583` | `22.274` |

Full pipeline (`evaluate` + mesh + `write_stl`, `scripts/audit/timed.py --wait`, start load
`2.15` to `2.38`):

| Part | Mode | Real (s) | User (s) | Instructions retired | Max RSS (bytes) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `m1_impeller` | `surface_nets` | `0.66` | `4.94` | `38261675860` | `11091968` |
| `m1_impeller` | `qef_clamped` | `8.87` | `82.87` | `621661139248` | `19218432` |
| `m1_impeller` | `qef_relaxed` | `8.89` | `82.77` | `621663847600` | `19218432` |
| `m1_volute` | `surface_nets` | `0.06` | `0.21` | `2335738238` | `17809408` |
| `m1_volute` | `qef_clamped` | `0.17` | `1.06` | `13693542213` | `40026112` |
| `m1_volute` | `qef_relaxed` | `0.17` | `1.07` | `13697435259` | `40026112` |
| `m3_bracket` | `surface_nets` | `0.06` | `0.16` | `2636549629` | `22396928` |
| `m3_bracket` | `qef_clamped` | `0.20` | `0.95` | `14579172305` | `40271872` |
| `m3_bracket` | `qef_relaxed` | `0.20` | `0.95` | `14580202158` | `40681472` |
| `m4_housing` | `surface_nets` | `1.31` | `10.60` | `214214369655` | `43646976` |
| `m4_housing` | `qef_clamped` | `2.31` | `19.56` | `391269275007` | `45449216` |
| `m4_housing` | `qef_relaxed` | `2.20` | `19.69` | `391089110826` | `44662784` |

## What this spike did not measure

- Exact cause breakdown of each self-intersection in `qef_clamped` (boundary-face clamping
  collisions vs quad-diagonal choice vs saddle/ill-conditioned QEF cells; **unverified**).
- Self-intersection mitigations (mass-point fallback on inverted/intersecting quads,
  quad-diagonal selection, or Manifold Dual Contouring vertex splitting).
- Finer resolutions on `m1_impeller` and `m1_volute` (measured at M1's acceptance `h = 1.00`).
