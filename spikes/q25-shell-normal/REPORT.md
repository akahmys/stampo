# A shell's outer normal for an operand found numerically

Q25 (ROADMAP.md §3), run 2026-11-23 against stampino at the commit `OUTPUT.txt` names, its
plan approved by the owner in the session. It reads no code from outside the repository.

## The question

The pairings' Hermite probe found a shell's outer crossings, for a thickening, at the same
fractions as its operand's alone and their normals up to a right angle off (ROADMAP.md §1).
Where the operand is found numerically, a crossing's normal is the whole field's central
differences, of 10⁻³ of the voxel (`hermite.rs`, `differenced`). The whole field of a shell
is `Hollow::wall`: the solid's φ outside it, the mesh's distance d inside, while
`Hollow::dual` takes the solid's term wherever d ≥ −t/2. Read, not measured, before the run:
the differences straddle φ outside and d inside, the mesh lying off the true surface. Why do
the normals lie off, and does a change to the differenced field alone bring them to the
operand's?

## The rule for deciding, set before measuring

- **C0**, the code at HEAD; **C1**, the differenced field alone taking `dual`'s terms: the
  solid's φ where d ≥ −t/2, −d − t below, the crossings' place, by `wall`, unchanged.
- **The failure's measure**: at each outer crossing, one whose fraction equals within
  10⁻¹⁴ the operand's alone on the same edge, the angle between their normals.
- **The cause's measure**: the crossings whose differences, at 10⁻³ of the voxel, reach a
  point where `wall` and `dual`'s terms differ, straddling; the cause holds if the
  crossings off in C0 are those straddling.
- **C1 is put to the owner as the fix** if, on fixtures (a) to (d), every outer crossing
  lies within 5 × 10⁻¹⁰ rad, half the tests' bound; on (e) and (f) every crossing's bits
  are C0's; and every crossing not judged outer, the inner surface's among them, keeps C0's
  bits. Otherwise the figures go to the owner.
- **The reference**, the operand's own normal by the same differences, is the computation
  C1 makes, so its error cancels; its error against the field is `hermite.rs`'s to bound.

## How

`q25-shell-normal` builds each fixture's operand and shell, takes both Hermite data at a
band of 3 and 160 steps, and prints, per fixture, the outer crossings judged, how many lie
past 5 × 10⁻¹⁰ rad and past 0.1 rad, the worst angle, how many straddled, and an FNV-1a
digest of every crossing's bits and of those not judged. The fixtures:

- (a) and (b): the blade of `hermite.rs`, thickened by 0.6, hollowed to 0.2, at voxels of
  0.25 and 0.5;
- (c): the blade thickened by 1.6, hollowed to 0.5, at 0.5;
- (d): `hermite.rs`'s scroll hollowed to 0.3, at 0.5;
- (e): a gyroid's sheet, period 4 and thickness 1 in a box 10 by 10 by 7, hollowed to 0.2,
  at 0.25, an operand valued from a mesh;
- (f): `hermite_shell.rs`'s cylinder, radius 5, 8 high, moved off the lattice, hollowed
  to 1, at 0.25, an operand in closed form.

It is built against HEAD's crates, and, with the feature `instrumented`, against a copy of
the workspace (`git archive HEAD`) patched by `copy.patch`: `Pointwise::phi_terms`, the
differences' field when `Q25_TERMS` is set, and the straddling crossings recorded for the
program to read. With `Q25_TERMS` unset the copy is C0, its digests HEAD's.

```bash
cd spikes/q25-shell-normal && cargo build && cd ../..
python3 scripts/audit/timed.py --wait spikes/q25-shell-normal/target/debug/q25-shell-normal
# then in a copy: git archive HEAD | tar -x -C <copy>; cd <copy>; patch -p1 < copy.patch;
# cp -R spikes/q25-shell-normal there, cargo build --features instrumented, run it with
# Q25_TERMS unset and set
```

## Findings

- **C0, HEAD**: every fixture of an operand found numerically has outer normals far off:
  931 of 953 judged past 5 × 10⁻¹⁰ rad on (a), the worst `9.050802048910385e-1` rad; 181
  of 181 on (b); 410 of 420 on (c); 2958 of 2958 on (d), the worst
  `9.361181027750002e-1` rad. (e) and (f) have none.
- **The cause holds where the mesh is fine enough**: on (a) every one of the 931 off
  straddles, on (c) all 410, on (d) 2950 of 2958; on (b) 127 of 181. The copy with
  `Q25_TERMS` unset gives HEAD's digests on every fixture.
- **C1 brings the straddling ones to the operand's, bit for bit**: (a) and (c) have no
  crossing past 5 × 10⁻¹⁰ rad, the worst `0e0`. Left off are those that did not straddle: 54
  on (b), the worst `7.051385674512605e-1` rad, and 8 on (d), the worst
  `1.9903254388467642e-1` rad.
- **Nothing else changes**: (e) and (f) keep C0's digests, and on every fixture the
  crossings not judged outer, the inner surface's among them, keep C0's digest.
- **By the rule, C1 is not chosen**: (b) and (d) keep crossings off. Their cause is not
  measured; the copy records only straddling.
- **Time**, each run of the six fixtures through `timed.py`: 11.57 s for HEAD's build,
  12.13 s and 11.68 s for the copy's with `Q25_TERMS` unset and set, the loads at their
  starts in `OUTPUT.txt`.

## Not measured

- Why (b)'s 54 and (d)'s 8 outer crossings, none straddling, lie off. Unmeasured
  hypothesis: the decider at the crossing is the inner surface, the mesh lying farther than
  t/2 from the true surface where the wall is about a voxel thick, (b)'s 0.6 at a voxel of
  0.5.
- The second step of 10⁻² of the voxel, taken where the first gives no normal.
- Shells of operands found numerically under a pattern, a transform or a blend, and of a
  thickening whose law varies.
