# M1's parts against a reference apart from their SDF: the casing's mass, both areas

Q41 (ROADMAP.md §3), run against stampo at the commit `OUTPUT.txt` names, its plan approved
by the owner in the session (2026-12-17). It reads no code from outside the repository and
patches only its second setting's copy. Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q41-m1-parts-reference/run.sh >> spikes/q41-m1-parts-reference/OUTPUT.txt 2>&1
```

## The question

M5's acceptance measures M1's parts against references worked out apart from the code
(ROADMAP.md §2). The impeller's mass properties have one (`spikes/q22c-m1-reference`); the
casing's have none, and neither part's area has one whose error is bounded. Against such a
reference, at which voxel does each part's SDF hold ADR-0047's bounds, and can a test take
it within TESTING.md §4's 80 s of CPU?

## The reference and the rule, set before measuring

**The reference** is arris's `mass_properties` over the B-rep `stampo-brep` builds, through
the product's `Brep::mass_properties` and `Brep::surface_area`: the impeller fused, as Q22c's
(a), the casing one solid.

**Its error**, two ways:

- **d**, the B-rep's surface off the part's own definition: the largest |φ| / |∇φ| at the
  points of arris's tessellation of the body, at chords 0.05 and 0.025, φ the part's
  pointwise field by `stampo::sensitivity`, ∇φ by central differences of 10⁻⁴ mm. It bounds
  the volume, the centroid and the inertia as Q22c's d does.
- **A second setting**: the same program on a copy whose fitted faces take twice their
  points, a blade's sides 57 × 65 for 29 × 33, a scroll's 33 across a span for 17 and a step
  of π/128 for π/64. The two references' difference, per quantity, is the reference's error
  by two of its settings; for the area, the only one.

**The rule**:

1. The reference is taken for a quantity if each of its two errors is below a tenth of
   that quantity's tolerance: volume 0.5 %, centroid 0.5 % of the size, inertia 1 %, area
   1 % (ADR-0047). Past that, the reference is mended, not the tolerance raised.
2. Against it, at each voxel, the part on the lattice and moved off it by under a tenth of
   a voxel along each axis (`OFF` in `src/main.rs`, as the tests' own): the SDF's errors in
   the four quantities, and `estimated`'s estimates over the errors.
3. For each part, the voxel a test takes is the coarsest measured at which, in both
   placements, the volume, the centroid and the inertia lie within their tolerance, each
   estimate at least its error, and the area within half its tolerance, 0.5 %, the
   margin the rule keeps from its bound; and whose run, the mass and the area, takes at
   most half of 80 s in the dev profile, so that the test binary, holding both placements'
   work and others, stays within it. Where no voxel measured meets both, the finding goes to
   the owner, nothing chosen.

The properties the answer may depend on, each varied: the part (thin blades and a hub, a
casing of scroll walls), the voxel (1/50 of the size and finer), the position against the
lattice (on it and off it).

## Findings

Each run started on a quiet machine (`timed:` lines). Times below are the program's own,
wall clock, in the dev profile.

### The reference

| | Casing, as is | Casing, twice the points | Impeller, as is | Impeller, twice the points |
| :--- | ---: | ---: | ---: | ---: |
| Volume | 40209.391093157 | 40209.391194454 | 20448.460309024 | 20448.460082372 |
| Area | 28970.952652268 | 28970.952709293 | 15494.669580159 | 15494.669215985 |
| d | 9.699828e-6 | 7.767432e-6 | 4.865085e-6 | 3.204161e-7 |

- The two settings agree in every quantity to within 10⁻⁷ of it, the area among them; the
  inertia's diagonals and the centroid likewise (the `reference:` lines).
- d bounds the casing's volume by 6.988747e-6, its centroid by 7.113789e-6 of the size and
  its inertia by 8.911163e-5; the impeller's by 3.686482e-6, 3.206267e-6 and 4.108810e-5.
  The casing's least |∇φ| is 0.451024, its scrolls' fields no distances; d is |φ| / |∇φ|
  to first order there.
- Each error is below a tenth of its tolerance: rule 1 takes the reference, for both
  parts, in all four quantities. The impeller's as is is Q22c's (a), to its last digit.
- The casing's size is 122.650492, the impeller's 79.987540, by their tessellations (the
  `extent` lines); the voxels' fractions of the size below take them. arris took 43.6 s for the casing and 324.0 s for the impeller, and 1248.7 s for
  the impeller at twice the points.

### The SDF against it

The casing (relative errors; the area's against 0.5 %, the rest against their tolerance):

| h | of the size | Volume | Centroid | Inertia | Area |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 2.45 | 1/50.1 | 2.019322e-2, 1.899366e-2 | 2.101191e-3, 2.451224e-3 | 1.774554e-2, 1.694313e-2 | 1.648471e-1, 1.608568e-1 |
| 2 | 1/61.3 | 1.907619e-2, 1.885511e-2 | 1.780343e-3, 1.934895e-3 | 1.577561e-2, 1.572076e-2 | 5.703708e-2, 5.411610e-2 |
| 1.25 | 1/98.1 | 6.704035e-3, 5.807010e-3 | 1.086242e-3, 1.018005e-3 | 6.276522e-3, 5.514872e-3 | 1.138271e-3, 1.289370e-3 |
| 1 | 1/122.7 | 1.843709e-3, 2.550170e-3 | 7.318222e-4, 7.178700e-4 | 2.583117e-3, 3.015401e-3 | 2.686633e-3, 7.747057e-4 |

The impeller:

| h | of the size | Volume | Centroid | Inertia | Area |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1.6 | 1/50.0 | 1.015680e-2, 9.359780e-3 | 3.484877e-4, 3.670115e-4 | 1.332655e-2, 1.430216e-2 | 1.695739e-2, 2.072418e-2 |
| 1 | 1/80.0 | 2.614857e-3, 2.392587e-3 | 2.642625e-4, 2.493790e-4 | 3.025982e-3, 3.525430e-3 | 1.042118e-2, 9.757642e-3 |
| 0.8 | 1/100.0 | 2.707274e-3, 2.449209e-3 | 8.203062e-5, 1.345938e-4 | 4.063112e-3, 4.127449e-3 | 9.243624e-3, 7.499767e-3 |
| 0.5 | 1/160.0 | 5.100714e-4, 4.904561e-4 | 5.478780e-5, 5.258455e-5 | 7.364100e-4, 8.632280e-4 | 3.311142e-3, 3.002119e-3 |

Each pair is on the lattice, then off it. Every estimate is at least its error: the least
ratio of estimate to error is the casing's centroid at h 1.25 on the lattice, 3.857.

- **The casing**: at 1/50 its volume and inertia are past their tolerances, its walls of 3
  a voxel and a quarter thick there; at h 1.25 its volume still is. h 1 is the coarsest
  meeting rule 3 in both placements, its area within half its tolerance; it took 0.0 s
  and 0.1 s for the mass and 0.2 s for the area.
- **The impeller**: its volume, centroid and inertia meet their tolerances from h 1, as
  `tests/mass.rs` asserts there; its area meets half of 1 % only at h 0.5, which took
  4.9 s and 5.0 s for the mass and 45.7 s and 48.1 s for the area, past half of 80 s in
  wall clock alone. Its area falls short of 1 % at 1/50, h 1.6, as ADR-0047's thin plates
  do below t/h of 2, its blades a millimetre thick at most (ROADMAP.md §1, `thin_walls`).

**What the rule chose**: the casing, h 1. The impeller's area, nothing: no voxel measured
meets both clauses of rule 3, and the finding goes to the owner.

## What it did not measure

- The CPU time of one voxel's run apart: the times above are wall clock, the program
  running its steps in parallel; the impeller's run took 2106.77 s of CPU over 568.08 s
  of wall clock, arris's serial reference among them. A test's CPU is measured by
  `tests.py` when one is planned.
- arris's quadrature against an independent integral; two settings of its fitted faces
  agreeing bound the fit, not the quadrature.
- d between the tessellation's points, which is sampled, not bounded; and d where |∇φ| is
  far from 1, which is first-order there.
- Voxels between those listed, and the impeller's area at h 0.5 by any other placement.
