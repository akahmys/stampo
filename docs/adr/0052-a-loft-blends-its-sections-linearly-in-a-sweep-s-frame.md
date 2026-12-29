# ADR-0052: A loft blends its sections linearly, in a sweep's frame

- **Status**: Accepted
- **Date**: 2026-12-02

## Context

M9 adds a `Loft` node through several closed sections placed along a `Kind::Path`, with
SDF and B-rep output. Q34 (`spikes/q34-loft`) placed the sections in the sweep's frame
(ADR-0051), corresponded them control point by control point, all of one degree and one
knot vector, and measured a linear (I1) and a cubic (I2) interpolation of their
homogeneous control coordinates, the sweep's field (M1) against a triangulated reference,
and bicubic NURBS B-reps in `arris`, on six fixtures from a prism to a circle lofted to a
diamond.

## Decision

- `Node::Loft(Loft)` (`Role::Shape(Shape::Loft)`, `has_brep() == true`) holds a
  `path: NodeId` (`Kind::Path`, open), two sections or more, each a closed `Profile` at a
  fraction of the path's parameter, the first at 0, the last at 1 and the fractions
  increasing, and `lipschitz: Value` (at least 1, ADR-0028). Canonical serialization adds
  `"Loft"` within `FORMAT = 4`.
- Sections correspond control point by control point: every section, a polygon read as a
  curve of degree 1 on uniform knots, has the first's degree, knot vector and count of
  control points, and turns the same way; otherwise it is an error. Nothing raises a
  section's degree or inserts its knots (Q34 measured none). A closed path is an error:
  Q34 measured none; so is one on a map whose ends meet in space (ADR-0051).
- Between two sections the homogeneous control coordinates (w·x, w·y, w) are interpolated
  linearly in the fraction (I1). Q34: I1 overshot no fixture's sections, and the cubic
  through them (I2) overshot F4's, a section a tenth of the way along, by `0.3337` of their
  scale, past the 5 % its rule allowed. A linear blend of positive weights stays positive,
  and the section at any fraction lies within its two sections' control hull.
- The frame is the sweep's: the path's rotation-minimizing frame on 64 stations, without
  scale or twist (ADR-0051). The field is the sweep's, the section at the path's nearest
  point taking the profile's place: the section's signed distance at the point's offset in
  the normal plane, joined, as an extrusion's, with the excess over the end faces, each end
  face the end section in its plane (Q34: its zero set within `2.617e-8` mm of the surface
  on every fixture, no sign error among the points judged; |∇φ| up to `2.0310` on F4, so a
  loft declares L as a sweep does). Its box is its path's grown by the farthest control
  point of any section. Hermite normals are the field's exact gradient (ADR-0020), faces named
  `side k`, `start` and `end`, as a sweep's.
- The B-rep in `stampino-brep` fits one bicubic NURBS patch per section knot span and per
  piece between the breaks, the sections' fractions and the path's interior knots, with
  plane end caps; a piece takes at least 17 points along it, more where the sweep's step
  (π/64 of the tangent's turn, at most 129) asks, and 2 across a polygon's edge or 17
  across a curve's span. Q34: every fixture passed `arris` `Level::Full`, its sides within
  `9.375e-6` mm of the surface, F2's frustum's volume within `3.806e-16` of its closed
  form, at most `101613568` bytes.

## Consequences

`Loft` shares `Kind::Path`, `Profile`, the sweep's frame and field, and `Scroll`'s face
naming. The sections' correspondence is the user's to give: a circle lofted to a square is
built from a square raised to the circle's degree and knots, as Q34's F6 was. A loft does
not check that it keeps clear of itself, nor that an interpolated section does. Not
measured by Q34: sections of differing counts or degrees, a closed path, sections crossing
one another along a tight bend, more than three sections, a path with interior knots, the
field's cost against a sweep's, and Hermite data.

## Done so far

- `Node::Loft` (`Loft::new`, `Section`, `MIN_LOFT_SECTIONS`), its checks, canonical
  serialization and `read_graph` seed and dictionary, its field, faces and box in
  `stampino` by `stampino::sweep::Swept::loft`, a section turning the other way refused as
  `EvalError::TurnsApart`, and `tests/loft.rs` (2026-12-02).
- Its B-rep in `stampino-brep`, built by the sweep's from its section at each point along
  it (`stampino::sweep::Swept::section`, `Blended`), its pieces broken at its sections'
  fractions too (`Swept::breaks`), and three tests in `tests/write.rs` (2026-12-02).
