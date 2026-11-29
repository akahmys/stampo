# Surface area from an SDF

Q22b (ROADMAP.md §3, Q22b), run 2026-11-30 against stampino at the commit `OUTPUT.txt` names
(`e419e4a`), its plan approved by the owner in the session. It reads no code from outside the
repository; `run.sh` exposes `stampino::qef::dc_mesh` as `pub` in the temporary `git archive`
copy so the spike measures the exact product implementation without modifying `HEAD`'s crates.
Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q22b-area/run.sh >> spikes/q22b-area/OUTPUT.txt 2>&1
```

## The question

Q22 (`spikes/q22-mass`) found both `surface_nets` mesh area and cosine-delta area past the
`0.01` (1 %) bound at a voxel of `1/50` of the largest dimension on sharp-edged solids. Which
means gives a solid's surface area from its SDF within `0.01` at `1/50` (sharp edges and unions
among the references), or at what order and constant?

## The candidate means and the decision rule

The references are Q22's eight non-plate solids (`cylinder`, `sphere`, `torus`,
`hollow cylinder`, `boss`, `L`, `box`, `box turned`) plus thin plates (`0.5`, `1`, `2`, `4`,
`8` voxels at `1/50`, axis-aligned and turned), each measured at `1/12.5`, `1/25`, `1/50` and
`1/100` across Q22's three lattice placements (`src/main.rs`), keeping the worst relative error
against closed forms.

Five SDF means are compared, plus `arris_brep` (`stampino-brep::brep` + `Brep::fused` +
`arris::ops::measure::mass_properties`) as a B-rep cross-check:

- **`deriv_two_half`**: `(V(+h/2) − V(−h/2)) / h`, where `V(±ε)` is Q22's corrected voxel
  volume of `φ ∓ ε`, summed per voxel as `share(φ − hi, h) − share(φ − lo, h)` to avoid
  cancelling interior volume.
- **`deriv_two_one`**: `(V(+h) − V(−h)) / (2h)`.
- **`deriv_out`**: one-sided `(V(+h/2) − V(0)) / (h/2)`.
- **`deriv_in`**: one-sided `(V(0) − V(−h/2)) / (h/2)`.
- **`qef_mesh`**: triangle area sum of `stampino::qef::dc_mesh(&hermite, h)` (ADR-0045), from
  `evaluate` with `Settings::DEFAULT_HERMITE_STEPS`.

**Decision rule (set before measuring):** a means is a candidate if its worst relative error
at `1/50` is at most `0.01` across all eight non-plate references. Among candidates, prefer
higher convergence order, then lower runtime cost (`timed.py`).

## Findings

### Non-plate references at `1/50`

Worst relative error over the three placements at `1/50`, and log-log convergence order across
`1/12.5` to `1/100`:

| Solid | `deriv_two_half` (order) | `deriv_two_one` (order) | `deriv_out` (order) | `deriv_in` (order) | `qef_mesh` (order) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `cylinder` | `3.436263e-3` (`0.423`) | `3.085409e-3` (`0.406`) | `3.018540e-2` (`1.400`) | `3.559647e-2` (`0.795`) | `1.381795e-4` (`1.945`) |
| `sphere` | `3.727016e-3` (`0.846`) | `8.719551e-4` (`1.568`) | `2.664038e-2` (`0.972`) | `1.935723e-2` (`0.990`) | `3.835587e-4` (`2.034`) |
| `torus` | `8.293191e-4` (`1.340`) | `1.704231e-4` (`1.249`) | `4.565586e-2` (`0.933`) | `4.558649e-2` (`1.008`) | `2.321014e-3` (`2.124`) |
| `hollow cylinder` | `8.322483e-3` (`0.625`) | `2.929961e-3` (`1.123`) | `2.175283e-2` (`0.604`) | `3.839779e-2` (`0.892`) | `2.272999e-4` (`1.938`) |
| `boss` | `4.253844e-2` (`-0.468`) | `3.690509e-2` (`-0.546`) | `5.498020e-2` (`0.464`) | `4.090961e-2` (`0.220`) | `1.106165e-4` (`1.938`) |
| `L` | `1.188307e-2` (`0.396`) | `1.137246e-2` (`0.462`) | `3.246240e-2` (`0.958`) | `5.622855e-2` (`0.760`) | `2.285714e-5` (`-5.153`) |
| `box` | `1.003609e-2` (`0.335`) | `9.563438e-3` (`0.402`) | `3.014056e-2` (`0.916`) | `5.021274e-2` (`0.743`) | `1.075971e-13` (`4.078`) |
| `box turned` | `3.365476e-3` (`0.901`) | `5.169736e-3` (`0.682`) | `1.930442e-2` (`1.037`) | `2.596729e-2` (`0.971`) | `3.487956e-4` (`0.531`) |
| **Max at `1/50`** | **`4.253844e-2` (past)** | **`3.690509e-2` (past)** | **`5.498020e-2` (past)** | **`5.622855e-2` (past)** | **`2.321014e-3` (within)** |

Key observations:

1. **`qef_mesh` is the only SDF means within `0.01` at `1/50`** (`max_err 2.321014e-3`, on
   `torus`; every other non-plate solid is at most `3.835587e-4`). It converges at order ~2 on
   every curved solid (`cylinder` `1.945`, `sphere` `2.034`, `torus` `2.124`,
   `hollow cylinder` `1.938`, `boss` `1.938`), reaches `1.075971e-13` on axis-aligned `box`,
   and `2.285714e-5` on `L` (falling to `5.714285e-6` at `1/100`; its coarse runs at `1/12.5`
   and `1/25` landed on exact grid lines at `8.515077e-10` and `2.128794e-9`, which makes the
   four-point log-log slope negative). On `box turned`, sub-cell rotated corners stay within
   `3.487956e-4` at `1/50` and `5.871930e-5` at `1/100`.
2. **All four volume-derivative means fail the `0.01` bound at `1/50`.** The worst failure is
   `boss` (`4.253844e-2` for `deriv_two_half`, `3.690509e-2` for `deriv_two_one`, worsening to
   `4.676501e-2` and `4.139223e-2` at `1/100`, negative orders `-0.468` and `-0.546`): because
   the cylinder rests flush on the box's top face, `min(φ_box, φ_cyl)` reaches `0` on the
   internal shared disk with `φ < 0` on both sides, so `V(−ε)` carves a slit of thickness `2ε`
   along that internal disk and adds an O(1) area bias that does not vanish as `h → 0`.
   `qef_mesh` only emits quads on sign-changing edges and is completely unaffected.

### Thin plates by `t/h`

Worst relative error over all plate thicknesses, resolutions, orientations (axis-aligned and
turned) and placements:

| Means | `t/h = 0.5` | `t/h = 1` | `t/h = 2` | `t/h = 4` | `t/h = 8` | `t/h = 16` | Within `0.01` from |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `deriv_two_half` | `3.5270e-1` | `2.4012e-1` | `1.4709e-2` | `1.3980e-2` | `1.2788e-2` | `6.5859e-3` | `t/h = 16` |
| `deriv_two_one` | `3.4369e-1` | `2.3800e-1` | `1.2068e-1` | `1.3214e-2` | `1.2114e-2` | `6.4176e-3` | `t/h = 16` |
| `deriv_out` | `2.1539e-1` | `1.2693e-1` | `1.7060e-1` | `6.7707e-2` | `3.8667e-2` | `1.9252e-2` | past at every `t/h` |
| `deriv_in` | `5.1923e-1` | `5.3704e-1` | `1.7977e-1` | `7.0345e-2` | `6.4242e-2` | `3.2424e-2` | past at every `t/h` |
| `qef_mesh` | `1.0000e0` | `1.3030e-1` | `4.2936e-4` | `8.8229e-4` | `9.9260e-5` | `9.1778e-5` | **`t/h = 2`** |

Below `t/h = 1`, a plate can sit between voxel corners with no sign change (`qef_mesh` error
`1.0000e0`). From `t/h = 2` upward, `qef_mesh` stays below `8.8229e-4` — four times thinner
than the `t/h = 8` threshold Q22 found for corrected volume.

### B-rep cross-check (`arris_brep`)

`arris_brep` built and fused all 18 fixtures (including `sphere`, `torus`, `boss`, `L`,
`hollow cylinder`, and all plates) and matched closed-form surface area to at most
`5.742533e-16` (`plate 4 voxels`), confirming both the closed-form references and that B-rep
area is exact where a B-rep exists.

### Runtime cost (`timed.py --wait`)

| Solid (`h`) | Method | Area | Real (s) | User (s) | Max RSS (bytes) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `boss` (`h=0.12`) | `eval` | — | `0.00` | `0.01` | `5603328` |
| `boss` (`h=0.12`) | `deriv_two_half` | `152.797678` | `0.00` | `0.00` | `5554176` |
| `boss` (`h=0.12`) | `qef_mesh` (`21400` tris) | `148.288349` | `0.02` | `0.09` | `12042240` |
| `boss` | `arris_brep` | `148.27433388230818` | `0.00` | `0.00` | `7176192` |
| `m1` (`h=1`) | `eval` | — | `0.65` | `4.88` | `8798208` |
| `m1` (`h=1`) | `deriv_two_half` | `15279.093191` | `0.66` | `4.89` | `8716288` |
| `m1` (`h=1`) | `qef_mesh` (`34448` tris) | `15656.142270` | `9.10` | `82.08` | `18481152` |

On `boss` at `1/50`, `qef_mesh` adds `0.02` s real (`12042240` B RSS). On `m1` at `h=1`,
`qef_mesh` takes `9.10` s real (`82.08` s user), dominated by Hermite evaluation of
`Thickening` blades (known from ADR-0045); when the caller already evaluated with Hermite
data, `dc_mesh` and triangle summation add only the mesh pass.

## What was not measured

- `SdfOnly` nodes (`Blend`, `Tpms`, `Shell`, `Offset`, `Opening`, `Closing`) and curved-face
  unions with non-axis-aligned seams.
- `m1`'s `qef_mesh` area (`15656.142270`) against Q22c's independent B-rep reference (only
  `m1`'s timing and raw area were printed here).
- `dc_mesh` time separated from `evaluate(..., with_hermite)` time on `m1`.

## Verdict

By the pre-set rule, **`qef_mesh` (`stampino::qef::dc_mesh` triangle area sum)** is the only
qualifying SDF means: it is within `0.01` at `1/50` on all eight non-plate references (worst
`2.321014e-3`, order ~2 on curved surfaces, exact to `1.075971e-13` on axis-aligned boxes),
works on thin plates down to `t/h = 2` (`4.2936e-4`), and reuses ADR-0045's shared
Hermite-QEF surface builder with no new geometry mechanism.
