# ADR-0028: A thickening declares how fast its field changes

- **Status**: Accepted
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
region with a dense evaluation. Q6 is closed.
