# ADR-0032: The band is kept, and redistanced only past it

- **Status**: Amended
- **Date**: 2026-11-05, rewritten 2026-11-29, amended 2026-11-29 and 2026-12-26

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

Where operands meet, φ kept within the band is no distance, inside a union near its seams
and outside a difference near its cut's rim (Q30, `spikes/q30-distance` to
`spikes/q30e-seams`, 2026-11-28 and 2026-11-29): an inward offset, an opening and a shell
may part a seam there, an outward offset and a closing lid a cut. ARCHITECTURE.md and the
API's documentation state it as a known limit, mass properties of such a result carrying
it, until Q30's redesign (the owner, 2026-11-29).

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

## Amendment (2026-11-17, the nearest triangle's search)

M4's review of the input boundary found a shell's cost in the search for a mesh's nearest
triangle, which the shell, the TPMS's sheet and the offsets share (ADR-0024, amended
2026-11-17). It ended at ring k · side, which is 0 at ring 0, so every search went over the
27 cubes about its point, 1500 to 2100 triangles. The spike `spikes/nearest-search`
(2026-11-17, its [REPORT.md](../../spikes/nearest-search/REPORT.md)) set six variants
against it on four meshes, bit for bit. Ending the search when the squared distance from the
point to the outside of the cubes searched is not below the best, and skipping a cube, then
a triangle, whose box lies no nearer than the best, with cubes of a leaf as now, gave every
answer the same, distance and foot, 5 to 14 times as fast in one thread; put into the
product on a copy, every test passed unchanged and a shell took half its time or less. A
tree of the triangles' boxes was 2 to 8 times as fast again, and cubes of 4h or 2h faster
on some meshes, but each found another of two triangles as near, at a box's edges and
corners: up to 5107 feet of 51 200 unlike, a shell's inner normal turned up to 90°. The
human decided (2026-11-17) that the search ends and skips so, its cubes a leaf's side, its
answers unchanged, in a unit of its own; smaller cubes are not taken. The tree was then
verified, its outputs allowed to change, on the condition that its search be shown right.
Under a rule of the nearest and, of those as near, the lowest numbered, with a box skipped
only when a bound of its computed gap that holds under rounding is above the best, the tree
answered every point of 5000 a mesh as a brute force did, bit for bit, and changed only the
TPMS's normals in the product; but built at every shell it was slower there than the cubes,
1.02 s against 0.68 hollowing a box of 100, and held 2.30 GB, and the criteria set before
measuring asked twice the cubes' speed within 2 GB. The tree is not taken. The human
decided (2026-11-18) that the cubes' search goes in without that rule or margin: the error
the margin guards is of the order of the rounding of a foot, far below a voxel, the search
as now has it too, and the brute force never met it; a rule among triangles as near
matters only when the search's order changes, and is added then. Keeping each triangle's box held 2.03 GB on a row of 10 000
cubes hollowed, past the gate's 2 GB, against 1.80 GB: that unit measures the box worked out
at each test instead.

## Amendment (2026-11-18, the search in the product)

The search went into `offset.rs` as decided, each triangle's box worked out from its three
vertices at each test rather than kept. On a copy at 5846d5c (2026-11-18), every test
passed, 341, none failed; brodo's cache bytes of a box of 100 hollowed to 1 with Hermite
data, of a row of 100 cubes hollowed with Hermite data, and of a gyroid of period 4 in a
cube of 20 at h = 0.25 were 0 unlike those of the search before. The row of 10 000 cubes
hollowed held 1.81 GB, as the search before did, where keeping the boxes had held 2.03 GB.
Working the box out cost time against keeping it, the two timed one after the other on a
quiet machine (the review's `t10` probe, waiting as `timed.py --wait` does, stopped at
60 s): 31.24 s against 14.50 for the box's Hermite data at a wall of 10, 18.98 against
13.87 for the box hollowed to 1 at h = 0.25, 6.15 against 4.62 for it hollowed to 100,
6.93 against 6.49 for 10 nested shells; each under the search before. Keeping the boxes in
f32, rounded outwards, was not measured. A break of the search's end, of a cube's or a
triangle's skip, or of the walk of a ring's cubes each failed the offset's, the shell's and
the TPMS's tests (`break_once.py`).


The search is `pentola`'s since 2026-12-27, a tree of the triangles' boxes (ADR-0060), the
cubes gone from `grid/nearest.rs`: of two triangles as near it may give the other, which on
eleven graphs changed no value and no normal by more than 7.948e-11. The tree not taken on
2026-11-18 was slower on a shell and held 2.30 GB, past the 2 GB then set; `pentola`'s, on
10 000 cubes hollowed, takes 9.23 s against the cubes' 10.80 and holds 2953494528 B against
2457550848 (`xtask boundary s3 10000`, release profile, 2026-12-26), taken so by the owner.

## Amendment (2026-11-29, graph nodes on the Hermite-QEF surface, Unit Q30-3)

Under ADR-0045, `offset`, `opening` and `closing` moved from standalone `&Sdf` functions to
`SdfOnly` graph nodes (`Node::Offset`, `Node::Opening`, `Node::Closing`, `Role::Meshed`) in
`stampino-param`, and the old `stampino::{offset, opening, closing}` API and `Band::Kept` /
`Band::Redistanced` split were removed:

- **Single mechanism**: `Offset(S, r)` evaluates `d_QEF(S) − r` clamped to the band, where
  `d_QEF(S)` is the signed Euclidean distance to the operand's Hermite-QEF Dual Contouring
  surface `qef::dc_mesh` signed by the operand's φ. `Opening(S, r)` and `Closing(S, r)`
  compose two offsets (`−r` then `+r`, and `+r` then `−r`), rebuilding Hermite-QEF on the
  intermediate result. Distances and radii scale with placement.
- **Hermite data and nesting**: `Step::Offset` supplies pointwise evaluation and Hermite
  crossings (group `<kind><node>:surface`, outward normal `±(p − q)` from the QEF mesh's
  nearest point `q`, zeroing tangential rounding noise below `f32::EPSILON·dist` along the edge
  axis), enabling second-step `Opening`/`Closing` and nested `Offset`/`Shell` at every depth.
  `Graph::shells` counts `Offset` (+1), `Opening` (+2) and `Closing` (+2) alongside `Shell`
  against `Shell::MOST_NESTED` (16) to bound untrusted graphs (T10).
- **The noise is an `f32`'s** (2026-12-26): a crossing's fraction, which places the operand's
  mesh, is an `f32`, so on a barrel through lattice points the part along an edge lying on it
  was found at 1.43e-8, over the 1e-12 first taken, and read as pointing the wrong way
  (`EvalError::NoNormal`). Six offsets refused so were made once the places were worked out
  in `f64`, and five of them still refused with the normals alone so. Of 1250 offsets,
  openings, closings and shells of cylinders, at the origin and moved by 1000, 14 were
  refused at 1e-12 and none at `f32::EPSILON`.
- **Measured accuracy** (`tests/offset.rs`, `h = 0.5`):
  - cylinder `Offset` (`r = ±0.5, ±2.0, −4.0`): max error `5.16e-3` (`0.010h`, down from
    `0.243` = `0.49h`);
  - cylinder `Opening` (`r = 0.5, 2.0`): `1.04e-2` / `1.06e-2` (`0.021h`, down from `0.250`);
  - cylinder `Closing`: `2.27e-2` at `r = 2.0` (`0.045h`), `0.2047` at `r = 0.5` (`0.41h`,
    1-voxel sub-cell fillet);
  - union seam of two touching boxes eroded by `−0.5` (under the band): `−1.250000` at
    `[0, 0, 0]` (exact `−1.25`, seam intact); flush-cut difference dilated by `+0.5` stays
    open (not lidded).
