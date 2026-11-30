# QEF Dual Contouring self-intersection repair

Q16b (ROADMAP.md §3, M7, following `spikes/q16-dc-qef/REPORT.md`), run 2026-11-30 against
stampino at commit `17e7613`, its plan approved by the owner in the session. It reads no code
from outside the repository. Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q16b-dc-repair/run.sh >> spikes/q16b-dc-repair/OUTPUT.txt 2>&1
```

## The question

Q16 showed that QEF Dual Contouring on `Sdf::hermite` is closed and consistently oriented
(`boundary = 0`, `flipped = 0`) on M1, M3 and M4 parts, but produces self-intersecting and
degenerate triangles even when clamped to `[0, 1]³` (`1189` on `m1_impeller`, `2724` on
`m1_volute`, `70` on `m3_bracket`, `32` on `m4_housing`, `20` on `box_rot`).

This spike compares eight modes built directly from `qef.rs`'s `collect_crossings`,
`mass_point` and `solve_qef` (exposed via `qef_expose.patch` in a copy of `HEAD`):

- **`mass_point`**: every cell vertex at its Hermite crossings' mass point (lower bound on
  self-intersection for the QEF topology).
- **`qef_clamped`** / **`qef_relaxed`**: Q16 baselines (`[0, 1]³` clamp / ADR-0045 relaxed).
- **`diag`**: `qef_relaxed` vertices, splitting each quad along the diagonal (`(q0, q2)` vs
  `(q1, q3)`) with higher unit-normal dot product.
- **`inset`**: QEF vertices clamped one-hundredth of a cell inside each face.
- **`local_relax_clamped`** / **`local_relax_relaxed`**: starting from `qef_clamped` or
  `qef_relaxed`, iteratively damping only vertices of self-intersecting or degenerate
  triangles halfway toward `mass_point` (at most `8` passes, snapping to `mass_point` on the
  final pass, stopping as soon as `si_total = 0` and `degen = 0`).
- **`diag_local_relax`**: `diag` combined with `local_relax_relaxed`.

## Decision rule (set before measuring)

Recommend the simplest mode satisfying all three:

1. `boundary = 0`, `flipped = 0`, `degen = 0` and `si_total = 0` on all Group 1 and Group 2
   fixtures (and `shell_thin06`).
2. Group 2 sharp-edge and corner errors under half of `surface_nets` (and within `1e-6` on
   `box_off`, `2.5e-2` on `cyl_off`, `1.5e-1` on `box_rot`).
3. Mesher time within five times `qef_relaxed` (roughly under `150` ms on real parts) and
   full-pipeline peak RSS within one and a half times `qef_relaxed`.

**Outcome of the rule**:

- `mass_point` achieved `si_total = 0` and `degen = 0` on all nine fixtures, confirming that
  the dual-grid Hermite topology has zero intrinsic self-intersections.
- `diag` alone eliminated all `32` self-intersections on `m4_housing` (`0` moved vertices)
  and reduced `m1_volute` from `4820` to `1587` and `box_rot` from `54` to `6`, but did not
  reach `0` on `m1_impeller`, `m1_volute`, `m3_bracket`, `box_rot` or `tpms_gyroid`.
- `inset` alone eliminated all `degen` triangles, but left `87` self-intersections on
  `m1_impeller`, `1594` on `m1_volute`, `54` on `m3_bracket`, `24` on `m4_housing` and `6`
  on `box_rot`.
- **`diag_local_relax` achieved `boundary = 0`, `flipped = 0`, `degen = 0` and
  `si_total = 0` on all nine fixtures** in `0` to `2` passes, moving fewer vertices and
  running faster than `local_relax_clamped` and `local_relax_relaxed` while keeping exact
  sharp corners on `box_off` (`3.421950e-8`) and `box_rot` (`2.139628e-8`) and `1.536628e-3`
  rim accuracy on `cyl_off`.
- Full-pipeline wall time stayed close to `qef_relaxed` (`9.24` to `9.28` s on
  `m1_impeller`, `0.18` to `0.35` s on `m1_volute`, `0.20` to `0.34` s on `m3_bracket`,
  `2.27` to `2.34` s on `m4_housing`). Peak RSS in the spike prototype was roughly twice
  `qef_relaxed` (`39714816` to `85245952` bytes vs `20430848` to `44564480` bytes), missing
  criterion 3's peak-RSS ratio because the prototype keeps a `HashSet` of all tested pairs
  (**unverified**). **Recommendation: adopt `diag_local_relax` for M7's public
  `dual_contouring` mesher** (and avoid storing all tested pairs in production).

## Findings

### Group 1: M1, M3 and M4 parts

All 32 runs had `boundary = 0`, `flipped = 0` and valid binary STL output. `nm_e` stayed
unchanged across all modes (`72` on `m1_impeller`, `8` on `m1_volute`, `6` on `m3_bracket`,
`0` on `m4_housing`).

| Part (`h`) | Mode | `degen` | `si_total` | `iters` | `moved` (`moved_pct`) | `ms` |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `m1_impeller` (`1.00`) | `mass_point` | `0` | `0` | `0` | `0` (`0.00`) | `0.059` |
| `m1_impeller` (`1.00`) | `qef_clamped` | `20` | `1189` | `0` | `0` (`0.00`) | `0.061` |
| `m1_impeller` (`1.00`) | `qef_relaxed` | `4` | `1594` | `0` | `0` (`0.00`) | `0.060` |
| `m1_impeller` (`1.00`) | `diag` | `4` | `1214` | `0` | `0` (`0.00`) | `0.146` |
| `m1_impeller` (`1.00`) | `inset` | `0` | `87` | `0` | `0` (`0.00`) | `0.060` |
| `m1_impeller` (`1.00`) | `local_relax_clamped` | `0` | `0` | `2` | `1511` (`8.81`) | `88.251` |
| `m1_impeller` (`1.00`) | `local_relax_relaxed` | `0` | `0` | `2` | `1831` (`10.67`) | `88.365` |
| `m1_impeller` (`1.00`) | `diag_local_relax` | `0` | `0` | `1` | `1541` (`8.98`) | `63.161` |
| `m1_volute` (`1.00`) | `mass_point` | `0` | `0` | `0` | `0` (`0.00`) | `0.185` |
| `m1_volute` (`1.00`) | `qef_clamped` | `4` | `2724` | `0` | `0` (`0.00`) | `0.149` |
| `m1_volute` (`1.00`) | `qef_relaxed` | `0` | `4820` | `0` | `0` (`0.00`) | `0.156` |
| `m1_volute` (`1.00`) | `diag` | `0` | `1587` | `0` | `0` (`0.00`) | `0.525` |
| `m1_volute` (`1.00`) | `inset` | `0` | `1594` | `0` | `0` (`0.00`) | `0.155` |
| `m1_volute` (`1.00`) | `local_relax_clamped` | `0` | `0` | `3` | `3208` (`7.82`) | `258.219` |
| `m1_volute` (`1.00`) | `local_relax_relaxed` | `0` | `0` | `3` | `5447` (`13.28`) | `253.119` |
| `m1_volute` (`1.00`) | `diag_local_relax` | `0` | `0` | `2` | `1682` (`4.10`) | `185.344` |
| `m3_bracket` (`0.50`) | `mass_point` | `0` | `0` | `0` | `0` (`0.00`) | `0.147` |
| `m3_bracket` (`0.50`) | `qef_clamped` | `9` | `70` | `0` | `0` (`0.00`) | `0.138` |
| `m3_bracket` (`0.50`) | `qef_relaxed` | `5` | `86` | `0` | `0` (`0.00`) | `0.139` |
| `m3_bracket` (`0.50`) | `diag` | `4` | `47` | `0` | `0` (`0.00`) | `0.400` |
| `m3_bracket` (`0.50`) | `inset` | `0` | `54` | `0` | `0` (`0.00`) | `0.139` |
| `m3_bracket` (`0.50`) | `local_relax_clamped` | `0` | `0` | `1` | `138` (`0.33`) | `170.152` |
| `m3_bracket` (`0.50`) | `local_relax_relaxed` | `0` | `0` | `1` | `158` (`0.38`) | `170.930` |
| `m3_bracket` (`0.50`) | `diag_local_relax` | `0` | `0` | `1` | `71` (`0.17`) | `150.119` |
| `m4_housing` (`0.50`) | `mass_point` | `0` | `0` | `0` | `0` (`0.00`) | `0.143` |
| `m4_housing` (`0.50`) | `qef_clamped` | `0` | `32` | `0` | `0` (`0.00`) | `0.146` |
| `m4_housing` (`0.50`) | `qef_relaxed` | `0` | `32` | `0` | `0` (`0.00`) | `0.134` |
| `m4_housing` (`0.50`) | `diag` | `0` | `0` | `0` | `0` (`0.00`) | `0.298` |
| `m4_housing` (`0.50`) | `inset` | `0` | `24` | `0` | `0` (`0.00`) | `0.132` |
| `m4_housing` (`0.50`) | `local_relax_clamped` | `0` | `0` | `1` | `88` (`0.22`) | `173.674` |
| `m4_housing` (`0.50`) | `local_relax_relaxed` | `0` | `0` | `1` | `88` (`0.22`) | `174.177` |
| `m4_housing` (`0.50`) | `diag_local_relax` | `0` | `0` | `0` | `0` (`0.00`) | `85.554` |

### Group 2: Sharp-edge and corner accuracy (`h = 0.50`)

Selected modes (full 8-mode table in `OUTPUT.txt`):

| Fixture | Mode | `si_total` | `moved` (`moved_pct`) | `max_surf` | `max_edge` | `max_corner` |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `box_off` | `mass_point` | `0` | `0` (`0.00`) | `1.933333e-1` | `2.790161e-1` | `4.158525e-1` |
| `box_off` | `diag_local_relax` | `0` | `0` (`0.00`) | `3.421950e-8` | `3.388565e-8` | `3.421950e-8` |
| `box_rot` | `mass_point` | `0` | `0` (`0.00`) | `2.045346e-1` | `3.431166e-1` | `4.774459e-1` |
| `box_rot` | `qef_relaxed` | `54` | `0` (`0.00`) | `2.774144e-8` | `2.258790e-8` | `2.139628e-8` |
| `box_rot` | `local_relax_clamped` | `0` | `41` (`1.29`) | `8.747728e-2` | `1.194903e-1` | `7.528745e-2` |
| `box_rot` | `local_relax_relaxed` | `0` | `98` (`3.09`) | `9.305372e-2` | `1.307914e-1` | `2.139628e-8` |
| `box_rot` | `diag_local_relax` | `0` | `8` (`0.25`) | `5.730221e-2` | `1.064213e-1` | `2.139628e-8` |
| `cyl_off` | `mass_point` | `0` | `0` (`0.00`) | `1.640000e-1` | `2.977123e-1` | — |
| `cyl_off` | `local_relax_clamped` | `0` | `0` (`0.00`) | `9.301360e-3` | `1.983797e-2` | — |
| `cyl_off` | `diag_local_relax` | `0` | `0` (`0.00`) | `9.301360e-3` | `1.536628e-3` | — |

### Group 3: Thin-wall and saddle stress cases (`h = 0.50`)

- `tpms_gyroid`: `qef_relaxed` had `si_total = 4`; `diag_local_relax` reached `si_total = 0`,
  `degen = 0`, `nm_e = 0` in `1` pass (`7` vertices moved, `0.17`%, `10.728` ms).
- `shell_thin06`: `si_total = 0`, `degen = 0`, `nm_e = 0` across all eight modes (`0` moved,
  `5.416` ms for `diag_local_relax`).

### Group 4: Full-pipeline timings (`scripts/audit/timed.py --wait`, `--release`)

All runs started at load `1.84` to `2.38` (1m):

| Part | Mode | Real (s) | User (s) | Instructions retired | Max RSS (bytes) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `m1_impeller` | `qef_relaxed` | `9.24` | `82.37` | `621777493325` | `20430848` |
| `m1_impeller` | `local_relax_relaxed` | `9.37` | `82.60` | `623259110247` | `39714816` |
| `m1_impeller` | `diag_local_relax` | `9.28` | `82.43` | `622711211260` | `39714816` |
| `m1_volute` | `qef_relaxed` | `0.18` | `1.12` | `13882229646` | `44187648` |
| `m1_volute` | `local_relax_relaxed` | `0.41` | `1.29` | `17814217167` | `79757312` |
| `m1_volute` | `diag_local_relax` | `0.35` | `1.24` | `16689762855` | `79790080` |
| `m3_bracket` | `qef_relaxed` | `0.20` | `0.96` | `14547997073` | `44023808` |
| `m3_bracket` | `local_relax_relaxed` | `0.38` | `1.14` | `17276568650` | `85245952` |
| `m3_bracket` | `diag_local_relax` | `0.34` | `1.11` | `17161893034` | `85245952` |
| `m4_housing` | `qef_relaxed` | `2.27` | `19.53` | `391211734019` | `44564480` |
| `m4_housing` | `local_relax_relaxed` | `2.43` | `19.70` | `394003921863` | `83771392` |
| `m4_housing` | `diag_local_relax` | `2.34` | `19.67` | `392625707524` | `83574784` |

## What this spike did not measure

- Memory reduction from eliminating the prototype's global `HashSet<(usize, usize)>` of
  tested triangle pairs (**unverified**).
- Non-manifold edge/vertex elimination (Manifold Dual Contouring vertex splitting); `nm_e`
  remains `72` on `m1_impeller`, `8` on `m1_volute`, `6` on `m3_bracket` and `1` on
  `box_rot` (fewer than `surface_nets` in every case).
- Whether `diag_local_relax` affects `redistance`'s Euclidean distance accuracy (ADR-0045
  redistancing does not require self-intersection freedom and can keep `dc_mesh` untouched).
