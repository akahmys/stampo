# One mechanism for polygon and curve profiles

Q47 (ROADMAP.md §3), measured before the whole review's R3 (`docs/review/rework.md`)
against stampo at `cda42d3`, its plan approved by the owner in the session. Every figure
below is in `OUTPUT.txt`. Run it again:

```bash
sh spikes/r3-profile/run.sh >> spikes/r3-profile/OUTPUT.txt 2>&1
```

The input boundary's probe, last in it, was run by a script of its own, `probe.sh`, its
commands the same.

`OUTPUT-1.txt` is the first run, its timed commands refused on a machine not quiet and run
after it one by one. It led to the way "D by type" below, and to each time being taken for
10 s in place of 2, one of its rows having differed from itself by 1.065. All was then run
again.

## The questions

1. Can one mechanism evaluate a profile given as a polygon and as a closed curve, keeping the
   polygon's speed and bits?
2. Is a revolution's profile that meets the axis along two runs, or at a lone point, taken or
   refused, and where?
3. Can a curve that crosses itself be refused when it is added to the graph?

## The ways compared

`stampo.patch` puts them in `crates/stampo/src/section.rs`, chosen by `R3`:

| | |
| :--- | :--- |
| A | today's two evaluations, chosen between at each caller |
| B | by span: a straight span in closed form, any other by search, a polygon being all straight; the side by the nearest point's pseudo-normal |
| C | one type in front, today's two evaluations behind it |
| D | a polygon as today, its side by even-odd; a curve by B's spans |
| D by type | D, a polygon extruded or turned told from a curve once for the shape, by its type, where C and D tell it at each point |

**D was added after the first trials were seen, and D by type after the first run's times**;
neither is part of the rule below.

## The rules, set before measuring

**The mechanism** is B when all hold, else C; and A, with only the checks made one, when C
fails 1 or 2:

1. every shape of a polygon has `HEAD`'s bits, its SDF and its Hermite data;
2. a polygon's time is at most a tenth over `HEAD`'s, at 4, 64, 1024 and 99990 vertices;
3. so is a curve's;
4. a curve's error against closed forms is no larger than `HEAD`'s, with no sign wrong.

Times are read only when a way against itself agrees within 5 %.

**The axis**, two runs and a lone point apart: SDF and B-rep right, both forms are taken; the
SDF alone right, the owner chooses between refusing it in the graph and an SDF-only form; the
SDF wrong, the graph refuses both forms.

**The crossing**: the check moves to the graph if adding 99990 spans takes at most 1 s more.

## What they chose

**The mechanism: A, with only the checks made one.** B fails 1 and 2, C fails 2:

| | A | B | C | D | D by type |
| :--- | :--- | :--- | :--- | :--- | :--- |
| 1. polygons' bits kept | - | no | yes | yes | yes |
| 2. a polygon's time, at most | 1.000 | 1.218 | 1.171 | 1.168 | 1.020 |
| 3. a curve's time, at most | 1.000 | 0.980 | 1.054 | 0.975 | 0.978 |
| 4. a curve's error and signs | - | no worse | the same | no worse | no worse |

D by type meets all four. It was made knowing what C and D had failed by, so that is a finding
for the owner to weigh, not the rule's choice.

**The axis**: two runs and a lone point both fall to the owner, the SDF alone being right.

The owner took D by type all the same, and a profile of two runs by its SDF alone, a lone
point refused (2026-12-27, ADR-0012).

**The crossing**: the check can move to the graph, 0.6850 s at most for 99965 spans.

## Findings

**Bits.** 14 polygons (7 shapes, either way round) and 15 curves, each in 8 uses. The
comparison sees a fault: B with 1e-9 added differed in every one, and today's against itself
in none.

| Use | B, polygons differing | C and both D, polygons differing | B, curves differing | C, curves differing |
| :--- | :--- | :--- | :--- | :--- |
| extruded | 4 | 0 | 8 | 0 |
| turned | 1 | 0 | 15 | 14 |
| scroll | 0 | 0 | 9 | 0 |
| swept | 0 | 0 | 1 | 0 |
| loft | 0 | 0 | 5 | 0 |
| cut | 4 | 0 | 8 | 0 |
| hollowed | 10 | 0 | 8 | 0 |
| in a pattern | 0 | 0 | 4 | 0 |

D's curves differ where B's do. B changes real parts: M1's impeller at a voxel of 1 has 266
crossings and 5648 of the shape's values changed, M3's bracket 215 crossings and 72 names. The
volute and M4's housing keep every bit. C and D keep the impeller's; of the bracket, C changes
52 crossings by nothing but the sign of a zero, D 119, shifted by up to 4.516e-4.

**Accuracy.** No way has a sign wrong. Against the exact distance, on some 21000 points a
shape:

| Shape | A and C | B and both D |
| :--- | :--- | :--- |
| polyline of 4 | 9.668e-11 | 0.000e0 |
| polyline of a star | 7.665e-11 | 0.000e0 |
| polyline of 17 degrees | 2.061e-10 | 0.000e0 |
| circle | 2.414e-14 | 2.414e-14 |
| stadium | 2.220e-15 | 2.220e-15 |
| cubic | 9.432e-11 | 9.432e-11 |
| weighted cubic | 8.358e-11 | 8.358e-11 |

Knots starting as far as 6e5 change nothing, 2.718e-8 at most in every way; from 1e9 the most
is 5.960e-7, with no sign wrong.

**The axis.** With the checks lifted, the SDF of two runs (a cylinder about a cylindrical
room, and a ball about a bubble) is within 2.965e-8 of the closed form, and of a lone point within
2.974e-8, no sign wrong, in every way and both forms. arris refuses each B-rep: two runs
because the solid's shells are not connected face to face, a lone point because its shells
touch or its genus is not whole. A run and a lone point together are refused as a profile that
crosses itself, in both forms. With no B-rep made, neither OpenCASCADE nor an exact volume had
anything to check.

**Two defects of `HEAD`**, found on the way:

- *A curve profile's sensitivity past a convex corner is wrong.* It takes the corner's
  pseudo-normal where the gradient is along the point less its foot. Past a square's corner,
  exactly -0.411152, a polygon gives -0.411152 and a polyline -0.707107. Against central
  differences, polylines are wrong at 853 of 2799 points extruded, 750 of 2800 turned, 1389 of
  2800 in a scroll, 2010 of 2800 swept, 1878 of 2794 lofted and 847 of 2799 cut, by up to
  1.960e0; polygons at none. B and both D are wrong at none but the loft's 1878. Curves with bent
  spans are wrong near their corners in every way, at 4 to 90 of some 1600. ADR-0055 records
  this case as not measured.
- *Whole-number profiles can be refused Hermite data* (`NoNormal`, a crossing exactly on an
  edge). Of 200 random triangles and quadrilaterals with whole vertices, at a voxel of 0.5:

| | A | B | C | both D |
| :--- | :--- | :--- | :--- | :--- |
| polygons extruded | 18 | 17 | 18 | 18 |
| polylines extruded | 117 | 32 | 117 | 32 |
| polygons turned | 66 | 74 | 66 | 66 |
| polylines turned | 172 | 93 | 172 | 93 |

  ADR-0043 says of `NoNormal` that no known input reaches it.

**Time**, as a part of today's. Today's against itself was within 1.025 in every row.

| | B | C | D | D by type |
| :--- | :--- | :--- | :--- | :--- |
| a point, a polygon of 4 | 1.218 | 1.160 | 1.163 | 0.990 |
| extruded, a polygon of 4 | 1.080 | 1.102 | 1.107 | 1.020 |
| turned, a polygon of 4 | 1.196 | 1.171 | 1.168 | 1.017 |
| turned, a polygon of 64 | 1.156 | 1.040 | 1.040 | 1.002 |
| turned, a polygon of 1024 | 1.107 | 1.005 | 1.004 | 1.001 |
| turned, a polygon of 99990 | 1.141 | 1.002 | 0.998 | 1.003 |
| extruded, a polyline of 64 | 0.054 | 0.924 | 0.054 | 0.054 |
| turned, a polyline of 64 | 0.013 | 0.985 | 0.013 | 0.014 |
| turned, a cubic of 4 spans | 0.961 | 1.000 | 0.964 | 0.966 |
| turned, a cubic of 64 spans | 0.362 | 0.996 | 0.358 | 0.353 |

What C and D lose on small polygons is telling the forms apart at each point, 0.0086 us
against 0.0074 us for a polygon of 4; told once for the shape, it is gone. A curve's gain on bent spans is from leaving
out those whose control points' box is farther than the best found: without it B takes 1.119
of today's on the turned cubic of 64.

**The check of a crossing**: 0.2436 s for 99989 spans of degree 1, 0.2423 s for 99987 of
degree 3, 0.6850 s for 99965 of degree 25; a polygon of 99990's whole check takes 0.0092 s.

**The input boundary's probe**: all 41 cases passed in every way, each with today's result.

**The runs**, each beginning with a load under 2.5:

| Command | Time | Memory |
| :--- | :--- | :--- |
| `crossing` | 1.33 s | 339263488 B |
| `cost point` | 39.40 s | 12419072 B |
| `cost curve` | 79.24 s | 6438912 B |
| `cost solid 4` | 123.11 s | 19890176 B |
| `cost solid 64` | 393.25 s | 22265856 B |
| `cost solid 1024` | 27.08 s | 12713984 B |
| `cost solid 99990` | 87.03 s | 298418176 B |

## Not measured

- The error of the Hermite data's normals on curves, beyond their difference from today's.
- Curves of a degree over 3 in their accuracy; degree 25 is measured for its check alone.
- A cure for either defect in A or C, and what it costs.
- A profile meeting the axis along three runs or more, or at two lone points.
- Dual Contouring's mesh of a solid touching itself at a lone point.
