# The nearest point along a path on a map or a ruled surface, none missed

Q51: how are the searches along a path on a map or a ruled surface kept from missing? Measured
against stampo at `ed5e919`, the plan and its rule approved by the owner before measuring. Every
figure below is in `OUTPUT.txt`. Run it again:

```bash
sh spikes/q51-along/run.sh >> spikes/q51-along/OUTPUT.txt 2>&1
```

`OUTPUT-1.txt` is the first whole run. It compared faces by their groups' numbers, which shift
when a face is added, and so called 5031 of M1's crossings renamed. The program now compares
names, and asks why a sweep's voxels are unlike as well as a blade's. The rule, the shapes, the
reference and the ways are as they were, and every figure of accuracy at points is the same.

## The ways compared

`stampo.patch` puts them in the product's code, chosen by a mode.

| | |
| :--- | :--- |
| A | today: 16 samples a span, then a golden section about each low one |
| B | a lower bound of the distance over each piece of the parameter; a piece that cannot hold a nearer point is left out, the others halved |
| C | A with 512 samples a span, for comparison only |

**How B misses none.** The squared distance to the ruling at t, φ(t), is the least over s of
the squared distance to the point (s, t). From a bound on the paths' speed, √φ over a piece h
wide is at least half of √φ(a) + √φ(b) − speed·h. From a bound on the speed and the second
derivative together, φ is at least the chord of φ(a) and φ(b) less a parabola. The bounds come
from control points: a path in space by its Bernstein rows, a path on a map by the curve's in
the plane, the map keeping angles, so that the speed is the radius times the plane's. Where a
meridian turns a corner the bend has no bound, and the speed's alone is used. One path is the
same with no s.

**Its tolerance.** A piece is left out when it cannot better the best found by more than 1e-10 of
the size, so B's own error is up to that, not rounding's.

**Its limit.** The pieces halved for one point are counted, and past 8 388 608 the search is an
error, not an approximation.

**The reference** (`src/reference.rs`) is written apart, by the speed's bound alone. It gives the
distance it found and one under which there is none, the two within 1e-6 of the size. So it
rules out any miss past 1e-6; a smaller one is seen only where the reference found the nearer
point. About cones, whose distance is known, it and all three ways are within 8.9e-16 at 480
points. At 413 of the 22 176 points below it was stopped at 400 000 pieces, its gap still open;
the plan judges by none of them. They stay in the counts, where they can only add misses.

## The rule, set before measuring

B is chosen when all hold:

1. at no point is its distance more than 1e-9 of the size past the one the reference found, nor
   under the reference's least;
2. the bounds are bounds: no speed or bend sampled along the paths is past them;
3. where A is right, B is within 1e-9 of it;
4. it takes at most 1.1 times A's time on M1's to M4's parts and 1.5 on single shapes;
5. the halving is limited, an error past a set number that is ten times the most measured.

If 4 alone fails the owner decides by the times; if 1, 2 or 5 fails B is not taken. C is never
chosen by the rule.

## What it chose

| | |
| :--- | :--- |
| 1. none missed | **not met as written**: 6 of 22 176 points past 1e-9, the worst 2.0e-8; none under the least |
| 2. bounds | met: none past, at 6 507 792 points |
| 3. where A is right | **not met as written**: 5 points |
| 4. time | met: 1.003 at most on the parts, 0.872 on single shapes |
| 5. a limit | met: 474 155 pieces the most, under a tenth of 8 388 608; but see below |

**So the rule does not take B**, and the owner decides. All 6 points, and so the 5, are of one
kind, `cusped`, whose meridian all but stands still at its start: see "The map's inverse".

**The limit was raised after trials.** It was 4 194 304, and one point needed 3 579 943 pieces, about
a path of 300 points given no more cells than a short one. The cells were then let grow with the
spans, 16 a span and 256, and the limit doubled. Both settings are fitted to these shapes, and
unconfirmed on others. The trials' output was not kept.

## Findings

**Misses.** Degrees 1, 2, 3, 5, 8, 12 and 25, weights even and spread to 10, 100 and 1000 either
way, 19 kinds (13 of ruled surface, 6 of them again as one path), asked about them, on them,
just off, far, at knots, on arcs' axes, between two nearest points and at corners:

| 22 176 points | past 1e-9 | past 1e-5 | refused | the worst, over the size |
| :--- | ---: | ---: | ---: | ---: |
| A | 782 | 214 | 0 | 5.8e-1 |
| B | 6 | 0 | 0 | 2.0e-8 |
| C | 674 | 43 | 0 | 3.0e-1 |

More samples do not end the misses. A misses on cubics of even weights too, at 2 of 810 points,
by up to 5.6e-6.

**The map's inverse, a defect of its own.** Today's `Meridional::parameter`, the meridian's
parameter at a length m′ along the map, is off by up to 3.1e-6 of that length in the first
twentieth of a `cusped` meridian, and by 2.5e-15 at most on the five other kinds. The path is then
drawn off its place there, by A as by B. With the map cut 16 times as fine the error is
3.2e-15, and on 3136 points of that kind B's misses go from 3, the worst 1.7e-7, to none, the
worst 4.5e-13. The 6 points of the table were not themselves asked again so.

**Whole solids**, 22 blades, sweeps and lofts at a voxel of 1/2, against 1024 samples a span:

| | values past 1e-5, of 552 448 | signs | crossings in one alone |
| :--- | ---: | ---: | ---: |
| A | 621 | 92 | 252 |
| B | 77 | 0 | 0 |

B's 77 are not misses. At 8 on a closed blade and 13 on one past its map's end the two searches
found different points as near, B's nearer by up to 4.4e-9 or farther by 8.9e-16. At 56 on a
cornered sweep they found the same point within 1.6e-11, B's the nearer, on either side of the
path's corner, where the section turns. The 45 crossings turned past 1e-3 are on those shapes
and two cornered blades: at 2 another point, at the others the same within 2.9e-10.

**B names a blade's ends.** Asked past a blade's end, A gives the end's own parameter at 0 of 360
points, 3.7e-11 off at most; B at 360. A crossing on an end face is named by that parameter, so
today some are named the side: B names 46 and 45 crossings of the two plain blades `edge t0` or
`edge t1` where A names `side +` or `side −`. On M1's impeller 128 of 17 224 differ, `edge t0` or
`edge t1` by B at each. This mends a defect and changes an output. B-reps are unchanged: their
faces' names and STEP files are alike by A and B on both plain blades and the impeller.

**M1's one crossing** that took another face's name (`spikes/r7-nearest`) is still there: against
512 samples a span A has 1 name unlike, `side +` for `edge 2`, and B has 2 there, `edge t1` for
`edge 2`. No value differs past 1e-5 by either, so it is not shown to be a miss. Which face it
should take is unmeasured.

**On plain blades, a plain sweep and loft, and M1's impeller** B's values are the dense search's
within 2.4e-7, no crossing gained or lost.

**Each part of B taken out alone**, a search past 100 000 pieces given up, 7392 points:

| | past 1e-9 | given up |
| :--- | ---: | ---: |
| whole | 1 | 30 |
| without the speed's bound | 1 | 1413 |
| without the bend's bound | 0 | 2117 |
| without the corners | 1 | 30 |
| without the slope's zero at the end | 1 | 30 |
| by the paths' own parameter | 1 | 43 |

Both bounds are needed. No fixture showed a miss without the corners, but the bend's bound is
then false where a meridian turns, so they stay for the proof. The slope's zero earned nothing
here, and the parameter's own pace little.

**Work.** The median point halves 17 pieces, one in a hundred 39 852 or more, the most 474 155: a
point on the axis of an arc, all of it as near, on a path past its map's end.

**The workspace's tests**, run on the copy by B, pass but `a_search_given_too_few_steps_says_so`,
which expects a refusal B has no need of. Among them are the sensitivities of a blade, a sweep
and a loft on maps.

## Time

SDF and Hermite data together, the best of 5 or 3, B's over A's; A measured twice to show the
noise. Shapes at a voxel of 1/2, parts at 1:

| | A | A again | B |
| :--- | ---: | ---: | ---: |
| blade, plain, in space | 0.138 s | 1.001 | 0.392 |
| blade, plain, on a map | 0.193 s | 1.009 | 0.750 |
| sweep, plain, on a map | 0.041 s | 0.967 | 0.872 |
| loft, plain, on a map | 0.046 s | 1.002 | 0.820 |
| blade, cornered, degree 3 | 2.200 s | 1.038 | 0.134 |
| blade, hub, degree 3 | 0.734 s | 0.988 | 0.163 |
| blade, straight, degree 25 | 3.655 s | 1.007 | 0.313 |
| blade, past, degree 3 | 2.254 s | 0.993 | 0.194 |
| M1's impeller | 9.420 s | 0.989 | 0.403 |
| M1's volute | 0.109 s | 1.008 | 1.003 |
| M3's bracket | 0.033 s | 1.009 | 0.993 |
| M4's housing | 0.114 s | 0.997 | 1.000 |

The volute, the bracket and the housing are timed to show no loss. Between paths of 300 points,
2000 nearest points take A 2.41 s and B 0.01 s; of 3000 points, A 24.30 s and B 0.03 s. The
largest resident memory was 23 101 440 bytes. The loads at each start are in `OUTPUT.txt`, under
`timed.py`'s limits.

## What it did not measure

- Misses between 1e-9 and 1e-6 of the size that the reference did not find either.
- The rounding of the bounds, worked out in f64: a slack allows for it, not proved.
- The bend by itself: it was sampled by differences, the most read 1.001897 of its bound and
  taken for their error, 2e-3 being allowed; 61 567 samples were too near rounding to read.
- The time of a solid with many voxels on an arc's axis, where a point costs the most.
- `scripts/audit/boundary.py`'s cases: none reaches this search, its sweeps being along paths in
  space. The paths of 300 and 3000 points stand in for them.
- The volume of M1's impeller by B, which takes minutes; its STEP file's bytes were compared.
- Sensitivities, apart from the workspace's own tests of them.
