# ADR-0032: The band is kept, and redistanced only past it

- **Status**: Accepted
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
