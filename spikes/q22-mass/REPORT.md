# A solid's mass properties from its SDF

Q22 (ROADMAP.md §3), M5's first half, run 2026-11-29 against stampino at the commit
`OUTPUT.txt` names, its plan approved by the owner in the session, with plates of half a
voxel and one voxel added before it ran. It reads no code from outside the repository and
needs no patch: HEAD's crates as they are. Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q22-mass/run.sh >> spikes/q22-mass/OUTPUT.txt 2>&1
```

## The question

Can a solid's volume, surface area, centroid and inertia tensor be had from its SDF within
the tolerances of 2026-11-22: volume 0.5 %, the centroid 0.5 % of the size, inertia and area
1 %, at a voxel of 1/50 of the largest dimension? By which means, at what order, and how
thin may a wall be?

## The means, the references and the rule, set before measuring

**The means** (`src/main.rs`):

- **mesh**: `surface_nets`' closed mesh by the divergence theorem, each triangle the
  tetrahedron it makes with the origin; the area its triangles'.
- **occupancy**: every voxel whose centre's φ is below zero, a cube; φ's sign alone.
- **corrected**: each voxel weighted by clamp(½ − φ/h, 0, 1), the share a plane at φ from its
  centre leaves inside; φ's value.
- **delta**: the area as Σ δ_ε(φ)·|∇φ|·h³, a cosine kernel of ε three halves of h, ∇φ by central
  differences; φ's value.

**The references**, each by a closed form worked out apart from the code: a cylinder, a
sphere, a torus, a hollow cylinder; two unions with seams, `boss` (a box 6 × 6 × 2 with a
cylinder of radius 3/2 standing on it, its area 120 + 9π) and `L` (two boxes overlapping, by
inclusion and exclusion); a box with sharp edges, along the axes and turned; plates 1 × 1 × t
of t = 0.5, 1, 2, 4 and 8 voxels at 1/50, along the axes and turned. Each at voxels of 1/12.5
to 1/100 of its largest dimension and at three placements on the lattice, the worst of the
three kept. The errors: volume and area relative, the centroid's distance over the size, the
inertia about the centroid in the Frobenius norm, relative.

**The rule**: a means is a candidate for a quantity if, at 1/50, it lies within the
quantity's tolerance on every reference but the plates; a means taking φ's value that fails
on the unions is left out or its range stated; failures are reported; if the plates alone
fail, the spike stops and reports; of the candidates, the higher order, then the faster.

## Findings

### Volume, centroid and inertia: `corrected` alone

At 1/50, `corrected` lies within every tolerance on every reference but the plates. Its
worst: volume 2.820532e-3 (`boss`), centroid 2.238491e-4 (`boss`), inertia 7.188347e-3 (`L`).
Its order is about 2 on the smooth shapes (cylinder 1.950, sphere 2.045, torus 2.161) and
lower where edges are sharp (box 1.473, `L` 1.532, `boss` 0.570). On `boss` it is not
monotone: 8.237853e-3 at 1/25, past the volume's bound, then 2.820532e-3 at 1/50.

The unions do not take it past the bound: inside a union near its seams φ is only a lower
bound on the distance (Q30d), but the weight reads φ only within half a voxel of the
boundary.

The others fail at 1/50 off the plates:

- **mesh**: volume 9.798608e-3 and inertia 1.163941e-2 on the torus; volume 5.274373e-3 and
  inertia 1.062053e-2 on `boss`. Its order is 2 throughout.
- **occupancy**: past on the cylinder, the torus, the hollow cylinder and `boss` (volume
  3.176789e-2); its centroid off by 1.732051e-2 on the box and `L`, a half voxel's shift at
  one placement. Along the lattice it is sometimes exact, which says nothing of a placement
  off it.

### Area: no candidate

Both `mesh` and `delta` lie past 1 % on every reference with a sharp edge, at an order of
about 1:

| Reference | mesh | delta |
| :--- | ---: | ---: |
| cylinder | 1.359181e-2 | 1.050449e-2 |
| hollow cylinder | 1.550361e-2 | 1.329184e-2 |
| `boss` | 3.189843e-2 | 1.358762e-2 |
| `L` | 2.804324e-2 | 2.358721e-2 |
| box | 2.301282e-2 | 1.930802e-2 |
| box turned | 2.167608e-2 | 2.045931e-2 |

On the sphere and the torus, smooth, both are within (mesh 9.802167e-4 and 3.603882e-3,
order 2). The mesh cuts each sharp edge off, as Q30 measured of its places; `delta` smooths
over ε, and outside a convex edge φ's level sets are rounded. Both errors are a share of h
per length of edge, so they halve with the voxel and do not pass at 1/50.

This is a failure off the plates, so the stop rule's case, the plates alone failing, does
not arise; by the rule there is no means for area, and the spike stops here and reports.

### The plates by t/h

Each line in `OUTPUT.txt` headed `plates … by t/h` lists, per means and quantity, the worst
error at each t/h over the placements and both orientations; `all` pools the sizes, `1/n`
keeps one. For `corrected`:

| t/h | volume 1/50 | volume 1/100 | centroid 1/50 | inertia 1/50 | inertia 1/100 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0.5 | 5.2060e-1 | | 1.6235e-3 | 5.4377e-1 | |
| 1 | 1.2190e-2 | 5.9970e-3 | 3.8280e-5 | 2.5651e-2 | 1.2276e-2 |
| 2 | 2.0400e-2 | 1.0100e-2 | 3.2270e-4 | 4.2833e-2 | 2.0704e-2 |
| 4 | 1.0400e-2 | 5.1000e-3 | 1.6701e-4 | 2.2835e-2 | 1.0705e-2 |
| 8 | 5.4000e-3 | 2.6000e-3 | 8.9735e-5 | 1.2848e-2 | 5.7070e-3 |
| 16 | | 1.3500e-3 | | | 3.2110e-3 |

The t/h each quantity needs, `corrected`, from every run at it and above within the bound:

- **volume**: none at 1/50 (5.4000e-3 at t/h 8, past 0.005); t/h 8 at 1/100.
- **centroid**: t/h 0.5 at 1/50, 1 at 1/100.
- **inertia**: none at 1/50 (1.2848e-2 at t/h 8); t/h 8 at 1/100.
- **area**: none, by either means, at any t/h.

The plates' error is their rim's, not their thinness's, from t/h 2 up: the volume's error
times (t/h)(L/h) is 2.040, 2.080 and 2.160 at t/h 2, 4 and 8 at 1/50, and 2.020, 2.040,
2.080 and 2.160 at 1/100 (the lines `times (t/h)(L/h)`), so the error is about 2 h²/(tL): a
share of h² per length of sharp edge, set against a volume that thins with t. The inertia's
constant is 4.141 to 5.139. Below t/h 1 the plate itself is lost: half a voxel at 1/50 errs
by 5.2060e-1 in volume.

So a wall's t/h alone does not say whether a solid is within; its edges' length over its
volume does. For the other means: `mesh` needs t/h 16 for volume and inertia pooled, 8 at
1/100; `occupancy` t/h 4 for volume and inertia, its centroid past at every t/h.

### M1 by t/h 8

Taking t/h 8, the only figure that holds volume and inertia on the plates (at 1/100), and
the blade's thinnest wall of 600 µm, M1's voxel is h = 0.075 mm, about 1/1000 of its
largest dimension of about 80 mm.

M1's regions counted against the budget, by halving it (`m1 … the least budget of regions it
passes`): 912 at h 2, 5112 at 1, 22752 at 0.5, 165176 at 0.25, 1037940 at 0.125. The
exponent of their growth runs 2.487, 2.154, 2.860, 2.652; at h 0.075 that gives 4021952 by
the last and 4805278 by 3, a box's growth. The budget is 2²², 4194304: at the edge of it,
within by the last exponent and past by a box's.

Its leaves: 345 at h 1, 1701 at 0.5, 7007 at 0.25, 35136 at 0.125; at h 0.075 115290 by the
last exponent, 2.326, or 162667 by 3.

Evaluating M1 and the three means over it, timed by `timed.py` in the release profile, the
load at each start quiet:

| h | Leaves | Time | Resident memory | Load at the start |
| ---: | ---: | ---: | ---: | :--- |
| 1 | 345 | 0.68 s | 8814592 bytes | 1.82 3.87 5.58 |
| 0.5 | 1701 | 1.75 s | 27344896 bytes | 1.92 3.86 5.57 |
| 0.25 | 7007 | 7.77 s | 85442560 bytes | 1.92 3.86 5.57 |
| 0.125 | 35136 | 32.91 s | 330137600 bytes | 2.10 3.72 5.45 |

Time and memory grow a little slower than the leaves. At h 0.075, three to five times the leaves of
0.125, the estimate is two to three minutes and 1 to 2 GB. It was not run: by the rule
measured above it would take a minute or more and may pass the budget.

### M1 by its own convergence

M1's whole volume by `corrected` is 20501.930104 at h 1, 20458.890484 at 0.5,
20451.096931 at 0.25 and 20449.415864 at 0.125: each step moves it about a fifth of the last,
order about 2, and the change from h 1 to 0.125 is under 0.5 % of it. By that, M1's volume
is within its bound at h 1, about 1/80 of its size; its blades' rims are a small part of its
volume. Its area by `mesh` is 15350.343276 at 0.25 and 15426.587185 at 0.125, by `delta`
15368.005432 and 15438.044060: still moving, as the references' order of 1 says.

## What it did not measure

- A means for area that keeps sharp edges: the derivative of `corrected`'s volume along an
  inward offset, a mesh by Hermite data (dual contouring), or area from the B-rep.
- The tolerance for area restated by the resolution (ADR-0046 item 4) instead of 1 %.
- M1 at h 0.075, and any reference for M1 apart from its own convergence.
- Closed voids, the face slope and the view direction, which the plan puts after the means
  are chosen.
- The time of each means apart from evaluation.
