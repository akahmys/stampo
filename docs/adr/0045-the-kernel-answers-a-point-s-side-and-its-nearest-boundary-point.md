# ADR-0045: The kernel answers two queries, a point's side and its nearest boundary point

- **Status**: Accepted
- **Date**: 2026-11-28

## Context

φ, joined by min and max, is no distance where operands meet: a union's inside is too
shallow, a difference's outside off (ADR-0032, Q30). Its zero set and its signs were made
right at any placement by ADR-0044's units (`tests/ties.rs`), but every path that takes a
distance took φ's value or the distance to `surface_nets`' mesh: an offset, an opening and
a closing (ADR-0032), a shell (ADR-0036), thin walls (ADR-0025). Q30
(`spikes/q30-distance/REPORT.md`, 2026-11-28) found φ parting unions' seams at every
placement, `m3`'s inward offset off R by 470381 voxels, and the mesh's distance in its
place parting none but cutting a box's edges and corners, its outward offset 1.1547 voxels
off the exact distance; no mode met ADR-0032's bound, measured on no shape with edges.

Where the boundary lies was asked of five mechanisms apart: φ's value, its dual number's
gradient, `Nearest` on the mesh (offsets, shells, TPMS sheets), `foot.rs`'s search on an
implicit surface (TPMS sheets, a shell's inner surface), and a curve's nearest point. A
crossing's face and normal took a rule of its own (ADR-0044 item 4), as did a named mesh's
faces and `faces_at`. The owner asked what a shape kernel's design should be, and for this
record first (2026-11-28).

## Decision

The owner accepted, 2026-11-28, each part's measure and move to come as units:

1. **The kernel answers two queries, and every path derives from them.** A point's
   **side**: inside or outside, φ's sign as ADR-0044 decides it. A point's **nearest
   boundary point**: the point of the regularized solid's boundary nearest it, with the
   face it lies on, that face's name and its outward normal there.
2. **φ is taken for its sign and its zero set alone, never for a distance.** A distance is
   the nearest boundary point's, signed by the side.
3. **The nearest boundary point is found in two stages**: where, a candidate face by the
   zero set's mesh and `Nearest`, to a voxel's accuracy; then the point itself, on the
   face's own surface, by its closed form or a search like `foot.rs`'s from the candidate,
   to a tolerance far below the voxel. Where faces meet, the point on each face and on
   their meeting curves is set against the others, the nearest taken.
4. **The paths become the queries' readers**: an offset by r is the distance less r; a
   closing and an opening, two offsets; a shell's wall, the distance and its thickness; a
   wall's thickness, the distance on its medial axis; a crossing's normal and group and a
   named mesh's face, the nearest boundary point's face at the crossing; `faces_at`, the
   same at its point.
5. **Where a shape has a B-rep, its nearest boundary point is the B-rep's**, the same face
   by the same name, so that the SDF and the B-rep agree.

## Consequences

- **Records rewritten once each part is measured and accepted**: ADR-0032 (the band kept),
  ADR-0036 (a shell), ADR-0025 (thin walls), ADR-0020 (Hermite data's normals and groups),
  ADR-0044 item 4 (a crossing's face, its outside end a special case of item 1's query).
- **Not measured, a spike's first (Q30b)**: the query's time on M1's paths against
  `HEAD`'s; its error against the exact distance on boxes, cylinders and R, R's own error
  measured first, under a bound far below a voxel; whether its search settles on a blend's
  fillet, a thickening, a scroll and a TPMS sheet, whose surfaces have no closed form; and
  how its points meet at a vertex of three faces or more.
- **Unverified**: whether arris projects a point onto a face, which item 5 needs.
- **Blends** take their operands' φ while the graph is evaluated, where no mesh is; item 3's
  first stage does not reach them, and a blend's distance is left to Q30b.
- The design is ARCHITECTURE.md's only once accepted and its first path moved.
