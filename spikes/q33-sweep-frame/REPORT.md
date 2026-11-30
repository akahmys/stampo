# Sweep moving frame, SDF/Hermite evaluation, and B-rep fitting

Q33 (ROADMAP.md §2 M9), run 2026-11-30 against stampino at commit `8d531db`, its plan
approved by the owner in the session. It reads no code from outside the repository. Every
figure below is in `OUTPUT.txt`, one run of:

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

Closed-curve holonomy closure:
- `F5b_closed_c1_circle`: `holonomy_rad=0.000000`, `closed_residual_rad=0.000e0`.
- `F5_closed_3d` (C0-closed clamped spline whose start and end tangents differ):
  `holonomy_rad=0.000041`, `closed_residual_rad=7.608e-3`.

RMF station convergence (`max_angle_rad` vs `M=2048`):
- `F1_straight`, `F2_inflection_S`, `F5b_closed_c1_circle`: `0.000e0` for all `M` from 32 to 512.
- `F3_helix`: `2.274e-6` (`M=32`), `1.414e-7` (`M=64`), `2.107e-8` (`M=128`), `1.490e-8` (`M=256`, `512`).
- `F4_vertical_loop`: `4.170e-6` (`M=32`), `2.792e-7` (`M=64`), `2.107e-8` (`M=128`, `256`), `1.490e-8` (`M=512`).
- `F5_closed_3d`: `3.139e-6` (`M=32`), `2.086e-7` (`M=64`), `2.107e-8` (`M=128`, `512`), `1.490e-8` (`M=256`).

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

### Part 3: B-rep fitting, `arris` `Level::Full`, and `mass_properties`

| Fixture | `stations` | `max_dev` | `fast_ok` / `full_ok` | `vol` | `exact` | `rel_err` |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `F1_straight_sq` | 5 | `1.776e-15` | `true` / `true` | `40.000000` | `40.000000` | `3.553e-16` |
| `F3_quarter_torus_sq` | 17 | `7.234e-5` | `true` / `true` | `62.831840` | `62.831853` | `2.076e-7` |
| `F3_helix_const_sq` | 65 | `4.918e-5` | `true` / `true` | `71.963382` | — | — |
| `F3_helix_scale_twist_sq` | 65 | `4.763e-5` | `true` / `true` | `41.978643` | — | — |

### Timings and memory (`scripts/audit/timed.py --wait`, release)

- `time_sdf`: `2.33` s real, `2.31` s user, `0.02` s sys, `2637824` bytes max RSS (load `2.44 3.05 2.71` → `2.57 3.07 2.72`).
- `time_brep`: `38.32` s real, `38.03` s user, `0.26` s sys, `21348352` bytes max RSS (load `2.25 2.92 2.69` → `2.54 2.91 2.69`).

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

## What was not measured

- Closed curved-profile (`Profile::Curve`) sweeps in `arris` (only 4-edge polygon profiles
  were assembled; curved profiles follow `scroll.rs`'s `ACROSS=17` per knot span).
- Self-intersecting sweeps where profile radius exceeds the spine's local radius of
  curvature.
- Multi-piece spines with C0 corners (where the tangent jumps at an interior knot).
