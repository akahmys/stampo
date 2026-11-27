# ADR-0044's open parts: P3 found by a reference, a quarter turn known, the cost, the crossings

Q29c (ROADMAP.md §3, Q29; ADR-0044's consequences), run 2026-11-27 against stampino at the
commit `OUTPUT.txt` names, its plan approved by the owner in the session and changed once
with the owner's approval (below). It reads no code from outside the repository. Every
figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q29c-bounds/run.sh >> spikes/q29c-bounds/OUTPUT.txt 2>&1
```

## The question

ADR-0044 left four parts open: (a) how a test's reference finds P3's points; (b) whether a
quarter turn is known by a tolerance or as the f64 nearest one; (c) 3lx's cost on the same
work as `HEAD`'s; (d) which crossing count is right where Q29b's two differed.

## The rule for deciding, set before measuring

- **(a)**: each sample whose sign M_d does not take is classed by its residual, the least
  nonzero value of one of the fixture's faces' functions at it, in f64, in units of its
  coordinates' rounding (f64's epsilon times the largest of 1 and their magnitudes). k is
  the least power of two at least twice the largest residual of 3lx's samples. It is set
  only if (1) every sample of 3lx's is explained, a face's residual in (0, k], and (2) every
  fixture on which `HEAD`'s signs disagree with M_d keeps a disagreement not so explained.
- **(b)**: B, a turn exact when its angle is the f64 nearest a quarter's multiple, is taken
  if it gives what A, Q29b's tolerance of 10⁻¹², gives on the bed and Q28's digests, and
  leaves an angle written short unrounded.
- **(c)**: with M1 moved off the lattice and its crossings the same in count, 3lx takes at
  most a twentieth more than `HEAD`.
- **(d)**: of two counts, the one whose signs M_d finds none wrong.

**Changed before measuring, the owner approving**: (a)'s explanation was a residual within
k; a sample exactly on a face, an exact tie that M_d decides, would have been taken out
too, so it is a residual in (0, k], zero not counted. (d)'s two fixtures' boxes touch
nowhere; their counts differed where faces met samples, so "right" is M_d's convention's.

## How

Q29b's bed (`src/main.rs`) with Q28's row of 10 boxes at 0.25 and chain of 200 unions at
0.5 added, under `HEAD` (0), 3lx (7) and 3lx with B (3lb, 8), a mode of the patched copy
(`copy.patch`, Q29b's with `stampino::q29b::sin_cos` public and B's rule). Each fixture's
faces' functions are its planes and, for `boss` and `m3`, its curved faces as M writes
them. 3lx's samples left unexplained are traced on `m3`, and each face near one is taken
again in exact rational arithmetic of its coordinates as stored. M1 (`src/m1.rs`) is moved
off the lattice by Q29a's overlap series' fractions, its crossings counted and digested,
timed.

## What it found

**(a) No k.** Of 3lx's samples whose sign M_d does not take, all on `m3`, 4494 of the SDF's
and 17000 of Hermite's have a residual within 1 unit, P3's by the rule; 78 of the SDF's and
72 of Hermite's have none, so (1) fails. `HEAD`'s keep unexplained disagreements on every
fixture they are on (`stack` 927, `row10` 7210, `chain200` 7400, `m3` 129936 SDF signs
among them), so (2) holds. The 150 traced:

- **132 lie on a torus exactly**, its tube's distance less 4 zero in exact arithmetic,
  where stampino's value is `-1.8237126e-10` to `-3.8626788e-10` (the SDF's 66 of them),
  past any rounding and of the order of M_d's move: the torus is a revolution of a curve
  (`m3_bracket.json` node 9) whose nearest point a search finds to a tolerance. That the
  search's tolerance is the cause is **unverified**.
- **16 lie off a cone in exact arithmetic**, at a decimal height such as 7.8, 6.2 or 9.4,
  where M's f64 rounds the residual to zero: P3, which a residual in f64 does not see.
- **2 lie on a cone's base circle on the plate's top in exact arithmetic**, (0, 18, 3) with
  a value `-1e-45`, ε, and (3, −15, 3) with `-4.440892e-16`. Whether the first is 3lx's
  choice at a tie or a rounding kept as ε is **unverified**.

**(b) B.** The bed's output under 3lx and 3lb differs on no line but the turns', and Q28's
digests on 0 of 19. Both take π/2's f64, a pattern's third of four and 11π/2's nearest f64
exactly; B leaves 11·(π/2)'s rounding and 1.5707963267949 as their sine and cosine.

**(c) Over the bound.** M1 moved has 16726 crossings under both. `HEAD` takes 9.42 s, 9.06 s
and 9.05 s, 3lx 10.05 s, 9.75 s and 9.61 s, each started quiet, each round more than a
twentieth slower. Their digests differ (`f8ea127e198c2bd7`, `31f60c139c5f4cca`); where, is
**unverified**.

**(d) 3lx's.** `row10` has 13500 crossings at `HEAD`, which disagrees with M_d at 7210
samples, each on a plane exactly; 15360 under 3lx, none. `chain200` 10800 at `HEAD`, 7400;
19200, none.

## What it decides

By its rule, (b) B and (d) 3lx's counts. (a) sets no k: a residual in f64 neither finds P3
where M's own rounding hides it nor tells a face found by a search from a sample's sign.
(c) fails. Both go to the owner. Q29b took a torus's point for P3 (its REPORT, "Hermite's
traced"); it is the first class above.

## What it did not measure

A reference in exact arithmetic of the stored inputs; the torus's error's cause; where 3lx's
time goes and where its digest differs; any fixture but the bed's and Q28's two; memory.
