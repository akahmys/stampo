# ADR-0051: A sweep follows a rotation-minimizing frame

- **Status**: Accepted
- **Date**: 2026-12-01, rewritten 2026-12-29

## Context

M9 adds a 3D `Sweep` node that sweeps a closed 2D `Profile` along any `Kind::Path`
(`Curve3d` or `OnMap`, ADR-0050), with optional `scale` and `twist` `Law`s and both SDF
and B-rep output. Q33 (`spikes/q33-sweep-frame`) measured Frenet-Serret, fixed-up and
double-reflection Rotation-Minimizing Frames (RMF), SDF accuracy, empirical Lipschitz
constants, Hermite normals, and bicubic NURBS B-rep assembly in `arris`.

## Decision

- `Node::Sweep(Sweep)` (`Role::Shape(Shape::Sweep)`, `has_brep() == true`) holds a closed
  `Profile`, a `path: NodeId` (`Kind::Path`), optional `scale: Option<NodeId>` (`Kind::Law`,
  every control value positive) and `twist: Option<NodeId>` (`Kind::Law`, radians), and
  `lipschitz: Value` (at least 1, ADR-0028, since Q33 measured `|∇φ|` up to 1.2247 on
  steep scale and 1.7348 on steep twist). Canonical serialization adds `"Sweep"` within
  `FORMAT = 4`.
- The moving frame is the Wang et al. (2008) double-reflection RMF built on 64 stations
  along the path's parameter domain (Q33: 0 failures and 0 flips across all 7 fixtures,
  max angle error vs `M=2048` at most `2.813e-5` rad, on a 48-span trefoil), evaluated
  continuously by double reflection from the bracketing stations. On a C1-closed path
  (end points and end tangents equal), the holonomy `Δθ` is removed by rotating the frame
  by `−Δθ·t` along the domain (Q33: `Δθ = −2.226` rad on the trefoil, residual `0` after).
- A closed path must be C1-closed: one whose end points meet but whose end tangents differ
  is an error, since the frame cannot close there (Q33: a residual equal to the tangent gap,
  `7.608e-3` rad). On a closed path, `scale` must take the same value at both ends and
  `twist` must change by a whole number of turns, or the profile would not meet itself;
  otherwise it is an error. The ends' directions and the twist's turns are held within
  `SEAM_ANGLE`, 10⁻⁹ rad, which moves a point r away by r·10⁻⁹, within the model's box's
  diagonal times 10⁻⁹ that holds f64's geometry; the scale's first and last control values
  are held equal exactly. A closed path is a `Curve3d` whose ends meet (`is_closed`); an
  `OnMap` path is always open, and one whose ends meet in space, its m′ the same and its θ
  whole turns apart, is refused (2026-12-29): taken as open, a ring's field was −0.05 where
  its ends met, 0.4 inside. The twist closes where its directions at the ends meet, not where
  the difference of its angles, past the largest float for some, rounds to whole turns.
- SDF evaluation finds the nearest point on the path (`Path::nearest`), projects
  the offset into the twisted and scaled RMF, evaluates the 2D profile signed distance, and
  joins it via `sdf::extrude` with the excess over the ends on an open path, and alone on a
  closed one (Q33: max band error `3.224e-10` on a straight cylinder, `3.997e-15` on a
  quarter torus and `2.665e-15` on a full torus). Past an end, where that end is as near as
  the point the search found, the excess is the distance beyond the end's plane; within
  the path, it is less the distance to the nearer end face, the profile at that end in its
  plane. Q33's excess within the path, the larger of the two end planes' signed distances
  capped at 0, left the field at 0 inside a helix where its end plane lay behind the point:
  at 178 of 199 points of Q33's helix's own path, against 0 with the end faces' distance
  (the Unit 3 prototype, 2026-12-01); Q33's helix figures were taken on that field. Hermite
  normals are the field's exact gradient (ADR-0020) and faces are named `side k`, `start`, and `end` as
  `Scroll` does (Q33: 0 `no_normal`, the closed trefoil included).
- B-rep construction in `stampino-brep` fits bicubic NURBS side patches via `Interpolation`,
  one patch per profile edge or curve knot span and each piece between path and law knots,
  with exact plane end caps on an open path and none on a closed one, whose side patches
  meet themselves (Q33: all 11 solids passed `arris` `Level::Full`; max surface deviation
  `7.234e-5` open and `3.617e-5` on a full torus, volume relative error `2.076e-7` on both
  tori). Splitting at the path's knots is required: one patch across them deviated by up to
  `1.438e-3` on a closed trefoil, against `9.350e-6` split at its knots with 9 stations each.
  The B-rep takes the SDF's own frame through `stampino::sweep::Swept`, made public, rather
  than a copy of it; it places a point at least every π/64 of the tangent's turn and the
  twist's together, a scroll's step, from 5 to 129 along a piece; and a closed path's ends
  meet within 10⁻⁹ mm plus `SEAM_ANGLE` times a point's distance from the path, so that it
  refuses no seam the graph lets through (the Unit 3b prototype, 2026-12-01: its sides
  within 2.13 × 10⁻⁶ mm of a torus and 2.35 × 10⁻⁷ mm of a scaled, twisted zero set).

## Consequences

`Sweep` shares `Kind::Path`, `Profile`, `Law`, `Interpolation`, and `Scroll`'s face-naming
and central-difference Hermite conventions, with both SDF and STEP output. A path with many
knots yields many faces: 192 on the closed trefoil, whose assembly and `Level::Full` check
took most of Q33's 483 s B-rep run. Closed sweeps with a `scale` law, C0 corners inside a
path, and self-intersecting sweeps were not measured. Within the path, the end faces' excess
takes two more profile distances at each point.

## Done so far

- `Node::Sweep` (`Sweep::new`, `scaled`, `twisted`, `SEAM_ANGLE`), its checks, canonical
  serialization and `read_graph` seed and dictionary, `Path::nearest` and `Path::is_closed`,
  its field, faces and box in `stampino`, and `tests/sweep.rs` (2026-12-01).
- Its B-rep in `stampino-brep`, from `stampino::sweep::Swept`'s stations and breaks, a point
  at least every π/64 of the tangent's turn and the twist's, as a scroll's; its sides within
  2.13 × 10⁻⁶ mm of the torus along a circle and 2.35 × 10⁻⁷ mm of the zero set scaled and
  twisted, and a closed trefoil a closed solid (`tests/write.rs`, 2026-12-01).
