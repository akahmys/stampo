# ADR-0050: Curves in space are 3D NURBS producing Kind::Path

- **Status**: Accepted
- **Date**: 2026-11-30, amended 2026-12-03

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
- **A `Curve3d` path's nearest point is searched over the spans that may hold it**
  (2026-12-03, M9's finding F2, the owner approving the plan). `Path::nearest` had searched
  every knot span at each point, sampling each and refining each bracket, so that a square
  swept along a helix through 256 points took 52.76 s in the dev profile (`xtask boundary
  w1 256`, ADR-0043). It now takes the nearest of the knots' points as an upper bound of
  the least squared distance, leaves out each span whose control points' box lies farther
  than that bound widened by a billionth (a span lies in its control points' convex hull,
  its weights positive), and searches each run of the spans left as `curve::minimum` does,
  the first of equal least ones in the parameter's order taken. `w1` took 0.51, 0.40 and
  1.83 s for 16, 64 and 256 points, against 1.15, 5.65 and 52.76 s before (`timed.py`,
  2026-12-03). Its grid and Hermite data were HEAD's to the bit on five sweeps and lofts:
  a polyline helix, a cubic helix, a closed rational circle, a twisted rational arc and a
  loft along a cubic helix; that it keeps every bit for every path is not shown, a run cut
  at a span left out changing where brackets start. An `OnMap` path, its points not a
  NURBS of its control points, is searched as before.
- **A `Curve3d` path's nearest point is found as a plane curve's is, none missed** (ADR-0012,
  amended 2026-12-28), in place of the search above; a span is still left out by its box.

## Consequences

Every node taking `Kind::Path` works on both meridional-mapped paths and direct 3D NURBS
curves. `FORMAT` stays at 4, and `read_graph` gains a `Curve3d` seed and dictionary token.

## Done so far

- `Curve3d` (`new`, `polyline`, `through`, `is_closed`), `Node::Curve3d` (`Kind::Path`),
  canonical serialization + `read_graph` seed/dict, 3D de Boor evaluation (`point_3d`,
  `tangent_3d`, `nearest_3d`), `Path` dispatch, `Thickening` 3D path bounds, and tests in
  `stampino` and `stampino-brep` (2026-11-30).
