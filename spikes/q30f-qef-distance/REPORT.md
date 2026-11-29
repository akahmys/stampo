# Hermite-derived QEF surface distance

Q30f (ROADMAP.md §3, Q30), run 2026-11-29 against stampino at the commit `OUTPUT.txt` names,
its plan approved by the owner in the session. It reads no code from outside the repository.
Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q30f-qef-distance/run.sh > spikes/q30f-qef-distance/OUTPUT.txt 2>&1
```

## The question

Can the distance needed by offsets, openings, closings, shells and wall thickness be taken
from a sharp-feature-preserving Dual Contouring (QEF) mesh built from `Sdf::hermite`, signed
by φ, eliminating both union/difference seam splits and `surface_nets`'s edge/corner cutting
(`1.154701` voxels in Q30), while converging quadratically on curved solids and working
uniformly across SDF-only nodes (`Blend`, `Tpms`, `Thickening`)?

## The modes and the rule, set before measuring

- **M0 (baseline)**: `HEAD`'s φ (`offset`, `Node::Shell`) and `surface_nets` mesh distance
  (`sn`), signed by φ, everywhere in and past the band.
- **M1 (`qef_clamped`)**: Dual Contouring mesh built from `Sdf::hermite` (lattice points at
  voxel corners), each dual cell's 3×3 QEF solved by Jacobi eigendecomposition with eigenvalue
  threshold 10⁻⁶ of the largest (singular value 10⁻³) about the mass point, clamped to the
  unit cell `[0, 1]³`.
- **M2 (`qef_relaxed`)**: the same QEF, allowing the solved vertex up to half a voxel past
  the unit cell when its RMS plane residual is at most 10⁻³, else clamped to `[0, 1]³`.

**The rule**: take M1 or M2 (preferring M1 unless M2 strictly improves rotated corners without
regression) if all of the following hold:

1. Zero seam splits on `stack`, `ring`, `boss`, `flush` and `m3` (`offset_in`, `shell`).
2. On `stack`, `ring` and `coplanar` at `h = 0.25`, max distance error against the exact box
   is at most 10⁻⁵ voxels across the 10 axis-aligned placements and at most 15 hundredths of a
   voxel across the 3 rotated placements.
3. On cylinder, sphere and torus at `h = 0.25`, max distance error is at most 5 hundredths of
   a voxel and shrinks by at least seven halves per halving of `h`.
4. `Blend`, `Tpms`, `m1` (`Thickening`) and 2-step `opening` / `closing` produce finite,
   non-empty results.
5. On `m3` at `h = 0.5`, QEF mesh construction plus `Nearest` is at most twice `surface_nets`
   plus `Nearest`.

## What it found

**Polyhedral CSG exact distance error** (max error in voxels, `h = 0.25`, 10 axis-aligned and
3 rotated placements):

| Fixture | Placement | `phi` | `sn` | `qef_clamped` | `qef_relaxed` |
| :--- | :--- | ---: | ---: | ---: | ---: |
| `stack` | axis-aligned | `1.799374e0` | `1.154701e0` | `7.075193e-8` | `7.075193e-8` |
| `stack` | rotated | `1.872585e0` | `9.669190e-1` | `2.788357e-1` | `2.476475e-1` |
| `ring` | axis-aligned | `1.799374e0` | `1.154701e0` | `7.075193e-8` | `7.075193e-8` |
| `ring` | rotated | `1.910657e0` | `9.669190e-1` | `4.750384e-1` | `4.750384e-1` |
| `coplanar` | axis-aligned | `5.914878e-8` | `1.154701e0` | `7.075193e-8` | `7.075193e-8` |
| `coplanar` | rotated | `5.957110e-8` | `9.959519e-1` | `2.476475e-1` | `2.476475e-1` |
| `boss` | axis-aligned | `1.956818e0` | `1.154701e0` | `3.982481e-2` | `3.982481e-2` |
| `boss` | rotated | `1.893409e0` | `9.243459e-1` | `2.639343e-1` | `7.257825e-2` |

**Sign disagreements vs R (merged)** across all 13 placements (`h = 0.25`):

| Fixture, path | `HEAD` | `sn` | `qef_clamped` | `qef_relaxed` |
| :--- | ---: | ---: | ---: | ---: |
| `stack` `offset_in` / `offset_out` / `shell` | 7487 / 0 / 132 | 21 / 13 / 68 | 0 / 0 / 0 | 0 / 0 / 0 |
| `ring` `offset_in` / `offset_out` / `shell` | 4107 / 0 / 45 | 19 / 30 / 45 | 0 / 0 / 0 | 0 / 0 / 0 |
| `coplanar` `offset_in` / `offset_out` / `shell` | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 |
| `flush` `offset_in` / `offset_out` / `shell` | 0 / 851 / 0 | 0 / 34 / 0 | 0 / 0 / 0 | 0 / 0 / 0 |
| `boss` `offset_in` / `offset_out` / `shell` | 2619 / 0 / 95 | 51 / 0 / 86 | 0 / 0 / 0 | 0 / 0 / 0 |

On `m3` at `h = 0.5`, `HEAD` has 2712 sign disagreements on `offset_in`; `qef_clamped` and
`qef_relaxed` both give 0 disagreements across `offset_in`, `offset_out`, `shell`, `opening`
and `closing`, with `seam_intact=true`.

**Curved analytic solids** (`h = 1.00`, `0.50`, `0.25`, world max error and ratio per halving):

| Solid | `h` | `sn` | `qef_clamped` | `qef_relaxed` |
| :--- | ---: | ---: | ---: | ---: |
| `cylinder` | `1.00` | `6.462927e-1` (`0.6463h`) | `3.892358e-2` (`0.0389h`) | `3.892358e-2` (`0.0389h`) |
| `cylinder` | `0.50` | `3.213621e-1` (`0.6427h`) | `1.457555e-2` (`0.0292h`) | `1.145191e-2` (`0.0229h`) |
| `cylinder` | `0.25` | `1.578022e-1` (`0.6312h`) | `9.262852e-3` (`0.0371h`) | `2.477478e-3` (`0.0099h`) |
| `sphere` | `1.00` | `1.177997e-1` (`0.1178h`) | `6.500473e-2` (`0.0650h`) | `6.560348e-2` (`0.0656h`) |
| `sphere` | `0.50` | `3.231907e-2` (`0.0646h`) | `1.719823e-2` (`0.0344h`) | `1.719823e-2` (`0.0344h`) |
| `sphere` | `0.25` | `8.008954e-3` (`0.0320h`) | `4.417455e-3` (`0.0177h`) | `4.417455e-3` (`0.0177h`) |
| `torus` | `1.00` | `2.499124e-1` (`0.2499h`) | `1.441885e-1` (`0.1442h`) | `1.441885e-1` (`0.1442h`) |
| `torus` | `0.50` | `5.821677e-2` (`0.1164h`) | `3.735470e-2` (`0.0747h`) | `3.735470e-2` (`0.0747h`) |
| `torus` | `0.25` | `1.549906e-2` (`0.0620h`) | `1.949925e-2` (`0.0780h`) | `1.949925e-2` (`0.0780h`) |

Ratios (`1->0.5` and `0.5->0.25`): `cylinder` `qef_relaxed` `3.40x` and `4.62x` (`qef_clamped`
`2.67x` and `1.57x`); `sphere` `3.81x` and `3.89x`; `torus` `3.86x` and `1.92x`.

**Universality**: `edge` (all 13 placements), `blend` (1588 vertices, 3172 triangles), `tpms`
(18328 vertices, 36864 triangles) and `m1` at `h = 1.0` (17154 vertices, 34448 triangles) all
produced finite, non-empty meshes, offsets, shells and 2-step openings.

## What the rule chose

**Not taken as set.** Both M1 and M2 pass rules 1, 4 and the axis-aligned part of rule 2:
every sign disagreement against R drops to 0 across all 13 placements on all five CSG fixtures
and `m3`, and axis-aligned box error drops from `1.154701` voxels (`sn`) to `7.075193e-8`
voxels (`f32` rounding). However, two items failed the pre-set thresholds:

1. **Rotated sharp corners** (rule 2): `stack` and `coplanar` reached `2.476475e-1` voxels and
   `ring` `4.750384e-1` voxels (past 15 hundredths of a voxel), when a rotated 90-degree corner
   pokes between lattice points without enclosing a corner sample, so no single dual cell sees
   all three faces meeting at the apex.
2. **Torus at `h = 0.25`** (rule 3): max error was `0.0780h` (`1.92x` ratio from `0.5` to
   `0.25`), past 5 hundredths of a voxel and below quadratic halving (`cylinder` `qef_relaxed`
   at `0.0099h` and `sphere` at `0.0177h` both passed).

No quiet-machine timing is quoted: the rule failed on accuracy first, and host load exceeded
`timed.py`'s quiet limit during the run.

## What it did not measure

- Quiet-machine wall-clock time and peak RSS via `scripts/audit/timed.py` (host load exceeded
  its quiet limit; the rule had already failed on rotated corners and the torus).
- Why the torus at `h = 0.25` had `0.0780h` error (whether a single grazing/saddle cell or
  the QEF eigenvalue threshold caused it).
- Hermite data of a 2-step `opening` or `closing` (step 2 used `surface_nets` of step 1's
  grid, as `offset_with_mesh` produces no Hermite data).
- `m3` across all 14 voxel sizes and 10 placements of Q30's full bed.
