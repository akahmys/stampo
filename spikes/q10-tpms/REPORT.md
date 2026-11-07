# Q10: how is a TPMS's field made a distance, and how is its wall thickness given?

The spike of ROADMAP.md §3 (Q10), run 2026-11-07 against stampino at 70d485c. Its plan was
approved by the human in the session. It reads no code from outside the repository; its
mesh distance is Q3's (`spikes/q3-redistance`). Every figure below is printed by
`q10-tpms bounds`, `q10-tpms reference` or `q10-tpms sheets`, whose timed runs are
`OUTPUT.txt`; distances are in voxels of 0.5 mm unless a unit is given.

## Summary

**Only the distance to the mid-surface gives the wall the thickness asked for.** A sheet of
thickness T made as the distance to the mesh of the TPMS's zero set, less T/2, has half its
thickness within 0.463 to 0.543 mm of 0.500 at T = 1 mm, and 0.969 to 1.044 mm of 1.000 at
T = 2 mm, on the gyroid, Schwarz P and the diamond.

**The field scaled to change no faster than the distance makes walls thicker than asked,
and unevenly.** |f(k p)|/(k √3) − T/2 never makes a wall thinner than T here (its least
half-thickness 0.506 mm at T = 1), but up to 0.899 mm at T = 1 and 2.076 mm at T = 2 on
Schwarz P, twice what was asked. Its values lie up to 1.754 voxels from the distance, and an
offset of it by +1 voxel up to 1.605 off.

**Redistancing the scaled sheet makes its values a distance but leaves its walls as
uneven**: within 0.432 of the distance in the band, its walls up to 2.105 mm at T = 2.

The choice is the human's (ADR to come). At a period of 10 mm the band holds nearly the
whole lattice whichever way is chosen: 7392 to 8000 of the period's 8000 voxels lie within
it for the scaled sheet.

## How

**The fields.** f is the gyroid's sin x cos y + sin y cos z + sin z cos x, Schwarz P's
cos x + cos y + cos z, or the diamond's
sin x sin y sin z + sin x cos y cos z + cos x sin y cos z + cos x cos y sin z, at k p, k being
2π over the period of 10 mm. g = f(k p)/(k G) with G = √3, the largest |∇f| sampled at 240³
points over a period: 1.732051 on all three (`bounds`). On Schwarz P it is the bound; on the
gyroid and the diamond the sample is not a proof (**unverified** as a bound). No wall the
scaled way made is thinner than asked, which a G too small would allow.

**The three ways**, for T of 1 and 2 mm:

- **scaled**: |g| − T/2;
- **redistanced**: the scaled sheet, each value replaced by the distance to its own
  surface-nets mesh, signed by it;
- **mid-surface**: the distance to the surface-nets mesh of g's zero set, less T/2.

stampino has no node for an implicit function, so each field is written by the spike into a
brodo grid, every region of the box from −6 to 16 mm a leaf, clamped to stampino's default
band of 3 voxels, with the metadata stampino's `evaluate` gives a grid. It is meshed with
stampino's `surface_nets` and offset with stampino's `offset`. The distance to a mesh is the
spike's ring search over binned triangles, Q3's, stampino's own being private.

**The reference** is the same fields at a quarter of the voxel, over −4 to 14 mm, meshed. The
scaled and redistanced sheets' true distance is the distance to the scaled sheet's fine
mesh, signed by the field; the mid-surface sheet's, the distance to g's fine mesh less T/2.
g's mesh at a quarter of the voxel lies within 0.003 (the gyroid and Schwarz P) and 0.004
(the diamond) of its mesh at an eighth, at the voxel centres of the period (`reference`).

**Measured** at the voxels whose centre lies in one period, 0 to 10 mm along each axis:

- **the band**: |value − true distance| at the voxels within the band;
- **the wall**: at the sheet's zero crossings between face neighbours, the distance to g's
  fine mesh, half the wall's thickness there;
- **an offset by r** of −0.5, +1 and +2 voxels, by `offset`: |true distance − r| at the
  result's crossings.

The mid-surface way is measured against the mesh it is built from, finer: its walls are the
mid-surface's tube by construction, and the figures say how closely the coarse grid holds it.

## Results

### The wall

Half the wall's thickness at its crossings, least to most, mm:

| Shape | T | scaled | redistanced | mid-surface |
| :--- | ---: | :--- | :--- | :--- |
| gyroid | 1 | 0.516 to 0.632 | 0.519 to 0.684 | 0.483 to 0.529 |
| gyroid | 2 | 1.135 to 1.404 | 1.145 to 1.454 | 0.991 to 1.029 |
| Schwarz P | 1 | 0.506 to 0.899 | 0.508 to 0.900 | 0.485 to 0.526 |
| Schwarz P | 2 | 1.034 to 2.076 | 1.037 to 2.105 | 0.987 to 1.011 |
| diamond | 1 | 0.522 to 0.654 | 0.526 to 0.708 | 0.463 to 0.543 |
| diamond | 2 | 1.185 to 1.533 | 1.208 to 1.578 | 0.969 to 1.044 |

The scaled sheet's wall is thickest where |∇f| is least. Redistancing changes the zero set
only as far as its mesh lies from the grid's crossings.

### The band

The largest |value − true distance|, in voxels:

| Shape | T | scaled | redistanced | mid-surface |
| :--- | ---: | ---: | ---: | ---: |
| gyroid | 1 | 1.754 | 0.131 | 0.063 |
| gyroid | 2 | 1.382 | 0.137 | 0.063 |
| Schwarz P | 1 | 1.606 | 0.051 | 0.037 |
| Schwarz P | 2 | 1.558 | 0.249 | 0.037 |
| diamond | 1 | 1.700 | 0.161 | 0.105 |
| diamond | 2 | 1.409 | 0.432 | 0.105 |

### Offsets

The largest |true distance − r| at r of −0.5, +1 and +2 voxels; "none" where the result has
no crossing in the period:

| Shape | T | scaled | redistanced | mid-surface |
| :--- | ---: | :--- | :--- | :--- |
| gyroid | 1 | 0.176, 0.566, none | 0.110, 0.111, 0.112 | 0.166, 0.058, 0.051 |
| gyroid | 2 | 0.342, none, none | 0.144, 0.203, 0.049 | 0.039, 0.051, 0.044 |
| Schwarz P | 1 | 0.412, 1.605, 1.550 | 0.061, 0.063, 0.066 | 0.151, 0.026, 0.024 |
| Schwarz P | 2 | 1.031, 0.917, 1.216 | 0.247, 0.142, 0.096 | 0.040, 0.024, 0.020 |
| diamond | 1 | 0.168, 0.859, none | 0.149, 0.160, 0.157 | 0.147, 0.089, 0.115 |
| diamond | 2 | 1.230, none, none | 0.375, 0.184, none | 0.082, 0.115, 0.009 |

Where an offset has no crossing, its sheet's walls, already thicker than T, have met across
the channels; that the period is then all solid is **unverified**, the spike printing only
the count of crossings.

### Cost

The time to make each sheet in the box, the mid-surface's including g's grid and mesh:

| Shape | T | scaled | redistanced | mid-surface |
| :--- | ---: | ---: | ---: | ---: |
| gyroid | 1 | 567.54µs | 1.25s | 687.28ms |
| gyroid | 2 | 538.67µs | 1.05s | 698.66ms |
| Schwarz P | 1 | 554.04µs | 887.83ms | 521.81ms |
| Schwarz P | 2 | 558.12µs | 662.10ms | 530.43ms |
| diamond | 1 | 622.58µs | 1.65s | 898.66ms |
| diamond | 2 | 600.79µs | 741.35ms | 824.86ms |

In the release profile, timed by `scripts/audit/timed.py`: `sheets` took 44.06 s and
172720128 bytes at most, its load 1.84 at the start; `reference` 16.03 s and 287277056 bytes.

## What is not measured

- A sheet cut by a body, max(body, sheet), and where the two surfaces meet.
- A period other than 10 mm, a voxel other than 0.5 mm, or a box larger than one of 22 mm.
- How a mid-surface way is classified into the band before its mesh exists (ADR-0016): the
  spike makes every region a leaf.
- A bound on |∇f| proven for the gyroid and the diamond.
