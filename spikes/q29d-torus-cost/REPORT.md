# A torus's error, 3lx's cost, and two samples on an edge

Q29d (ROADMAP.md §3, Q29; Q29c's open parts), run 2026-11-28 against stampino at the commit
`OUTPUT.txt` names, its plan approved by the owner in the session and changed once before
its last run (below). It reads no code from outside the repository. Every figure below is
in `OUTPUT.txt`, one run of:

```bash
sh spikes/q29d-torus-cost/run.sh >> spikes/q29d-torus-cost/OUTPUT.txt 2>&1
```

## The question

Q29c left three things to measure before ADR-0044 is rewritten: (A) why stampino's value on
`m3`'s torus is off zero past a rounding, and by how much at most; (B) where 3lx's time and
its digest differ from `HEAD`'s on M1 moved off the lattice; (C) whether Q29c's two samples
on a boss's base circle lie on it exactly.

## The rule for deciding, set before measuring

- **(A)**: the reference is the exact distance from M3's curve as stored (`m3_bracket.json`
  node 9, its control points and weights as f64), at two precisions, their difference its
  own error. φ is taken under procedures 0 and 3lx with three searches of
  the curve's nearest point: `head`, `HEAD`'s; `t12`, its tolerance 10⁻¹²; `s`, narrowed by
  the squared distance's slope as a ruled surface's search is. At points exactly on the
  curve, at knots and at Q29c's 132 samples, and at points 10⁻ᵏ off it, k from 1 to 12, on
  the revolved, extruded and scrolled curve. (1) Under `t12` the largest error on the curve
  is at most a fiftieth of `head`'s. (2) Under `s` it is within 8 ulps of 10, 1.4e-14.
  (3) Under 3lx with `s`, Q29c's bed on `m3` has no sample on a torus among those M_d's sign
  is not taken at, and no other count changes. (4) `s` costs at most a twentieth more than
  `head` on the same work, Hermite data of the three curve fixtures. The bound is the
  largest error under `head`.
- **(B)**: a whole run's profile of each (macOS `sample`); the two sizes' 3lx-to-`HEAD`
  time ratios differ by at most two hundredths; the crossings set against each other one by one, the
  procedure adding one item at a time (0, 1, 2, 3, 3l, 3lx).
- **(C)**: the two samples' local points and the faces' functions there, in exact rational
  arithmetic of the coordinates as stored.

**Changed before the last run**: (B)'s smaller size was a coarser voxel than 1, whose
voxels the first run found about four times fewer, not ten. The sizes are 1 and 0.33, whose
voxels are 176640 and 1949184. The owner confirmed the change (2026-11-28). The reference was first a Python
script, Decimal at 40 and 60 digits; CODING.md L4 keeps a script out of a spike, so it is
`src/reference.rs`, binary fixed point of 266 and 400 bits, the owner choosing (2026-11-28).
On the same inputs it printed what the script printed, line for line, but the reference's
own error and one band: two normals apart by a zero's sign alone, which the script counted
as 2 to 15 ulps, are their own band.

## How

Q29c's patched copy (`copy.patch`, Q29c's with `stampino::q29b::search_mode`, which
`curve.rs`'s `nearest` and `outward_off_axis` read, and `stampino::q29b::phi_at`).
`src/main.rs` takes φ at given points and times Hermite data; `src/m1.rs` is Q29c's M1 moved
off the lattice, each crossing printed. `src/reference.rs` evaluates the curve's four
rational quadratic spans in binary fixed point (`num-bigint`), finds the nearest point by 32
samples a span, bisection and Newton's method held within the bracket, rebuilds each of
Q29c's traced samples from its fixture's move and classes it in exact rationals
(`num-rational`), and sets crossings and profiles side by side.

## What it found

**(A) The search's tolerance; no rule but (1) holds.** The reference's own error is at most
6.525e-69; the stored curve lies within 2.346e-17 of the circle.

- Under `head`, φ's error on the curve is at most 3.863e-10, at knots and on Q29c's 132
  samples, under both procedures. Off it, it is at most 3.304e-15 for k up to 5 and grows
  with k from 6, 2.381e-14, to 12, 2.127e-10: the search stops at its tolerance, and the
  nearer the point the larger the distance's error relative to it.
- **(1) holds**: under `t12`, at most 5.082e-12 on the curve and 6.106e-13 off it.
- **(2) fails**: under `s`, 3.863e-10 on the curve, at knots, and at most 3.304e-15 off it.
  Why `s` leaves the knots' error is **unverified**; by reading the code, the minimum lies at
  a bracket's end, where the slope does not narrow the search.
- **(3) fails**: of the samples M_d's sign is not taken at, those on a torus exactly are 132
  under `head`, 72 under `s` and 84 under `t12`; the 18 others stay under each. `s` changes
  10 of the bed's 161 `m3` lines, crossings among them (168794 under `head`, 168770 under
  `s`, at 0.25 on the lattice). Why 84 remain under `t12`, its error a fiftieth of `head`'s or less,
  is **unverified**.
- **(4) fails**: rev, ext and scroll have 365636, 48452 and 192598 crossings under both, their
  digests differing. `head` takes 38.37 s, 39.39 s and 38.72 s, `s` 40.77 s, 41.87 s and
  40.91 s; in user time 270.08 s, 271.73 s and 271.01 s against 302.92 s, 306.31 s and
  305.40 s. Every round is more than a twentieth slower, in real time and in user time.

The bound under `head` is 3.863e-10 over every point measured.

**(C) Both inside; Q29c's classes corrected.** Neither sample lies on the edge exactly: each
local point printed was the f64 nearest the moved sample's, not it. (0.15, 18.15, 3.15) at
0.3 has a local point exactly inside the cone by 8.555656e-15 and below the plate's top by
8.326673e-17; φ is −0 under 0 and −ε under 3lx. (3.3, −14.7, 3.3) at 0.6 is inside by
1.124101e-15 and below by 1.665335e-16; φ is −4.440892e-16 under both. Of Q29c's 18 samples
not on a torus, 10 have a rounded local point, and none lies on a face in exact arithmetic.
stampino's sign is right at 13 and wrong at 5; M_d's right at 5 and wrong at 13. Q29c's 16
"off a cone, P3" and 2 "on an edge exactly" are one class: within rounding of a face, not
on it, where f64 decides the sign and M_d's move, 10⁻⁹·h, crosses the face.

**(B) Lexicographic order alone changes the digest; 3lx's time grows as `HEAD`'s.**

- At both sizes, procedures 1 and 2 change no crossing. 3 changes normals alone: at 1, 3000
  of 16726, 2543 by under 1e-06 degrees and 457 under 1e-05; at 0.33, 25235 of 158004,
  22733 and 2502. Fractions and groups are the same at every crossing; 3l and 3lx change
  nothing more.
- Profile at 1: `HEAD` 79145 samples at the top of the stack, 3lx 85550. 3lx adds
  `Meridional::point`, 3504, and `EvalError`'s drop, 1938, a value built and dropped where
  `HEAD` builds none; `curve::blended`, `Meridional::parameter` and `sincos` are the largest
  under both. Whether `Meridional::point`'s frames are new work or inlined in `HEAD`'s
  build is **unverified**.
- Time: at 1, `HEAD` 9.17 s, 9.18 s and 9.05 s, 3lx 9.84 s, 9.70 s and 9.73 s; at 0.33,
  `HEAD` 83.65 s, 82.70 s and 88.67 s, 3lx 89.79 s, 88.56 s and 88.80 s; in user time at
  0.33, `HEAD` 808.99 s, 806.98 s and 804.03 s, 3lx 863.34 s, 865.88 s and 865.30 s;
  instructions retired, round one, 627084670490 against 737481141857 at 1 and
  5943075800348 against 6991749847007 at 0.33. In rounds one and two, and in user time in
  every round, the two sizes' ratios differ by less than two hundredths. In round three
  `HEAD` at 0.33 took 88.67 s of real time on 804.03 s of user time, no more work than its
  other rounds, so something other than its work slowed it, and that round's real-time
  ratios differ by more; the rule holds on the rest, as the owner
  confirmed (2026-11-28). 3lx's cost is a fixed share, not one growing with the voxels. It is more than a
  twentieth, as Q29c found.

**Time, memory, load.** M1 at 0.33 takes at most 69074944 bytes resident, the curve
fixtures at 0.05 at most 748027904; each timed run started at a quiet load, as `timed.py`
waits for.

## What it decides

By its rules: the torus's error is the curve search's tolerance (rule 1), bounded by
3.863e-10 at `HEAD`; neither a narrowed search (`s`) nor a finer tolerance (`t12`) leaves
the bed without torus samples, and `s` costs more than a twentieth. 3lx's cost is a fixed
share, its digest's difference f32 rounding of normals by the lexicographic order alone.
Whether to change the search, or have a test's reference leave a sample within the bound
unjudged, and whether 3lx's cost is accepted, went to the owner, with P3 now a sample within
rounding of a face rather than one on it. The owner decided (2026-11-28): the search kept,
a test's reference leaving such a sample unjudged, 3lx's cost accepted, P3 so defined
(ADR-0044).

## What it did not measure

Why `s` keeps the knots' error and why 84 torus samples remain under `t12`; where 3lx's
added frames come from; a curve other than M3's, or a scroll whose law varies; memory of a
mode against another.
