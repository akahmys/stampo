# A sample's sign and a crossing's face where φ is zero off the boundary

Q29b (ROADMAP.md §3, Q29, its problem I), run 2026-11-27 against stampino at the commit
`OUTPUT.txt` names, its plan approved by the owner in the session and changed twice with
the owner's approval (below). It reads no code from outside the repository; it draws on
Simulation of Simplicity (Edelsbrunner and Mücke), regularized sets (Requicha and Tilove)
and Danskin's theorem on the directional derivative of a minimum. Every figure below is in
`OUTPUT.txt`, one run of:

```bash
sh spikes/q29b-ties/run.sh >> spikes/q29b-ties/OUTPUT.txt 2>&1
```

**Corrected by Q29c** (`spikes/q29c-bounds/REPORT.md`, 2026-11-27): not all of 3lx's
residuals on `m3` are P3's. Of those no residual in f64 explains, 132 lie on a torus exactly,
where stampino's value is off zero by more than a rounding, the torus a revolution of a
curve whose nearest point is searched for; the torus's point named below is one. The
figures below are left as run.

## The question

Which procedure for a sample's sign and a crossing's face and normal, where φ is zero off
the solid's boundary, makes the paths of problem I right on `spikes/q29a-tie-bed`'s
fixtures at any placement, and at what cost?

## The rule for deciding, set before measuring

- On every fixture and placement, the acceptance set of I (the SDF's signs and skins,
  Hermite data's refusals and signs, by M), N, and the signs M_d sets on the boundary (a
  sample on it taken inside when the point moved by 10⁻⁹·h along d is) are none.
- M1's Hermite data takes at most a twentieth more than HEAD's time.
- Every test of stampino's failing under it is named and classed; Q28's digests that
  change are counted; II's paths are reported, not judged.

## How

The bed is Q29a's (`src/main.rs`), each procedure a mode of a patched copy
(`copy.patch`, `crates/stampino/src/q29b.rs` its switch), set by `Q29B`:

- **0**, HEAD.
- **1**, a shape's value exactly zero taken as ±ε, f32's least, by its gradient's slope
  along d = (1, √2, √3)/√6; a value rounding to zero in f32 kept its sign.
- **2**, 1 and a crossing's face taken by its bracket's end whose term's own value changes
  sign across the bracket.
- **x**, 2 and a turn by a multiple of a quarter exact.
- **3**, 1 with Dual's order lexicographic on its value and its slopes along a probe, d
  then (√5, √7, √11) made a unit, so that a min or max of tied terms takes the one-sided
  derivative; `absolute`, `hypotenuse` and `square_root` one-sided at zero; a polygon's
  distance the length of its nearest edge's offset; a crossing decided with the probe the
  edge, outwards, then d, by the term whose own value changes sign across the bracket.
- **3x**, 3 with exact quarter turns.
- **3l**, 3 with the probe turned back into each placed shape's own frame, where its
  gradients are.
- **3lx**, 3l with exact quarter turns.

The program prints each as its number, 0 to 7.

**Changed while it ran, the owner approving**: 3 was added after 1 and 2 failed, Dual's
gradient being zero at a kink inside a shape, so that most exact zeros were left
unresolved (E); 3l and 3lx after 3's residuals on `ring` and `m3` were traced to a shape's
own comparisons taking the probe in the world's frame.

**The references, mended while it ran.** M's side was Q29a's: inside with its six axis
neighbours, outside by the point alone. It took a point on a concave edge for inside and
counted its own rounding as outside; it is now the 27 points of a cube of 10⁻⁶·h about the
point, inside if all are, outside if none, else on the boundary. M_d is parted into the
samples exactly zero or ±ε ("decided"), those within 10⁻⁹·h of zero but not zero ("near
a tie, by rounding"), and, of the decided and of Hermite's, those whose point lies exactly
on one of the fixture's planes ("on a plane exactly").

## What it found

**HEAD, by the mended M.** The SDF's signs are wrong on `stack` (283), `ring` (70), `boss`
(143) and `m3` (16288), its skins on `stack` (472), `ring` (112), `boss` (216) and `m3`
(34696); Hermite data is refused on `flush` (3 runs), `ring` (3) and `m3` (10), its signs
wrong on `stack` (283), `boss` (143) and `m3` (493). `edge` and `flush` have no wrong
sign: Q29a's 25 and 100 there were M's errors, as were 8 of `boss`'s SDF signs and 187 of
`m3`'s.

**1, 2 and x** leave exact zeros unresolved on every fixture, `m3` 2084676 under 1, and
take 100 normals on `stack` wrong; none passes.

**3** makes every count of I, N, M_d and E none on `stack`, `edge`, `flush`, `coplanar`,
`boss` and `row`, at every placement; on `m3` it leaves no wrong sign by M, no skin and no
refusal, its decided M_d 31 in 7 runs; on `ring` decided M_d 14.

**3lx** makes every count none on `ring` too. Of `ring`'s under 3, traced: a copy turned a
rounded quarter takes the corner (−2, 2) back to a point of its block's top edge, not its
corner, which the probe then decides; the probe in the world's frame decided the rest.
What it leaves is on `m3` alone: decided M_d 25 in 4 runs, each on a plane exactly, and
Hermite's M_d 17072 in 10 runs, 153 of them on a plane exactly.

- The decided ones traced lie on the plate's top where a boss meets it, on the boss's
  circle in real numbers: of 9, the radius taken in f64 is 3 to within about 10⁻¹⁵
  (2.9999999999999987, 3.000000000000002). The boss's φ is rounded off zero there, and the
  plate's exact zero decides.
- Hermite's traced lie on a curved face (a torus's point (−31, 0, −6), a cone's), or on a
  plane reached by a rounding, as the plate's bottom at local z −3.0000000000000004 at a
  voxel of two fifths moved alike by 0.5: the point lies off the face by a rounding, and M_d's
  move of 10⁻⁹·h crosses it. That run HEAD refuses.

These are P3's, a face that passes through a sample in real numbers and not in f64; no
perturbation of a sample decides them, and an exact arithmetic of the inputs as stored
gives what f64 gives. By the rule's letter 3lx fails on `m3`.

**3x** leaves 11 normals on `ring` wrong; 3l, `ring` as 3 does.

**Its cost.** M1's Hermite data at 1 takes 12.69 s, 12.51 s and 12.44 s at HEAD and 9.63 s,
9.17 s and 9.20 s under 3lx, each started quiet. It is not the same work: 3lx's data has
17224 crossings, HEAD's 20268.

**The suite under 3lx**: 3 of stampino's tests fail, each by a shortcut of the patch, not
the procedure. `gradients_in_closed_form_are_the_field_s`: a value one bit apart, the
polygon's distance taken by its offset's length in Dual and by the square root in f64;
`sheets_match_the_grid`: a sample ±ε by one path and 0 by the grid's, a path the patch does
not take through `placed`; `a_boolean_or_a_blend_of_a_sheet_crosses_where_its_operands_do`:
a normal 0.00000004110665154388857 rad off, taken at the bracket's outside end, not its
middle.

**Q28's digests**: 18 of 19 lines differ under 3lx, every fixture's Hermite digest; the
named meshes of `m1_volute` (19260 faces, 20164 under 3lx)
and the blend change. A row of 10 boxes has 13500 crossings at HEAD and 15360 under 3lx; a
chain of 200 unions 10800 and 19200. Which is right is **unverified**: nothing checks a
crossing count.

**II**: every count of the offsets, opening, closing, shell and thin walls over the control
placements is the same under each procedure; a shell's sign differs from R's less at the
lattice placements, `m3` 75159 at HEAD and 18783 under 3lx.

## What it decides

By its rule, no procedure. 3lx is the one whose failures are all P3's, on `m3` alone, and
whose cost is no more than HEAD's. The owner set in the session (2026-11-27) that no exact
arithmetic library is taken for P3, and that a test's reference sets no sign within the
inputs' representation of a face; an ADR records the procedure and that bound.

## What it did not measure

The patch's three shortcuts mended; a crossing count's truth; normals where M finds no
plane face; any fixture but the bed's; a placement but the bed's ten; memory; 3lx's cost on
the same work as HEAD's.
