# `thin_walls`'s 7 voxels: why is a trailing edge 1.0 thick reported at 0.6?

The spike of ROADMAP.md §1 (Next, small spikes), run 2026-11-04 against stampino at
18acfe2. Its plan was approved by the human in the session. It reads no code from outside
the repository.

## Summary

**Voxel sampling.** The 7 voxels are one column, z = 1.5 to 7.5, 1 mm apart, on one blade's
trailing edge, 0.7 mm from its end, at (x, y) = (−3.5, 37.5). Each is 0.283 off the
blade's surface. The wall there is 2 × 0.526 thick. A voxel 0.283 off the surface is
0.243 deep, and its 26 neighbours are shallower still, the blade ending and turning across
the grid, so the voxel is a local maximum shallower than 0.3.

- **The field is exact there.** φ is the true depth to 10⁻⁴: grid −0.2435, the field worked out
  here −0.2435, the depth found by φ's sign alone 0.2434.
- **The hub plays no part.** Without it the same column is reported, longer by the two voxels the
  hub's union buries.
- **A finer voxel removes the reports**: none on any trailing edge at 0.5 or 0.25 mm.
- **The leading edges are reported instead**, at 0.5 and 0.25 mm. They are 0.6 thick by design,
  the minimum itself, and the same sampling puts their voxels shallower than 0.3.

**`thin_walls` reports a wall as thin when a voxel on its medial axis is shallower than half
the minimum.** That voxel is shallower than the wall's half thickness by its distance from the
medial surface: here 0.28 of a voxel of 1 mm. So a wall thicker than the minimum by less
than about twice that distance may be reported. How far off the medial surface such a voxel
can lie is not measured here.

## How

`thin-walls <n> <hub> <h>` builds the impeller as `crates/stampino/tests/acceptance.rs`'s
template does, with `n` blades and the hub (1) or without it (0). It then:

1. checks that the graph is `crates/stampino/tests/golden/m1_radial_impeller.json` byte for
   byte, for 7 blades with the hub;
2. evaluates the graph at a voxel of `h` mm with the default band of 3;
3. runs `thin_walls` at 0.6.

The field is worked out again from the template's numbers alone:

- A blade's surface is the spiral ρ = 12·e^{t·ln(38/12)}, θ = −60°·t, run straight up from
  z = −1 to 8, turned by 2πk/7.
- Its nearest point is found by 2001 samples of t and golden-section search, with z clamped.
- φ = d − τ(t*)/2, where τ is the law's quadratic Bernstein form through 0.6, 3.2 and 1.0.
- The hub's φ is the signed distance in (ρ, z) to its polygon, less the polygon's edge on the
  axis.
- The union takes the least of the blades' and the hub's.

Two checks use this field:

- **Against the grid.** It is set against the grid's leaf voxels within 0.9 of the band, a
  sample of them (every 37th at 1 mm, as many in all at a finer voxel).
- **Exact depths.** For each reported voxel it gives the exact depth, by φ's sign alone. Along
  each of 20 000 directions it finds the first point where φ ≥ 0, by steps of 0.01 and 40
  bisections, and takes the least. It does the same at the surface's point nearest the voxel,
  which gives the wall's half thickness there.

## Measured

| Blades, hub, h | Voxels compared | Worst \|grid − field\| | Reported at 0.6 | Where |
| :--- | ---: | ---: | ---: | :--- |
| 7, hub, 1 | 1818 | 1.2 × 10⁻⁷ | 7 | blade 3's trailing edge, t* 0.988, z 1.5 to 7.5 |
| 7, none, 1 | 742 | 1.2 × 10⁻⁷ | 9 | the same column, z −0.5 to 7.5 |
| 7, hub, 0.5 | 2269 | 6.4 × 10⁻⁸ | 45 | the leading edges of blades 1, 3 and 4, 15 each, t* < 0.014 |
| 7, hub, 0.25 | 2302 | 3.2 × 10⁻⁸ | 32 | blade 1's leading edge, t* 0.0075 |

Each reported voxel:

| h | Off the surface | τ(t*)/2 | Grid φ | Exact depth | Depth at the surface's nearest point |
| :--- | ---: | ---: | ---: | ---: | ---: |
| 1, trailing | 0.283 | 0.526 | −0.2435 | 0.2434 | 0.5260 |
| 0.5, blade 4 | 0.075 | 0.300 | −0.2246 | 0.2246 | 0.3000 |
| 0.5, blade 3 | 0.073 | 0.302 | −0.2290 | 0.2273 | 0.3005 |
| 0.5, blade 1 | 0.171 | 0.334 | −0.1622 | 0.1607 | 0.3306 |
| 0.25, blade 1 | 0.029 | 0.319 | — | 0.2875 | 0.3164 |

At the leading edge φ is deeper than the exact depth, by at most 0.0017 at these voxels.
There τ changes fastest, and φ changes faster than the distance (ADR-0028). That makes a
report less likely there, not more.

Not timed: the machine's load was above PLANNING.md's bounds. The runs took 3 to 12
minutes each, almost all of it the spike's own ray searches.

## Not measured

- How far a medial voxel can lie off the medial surface: the worst case, and so the margin a
  corrected check would allow.
- Walls other than the impeller's blades, the volute's among them: its test at 1.5 reports
  nothing.
- Whether a check could compare the depth against something other than the voxel's own,
  such as a depth interpolated onto the medial surface. That is a change to `thin_walls` and
  a question for the human.
