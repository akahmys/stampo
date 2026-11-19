# ADR-0037: A curve through points is interpolated at chord length, a law at its abscissae

- **Status**: Amended
- **Date**: 2026-11-19

## Context

The owner asked on 2026-11-17 for a curve through given points: tabulated points spaced
unevenly, for a plane curve or for a quantity along a parameter. Until then a graph's
curves and laws were NURBS a template wrote out whole (ADR-0012), and `Curve::circle`,
`Curve::polyline`, `Law::linear` and `Law::constant` were the only ones stampino built.
`stampino-brep`'s `fit.rs` already interpolated grids of points by cubic B-splines, at
the parameters i/(n − 1), for B-rep faces.

The owner approved the plan on 2026-11-19, choosing each proposal put:
- the curve made by a function returning a NURBS, not by a node holding the points;
- exact interpolation, cubic, open, with no end conditions;
- from 2 to 256 points;
- its code shared with `fit.rs`.

The plan also fixed, before measuring, three bounds:
- A1: within 1e-9 of the extent at the points;
- A2: a law through a cubic's values reproducing it within 1e-9;
- A3: points on a 270° arc spaced in a ratio up to 4, from 9 to 33 of them, within 1e-3
  of the radius, the turn never changing sign.

Q18's spike measured these on 2026-11-19 (`spikes/q18-curve-through-points/REPORT.md`):
- **The rules on the arc.** Chord length alone never changed the turn's sign at uneven
  spacing; uniform and centripetal parameters did.
- **A3 at 9 points failed for every rule,** 3.133e-3 off even at even spacing, and chord
  length 1.221e-3 off on a ramp of 17.
- **A2 held** to 1.38e-15.
- **A cubic's graph made as a plane curve** was up to 5.251e-1 off by chord length at 9
  points.
- **Sharing with `fit.rs`.** Given i/(n − 1), the generalised knots were `fit.rs`'s bits.
- **No system was singular** up to a ratio of 10⁶ between neighbouring steps, and
  pivoting mattered past 10².

## Decision

The human decided (2026-11-19), each the proposal put:

1. **A plane curve's parameters are its chord lengths**, summed and divided by their total;
   a law's are its abscissae. `Law::through` is the one documented for data of the form
   y = f(x).
2. **A3 is checked at 33 points**, in each spacing the spike ran, within 1e-3 of the radius;
   the turn's sign is checked from 9 to 33 points. The 9 and 17 points' deviations are
   interpolation's error at so few points, as even spacing showed, and are recorded here,
   not bounded.

## Consequences

- **The interpolation moves to `stampino-param`.** Its knots by averaging, its basis and
  its elimination with partial pivoting go there, generalised to given parameters, and
  `fit.rs` calls them with i/(n − 1), keeping its recorded eliminations and its bits.
- **Data of a function's form should go through `Law::through`.** As a plane curve, the
  spike showed it far off with few points, by every rule.
- **Not measured, and so not claimed:**
  - steps whose neighbours differ by more than 10⁶;
  - whether averaged knots make the system regular for every increasing set of
    parameters.

## Amendment (2026-11-19, the interpolation moved)

Planned and approved by the human (2026-11-19), M4a's first unit.

- **The public type.** The interpolation is `stampino_param::Interpolation`, made from its
  parameters and replayed on each set of points. Its refusals are
  `stampino_param::InterpolationError`:
  - too few points, or more than `MAX_POINTS`, 256;
  - a parameter not finite, or not above the one before it;
  - a leading value of 10⁻¹² or less, fit.rs's threshold.
- **`fit.rs` keeps its grids.** It records one interpolation for each number of points, at
  i/(n − 1).
- **The bytes are unchanged.** The STEP of M1's impeller, fused and apart, its volute and
  M3's bracket were the same bytes before and after.
- **A finding.** Steps alternating 1 and 4 swapped no rows in elimination, while steps of
  1 then 4 did, from four points, so the replay's test takes the latter (measured
  2026-11-19).

## Amendment (2026-11-19, a curve through points)

Planned and approved by the human (2026-11-19), M4a's second unit.

- **`Curve::through`** takes the plane points and returns the curve or an
  `InterpolationError`, the one type the human chose over an error of the curve's own. Its
  index names a point:
  - a point not finite, or so far from the one before that the chords' sum overflows,
    `NotFinite`;
  - a point equal to the one before, or too near it for its parameter to rise,
    `NotIncreasing`.
- **Measured (2026-11-19).**
  - At its parameters it is within 5.551e-16 of each point.
  - Through 33 points on the arc it is within 1.428e-4 of the circle, at each of the
    spike's spacings.
  - The spike's figures for each rule were reproduced to every digit printed.
  - A curve through 256 points took 138 ms in the dev profile.
- **Not claimed.** In the cases run, the end control points were the end points to the
  bit, and a curve whose first point was its last was closed. Neither is promised, closed
  curves being left out of the first version.

## Amendment (2026-11-19, a law through values)

Planned and approved by the human (2026-11-19), M4a's third unit.

- **`Law::through`** takes (x, y) pairs, the human's choice over abscissae and values apart,
  which would have needed an error for their lengths differing. Its domain is the first
  abscissa to the last, not rescaled. A value not finite is refused at its point's index,
  as an abscissa is.
- **Measured (2026-11-19).**
  - Through a cubic's values it is the cubic within 1.377e-15 of its largest value, the
    spike's 1.38e-15 reproduced.
  - At its abscissae it takes sin x + 2 within 4.441e-16.
  - A law through 256 values took 139 ms in the dev profile.
- **A consequence for its users.** A thickening reads a law at its surface's t, from 0 to 1,
  so a law for one takes abscissae on 0 to 1. Values above zero can give control values
  that are not: through 1, 1, 0.01, 1, 1 at 0, 1, 1.1, 2, 3, one was −14.80, which a
  thickening and a scroll's scale refuse.

## Amendment (2026-11-19, M4a's acceptance)

Planned and approved by the human (2026-11-19), each proposal put.

- **The part.** Two blades on discs' maps, joined
  (`crates/stampino/tests/acceptance_m4a.rs`):
  - one on the curve through 33 points of a 270° arc of radius 0.6 in (m′, θ), thickened
    by 0.5;
  - one on a line, thickened by the law through τ(t) = 0.8 + 4.8t² − 3.2t³ at 9
    abscissae.

  Both are spaced 1 over the first half and 10 over the second. A thickness from 0.4 left 8 pinched edges in the mesh, with the exact law too, at a voxel
  of 0.5, so the cubic was doubled.
- **The bound in space.** A3's 1e-3 of the radius is carried into space as 1e-3 times the
  arc's radius times the largest ρ it reaches, 3.28e-3, the map stretching (m′, θ) by ρ.
- **Measured (2026-11-19)**, at every voxel against the closed forms:
  - The arc's blade was within 2.385e-4, and the cubic's within 1.192e-7. Against the
    exact rational arc and Bézier cubic, the comparison was 0 and 1.192e-7 off.
  - At uniform parameters the arc's blade was 1.194e-2 off. At uniform abscissae the
    cubic's was 3.92e-1 off.
  - The mesh was closed, of 1504 triangles.
  - The whole took 1.90 s in the dev profile and held 5.0 MB.
- **Not done.** No STEP is written for it, as the human chose. A thickening's B-rep is
  fitted by `fit.rs`'s grids, whose error is not this ADR's.
