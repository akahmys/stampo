# ADR-0032: The band is kept, and redistanced only past it

- **Status**: Amended
- **Date**: 2026-11-05

## Context

ARCHITECTURE.md had offset and smoothing dilate the topology, then redistance by fast
sweeping. After which operations to redistance was left open (Q3). The human took smoothing
to be a morphological opening and closing: an offset outward and one back, or inward and
back.

The Q3 spike (`spikes/q3-redistance/REPORT.md`, 2026-11-05) measured five shapes evaluated by
stampino:

- a cylinder;
- a union;
- a difference;
- a thickening at L 3;
- a scroll at L 4.

Each was measured against the distance to a mesh of the same graph at a quarter of the voxel.
That reference resolves about 0.175 voxels.

- **φ as evaluated.** Within the band (3 voxels) φ is the distance within 0.546 voxels on
  every shape, but for a difference's outside, max(a, −b), which is off by up to 1.122. An
  offset by r up to 2 voxels taken as φ − r lies within 0.617.
- **First-order fast sweeping.** It is worse than φ inside the band (+1 on the cylinder:
  0.505 against 0.060, both against its closed form). Off the surface its error grows: 0.731
  to 1.286 at +8. Started from |φ|/|∇φ| it is no better.
- **The distance to the zero set's own `surface_nets` mesh, signed by φ.** It is off by 0.253
  to 0.505 at +8, and by up to 0.646 at +0.5, close to the surface.
- **Redistancing between the two offsets.** An opening or a closing needs it: without it the
  second offset undoes the first exactly.

## Decision

Chosen by the human (2026-11-05), of three put:

- **Keeping the band.** φ is kept as evaluated within the band. An offset by |r| below the
  band is φ − r, with no redistancing.
- **Filling past the band.** Where an operation needs values past the band, they are the
  distance to the zero set's `surface_nets` mesh, signed by φ, out to the reach the operation
  needs. The operation is an offset by |r| at or above the band, or the second offset of an
  opening or a closing. The topology is grown first by brodo's `morphology::dilate`.
- **Between an opening's or a closing's two offsets**, the values are redistanced so.
- **Evaluation and the Booleans** redistance nothing.

Not taken:

- first-order fast sweeping everywhere, ARCHITECTURE.md's former method, off by up to
  1.286 voxels at 8;
- another spike of a higher-order sweep before deciding.

## Consequences

ARCHITECTURE.md §5.1 says so, and Q3 leaves ROADMAP.md §3.

Not measured:

- **The joined field.** φ in the band and the mesh's distance past it were measured apart.
  The two joined at the band's edge were not (**unverified**). The offset unit measures it
  first.
- **The difference's outside.** It stays off by up to 1.122 voxels, and its offset at +2 by
  0.617.
- **A closing's error on a shape with concave regions.** It is not separated from the
  filling a closing is meant to do.

The time of the mesh's distance against sweeping is in the REPORT, measured on a quiet
machine.

## Amendment (2026-11-06, the implementation)

Planned and approved by the human (2026-11-06):

- **On an SDF, not a node.** `offset`, `closing` and `opening` take an `Sdf`, as
  `thin_walls` does. A node would have been the first without a B-rep, bringing
  representability's flag (ADR-0013) ahead of TPMS.
- **Grown by stampino's own edits, not brodo's `dilate`.** brodo v0.7.0's
  `morphology::dilate` adds leaves to the background only and splits no tile (its
  `morphology.rs`, read 2026-11-06; verified). An offset inwards must make the tiles within
  reach leaves, so every region within |r| and the band of a leaf is activated outwards or
  split inwards, by the edits Booleans use.
- **The band refilled at every offset.** An offset's result holds a whole band, which on
  one side reaches past the input's, so the voxels past the input's band are filled from
  the mesh at every offset, |r| below the band too. "φ − r with no redistancing" holds of
  the values within the input's band.
- **The result** keeps no graph hash and no Hermite data, and has no sources. Its regions are
  bounded by a `max_regions` given, past which `EvalError::OffsetOverBudget`.

Measured as it was written (2026-11-06): a closing's second offset taking φ − r within the
band left a gap of 1.0 open, closed by 1.0: the first offset's φ − r is the distance to the
input's zero set less r, which, where surfaces joined, is not the distance to the result's.
So the second offset of a closing or an opening takes every value from the first's mesh,
as this record's decision had it, "redistanced between the two offsets". A cylinder 20
high, at 0.5 mm, offset by ±1, ±4 and −8 voxels, equalled its closed form less r within
9·10⁻⁸ mm in the input's band and 0.243 mm past it; closed by 0.5 and 2, itself, and
opened, the cylinder shrunk by r less r, within 0.250 mm.
