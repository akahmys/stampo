# A loft's correspondence, interpolation, field and B-rep

Q34 (ROADMAP.md §3, M9), its plan approved by the owner in the session (2026-12-01), the
sections placed on a path in the sweep's frame (A) and corresponding control point by
control point, all of one degree and one knot vector (a). It reads no code from outside
the repository.

## The question

How should a loft through closed sections placed along a `Kind::Path` interpolate between
them, evaluate its SDF and build its B-rep in arris?

## Decision rule (set before measuring)

Candidates: interpolation I1, linear between sections in t, and I2, a cubic through them
(`Interpolation`), each of the homogeneous control coordinates (w·x, w·y, w); field M1, the
sweep's (the path's nearest point, the section there in its plane, the end faces' excess),
and M2, the distance to the skinned surface by a search in (s, t). The reference is the
surface S(s, t), the section at t at its parameter s placed in the frame, and its closed
triangulation, its sign by its winding number; its own error by two triangulations
(128 and 256 points each way) agreeing.

The first trial run found that error at `2.478e-3` on F4 under I1, past the 10⁻³ the sign
check judges at: the triangulations' rows fell evenly in t, not on the crease I1 makes at a
section. Each triangulation's rows were then set piece by piece between the breaks, before
the run reported here; the rule was left as it stood.

Each fixture states the property it exercises and prints a figure showing it does
(`docs/templates/spike.md` item 1):

| Fixture | Property | Figure printed |
| :--- | :--- | :--- |
| F1 two equal squares, straight | correspondence trivial, a prism | M1 against the prism's closed form |
| F2 squares of side 2 and 4, straight | scale changing, a frustum | B-rep volume against the frustum's |
| F3 squares at 0°, 45°, 90° | I1 and I2 differing | a corner's angle at t = 0.25 under each |
| F4 squares at the start, a tenth of the way and the end | a cubic's overshoot | the overshoot past the sections about t |
| F5 squares along a quarter circle | a bending path's frame | the path's turn |
| F6 a circle and a diamond on its knots | a curve and a polygon raised to it, rational | spans, compatible, rational |

1. **Interpolation**: I2 if on F3 and F4 its overshoot is at most 5 % of the sections'
   scale and no section crosses itself; otherwise I1.
2. **Field**: M1 if on every fixture its zero set lies within 10⁻⁴ mm of the surface, it
   has no sign error where the reference's distance passes 10⁻³, and its measured |∇φ| is
   within a declared L; otherwise M2.
3. **B-rep**: every fixture passes arris's `Level::Full`, its sides within 10⁻⁴ mm of the
   surface, F2's volume within 10⁻³ of the frustum's, within 2 GB.

## How to run it

Every figure below is in `OUTPUT.txt`, one run (`## run.sh ef3d12d 2026-12-01`) of:

```bash
sh spikes/q34-loft/run.sh >> spikes/q34-loft/OUTPUT.txt 2>&1
```

## Findings

### Part 1: correspondence and interpolation

Every fixture's sections are compatible (one degree, one knot vector), 4 spans each; F6's
are rational. No interpolated section crosses itself under either (`crossing_t=0`).

| Fixture | I1 overshoot | I2 overshoot | corner 0 at t = 0.25, I1 / I2 |
| :--- | :--- | :--- | :--- |
| `F3_twisted` | `0.0000` | `0.0000` | `-112.5000` / `-110.8812` |
| `F4_uneven` | `0.0000` | `0.3337` | `-135.0000` / `-135.0000` |
| `F5_arc` | `0.0000` | `0.0000` | `-135.0000` / `-135.0000` |

### Part 2: field M1 against the reference

| Fixture | `zero_set_err` | `ref_err` | `judged` | `sign_errors` | `max_grad` |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `F1_prism` I1 | `2.073e-10` | `2.265e-14` | 2744 | 0 | `1.0000` |
| `F2_frustum` I1 | `5.292e-9` | `2.331e-14` | 2720 | 0 | `1.0607` |
| `F3_twisted` I1 | `5.206e-9` | `1.802e-4` | 2744 | 0 | `1.1166` |
| `F3_twisted` I2 | `5.168e-9` | `1.843e-4` | 2743 | 0 | `1.1161` |
| `F4_uneven` I1 | `2.617e-8` | `4.441e-16` | 2744 | 0 | `2.0310` |
| `F4_uneven` I2 | `2.495e-8` | `3.012e-4` | 2744 | 0 | `2.1684` |
| `F5_arc` I1 | `6.512e-9` | `2.375e-4` | 2742 | 0 | `1.0058` |
| `F5_arc` I2 | `7.581e-9` | `2.727e-4` | 2742 | 0 | `1.0147` |
| `F6_circle_diamond` I1 | `1.917e-9` | `5.024e-4` | 2744 | 0 | `1.0082` |

The two triangulations' windings disagree nowhere (`winding_disagree=0`). F1's field lies
within `1.931e-10` of the prism's closed form; F5's path turns `90.0000`°. A fixture of two
sections is run under I1 alone, the cubic through two sections being the line.

### Part 3: B-rep in arris

| Fixture | pieces | `max_dev` | `fast_ok` / `full_ok` | `vol` | `rel_err` |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `F1_prism` I1 | 1 | `8.882e-16` | `true` / `true` | `16.000000` | `4.441e-16` |
| `F2_frustum` I1 | 1 | `9.155e-16` | `true` / `true` | `37.333333` | `3.806e-16` |
| `F3_twisted` I1 | 2 | `8.899e-16` | `true` / `true` | `14.437903` | — |
| `F3_twisted` I2 | 2 | `9.421e-16` | `true` / `true` | `15.816989` | — |
| `F4_uneven` I1 | 2 | `4.965e-16` | `true` / `true` | `46.933333` | — |
| `F4_uneven` I2 | 2 | `9.930e-16` | `true` / `true` | `83.423868` | — |
| `F5_arc` I1 | 2 | `6.432e-6` | `true` / `true` | `100.513424` | — |
| `F5_arc` I2 | 2 | `8.018e-6` | `true` / `true` | `114.231886` | — |
| `F6_circle_diamond` I1 | 1 | `9.375e-6` | `true` / `true` | `22.811462` | — |

Each side is a patch for each of the sections' 4 spans and each piece between the
sections and the path's knots, 17 points along a piece and 2 across a polygon's edge or 17
across a curve's span; the ends are planes.

### Timings and memory (`scripts/audit/timed.py --wait`, release)

- `time_field`: `40.47` s real, `40.40` s user, `101613568` bytes max RSS (load `1.73 2.21 3.45` → `1.49 2.09 3.35`).
- `time_brep`: `74.60` s real, `74.46` s user, `64143360` bytes max RSS (load `1.49 2.09 3.35` → `1.48 1.96 3.19`).

## What the rule chooses

1. **I1, linear between sections**: I2 overshoots F4's sections by `0.3337` of their scale,
   past 5 %; I1 by `0.0000` on every fixture, and no section crosses itself under it.
2. **M1, the sweep's field, with a declared Lipschitz constant**: its zero set lies within
   `2.617e-8` mm of the surface on every fixture, no sign error among the points judged,
   and its |∇φ| reaches `2.0310` (F4 under I1), so that the node declares L as a sweep does.
   M2 was not needed and not built.
3. **Bicubic patches between the breaks, plane ends**: every fixture passes `Level::Full`,
   its sides within `9.375e-6` mm of the surface, F2's volume within `3.806e-16` of the
   frustum's, at `101613568` bytes at most.

## What was not measured

- Sections of differing counts (scope b), and a polygon of degree 1 lofted to a curve of
  another degree than 2.
- A closed path; sections crossing one another along the path (a section past the path's
  curvature radius).
- More than three sections, or a path with knots inside it (F5's quarter circle has none).
- The field's cost against a sweep's, and the B-rep at a path's or sections' limits.
