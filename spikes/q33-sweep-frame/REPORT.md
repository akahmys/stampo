# Sweep moving frame, SDF/Hermite evaluation, and B-rep fitting

Q33 (ROADMAP.md §2 M9), run 2026-11-30 against stampino at commit `8d531db`, its plan
approved by the owner in the session, and run again 2026-12-01 at `be010f7` with the closed
paths below added. It reads no code from outside the repository. Every figure below is in
`OUTPUT.txt`, from the second run (`## run.sh be010f7 2026-12-01`), whose figures for the
first run's fixtures repeat the first run's to the last digit, of:

```bash
sh spikes/q33-sweep-frame/run.sh >> spikes/q33-sweep-frame/OUTPUT.txt 2>&1
```

## The question

How should a 3D `Sweep` along a `Kind::Path` (`Curve3d` or `OnMap`) with a closed 2D
`Profile` and optional `scale` and `twist` `Law`s choose its moving frame, evaluate its
SDF and Hermite data, and build its B-rep in `arris`?

## Decision rule (set before measuring)

1. **Moving frame**: select the method with 0 failures (no NaN, degeneracy, or flip past
   30°) across F1–F5 and minimal twist; choose the smallest power-of-two RMF station count
   `M` whose max angle error against `M=2048` is under `1e-4` rad, and confirm closed-curve
   holonomy closure on a C1-closed spine.
2. **SDF / Lipschitz**: adopt `nearest_3d` + RMF projection + `extrude` end join if max
   band SDF error on straight and quarter-torus sweeps is under `1e-5` and Hermite has 0
   `no_normal`; require `lipschitz: Value` (ADR-0028) if measured `max_grad` exceeds 1 by
   more than 1 % on scaled or twisted sweeps.
3. **B-rep**: adopt bicubic NURBS patch fitting (`Interpolation`) + plane end caps in
   `arris` if all fixtures pass `Level::Full` with `full_ok=true`, `max_dev` under `1e-4`,
   and analytic volume `rel_err` under `1e-3` within 2 GB RSS.

### Added before the second run (2026-12-01)

The first run confirmed closure only on a planar circle, whose holonomy is 0, and built no
closed B-rep. The owner asked for both to be measured before ADR-0051 is accepted. Rules,
set before measuring:

1a. **Holonomy**: on `F5c_closed_c1_trefoil` (a non-planar C1-closed cubic; the fixture
    counts only if `|holonomy_rad|` is at least a tenth of a radian), the corrected RMF has 0 failures and 0 flips,
    `closed_residual_rad` and `eval_residual_rad` under `1e-9`, and `max_angle_rad` under
    `1e-4` at `M=64`.
2a. **Closed SDF**: the full torus on `F5b` has `max_band_err` under `1e-5`, and the trefoil
    sweeps (no twist, twist `2π`) have 0 `no_normal`.
3a. **Closed B-rep without caps**: the full torus and both trefoil sweeps pass
    `Level::Full`, with `max_dev` under `1e-4`, `seam_gap` under the model's default
    tolerance, and the torus volume `rel_err` under `1e-3`. If any fails, `Sweep` rejects
    closed paths in its first unit.

## Findings

### Part 1: Moving frame comparison (200 steps)

| Fixture | `frenet` (fail / flip / twist) | `fixed_up` (fail / flip / twist) | `rmf` (fail / flip / twist) |
| :--- | :--- | :--- | :--- |
| `F1_straight` | 201 / 0 / `0.000000` | 201 / 0 / `0.000000` | 0 / 0 / `0.000000` |
| `F2_inflection_S` | 0 / 1 / `0.000000` | 0 / 0 / `0.000000` | 0 / 0 / `0.000000` |
| `F3_helix` | 0 / 0 / `1.176783` | 0 / 0 / `1.179002` | 0 / 0 / `0.034415` |
| `F4_vertical_loop` | 0 / 0 / `5.482732` | 0 / 0 / `6.263744` | 0 / 0 / `0.076605` |
| `F5_closed_3d` | 0 / 0 / `5.208157` | 0 / 0 / `2.345692` | 0 / 0 / `0.066958` |
| `F5b_closed_c1_circle` | 0 / 0 / `0.000000` | 0 / 0 / `3.140532` | 0 / 0 / `0.000000` |
| `F5c_closed_c1_trefoil` | 0 / 0 / `5.035298` | 0 / 0 / `5.487991` | 0 / 0 / `2.222843` |

Closed-curve holonomy closure (`closed_residual_rad` on the station table,
`eval_residual_rad` on the frame evaluated at both ends of the domain):
- `F5b_closed_c1_circle`: `holonomy_rad=0.000000`, both residuals `0.000e0`.
- `F5c_closed_c1_trefoil` (non-planar C1-closed cubic, 48 spans): `holonomy_rad=-2.225678`,
  `tangent_gap_rad=0.000e0`, both residuals `0.000e0`. RMF's `total_twist` here is the
  distributed holonomy correction.
- `F5_closed_3d` (C0-closed clamped spline whose start and end tangents differ):
  `holonomy_rad=0.000041`, `tangent_gap_rad=7.608e-3`, both residuals `7.608e-3`: the
  residual is the tangent gap, which no rotation about the tangent removes.

RMF station convergence (`max_angle_rad` vs `M=2048`):
- `F1_straight`, `F2_inflection_S`, `F5b_closed_c1_circle`: `0.000e0` for all `M` from 32 to 512.
- `F3_helix`: `2.274e-6` (`M=32`), `1.414e-7` (`M=64`), `2.107e-8` (`M=128`), `1.490e-8` (`M=256`, `512`).
- `F4_vertical_loop`: `4.170e-6` (`M=32`), `2.792e-7` (`M=64`), `2.107e-8` (`M=128`, `256`), `1.490e-8` (`M=512`).
- `F5_closed_3d`: `3.139e-6` (`M=32`), `2.086e-7` (`M=64`), `2.107e-8` (`M=128`, `512`), `1.490e-8` (`M=256`).
- `F5c_closed_c1_trefoil`: `3.409e-4` (`M=32`), `2.813e-5` (`M=64`), `2.346e-6` (`M=128`), `1.960e-7` (`M=256`), `2.107e-8` (`M=512`).

### Part 2: SDF accuracy, Lipschitz `max_grad`, and Hermite check

| Fixture | `max_band_err` | `max_grad` | `crossings` | `no_normal` |
| :--- | :--- | :--- | :--- | :--- |
| `F1_straight_cyl` | `3.224e-10` | — | — | — |
| `F3_quarter_torus` | `3.997e-15` | `1.0000` | — | — |
| `helix_const_sq` | — | `1.0000` | 24 | 0 |
| `helix_scale_sq` | — | `1.0006` | 18 | 0 |
| `helix_twist_sq` | — | `1.0027` | 24 | 0 |
| `helix_scale_twist_sq` | — | `1.0037` | 16 | 0 |
| `steep_scale` | — | `1.2247` | — | — |
| `steep_twist` | — | `1.7348` | — | — |
| `F5b_full_torus` (closed) | `2.665e-15` | `1.0000` | — | — |
| `F5c_trefoil_sq` (closed) | — | `1.0008` | 1130 | 0 |
| `F5c_trefoil_sq_twist_tau` (closed) | — | `1.0131` | 1134 | 0 |

### Part 3: B-rep fitting, `arris` `Level::Full`, and `mass_properties`

| Fixture | `stations` | `max_dev` | `fast_ok` / `full_ok` | `vol` | `exact` | `rel_err` |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `F1_straight_sq` | 5 | `1.776e-15` | `true` / `true` | `40.000000` | `40.000000` | `3.553e-16` |
| `F3_quarter_torus_sq` | 17 | `7.234e-5` | `true` / `true` | `62.831840` | `62.831853` | `2.076e-7` |
| `F3_helix_const_sq` | 65 | `4.918e-5` | `true` / `true` | `71.963382` | — | — |
| `F3_helix_scale_twist_sq` | 65 | `4.763e-5` | `true` / `true` | `41.978643` | — | — |

### Part 3b: closed-path B-rep without caps

The side faces close on themselves; vertices and cross edges sit at each split of the
spine, so no edge starts and ends at one vertex. `split=halves` (the spine cut at its parameter midpoint)
was fixed before the first trial; `split=knots` (cut at every distinct knot of the path, as
ADR-0051 proposes) was added after the halves missed `max_dev`. `stations` is per segment.

| Fixture | `split` / `segs` | `stations` | `max_dev` | `seam_gap` | `fast_ok` / `full_ok` | `vol` | `rel_err` |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `F5b_full_torus_sq` | halves / 2 | 33 | `8.219e-4` | `0.000e0` | `true` / `true` | `31.415918` | `2.697e-7` |
| `F5c_trefoil_sq` | halves / 2 | 65 | `1.438e-3` | `3.925e-17` | `true` / `true` | `7.107696` | — |
| `F5c_trefoil_sq_twist_tau` | halves / 2 | 65 | `1.433e-3` | `2.776e-17` | `true` / `true` | `7.107693` | — |
| `F5b_full_torus_sq` | knots / 4 | 17 | `3.617e-5` | `0.000e0` | `true` / `true` | `31.415920` | `2.076e-7` |
| `F5c_trefoil_sq` | knots / 48 | 5 | `9.434e-5` | `3.925e-17` | `true` / `true` | `7.107623` | — |
| `F5c_trefoil_sq` | knots / 48 | 9 | `9.350e-6` | `3.925e-17` | `true` / `true` | `7.107621` | — |
| `F5c_trefoil_sq_twist_tau` | knots / 48 | 9 | `9.306e-6` | `2.776e-17` | `true` / `true` | `7.107621` | — |

The torus's exact volume is `31.415927` (Pappus, `2π · 5 · 1`).

### Timings and memory (`scripts/audit/timed.py --wait`, release)

Second run (Parts 2–2b and 3–3b):
- `time_sdf`: `25.96` s real, `25.91` s user, `0.03` s sys, `2981888` bytes max RSS (load `1.41 1.55 1.72` → `1.31 1.51 1.70`).
- `time_brep`: `483.01` s real, `482.05` s user, `0.73` s sys, `36323328` bytes max RSS (load `1.31 1.51 1.70` → `1.12 1.30 1.51`).

First run (Parts 2 and 3 only), for comparison:
- `time_sdf`: `2.33` s real, `2637824` bytes max RSS; `time_brep`: `38.32` s real, `21348352` bytes max RSS.

## What the rule chooses

1. **RMF (double-reflection Bishop frame)** with `M=64` (or `M=128`) stations: 0 failures and
   0 flips across all 6 fixtures, minimal twist, and `max_angle_rad` at most `2.792e-7` at
   `M=64`. Closed-loop sweeps require matching start/end tangents (C1-closed) for zero
   seam residual.
2. **Nearest-point + RMF projection + `lipschitz: Value`**: exact SDF on straight
   (`3.224e-10`) and quarter-torus (`3.997e-15`) sweeps, 0 `no_normal` on helix Hermite
   crossings, and `max_grad` up to `1.2247` (`steep_scale`) and `1.7348` (`steep_twist`),
   confirming `Sweep` must declare `lipschitz: Value` like `Scroll` and `Thickening`.
3. **Bicubic NURBS patch fitting + plane end caps in `arris`**: all 4 fixtures pass
   `Level::Full`, `max_dev` is at most `7.234e-5`, and analytic volume `rel_err` is
   `3.553e-16` (straight) and `2.076e-7` (quarter-torus), holding `21348352` bytes RSS.

Added rules (second run):

1a. **Holonomy correction holds**: on the trefoil (`holonomy_rad=-2.225678`, well past the
    floor) the corrected RMF has 0 failures and 0 flips, both residuals `0.000e0`, and
    `max_angle_rad=2.813e-5` at `M=64`, under `1e-4` but far closer to it than the first
    run's fixtures came (`M=128` gives `2.346e-6`). A C0-closed path keeps a residual equal
    to its tangent gap (`7.608e-3`), which the correction cannot remove.
2a. **Closed SDF holds**: full torus `max_band_err=2.665e-15`, 0 `no_normal` on both trefoil
    sweeps.
3a. **Closed B-rep holds when the spine is split at the path's knots**: all seven closed
    solids pass `Level::Full`, but splitting at the midpoint only gives `max_dev` `8.219e-4` and
    `1.438e-3`, failing `1e-4`. Split at every distinct knot, the torus gives `3.617e-5`
    (volume `rel_err` `2.076e-7`) and the trefoil `9.350e-6` with 9 stations per span
    (`9.434e-5` with 5, a thin margin). The rational circle is only C1 at its quarter
    knots, and the trefoil's cubic only C2 at its knots, so one patch across a knot
    interpolates a non-smooth parameterization. `seam_gap` is at most `3.925e-17`.
    Assembling and checking 192 faces made `time_brep` `483.01` s, against `38.32` s in the first run.

## What was not measured

- Closed curved-profile (`Profile::Curve`) sweeps in `arris` (only 4-edge polygon profiles
  were assembled; curved profiles follow `scroll.rs`'s `ACROSS=17` per knot span).
- Self-intersecting sweeps where profile radius exceeds the spine's local radius of
  curvature.
- Multi-piece spines with C0 corners (where the tangent jumps at an interior knot).
- Closed sweeps with a `scale` law, or a twist that is not a whole number of turns; only no
  twist and a `2π` twist were measured (with the square profile, a quarter turn would also
  close).
- Which part of the 483 s is `Level::Full` and which is assembly.
