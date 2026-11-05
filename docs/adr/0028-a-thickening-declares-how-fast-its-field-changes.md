# ADR-0028: A thickening declares how fast its field changes

- **Status**: Amended
- **Date**: 2026-10-24

## Context

A thickening's field is φ = d − τ(t*)/2: d the distance to its surface, τ its law of
thickness, t* the nearest point's parameter. The narrow band classifies each region by φ
at its centre, which holds only for a φ that changes no faster than the distance
(ADR-0016). Q6 asked whether this φ does. Spike S (`spikes/q6-thickening/REPORT.md`,
2026-10-24) measured, about spiral blades with linear and quadratic laws, |∇φ| up to 1.63
and, between points a voxel apart, |Δφ|/|Δp| up to 1.27: at most of the band's points it
exceeds 1 wherever τ varies, most near a thin leading edge.

## Decision

The human decided as proposed: a thickening carries a Lipschitz constant L ≥ 1, declared
by whoever builds it, as ARCHITECTURE.md §5.1 already allows; its regions are classified
with R scaled by L, inside when φ(c) ≤ −(band·h + L·R) and background when
φ(c) ≥ band·h + L·R. Its values are φ clamped to the band, not distances. A bound computed
from τ′ and the surface's curvature was not taken, nor waiting for redistancing (Q3).

## Consequences

An L declared too small misclassifies silently; the thickening's tests compare every
voxel of a box holding the band, background and tiles included, with a field worked out
another way. Q6 is closed.

Measured (2026-10-24) once the thickening was built: with L = 1, nine blades (k of 0.7,
1.5 and 2.5, quadratic laws peaking at 1.0, 1.55 and 2.0 from ends of 0.2, 0.1 and 0.05)
misclassified no voxel. φ changes faster than the distance only near the surface, while a
region left to the background or made a tile has its centre at least band·h + R away,
where φ changes about as fast as the distance. No test fails when L is ignored, so the
scaling is a margin no measurement has yet shown needed. A scroll declares one too
(ADR-0012); with it ignored, its growing circle's test passed as well (2026-10-25).

## Amendment (2026-11-04, the scaling is needed)

The spike `spikes/lipschitz` (its REPORT.md) measured whether the scaling was needed. It ran
54 thickenings, of spirals winding up to past a full turn and laws as steep as 0.05 to 4,
at voxels of 0.5 to 0.125 and bands of 1 and 3. It also ran a circle growing from 1 to 10
along a scroll.

- **At L = 1** 17 of the thickenings and 2 of the 4 scrolls were evaluated wrongly: regions
  made a tile or left to the background held voxels within the band, off by up to its width.
- **The L needed.** Worked out from a closed-form field over every region, each case's need
  reached 2.84. Every case needing 1 or more was misclassified at L = 1, and none needing
  less. A declared L above the need removed the misclassification.
- **M1's law** needed at most 1.58, under the impeller's 1.7.

So the reading above that φ changes faster than the distance only near the surface did not
hold. The scaling was kept. It cost M1's impeller 10 % more leaves at 1 mm, 345 against 314.

An L declared too small still misclassifies silently, and nothing tells a user which L a
shape needs. Whether stampino should compute or check it was left open for the human.

## Amendment (2026-11-05, computing or checking L)

The spike's second part (`spikes/lipschitz/REPORT.md`) set three methods against the
regions misclassified at L = 1.

- **Computing L from τ′ and the curvature** gave an infinite bound in 53 of the 54
  thickenings: the band, a region's reach and half the thickest wall pass the spiral's
  radius of curvature at its inner end.
- **Sampling φ at a tile's or the background's 8 corner voxels** found every misclassified
  region of the 17 thickenings and 2 scrolls, and flagged none else, for 8 evaluations of φ
  a region. It samples: a piece of the band inside a region away from its corners escapes it.
- **A jump of more than L·h across a constant region's faces**, read from the grid alone,
  found 16 of the 17 thickenings and both scrolls, and flagged no case wrongly.

Every misclassified region of a thickening held voxels whose nearest points lay apart in
t*, more than 0.05. Which method, if any, stampino takes, and whether a check refuses or
reports, was left to the human.

## Amendment (2026-11-05, a test of the scaling)

The reading above that no test failed when L was ignored no longer held of the golden
images: with the scaling removed, M1's impeller's axial slice differed. Its values did not:
at every voxel of a box of 112 by 112 by 40 holding it they were the same bit for bit, and
only its leaves changed, 314 against 345, which the slice draws. No test failed on a value.

`a_blade_needing_a_lipschitz_constant_above_one_is_its_field`
(`crates/stampino/tests/thickening.rs`) now does: a blade winding past a full turn,
θ = 6·m′, its law from 0.05 to 4, at a voxel of 0.25 and a band of 3, whose regions need
1.489, declares 1.6, and is compared with its closed form at every voxel of its box. With
the scaling removed, 40 voxels are wrong (`scripts/audit/break_once.py`, 2026-11-05).

## Amendment (2026-11-05, a test of a scroll's scaling)

A scroll had no closed form to be compared with, so the L its regions needed was measured
first, through stampino (`spikes/lipschitz scroll-need`): the spike's scroll, a unit circle
turned 1.9π, its centre from ρ = 10 to 20 and its radius from 1 to 10, needed 3.5 at a
voxel of 0.5 and the default band of 3, 2.0 at a band of 1, and 1 at a voxel of 0.25. Its
reference was the same scroll at L = 1 with a band of 24 voxels, clamped to the band, which
did not rest on the scaling; it agreed at every voxel with a band of 32 and with L = 10.

`a_scroll_needing_a_lipschitz_constant_above_one_is_its_wide_band`
(`crates/stampino/tests/scroll.rs`) declares 4 and is compared with that reference at every
voxel of a box of 144 by 144 by 64. With the scaling removed, 390 voxels are wrong
(`scripts/audit/break_once.py`, 2026-11-05). The reference is not a closed form: that it is
right rests on the three grids agreeing, unverified otherwise.
