# M1's parts' slope and visibility against arris's B-rep

Q44 (ROADMAP.md §3), run against stampo at the commit `OUTPUT.txt` names, ce285f0, the
product unpatched; its plan approved by the owner in the session (2026-12-19), the impeller
measured and reported, not judged. It reads no code from outside the repository. Every
figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q44-m1-slope-visibility/run.sh >> spikes/q44-m1-slope-visibility/OUTPUT.txt 2>&1
```

## The question

M5's acceptance sets the slope (ADR-0056) and the visibility (ADR-0057) against a reference
worked out apart from the code (ROADMAP.md §2). Q40 and Q14 set them against closed forms
on simple shapes; M1's parts have none. Against arris's B-rep of each part, do they hold
those ADRs' figures at the voxel ADR-0058 measures M1's parts at, h 1, within a test's CPU?

## The reference and the rule, set before measuring

**The reference**: the part's B-rep by `stampo_brep::brep`, the impeller's bodies fused,
tessellated by arris at two chords, `0.0500` and `0.0250` of the voxel, with each
triangle's corner normals from the surface (`reference_mesh` in `src/main.rs`). Each mesh
is closed and its area lies within 2.1940e-3 of Q41's quadrature. Its error is taken as
the two chords' disagreement; Q14's spool, whose closed form Q14 traced, checks it first.

- **The slope**: each triangle's area, a third at each corner, by the angle of that
  corner's normal from d; set against the product's area by angle as Q40 set them, the sup
  and the Lévy distance allowing 1° (levy1°), divided by the reference's area.
- **The visibility**: Q14's classes (visible, blocked, back, grazing, marginal) traced
  along each facet's ray, the signed distance the mesh's nearest point, its sign the parity
  of the ray's crossings. A facet the two chords sort differently is taken as marginal.

**The product's figures**: `facets`, `area_between` and `Visibility::seen` on the part at h 1,
on the lattice and moved off it by under a tenth of a voxel (`OFF`, the tests' own); the
slope from z and from g = (1, 2, 3)/√14; the visibility from +z, −z, +x and g. Its CPU by
`getrusage` around it.

**The rule**, for the casing:

1. The slope's levy1° at most 7.0260e-3, ADR-0056's figure on its shapes but the torus at
   1/50, the reference's chords apart by at most a tenth of it.
2. No facet the reference hides read seen; at most `2e-3` of the area read hidden that the
   reference calls visible (ADR-0057), the reference's chords sorting at most `2e-4` of the
   area differently.
3. Both placements' product work within 40 s of CPU, half a test's 80 s.
4. Where a clause is not met, the finding goes to the owner, nothing chosen.

## The reference mended, and the owner's decision

The first run on the casing read the reference's chords sorting up to about 4·10⁻² of the
area differently, its output not kept. Three of Q14's choices, exact on its closed forms, were finer than a
tessellated reference tells, and were mended in the reference, the bounds unchanged:

- The trace's sample landing on μ itself, where a ray leaves a plane face, was counted as
  passing within μ, reading flat faces' rays marginal. It now ends the first phase and is
  in neither's minimum.
- At each of the seven points about a facet, the nearest triangle's normal alone; now
  every triangle's within the coarser chord of the nearest.
- A ray dipping inside by up to 10⁻³ of a voxel before reaching μ; now by up to the coarser
  chord.

Mended, the spool still sorts no facet visible by one reference and blocked or back by the
other, and the casing's chords disagree on 4.3034e-4 of the area at most. That and the
slope on the lattice did not meet the rule. The owner amended it after measuring
(2026-12-19), the amendment printed as the rule "as amended", its bounds fitted to the
casing they were chosen from, and unconfirmed on another case (ADR-0042):

- the slope's levy1° on the lattice at most 2.4e-2, the worst measured within half of it,
  as ADR-0058 set the impeller's area; off it still 7.0260e-3;
- the reference's chords sorting at most `1e-3` of the area differently, half of clause 2's
  bound, the worst wrongly hidden and it together within `2e-3`;
- ADR-0056 corrected to what the ridge below shows, and which normal a crossing on a ridge
  takes opened as Q45, the product unchanged here.

No other figure of the first run is quoted here.

## Findings

Each part's run started on a quiet machine (`timed:` lines). Times are the program's own,
in the dev profile of the product; CPU by `getrusage`.

**The reference on Q14's spool**: its area 14.626638 and 14.641087 at the two chords
against the closed form's 14.655530. On and off the lattice, from z and the generic
direction, no facet is visible by one and blocked or back by the other; the two sort alike
at least 9.8891e-1 of the area.

**The casing** (on the lattice, then off it):

| | On | Off |
| :--- | ---: | ---: |
| Facets' area from Q41's | 2.6866e-3 | 7.7471e-4 |
| Product CPU | 1.4 s | 1.5 s |
| Normals past 1°, off the edges' strip | 0.0000e0 | 0.0000e0 |
| Normals past 1°, in it | 2.5003e-2 | 9.9697e-4 |
| Off the strip, the worst | 0.0111° | 0.0116° |
| Slope from z, levy1° | 1.1641e-2 | 1.5304e-3 |
| Slope from g, levy1° | 2.7644e-3 | 8.5229e-4 |

- The reference: 284984 and 538460 triangles, its area −8.6272e-5 and −7.7514e-5 from
  Q41's; its chords' slope apart by 8.7585e-6 from z and 4.5777e-4 from g at the sup.
- **The slope on the lattice from z** exceeds 7.0260e-3. Of the area past 1° there,
  9.0865e-1 lies on the plane z = 4.000000, its facets at 90.00° from z, where the
  reference's normals are at 82.50° and 97.50°: a ridge between two faces tilted alike up
  and down lies on a lattice plane, and each crossing on it takes neither face's normal but
  their bisector. Off the lattice the ridge lies between crossings, and the same slope is
  1.5304e-3.
- **The visibility**: no hidden facet read seen, from any direction, in either placement.
  The most read hidden that the reference sees, 4.0130e-4 of the area, from +x on the
  lattice. The reference's chords sort at most 4.3034e-4 differently (g, on the lattice),
  every such facet between neighbouring classes: none visible by one and hidden by the
  other (0.0000e0 throughout).
- Both placements' product work 3.0 s of CPU.

**By the rule as set**, the slope and the reference's sorting are not met; the rest is.
**By the rule as amended**, all is met: the slope on the lattice 1.1641e-2 within 2.4e-2,
off it 1.5304e-3 within 7.0260e-3; the reference's chords within `1e-3`, with the worst
wrongly hidden 8.3164e-4 within `2e-3`.

**The impeller**, reported, not judged (the plan):

- Product CPU 107.2 s and 109.9 s, each placement past clause 3's 40 s; its facets' area
  1.0421e-2 and 9.7576e-3 from Q41's.
- The reference: 28978 and 41720 triangles, its area −2.1940e-3 and −1.4970e-3 from Q41's;
  its chords' slope apart by up to 2.5996e-3 at the sup, past a tenth of 7.0260e-3, and
  sorting up to 1.3444e-2 of the area differently: at h 1 its blades are about a voxel thick,
  and the reference's chords do not agree as finely as clause 1 and 2 ask.
- The slope's levy1°: 1.1646e-2 and 1.1257e-2 from z, 1.1936e-2 and 1.1271e-2 from g. On
  the lattice 6.9630e-1 of the area past 1° lies on the plane z = -3.000000.
- The visibility: from g off the lattice one facet the reference hides is read seen,
  6.3915e-5 of the area; the most read hidden that it sees, 5.0083e-4.

**The run's cost** (`timed.py`): the casing, both placements with their four reference
meshes, 133.36 s real and 135.34 user; the impeller 238.48 s real and 431.55 user.

## What it did not measure

- Any voxel but h 1, and directions but the four (visibility) and two (slope) above.
- Which normal a crossing on a ridge should take, or how the area of a ridge's strip is
  told to the user: Q45.
- Why the impeller reads one hidden facet seen: its blades are under three voxels thick,
  which ADR-0057 does not claim.
- A reference finer than the chords above for the impeller, whose chords disagree past
  the rule's tenth.
