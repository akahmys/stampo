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
