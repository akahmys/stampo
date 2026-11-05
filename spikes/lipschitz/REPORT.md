# Is a region's reach scaled by the declared Lipschitz constant needed?

The spike of ROADMAP.md §1 (Next, a small spike), run 2026-11-04 against stampino at
1a0ac4b. Its plan was approved by the human in the session. It reads no code from outside
the repository.

## Summary

**Yes.** With L = 1, 17 of 54 thickenings and 2 of 4 scrolls are evaluated wrongly: some
regions are made a tile or left to the background while they hold voxels within the band.
Those voxels are off by up to the band's whole width.

The L each thickening needs, worked out from a closed-form field, is up to 2.84. Every case
whose need is at least 1 was misclassified at L = 1, and none whose need is below 1 was.
A declared L above the need removes the misclassification: the worst case misclassified 2
voxels at L = 2.8 and none at L = 2.9.

The need grows as the voxel shrinks, as the spiral winds tighter, and as the law of thickness
changes faster.

- **M1's law** needs at most 1.58, under the impeller's declared 1.7.
- **A law from 0.05 to 4** needs up to 2.27.
- **A quadratic law through 0.05, 6 and 0.05** needs up to 2.84.

ADR-0028's reading that φ changes faster than the distance only near the surface does not
hold for these. Its claim that "no test fails when L is ignored" stays true of the tests, which
do not reach these shapes.

The scaling costs M1's impeller, at 1 mm, 345 leaves at its L of 1.7 against 314 at L = 1:
10 % more.

## How

`lipschitz thickenings` builds, as `crates/stampino/tests/thickening.rs` does, the
thickening of the surface between the line θ = k·m′ on the maps of the discs ρ 1.5 to 6 at
z = 0 and z = 3. It runs every combination of:

- k = 0.7, 2.5 and 6 (6 winds past a full turn);
- three laws: M1's (quadratic through 0.6, 3.2, 1.0), linear from 0.05 to 4, and quadratic
  through 0.05, 6, 0.05;
- h = 0.5, 0.25 and 0.125;
- a band of 1 and of 3 voxels.

For each case it does three things:

1. **Grids.** It evaluates the case at L = 1 and at L = 10, and compares the two at every voxel
   of a box holding the shape, the band and a region more.
2. **Reference.** It compares the L = 10 grid with the field worked out here:
   - the spiral ρ = 1.5·e^m, θ = k·m, m in [0, ln 4];
   - its nearest point by 401 samples and golden-section search, z clamped to [0, 3];
   - φ = d − τ(m/ln 4)/2.
3. **The L needed.** It takes the same field at every leaf-sized region of 8 voxels in the box,
   with centre c and reach R = 3.5·√3·h.
   - A region needs attention when |φ(c)| is at least the band, yet it holds a voxel whose
     value is not the tile's or the background's.
   - Any L up to (|φ(c)| − band)/R misclassifies such a region.
   - The largest of these values over the case is the L the case needs; a declared L above it
     classifies every region rightly.

`lipschitz scrolls` compares, the same way, a unit circle along a scroll. The scroll turns
1.9π, its centre runs from ρ = 10 to 20 and its radius grows from 1 to 10. It is run at h = 0.5
and 0.25, with bands of 1 and 3. There is no closed form, so the L = 10 grid is the reference.

`lipschitz one <k> <law> <h> <band> <L>` sets one thickening at L against L = 10.
`lipschitz impeller <L>` counts M1's impeller's leaves at 1 mm, its blades declaring L.

## Measured

At L = 10 every thickening is its closed form to within 9.7 × 10⁻⁸, at every voxel of its
box. Every case had regions past the band holding a voxel within it, from 10 to 471.

Thickenings misclassified at L = 1 (the other 37 cases differ nowhere, each needing less
than 1, at most 0.982):

| k | Law | h | Band | Voxels differing (most) | L needed |
| :--- | :--- | ---: | ---: | ---: | ---: |
| 0.7 | quadratic 0.05 6 0.05 | 0.25 | 3 | 1 (0.035) | 1.000 |
| 0.7 | quadratic 0.05 6 0.05 | 0.125 | 1 | 48 (0.250) | 1.015 |
| 0.7 | quadratic 0.05 6 0.05 | 0.125 | 3 | 152 (0.082) | 1.588 |
| 2.5 | quadratic 0.05 6 0.05 | 0.5 | 3 | 1 (0.194) | 1.040 |
| 2.5 | quadratic 0.05 6 0.05 | 0.125 | 1 | 62 (0.250) | 1.047 |
| 2.5 | quadratic 0.05 6 0.05 | 0.125 | 3 | 28 (0.009) | 2.272 |
| 6 | M1's | 0.125 | 1 | 98 (0.108) | 1.526 |
| 6 | M1's | 0.125 | 3 | 640 (0.358) | 1.578 |
| 6 | linear 0.05 to 4 | 0.5 | 1 | 2 (0.236) | 1.045 |
| 6 | linear 0.05 to 4 | 0.25 | 1 | 81 (0.500) | 1.330 |
| 6 | linear 0.05 to 4 | 0.25 | 3 | 40 (0.507) | 1.489 |
| 6 | linear 0.05 to 4 | 0.125 | 1 | 5136 (0.250) | 2.271 |
| 6 | linear 0.05 to 4 | 0.125 | 3 | 5176 (0.750) | 2.272 |
| 6 | quadratic 0.05 6 0.05 | 0.25 | 1 | 1 (0.066) | 1.330 |
| 6 | quadratic 0.05 6 0.05 | 0.25 | 3 | 42 (0.566) | 1.000 |
| 6 | quadratic 0.05 6 0.05 | 0.125 | 1 | 2238 (0.250) | 2.601 |
| 6 | quadratic 0.05 6 0.05 | 0.125 | 3 | 3528 (0.750) | 2.837 |

A need of exactly 1.000 is misclassified, since a region is a tile or the background when
|φ(c)| reaches band + L·R, the bound included.

Declared above the need, against L = 10:

| k | Law | h | Band | L | Voxels differing |
| :--- | :--- | ---: | ---: | ---: | ---: |
| 6 | quadratic 0.05 6 0.05 | 0.125 | 3 | 2.8 | 2 |
| 6 | quadratic 0.05 6 0.05 | 0.125 | 3 | 2.9 | 0 |
| 6 | linear 0.05 to 4 | 0.125 | 3 | 2.3 | 0 |
| 6 | M1's | 0.125 | 3 | 1.7 | 0 |
| 0.7 | quadratic 0.05 6 0.05 | 0.125 | 3 | 1.7 | 0 |

Scrolls, L = 1 against L = 10:

| h | Band | Voxels | Differing (most) |
| ---: | ---: | ---: | ---: |
| 0.5 | 1 | 1 327 104 | 62 (0.281) |
| 0.5 | 3 | 1 327 104 | 390 (1.28) |
| 0.25 | 1 | 8 286 208 | 0 |
| 0.25 | 3 | 8 286 208 | 0 |

Not timed: the runs were not taken on a machine as quiet as PLANNING.md asks.

## Not measured

- **Where the misclassified regions lie.** Whether they lie on the concave side near the
  curve's centres, inside the thick part, or elsewhere is not located.
- **The scroll's reference.** The L = 10 grid for the scroll is not checked against a closed
  form, so which of the two grids is right there is assumed, not shown.
- **Whether a user can tell which L to declare.** A bound computed from τ′ and the surface's
  curvature (ADR-0028, not taken) is not tried.

# Can stampino compute L, or check it?

The second part, run 2026-11-05 against stampino at 1f09966, its plan approved by the human
in the session. It sets three methods against the misclassification found above, the
regions of a grid at L = 1 that are a tile or the background and yet differ from the L = 10
grid. It reads no code from outside the repository.

## Summary

- **A, computing L from τ′ and the curvature, gives nothing usable.** The bound is infinite
  in 53 of the 54 thickenings and 20.2 in the other, which needs less than 1. The band, a
  region's reach and half the thickest wall reach past the spiral's radius of curvature at its
  inner end, where the nearest point stops depending smoothly on the point.
- **C, sampling φ at a constant region's 8 corner voxels, found every misclassified region**:
  all 17 thickenings and both scrolls, every region in each, and flagged no other region,
  at L = 1 or at L = 10. It costs 8 evaluations of φ for each tile or background region,
  against the 1 at its centre that classifies it. It samples; it does not prove.
- **B, looking for a jump of more than L·h across a constant region's faces, found 16 of the
  17 thickenings and both scrolls, and missed 11 regions.** It flagged no case, and no region
  at L = 10, where nothing was misclassified. It costs a read of the grid.
- **Where.** Every misclassified region of a thickening holds voxels whose nearest points lie
  more than 0.05 apart in t*: the nearest point jumps inside it, where φ changes fastest.
  The regions lie on both sides of the surface, κ·s from −1.58 to 1.26, and in 12 of the 17
  cases their centres' nearest point is an end of the surface. The scroll's lie at its end,
  θ about 1.95π, past its last turn of 1.9π.

## How

`lipschitz checks` builds the 54 thickenings above, at L = 1 and L = 10, and
`lipschitz scroll-checks` the 4 scrolls, with a third grid of the scroll at L = 10 and a band
2 voxels wider. The plan named modes `locate`, `bound` and `checks`; they were written as
these two.

- **Truth.** A region is constant when its 512 voxels all hold +band or −band. It is
  misclassified when it is constant at L = 1 and one of its voxels differs from the L = 10
  grid by more than 2 × 10⁻⁶.
- **A.** Off the cut locus ∇φ = ∇d − τ′/(2·ln 4)·∇m, the two perpendicular, with
  |∇m| = 1/(|P′|·(1 − κ·s)), s the distance towards the centre of curvature. A point within
  the band, and a segment of length R from a region's centre to it, lie within
  s ≤ max τ/2 + band + R. A is √(1 + g²) for g the largest |τ′|/(2·ln 4·|P′|·(1 − κ·s)) over
  2001 points of the spiral at that s, infinite where 1 − κ·s reaches 0.
- **B.** A constant region is flagged when a voxel across one of its faces, inside the box,
  differs from its value by more than L·h + 10⁻⁵.
- **C.** A constant region is flagged when φ at one of its 8 corner voxels lies within the
  band. φ is the closed form for a thickening, and the wide band's grid for a scroll; a value
  clamped there is past the narrow band all the same.
- **Where.** At each misclassified region of a thickening: its centre's t*, the signed s and
  κ·s, whether t* is an end, and the spread of t* over its 512 voxels.

Checks that would have shown the methods wrong:

1. A at least the need of every thickening (part one's table): it holds, trivially, being
   infinite but once, and 20.2 against 0.713.
2. B and C flag nothing on the L = 10 grids: none flagged. A flag on one of the 37
   thickenings with no misclassified region at L = 1 is a false alarm too: none.
3. A flagged region counts as found only when it is itself misclassified.
4. The wide band's scroll, clamped to the band, against the L = 10 grid: no voxel differs by
   more than 2 × 10⁻⁶ in any of the four.
5. The L = 10 grid against the closed form within each misclassified region: at most
   3.6 × 10⁻⁸.

## Measured

Thickenings with a misclassified region at L = 1 (the counts of regions; B and C give the
regions flagged, of them misclassified, and the misclassified missed):

| k | Law | h | Band | Misclassified | B | C | Concave | κ·s | Centre at an end |
| :--- | :--- | ---: | ---: | ---: | :--- | :--- | ---: | :--- | ---: |
| 0.7 | quadratic 0.05 6 0.05 | 0.25 | 3 | 1 | 1, 1, 0 | 1, 1, 0 | 0 | −0.20 | 1 |
| 0.7 | quadratic 0.05 6 0.05 | 0.125 | 1 | 2 | 2, 2, 0 | 2, 2, 0 | 2 | 0.13 | 0 |
| 0.7 | quadratic 0.05 6 0.05 | 0.125 | 3 | 5 | 5, 5, 0 | 5, 5, 0 | 5 | 0.65 | 0 |
| 2.5 | quadratic 0.05 6 0.05 | 0.5 | 3 | 1 | 1, 1, 0 | 1, 1, 0 | 1 | 0.58 | 0 |
| 2.5 | quadratic 0.05 6 0.05 | 0.125 | 1 | 2 | 2, 2, 0 | 2, 2, 0 | 2 | 0.64 | 0 |
| 2.5 | quadratic 0.05 6 0.05 | 0.125 | 3 | 7 | 5, 5, 2 | 7, 7, 0 | 7 | 0.64 to 1.26 | 5 |
| 6 | M1's | 0.125 | 1 | 7 | 7, 7, 0 | 7, 7, 0 | 0 | −0.70 to −0.16 | 7 |
| 6 | M1's | 0.125 | 3 | 10 | 10, 10, 0 | 10, 10, 0 | 5 | −0.16 to 0.49 | 10 |
| 6 | linear 0.05 to 4 | 0.5 | 1 | 1 | 1, 1, 0 | 1, 1, 0 | 0 | −1.58 | 0 |
| 6 | linear 0.05 to 4 | 0.25 | 1 | 4 | 3, 3, 1 | 4, 4, 0 | 1 | −0.88 to 0.22 | 1 |
| 6 | linear 0.05 to 4 | 0.25 | 3 | 4 | 3, 3, 1 | 4, 4, 0 | 1 | −0.88 to 0.22 | 1 |
| 6 | linear 0.05 to 4 | 0.125 | 1 | 49 | 67, 47, 2 | 49, 49, 0 | 0 | −0.83 to −0.16 | 12 |
| 6 | linear 0.05 to 4 | 0.125 | 3 | 42 | 45, 42, 0 | 42, 42, 0 | 5 | −0.83 to 0.49 | 16 |
| 6 | quadratic 0.05 6 0.05 | 0.25 | 1 | 1 | 0, 0, 1 | 1, 1, 0 | 1 | 0.22 | 1 |
| 6 | quadratic 0.05 6 0.05 | 0.25 | 3 | 1 | 1, 1, 0 | 1, 1, 0 | 1 | 0.22 | 1 |
| 6 | quadratic 0.05 6 0.05 | 0.125 | 1 | 22 | 26, 20, 2 | 22, 22, 0 | 10 | −0.70 to 1.24 | 22 |
| 6 | quadratic 0.05 6 0.05 | 0.125 | 3 | 30 | 28, 28, 2 | 30, 30, 0 | 19 | −0.70 to 1.24 | 30 |

In every one of these regions t* spreads more than 0.05 over its voxels. B's flags on
regions not misclassified (20, 3 and 6, in three cases) are constant regions classified
rightly beside a jump of more than h in the band: they fall in cases misclassified
elsewhere, so no case was flagged wrongly.

Scrolls, the same way:

| h | Band | Misclassified | B | C | Wide band against L = 10 | Centres: ρ, θ/π, z |
| ---: | ---: | ---: | :--- | :--- | ---: | :--- |
| 0.5 | 1 | 4 | 4, 4, 0 | 4, 4, 0 | 0 | 14.1, 1.95, −6.0 to 6.0 |
| 0.5 | 3 | 10 | 10, 10, 0 | 10, 10, 0 | 0 | 14.1 to 18.1, 1.95 to 1.96, −10.0 to 10.0 |
| 0.25 | 1 | 0 | — | — | 0 | — |
| 0.25 | 3 | 0 | — | — | 0 | — |

The runs held at most 120 MB (`/usr/bin/time -l`): the scrolls 71 s, the thickenings 146 s,
on a machine whose load was near 10, so not a timing PLANNING.md accepts.

## Not measured

- **How common a jump of t* is.** Every misclassified region holds one; how many of the
  regions classified rightly do was not counted, so the jump is a place, not yet a cause.
- **C's misses elsewhere.** C found every misclassified region here, but a piece of the band
  wholly inside a region, away from its corners, escapes it, as it escapes B; no shape was
  built to show one.
- **The cost of C in time,** within stampino; only its count of evaluations is stated.
- **A bound away from the cut locus and the inner end**, by curvature taken locally rather
  than at its largest: A as written takes the worst point of the whole spiral.

# The L a scroll needs

The third part, run 2026-11-05 against stampino at b6cf328, for the test of a scroll's
scaling (ADR-0028, amended). `lipschitz scroll-need` evaluates the scroll of `scrolls` at
each L from 1 to 10 by 0.1, at the voxels and bands above, against the same scroll at L = 1
with a band of 24 voxels, its values clamped to the narrow band. That reference does not
rest on the scaling, only on the band being wide enough; it is checked against a band of 32
and against L = 10 at the narrow band. Every voxel of the box is compared, to 2 × 10⁻⁶.

| h | Band | Band 16 against 24 | 24 against 32 | 24 against L = 10 | L = 1 differing | Least L with none |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0.5 | 1 | 0 | 0 | 0 | 62 | 2.0 |
| 0.5 | 3 | 8 | 0 | 0 | 390 | 3.5 |
| 0.25 | 1 | 0 | 0 | 0 | 0 | 1.0 |
| 0.25 | 3 | 0 | 0 | 0 | 0 | 1.0 |

A band of 16 is not wide enough at h = 0.5 and a band of 3: 8 voxels differ by up to 0.045.
The reference is not a closed form; the three grids agreeing is all that shows it right.
