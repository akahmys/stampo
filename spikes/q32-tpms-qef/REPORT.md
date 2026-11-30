# TPMS mid-surface distance: `surface_nets` vs Hermite-QEF

Q32 (ROADMAP.md §1, ADR-0033, ADR-0045 item 2), run 2026-11-30 against stampino at commit
`1f32647`, its plan approved by the owner in the session. It reads no code from outside the
repository. Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q32-tpms-qef/run.sh >> spikes/q32-tpms-qef/OUTPUT.txt 2>&1
```

## The question

ADR-0045 item 2 routes Euclidean distance queries through one shared Hermite-QEF Dual
Contouring surface (`qef.rs`), with one remaining unmeasured exception: `Node::Tpms` builds
its mid-surface `f = 0` with `surface_nets` (`tpms.rs`, ADR-0033) and takes unsigned
`Nearest` distance less half the thickness.

This spike compares two modes through the product's own `stampino::evaluate` on copies of
`HEAD` (`git archive HEAD`):

- **`current`**: `HEAD` unmodified (`mid_surface` rasterized on the grown leaf box, meshed by
  `surface_nets`).
- **`qef`**: `HEAD` with `qef.patch` applied in the temporary copy (`f` evaluated at voxel
  corners of the same grown leaf box, sign-changing interior edges bisected to `f32` fraction
  precision with exact `∇f / |∇f|`, meshed by `qef::dc_mesh_from_samples`).

## Decision rule (set before measuring)

Switch TPMS mid-surface reconstruction from `surface_nets` to Hermite-QEF if all three hold:

1. `qef` strictly lowers both max half-wall error and max band SDF error on all three
   surfaces (`Gyroid`, `SchwarzP`, `Diamond`) at `h = 0.50` and `h = 0.25`, with near-quadratic
   convergence as `h` halves.
2. Zero `NoNormal`, `NotConverged` or panics across all fixtures (on-lattice, off-lattice,
   ADR-0033 cases, rotated copy via `CircularPattern`, and surrounding node compositions).
3. Release wall time (`scripts/audit/timed.py --wait`) of `qef` is at most twice `current`
   and peak RSS is at most one and a half times `current`.

Otherwise, keep `surface_nets` or put the measured trade-off to the owner.

**Outcome of the rule**: **criteria 1 and 3 both failed.** At `h = 0.25`, `current`
(`surface_nets`) has lower `wall_max` on all three surfaces and lower `band_max` on Gyroid
and Diamond, converges faster from `h = 0.50` to `h = 0.25`, and uses less time and less
memory on every timed case. **Recommendation: keep `surface_nets` for the TPMS mid-surface as
a measured exception in ADR-0033 and ADR-0045.**

## Reference verification

Analytic projection onto `f = 0` (`surface_foot_step`, 27 starts around each query point,
discarding unconverged feet) was checked on band voxels inside `[0, 10]³` at `h = 0.50` by
comparing step `0.50 h` against `0.75 h`:

| Surface | `n` | `max_abs_f` | `max_align` | `max_step_diff` |
| :--- | :--- | :--- | :--- | :--- |
| `gyroid` | `4008` | `1.506548e-10` | `2.572425e-5` | `1.295120e-8` |
| `schwarzp` | `3344` | `2.553513e-15` | `5.012516e-11` | `1.332268e-15` |
| `diamond` | `4080` | `6.704338e-12` | `8.625043e-9` | `1.554312e-15` |

Reference error is at most `1.295120e-8` mm, five orders of magnitude below the measured
discretization errors.

## Findings

### Group 1: Core 3 surfaces convergence (`period = 10`, `T = 1`, off-lattice cube)

On-lattice and off-lattice cubes produced identical `wall_max` and `band_max` on Gyroid and
Diamond and nearly identical values on Schwarz P (full table in `OUTPUT.txt`). Off-lattice
results:

| Surface | `h` | `current` `wall_max` (`wall_rms`) | `qef` `wall_max` (`wall_rms`) | `current` `band_max` (`band_rms`) | `qef` `band_max` (`band_rms`) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `gyroid` | `1.00` | `2.150162e-1` (`5.802225e-2`) | `1.657574e-1` (`4.385722e-2`) | `9.613404e-2` (`4.133739e-2`) | `7.152495e-2` (`2.766331e-2`) |
| `gyroid` | `0.50` | `2.734984e-2` (`9.718556e-3`) | `2.376613e-2` (`8.076501e-3`) | `3.156657e-2` (`8.378405e-3`) | `2.517923e-2` (`6.950391e-3`) |
| `gyroid` | `0.25` | `5.802147e-3` (`1.964097e-3`) | `8.839374e-3` (`1.919077e-3`) | `7.566807e-3` (`2.124077e-3`) | `7.709259e-3` (`1.853474e-3`) |
| `schwarzp` | `1.00` | `8.124007e-2` (`2.437657e-2`) | `1.919378e-2` (`6.239084e-3`) | `8.712669e-2` (`2.380067e-2`) | `2.231997e-2` (`7.674247e-3`) |
| `schwarzp` | `0.50` | `2.621794e-2` (`7.870799e-3`) | `1.675196e-2` (`5.313177e-3`) | `1.864570e-2` (`6.590525e-3`) | `2.004617e-2` (`4.451085e-3`) |
| `schwarzp` | `0.25` | `5.737406e-3` (`1.446461e-3`) | `5.909572e-3` (`1.270100e-3`) | `7.127654e-3` (`1.877934e-3`) | `4.900837e-3` (`1.172427e-3`) |
| `diamond` | `1.00` | `1.716456e-1` (`7.554541e-2`) | `1.987678e-1` (`5.628190e-2`) | `1.732748e-1` (`6.754370e-2`) | `1.839678e-1` (`4.145263e-2`) |
| `diamond` | `0.50` | `4.388799e-2` (`1.361360e-2`) | `2.689588e-2` (`1.052036e-2`) | `5.423773e-2` (`1.464409e-2`) | `4.358578e-2` (`1.266405e-2`) |
| `diamond` | `0.25` | `9.347522e-3` (`3.039920e-3`) | `1.029882e-2` (`3.017240e-3`) | `1.045015e-2` (`3.088627e-3`) | `1.204202e-2` (`3.182281e-3`) |

Convergence ratios from `h = 0.50` to `h = 0.25` (off-lattice):

| Surface | `current` `wall_05_025` | `qef` `wall_05_025` | `current` `band_05_025` | `qef` `band_05_025` |
| :--- | :--- | :--- | :--- | :--- |
| `gyroid` | `4.714` | `2.689` | `4.172` | `3.266` |
| `schwarzp` | `4.570` | `2.835` | `2.616` | `4.090` |
| `diamond` | `4.695` | `2.612` | `5.190` | `3.619` |

`qef` improves RMS error modestly on most cases, but has larger worst-case `wall_max` on all
three surfaces at `h = 0.25` and slower worst-case convergence (`2.612` to `2.835` vs `4.570`
to `4.714` for `current`). Whether the worst-case QEF outliers come from `RELAXED_LIMIT` or
`EIGEN_THRESHOLD` on smooth saddle cells was not measured (**unverified**).

### Group 2: ADR-0033 cases and rotation (`h = 0.50`)

| Case | `current` `wall_max` (`band_max`) | `qef` `wall_max` (`band_max`) |
| :--- | :--- | :--- |
| `schwarzp_p20_t4` | `1.085059e-2` (`8.345161e-3`) | `9.492256e-3` (`9.007988e-3`) |
| `schwarzp_p10_t2` | `1.291684e-2` (`1.810655e-2`) | `2.295718e-2` (`1.382028e-2`) |
| `gyroid_rot120` | `3.796651e-2` (`4.293891e-2`) | `3.322408e-2` (`3.668805e-2`) |

### Group 3: Hermite data (`h = 0.50`)

Both `current` and `qef` succeeded on all five cases with `sdf_same=true` and `wrong_dir=0`:

| Case | `current` `max_dist_err` (`max_ang_err`) | `qef` `max_dist_err` (`max_ang_err`) |
| :--- | :--- | :--- |
| `gyroid_off` | `1.841348e-2` (`2.495950e-4`) | `2.701724e-2` (`2.657187e-4`) |
| `schwarzp_off` | `1.555753e-2` (`2.664531e-4`) | `1.669928e-2` (`2.955931e-4`) |
| `diamond_off` | `4.683450e-2` (`2.566707e-4`) | `2.972006e-2` (`2.714054e-4`) |
| `schwarzp_p20_t4` | `1.251650e-2` (`2.688476e-4`) | `9.641018e-3` (`2.920176e-4`) |
| `gyroid_rot120` | `3.857648e-2` (`1.538021e-1`) | `2.947766e-2` (`2.838751e-4`) |

### Group 4: Surrounding nodes (`h = 0.50`)

Both `current` and `qef` succeeded without error on plain evaluation and Hermite data across
all four compositions:

| Composition | `current` leaves / inside / crossings | `qef` leaves / inside / crossings |
| :--- | :--- | :--- |
| `tpms_of_union` | `63` / `1718` / `2844` | `63` / `1718` / `2856` |
| `shell_of_tpms` | `64` / `2649` / `7488` | `64` / `2740` / `7464` |
| `offset_of_tpms` | `63` / `4065` / `4908` | `63` / `4111` / `4904` |
| `blend_with_tpms` | `63` / `3540` / `4062` | `63` / `3539` / `4084` |

### Group 5: Quiet timings and peak RSS (`scripts/audit/timed.py --wait`, `--release`)

All runs executed at load `2.44` to `2.48` (1m), `2.68` to `2.69` (5m), `2.52` (15m):

| Case | Mode | Real (s) | User (s) | Instructions retired | Max RSS (bytes) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `gyroid_05` | `current` | `0.06` | `0.16` | `1944587944` | `20480000` |
| `gyroid_05` | `qef` | `0.13` | `0.21` | `2313469855` | `35635200` |
| `schwarzp_05` | `current` | `0.04` | `0.14` | `1862258937` | `14319616` |
| `schwarzp_05` | `qef` | `0.11` | `0.20` | `2387081205` | `29442048` |
| `diamond_05` | `current` | `0.06` | `0.16` | `1877495233` | `22020096` |
| `diamond_05` | `qef` | `0.19` | `0.27` | `2857558273` | `43810816` |
| `gyroid_05_h` | `current` | `0.08` | `0.35` | `4558355882` | `21331968` |
| `gyroid_05_h` | `qef` | `0.15` | `0.39` | `4747599056` | `36700160` |
| `schwarzp_05_h` | `current` | `0.06` | `0.30` | `4125184192` | `15089664` |
| `schwarzp_05_h` | `qef` | `0.14` | `0.35` | `4600983083` | `30326784` |
| `diamond_05_h` | `current` | `0.09` | `0.36` | `4760385387` | `23003136` |
| `diamond_05_h` | `qef` | `0.22` | `0.47` | `5704553668` | `44957696` |
| `gyroid_025` | `current` | `0.12` | `0.65` | `8502432237` | `24903680` |
| `gyroid_025` | `qef` | `0.22` | `0.75` | `8939315395` | `50200576` |
| `schwarzp_025` | `current` | `0.11` | `0.60` | `8691860948` | `22773760` |
| `schwarzp_025` | `qef` | `0.18` | `0.68` | `9215804214` | `38518784` |
| `diamond_025` | `current` | `0.13` | `0.67` | `8291976375` | `27033600` |
| `diamond_025` | `qef` | `0.29` | `0.82` | `9372920041` | `57737216` |
| `gyroid_025_h` | `current` | `0.25` | `1.76` | `25594988922` | `27885568` |
| `gyroid_025_h` | `qef` | `0.36` | `1.88` | `26062858590` | `53035008` |

`qef` is slower in wall time and uses roughly double the peak RSS on every timed case
(caused in part by the unparallelized corner evaluation and `BTreeMap` accumulation in
`qef.patch`, **unverified**).

## What this spike did not measure

- QEF with `RELAXED_LIMIT = 0` (strict `[0, 1]³` clamping) or a different `EIGEN_THRESHOLD`
  tuned for smooth minimal surfaces; the spike tested the shared `qef::dc_mesh` solver as
  defined in ADR-0045.
- Parallelizing `mid_surface_qef`'s corner evaluation and crossing bisection.
- Periods smaller than `10` mm, thicknesses thinner than one voxel, or grids larger than
  `343` leaves.
- Why `gyroid_rot120` in Group 3 showed a single larger `max_ang_err` (`1.538021e-1` rad) on
  `current` vs `2.838751e-4` rad on `qef`.
