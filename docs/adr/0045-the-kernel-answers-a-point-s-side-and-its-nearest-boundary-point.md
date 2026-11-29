# ADR-0045: φ defines sign and zero set; Euclidean distance comes from the Hermite-QEF surface

- **Status**: Amended
- **Date**: 2026-11-28, rewritten 2026-11-29 and 2026-11-30

## Context

φ, joined by min and max, is no distance where operands meet: a union's inside is too
shallow near its seams, a difference's outside off near its cut's rim (ADR-0032, Q30), and
a thickening, a scroll and a blend are no distance either. Its zero set and signs were made
right at any placement by ADR-0044 (`tests/ties.rs`), but every path taking a distance
(offsets, openings, closings, shells, thin walls) took φ or `surface_nets`'s mesh distance.
Q30 (`spikes/q30-distance/REPORT.md`, 2026-11-28) found φ parting unions' seams at every
placement (`m3`'s inward offset off R by 470381 voxels) and `surface_nets`'s mesh parting
no seam but cutting box corners by `1.1547` voxels.

The first version of this record (2026-11-28) proposed answering every distance consumer
from one exact `nearest_boundary_point` query held to the model's diagonal times 10⁻⁹
(ADR-0046). Four spikes then measured that premise and failed it:

- Q30b (`spikes/q30b-nearest`, not kept) found an exact nearest point at every band voxel
  too slow (2570 s on `m3`).
- Q30c (`spikes/q30c-stages/REPORT.md`, 2026-11-29) tried proving where φ equals the exact
  distance: it left 10.481% of `stack`, 10.474% of `ring` and 28.820% of `m1` unshown, at
  about six times evaluation's instructions, and found arris projects onto untrimmed
  surfaces only, not trimmed faces.
- Q30d (`spikes/q30d-processing/REPORT.md`, 2026-11-29) found dilation distributing over
  unions, leaving 9% to 33% of eroded unions' ranges hidden at seams.
- Q30e (`spikes/q30e-seams/REPORT.md`, 2026-11-29) tried finding seam distances from CSG
  terms and meeting curves alone: 0 of 2981 points found on `stack`, 0 of 1947 on `ring`,
  0 of 1496 on `boss`, 0 of 657 on `m1`. Exact trimmed-face projection would require full
  B-rep Booleans, which fail on crossing blades and scrolls in arris and do not exist at
  all for SDF-only nodes (`Blend`, `Tpms`, `Shell`, or a second-step `Opening`/`Closing`).

Q30f (`spikes/q30f-qef-distance/REPORT.md`, 2026-11-29) then measured a Dual Contouring
mesh with QEF built from `Sdf::hermite` (`Nearest`, signed by φ) on Q29b/Q30's fixtures
across 10 axis-aligned and 3 rotated placements, curved analytic solids (`h` 1.0, 0.5,
0.25), `m3` (`h` 0.5), `Blend`, `Tpms` and `m1` (`h` 1.0):

- Sign disagreements against R dropped to 0 across all 13 placements on `stack`, `ring`,
  `coplanar`, `flush`, `boss` and `m3` (`seam_intact=true`).
- Axis-aligned box distance error dropped from `1.154701` voxels (`surface_nets`) to
  `7.075193e-8` voxels (`f32` rounding).
- Cylinder (`qef_relaxed`: `0.0389h` to `0.0099h`, `4.62x`) and sphere (`0.0656h` to
  `0.0177h`, `3.89x`) converged quadratically; `Blend`, `Tpms`, `m1` and 2-step openings
  all succeeded cleanly.
- Resolution-dependent residuals remained on rotated sharp corners (`0.2476h` on `stack`
  and `coplanar`, `0.4750h` on `ring`, where an apex pokes between lattice points without
  enclosing one) and on a torus at `h = 0.25` (`0.0780h`, `1.92x`).

## Decision

The owner accepted on 2026-11-29, rewriting this record in place and replacing the exact
nearest-boundary-point contract with the two-tier contract aligned with ADR-0046:

1. **φ defines sign, zero set, Hermite data and Lipschitz bound — never Euclidean distance
   away from the zero set** (Tier 1, ADR-0046 item 1). Evaluation stays fast and
   compositional; Hermite crossings, normals and named meshes stay Tier 1 queries on φ's
   zero set rather than being routed through a distance query.
2. **Euclidean distance comes from one shared mechanism: the Hermite-QEF surface** (Tier 2,
   ADR-0046 item 4). Whenever an operation requires signed Euclidean distance away from
   ∂S, it builds a QEF Dual Contouring mesh from the operand's `Sdf::hermite` and takes
   `Nearest` signed by φ. Its error is stated by the resolution `h`: `f32` rounding on
   resolved axis-aligned polyhedral edges, O(h²) on smooth curved surfaces, and O(h) on
   rotated sub-cell corners and features thinner than `h`.
3. **Every distance consumer uses this mechanism and becomes a graph operation where it
   produces a solid**:
   - `Offset`, `Opening` and `Closing` become `SdfOnly` graph nodes (`Role::Meshed`):
     `Offset(S, r) = d_QEF(S) - r`, with `Opening` and `Closing` as two-step compositions,
     removing `offset.rs`'s `Band::Kept` / `Band::Redistanced` split.
   - `Shell(S, t)` becomes `max(d_QEF(S), -d_QEF(S) - t)`. Q25's region-held differences
     and Q26's `SOLID_LAYER`, expected here to become unnecessary, were kept by measurement
     (ADR-0036).
   - `thin_walls` and M5's wall-thickness field read `d_QEF(S)` rather than raw φ, removing
     union-seam false positives and the twice-the-band cap.
   - An explicit redistancing operation is provided when an external consumer needs a true
     Euclidean SDF in brodo's SDF v2 format, while plain `evaluate` keeps fast φ.

## Consequences

- **Records rewritten as each path moves in its own unit**: ADR-0032 (offsets, openings and
  closings), ADR-0036 (shells), ADR-0025 (thin walls).
- **Synergy with M7**: the QEF Dual Contouring surface builder serves both Q30's
  redistancing (which needs no manifoldness guarantee, since sign comes from φ) and M7's
  mesher.
- **Measured before or during the implementation units**:
  - the torus's `0.0780h` error at `h = 0.25` was traced to the `1e-6` eigenvalue threshold
    fitting sharp corners on smooth saddle cells; raising the threshold to `1e-2` (singular
    value `0.1`, Ju et al. 2002) reduced torus error to `0.0305h` (`4.16x`), keeping
    cylinder (`0.0111h`, `4.13x`), sphere (`0.0175h`, `3.71x`) and axis-aligned boxes
    (`7.075193e-8h`), and landed with `qef::dc_mesh` and `stampino::redistance` (Unit Q30-1);
  - Hermite data of `Node::Offset` (`Decided::Offset`), so that a second-step
    `Opening`/`Closing` or nested `Offset`/`Shell` uses QEF at every depth.
- **Not measured**: the QEF paths' time on `m3` and `m1` by `timed.py` on a quiet machine
  (Q30f's host load was over the limit), and whether `Sdf::hermite`'s bisection on
  `Thickening` (`Ruled::nearest`) needs acceleration.
- **Two paths do not follow items 1 and 2 yet** (found 2026-11-30):
  - **A blend** joins its operands' φ by the rolling ball's formula (ADR-0035), reading φ
    as a distance within its radius, which item 1 forbids. A probe on a copy of `39910a8`,
    not kept, blended a box [−3, 3] × [−1.1, 1.1]² with a box [−0.5, 0.5] × [−3, 3] ×
    [−0.4, 1.6] at h 0.25, the first made whole and again as the union of [−3, 0.9] and
    [0.6, 3]: the difference changed sign at 30 voxels at r 0.75 (largest difference
    0.92 voxels) and 26 at r 1.5 (1.69), the intersection at 4 at each, the union at
    none, its inside values alone apart. One solid so takes two shapes by how it is built.
    `tests/blend.rs` builds its references by the same formula on φ, so it cannot see
    this. How a blend's operands take a distance is Q31 (ROADMAP.md §3).
  - **A TPMS sheet** takes its distance from `surface_nets`' mesh of its field's zero set
    (ADR-0033), not from a Hermite-QEF surface as item 2 has every distance; its error
    against QEF's is not measured.
- ARCHITECTURE.md is updated as each unit lands, not before.
