# ADR-0050: Curves in space are 3D NURBS producing Kind::Path

- **Status**: Accepted
- **Date**: 2026-11-30

## Context

ADR-0012 left curves in the plane until sweeps needed them in space, with `OnMap` as the only
node producing `Kind::Path` ("a curve in space"). M9 adds general 3D curves, sweeps along
them, lofts, and chamfers.

## Decision

- `Curve3d` is a 3D NURBS curve (`degree`, `knots`, `points: Vec<[f64; 3]>`, `weights`),
  checked by the same `check_spline` and `ReadLimits::curve_points` (256) as `Curve`, with
  `Curve3d::polyline` and `Curve3d::through` (chord-length cubic interpolation via
  `Interpolation`, ADR-0037).
- `Node::Curve3d(Curve3d)` produces `Kind::Path`, joining `Node::OnMap` so that `Ruled`,
  `Thickening`, `stampino::path::Path`, `stampino-brep`, and future sweeps accept both
  without a second path kind (PLANNING.md §4).
- `stampino::curve` generalizes de Boor's algorithm over the homogeneous dimension `N` (3
  for 2D/law, 4 for 3D) and provides `point_3d`, `tangent_3d`, and `nearest_3d`.
- `Thickening`'s bounding box takes the hull of its two paths' 3D boxes: the meridian's
  solid of revolution for `OnMap` (bit-identical to before) and the control points' box for
  `Curve3d`.
- Canonical serialization adds the `"Curve3d"` variant within `FORMAT = 4`; existing graphs
  keep identical bytes and hashes.

## Consequences

Every node taking `Kind::Path` works on both meridional-mapped paths and direct 3D NURBS
curves. `FORMAT` stays at 4, and `read_graph` gains a `Curve3d` seed and dictionary token.

## Done so far

- `Curve3d` (`new`, `polyline`, `through`, `is_closed`), `Node::Curve3d` (`Kind::Path`),
  canonical serialization + `read_graph` seed/dict, 3D de Boor evaluation (`point_3d`,
  `tangent_3d`, `nearest_3d`), `Path` dispatch, `Thickening` 3D path bounds, and tests in
  `stampino` and `stampino-brep` (2026-11-30).
