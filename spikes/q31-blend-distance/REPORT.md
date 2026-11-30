# How a blend takes its operands' distances

Q31 (ROADMAP.md §3, ADR-0035, ADR-0045), run 2026-11-30 against stampino at commit `ca89203`,
its plan approved by the owner in the session. It reads no code from outside the repository.
Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q31-blend-distance/run.sh >> spikes/q31-blend-distance/OUTPUT.txt 2>&1
```

## The question

`Node::Blend` joins its operands' φ by the rolling ball's formula (ADR-0035), reading φ as
a signed distance within the blend radius `r`. When an operand is a union, difference,
intersection, thickening, scroll, shell or another blend, φ is not Euclidean distance
(ADR-0045 item 1): the same solid built as a union of two overlapping boxes blends to a
different shape than when built as a single box.

This spike compares three modes through the product's own `evaluate` and `Node::Offset` at
zero distance (Hermite-QEF redistancing, ADR-0045) without modifying `HEAD`'s crates:

- **`current` (option c)**: operands' raw φ passed directly to the rolling-ball formula.
- **`always_qef` (option a)**: every `Blend` operand wrapped in a zero-distance `Offset`.
- **`structural` (option d)**: only operands whose subgraph is not a single exact-distance
  primitive (`Cylinder`, `Extrusion` or `Revolution` under `Transform` / `Composite`) are
  wrapped in a zero-distance `Offset`.

It also fills ADR-0045's unmeasured quiet timings for `m3` (`h = 0.5`) and `m1` (`h = 1`).

## Decision rule (set before measuring)

- **Seam probe (Group 1)**: `sign_diffs = 0` against the single-box closed form, and maximum
  absolute error within ADR-0045's resolution contract (within one-twentieth of `h` on
  axis-aligned boxes).
- **Existing Q13 pairs (Group 2)**: `structural` bit-identical to `current` (`total_struct_bit_diffs = 0`);
  `always_qef` measured against `tests/blend.rs`'s closed form (`sign_diffs` and max error in `h`)
  to inform whether existing tolerances may be relaxed.
- **Time ratio**: measured on `housing`, `seam`, `m3` and `m1` via `scripts/audit/timed.py --wait`
  for the owner's decision.

## Findings

### Group 1: Seam probe (union vs single box, `h = 0.25`, `band = 3`)

ADR-0045's seam probe (the two-box union blended with a crossing box, see `src/main.rs`),
compared against the closed form of the single box A.

| Placement | `r` | Op | `current` sign diffs (max err) | `always_qef` sign diffs (max err) | `structural` sign diffs (max err) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| on-lattice | `0.75` | `union` | `0` (`4.085560e-1`, `1.634224h`) | `0` (`3.795725e-8`, `0.000000h`) | `0` (`3.795725e-8`, `0.000000h`) |
| on-lattice | `0.75` | `diff` | `30` (`2.301859e-1`, `0.920744h`) | `0` (`5.419159e-8`, `0.000000h`) | `0` (`5.419159e-8`, `0.000000h`) |
| on-lattice | `0.75` | `inter` | `4` (`1.206154e-1`, `0.482462h`) | `0` (`5.195479e-8`, `0.000000h`) | `0` (`5.195479e-8`, `0.000000h`) |
| on-lattice | `1.50` | `union` | `0` (`1.739517e-1`, `0.695807h`) | `0` (`6.146235e-8`, `0.000000h`) | `0` (`6.146235e-8`, `0.000000h`) |
| on-lattice | `1.50` | `diff` | `26` (`4.217338e-1`, `1.686935h`) | `0` (`5.585371e-8`, `0.000000h`) | `0` (`5.585371e-8`, `0.000000h`) |
| on-lattice | `1.50` | `inter` | `4` (`3.273030e-1`, `1.309212h`) | `0` (`4.380671e-8`, `0.000000h`) | `0` (`4.380671e-8`, `0.000000h`) |
| off-lattice | `0.75` | `union` | `0` (`4.140145e-1`, `1.656058h`) | `0` (`5.295694e-8`, `0.000000h`) | `0` (`5.295694e-8`, `0.000000h`) |
| off-lattice | `0.75` | `diff` | `30` (`2.339398e-1`, `0.935759h`) | `0` (`5.328431e-8`, `0.000000h`) | `0` (`5.328431e-8`, `0.000000h`) |
| off-lattice | `0.75` | `inter` | `4` (`1.173211e-1`, `0.469284h`) | `0` (`5.474044e-8`, `0.000000h`) | `0` (`5.474044e-8`, `0.000000h`) |
| off-lattice | `1.50` | `union` | `0` (`1.684321e-1`, `0.673728h`) | `0` (`7.791977e-8`, `0.000000h`) | `0` (`7.956767e-8`, `0.000000h`) |
| off-lattice | `1.50` | `diff` | `26` (`4.319251e-1`, `1.727700h`) | `0` (`6.381258e-8`, `0.000000h`) | `0` (`6.381258e-8`, `0.000000h`) |
| off-lattice | `1.50` | `inter` | `4` (`3.271780e-1`, `1.308712h`) | `0` (`4.081200e-8`, `0.000000h`) | `0` (`4.081200e-8`, `0.000000h`) |

Both `always_qef` and `structural` eliminate every seam sign disagreement (`0` across all 12
cases) and match the single-box closed form to `f32` rounding (worst `7.956767e-8`).

### Group 2: Existing Q13 pairs (`tests/blend.rs`, `h = 0.25`, `band = 3`)

Across all 18 cases (`beams`, `discs`, `beam-disc` × `union`/`diff`/`inter` × `r` in `{0.75, 3.00}`):

- **`structural` vs `current`**: `total_struct_bit_diffs = 0` (bit-identical on every voxel of
  every case).
- **`always_qef` vs closed form**:
  - `beams` (axis-aligned boxes): `qef_sign = 0`, worst `9.439641e-8` (matches `current`).
  - `discs` and `beam-disc` (curved cylinders): worst `qef_max = 6.359187e-3` (`0.025437h`,
    `beam-disc r=0.75 union`) and worst `qef_sign = 16` (`discs r=3.00 union` and
    `beam-disc r=3.00 union`), exceeding `tests/blend.rs`'s `2.383e-6` tolerance.

### Group 3: Non-distance operand (`Thickening` + `Cylinder`, `h = 0.5`, `r = 1.0`)

A tapered `Thickening` blade blended with a `Cylinder` (see `build_thickening_blend` in
`src/main.rs`), compared against `always_qef` at `h = 0.125`:

- Reference convergence check (`h = 0.25` vs `h = 0.125`): `union` `sign_diffs = 6`,
  `max_err = 7.957028e-2` (`0.159141h_coarse`); `diff` `sign_diffs = 3`,
  `max_err = 7.957028e-2`.
- At `h = 0.5`:
  - `union`: `current` `sign_diffs = 0`, `max_err = 4.036723e-2` (`0.080734h`); `always_qef`
    `sign_diffs = 8`, `max_err = 1.575656e-1` (`0.315131h`); `structural` `sign_diffs = 0`,
    `max_err = 1.575656e-1` (`0.315131h`).
  - `diff`: `current` `sign_diffs = 0`, `max_err = 4.593788e-2` (`0.091876h`); `always_qef`
    and `structural` both `sign_diffs = 0`, `max_err = 1.575656e-1` (`0.315131h`).

Note: the blade's trailing edge tapers thinner than `h = 0.5`, where QEF's sub-voxel feature
error (`O(h)`, ADR-0045) dominates over the gentle thickness gradient.

### Group 4: Nested blends

**4a. 3-box nested blend (`Blend(Diff, Blend(Union, A, B, 0.75), C, 0.75)`, `h = 0.25`)**,
compared against `always_qef` on single-box A at `h = 0.0625` (reference check `h = 0.125` vs
`h = 0.0625`: `sign_diffs = 8`, `max_err = 2.031250e-2`, `0.081250h_coarse`):

| Variant | `current` sign diffs (max err) | `always_qef` sign diffs (max err) | `structural` sign diffs (max err) |
| :--- | :--- | :--- | :--- |
| `single-A` | `28` (`6.991853e-2`, `0.279674h`) | `4` (`1.809858e-2`, `0.072394h`) | `4` (`1.809858e-2`, `0.072394h`) |
| `union-A` | `52` (`1.515325e-1`, `0.606130h`) | `4` (`1.809858e-2`, `0.072394h`) | `4` (`1.809858e-2`, `0.072394h`) |

Even with a single box A, the inner `Blend(Union)` is not a Euclidean distance (gradient up to
√2), causing `28` sign diffs in `current`; with `union-A` that rises to `52` (`0.606130h`).
Both `always_qef` and `structural` cut this to `4` sign diffs (`0.072394h`, within the
reference's `0.081250h_coarse` discretisation).

**4b. `m4_housing.json` (`h = 0.5`, `band = 3`, `Shell` + 2 nested `Blend`s)**:

- `current` vs `always_qef`: `sign_diffs = 0`, `max_diff = 5.000000e-1` (`1.000000h`), `rms_band = 1.941874e-2`.
- `current` vs `structural`: `sign_diffs = 0`, `max_diff = 5.000000e-1` (`1.000000h`), `rms_band = 1.939342e-2`.
- `always_qef` vs `structural`: `sign_diffs = 0`, `max_diff = 1.257432e-2` (`0.025149h`), `rms_band = 1.080810e-3`.

### Group 5: Quiet timings and peak RSS (`scripts/audit/timed.py --wait`)

| Case | Mode | Real (s) | User (s) | Instructions retired | Max RSS (bytes) | Start load (1m / 5m / 15m) |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `seam` (`h=0.25`) | `current` | `0.01` | `0.00` | `51400044` | `4145152` | `2.24` / `2.86` / `3.32` |
| `seam` (`h=0.25`) | `always_qef` | `0.00` | `0.03` | `536122366` | `5472256` | `2.24` / `2.86` / `3.32` |
| `seam` (`h=0.25`) | `structural` | `0.00` | `0.02` | `307617053` | `5324800` | `2.24` / `2.86` / `3.32` |
| `housing` (`h=0.5`) | `current` | `0.13` | `0.95` | `18437740178` | `22855680` | `2.24` / `2.86` / `3.32` |
| `housing` (`h=0.5`) | `always_qef` | `1.29` | `11.16` | `221891239873` | `40845312` | `2.24` / `2.86` / `3.32` |
| `housing` (`h=0.5`) | `structural` | `1.28` | `10.60` | `212935379014` | `39256064` | `2.24` / `2.86` / `3.32` |
| `m3` (`h=0.5`) | `eval` | `0.03` | `0.14` | `2035621147` | `16596992` | `2.24` / `2.86` / `3.32` |
| `m3` (`h=0.5`) | `eval_hermite` | `0.17` | `0.93` | `14065677175` | `25395200` | `2.24` / `2.86` / `3.32` |
| `m3` (`h=0.5`) | `redistance` | `0.28` | `1.84` | `31392648539` | `41041920` | `2.24` / `2.86` / `3.32` |
| `m1` (`h=1`) | `eval` | `0.63` | `4.90` | `41338925583` | `8617984` | `2.24` / `2.86` / `3.32` |
| `m1` (`h=1`) | `eval_hermite` | `8.97` | `82.48` | `674208989606` | `11599872` | `2.50` / `2.89` / `3.23` |
| `m1` (`h=1`) | `redistance` | `9.21` | `82.13` | `679578643926` | `18448384` | `2.28` / `2.82` / `3.17` |

Key timing observations:
- On `housing` (`Shell` + 2 nested `Blend`s), both `always_qef` (`1.29` s) and `structural`
  (`1.28` s) take about ten times `current` (`0.13` s), because the `Shell` and inner `Blend`
  operands are non-distance in both modes and dominate the cost.
- On `m3`, `redistance` completes in `0.28` s (`41041920` bytes RSS).
- On `m1`, `redistance` takes `9.21` s (`18448384` bytes RSS), of which `8.97` s is
  `eval_hermite` (bisection on `Thickening` blades); QEF mesh construction and distance
  evaluation add the small remainder.

## What it did not measure

- **Hermite data of a QEF-backed `Blend`**: a zero-distance `Offset` keeps the operand's zero
  set for Hermite crossings, but an outer `Blend` whose operand is wrapped in a zero-distance
  `Offset` needs its own Hermite crossing / normal check against closed forms if option (a) or
  (d) is adopted.
- **High-Lipschitz `Thickening` with thickness well above `h`**: Group 3's blade tapered below
  `h = 0.5`; a thick, steeply tapered blade (`t >= 2h`) was not measured separately.
- **Overlapping `CircularPattern` / `LinearPattern` copies**: `structural` conservatively treats
  every pattern as non-distance (requiring QEF), even when copies are disjoint.
