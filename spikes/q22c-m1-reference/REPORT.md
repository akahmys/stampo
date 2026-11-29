# M1's mass properties: a reference apart from its SDF

Q22c (ROADMAP.md §3, Q22), run 2026-11-29 against stampino at the commit `OUTPUT.txt` names,
its plan approved by the owner in the session with three changes: the blade's overlap taken
with the hub, not a box; the premises of the area's sum measured; the reference's error
bounded per quantity. It reads no code from outside the repository and needs no patch. Every
figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q22c-m1-reference/run.sh >> spikes/q22c-m1-reference/OUTPUT.txt 2>&1
```

## The question

Q22 (`spikes/q22-mass`) found M1's volume within its bound at h 1 by M1's own convergence
alone. Is it, against a reference worked out apart from the code that measures it?

## The reference and the rule, set before measuring

**The reference** is arris's `mass_properties`, integrated over the faces of the B-rep
`stampino-brep` builds of M1, a hub and seven blades in a union, taken two ways:

- **(a) fused**, by `Brep::fused`;
- **(b) by parts**: M1 = hub + Σₖ (bladeₖ − hub), each blade less the hub by arris's `cut`,
  each quantity a sum of the parts' moments about the origin. The area is the hub's and each
  blade-less-hub's, less twice the face the cut leaves on the hub's top, F, counted by the
  triangles of arris's tessellation on z = 0.

(b)'s area holds only where each blade's foot lies on the hub's flat top and the blades do
not meet, which the program measures from each blade's boundary points by arris's
tessellation, at two chords. The hub, exact faces, is checked against Pappus's theorem.

**The reference's own error**: each blade's faces are fitted (ADR-0030), off the blade's own
definition by d, the largest |φ| at its tessellation's points, φ the thickening's distance to
its ruled surface less half the law's thickness at the nearest point's t, by stampino's
`Ruled::nearest` and `law::value`. A boundary within d of the true one moves the volume by at
most d·A per blade, the first moment by d·A·r, the second by d·A·r², A a blade's area and r
the farthest point from the origin; carried through to the centroid and the inertia about it
(`src/main.rs`).

**The rule**: the reference is taken if its error bound is below a tenth of the tolerance in
each quantity (volume half a percent, the centroid half a percent of the size, inertia one
percent); then `corrected`'s
error against it is set out at h 1, 0.5, 0.25 and 0.125, and Q22's claim, M1's volume within
its bound at h 1, is kept only if it holds against it.

## Findings

### The hub and the premises

The hub by arris and by Pappus agree: volume 16964.600329385 both, area 11184.069846780 both,
the inertia's error 1.5277953882325638e-16.

The premises hold at both chords, 0.05 and 0.025 (`premises:` lines):

- the blades' boundary points below z 0 lie at ρ from 11.700144 to 38.499770, within the
  hub's flat top from ρ 10 to 40;
- the lowest at z −2.004000, above the hub's bottom at −3, and within its rim at ρ 40;
- the least φ of the uncopied blade at the other six blades' points is 8.418044e0: no blade's
  boundary point lies inside another.

### The reference

Each blade's volume is 593.200148964, less the hub 497.694282806; its foot F 57.444713338 at
both chords, the same to the last digit printed, so the chords do not show F's own error.

| | Volume | Area | Centroid z |
| :--- | ---: | ---: | ---: |
| (b) by parts | 20448.460309024 | 15494.820426717 | −0.091202698 |
| (a) fused | 20448.460309024 | 15494.669580159 | −0.091202698 |

arris fused M1 without refusing it (ADR-0030's refusal is of solids crossing along fitted
faces; here a fitted blade meets the hub's plane). The two agree in volume to
1.4232773527643084e-15, in the centroid to 1.0561309225967864e-16, in the inertia to
5.112163087345075e-16, in area to 9.735289211810895e-6: (b)'s F counts the tessellation's
triangles, whose edges cut the foot's curved boundary. The reference taken is (a).

Its error bounds, d being 4.754730e-6: volume 1.361764e-6, centroid 1.161190e-6 of the size,
inertia 1.459530e-5, each below a tenth of its tolerance. The area is not bounded by d alone,
since a moved boundary changes area by its curvature too; (a) and (b) agree within
9.735289211810895e-6.

### `corrected` against the reference

| h | Volume | Centroid | Inertia | Area by mesh | Area by delta |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 2.614857e-3 | 2.642213e-4 | 3.025982e-3 | 4.505646e-2 | 1.068836e-1 |
| 0.5 | 5.100714e-4 | 5.477927e-5 | 7.364100e-4 | 2.049834e-2 | 2.840264e-2 |
| 0.25 | 1.289399e-4 | 1.550516e-5 | 1.693400e-4 | 9.314578e-3 | 8.174692e-3 |
| 0.125 | 4.672993e-5 | 6.809157e-6 | 4.549472e-5 | 4.393924e-3 | 3.654516e-3 |

Q22's claim holds: at h 1, about 1/80 of M1's size, the volume, the centroid and the inertia
are within their bounds against the reference. Each halving of h cuts the volume's error about five
times, then four, then under three. The area is within 1 % from h 0.25 by
either means, past it at h 1 and 0.5, as Q22's order of 1 says.

## What it did not measure

- arris's own quadrature against an independent integral on M1; its documentation states
  agreement with Open CASCADE to 1e-9 relative on its fixtures, not measured here.
- d between the tessellation's points, which is sampled, not bounded.
- F's own error, which the two chords do not show.
- M1's area reference's error by any bound; only (a) and (b) agreeing.
- Times: none is quoted.
