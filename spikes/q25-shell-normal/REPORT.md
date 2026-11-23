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
past 5 × 10⁻¹⁰ rad and past 0.1 rad, the worst angle, and of those past it how many
straddled, how many the inner surface decided, how many took the second step of 10⁻² of
the voxel and how many none of these, and an FNV-1a digest of every crossing's bits and of
those not judged. The fixtures:

- (a) and (b): the blade of `hermite.rs`, thickened by 0.6, hollowed to 0.2, at voxels of
  0.25 and 0.5;
- (c): the blade thickened by 1.6, hollowed to 0.5, at 0.5;
- (d): `hermite.rs`'s scroll hollowed to 0.3, at 0.5;
- (e): a gyroid's sheet, period 4 and thickness 1 in a box 10 by 10 by 7, hollowed to 0.2,
  at 0.25, an operand valued from a mesh;
- (f): `hermite_shell.rs`'s cylinder, radius 5, 8 high, moved off the lattice, hollowed
  to 1, at 0.25, an operand in closed form.

It is built against HEAD's crates, and, with the feature `instrumented`, against a copy of
the workspace (`git archive HEAD`) patched by `copy.patch`: `Pointwise::phi_terms` and
`Pointwise::phi_solid`, the differences' field chosen by `Q25_TERMS`, and the crossings that
straddled, that the inner surface decided and that took the second step recorded for the
program to read. With `Q25_TERMS` unset the copy is C0, its digests HEAD's.

```bash
cd spikes/q25-shell-normal && cargo build && cd ../..
python3 scripts/audit/timed.py --wait spikes/q25-shell-normal/target/debug/q25-shell-normal
# then in a copy: git archive HEAD | tar -x -C <copy>; cd <copy>; patch -p1 < copy.patch;
# cp -R spikes/q25-shell-normal there, cargo build --features instrumented, run it with
# Q25_TERMS unset, 1 and 2
```

## The run, extended at the owner's word

The first run, by the rule above, left C1 unchosen: 54 crossings on (b) and 8 on (d) off,
none straddling by the first measure, which set `wall` against `dual`'s terms. The owner
chose to measure them (2026-11-23). The copy then recorded the crossings the inner surface
decided and those taking the second step, and straddling was measured more widely, as a
difference point where the shell's field is not its solid's φ (`phi_solid`), the inner
surface's region reaching inside the true surface where the mesh lies far from it. A third
candidate was added, **C2**: the differences of the field with each shell's wall left out,
the solid's φ, the crossings' place unchanged. `OUTPUT.txt` holds this run's four builds.

## Findings

- **C0, HEAD**: every fixture of an operand found numerically has outer normals far off:
  931 of 953 judged past 5 × 10⁻¹⁰ rad on (a), the worst `9.050802048910385e-1` rad; 181
  of 181 on (b); 410 of 420 on (c); 2958 of 2958 on (d), the worst
  `9.361181027750002e-1` rad. (e) and (f) have none. The copy with `Q25_TERMS` unset gives
  HEAD's digests on every fixture.
- **Every crossing off has one of two causes**, none taking the second step and none left:
  - **the differences reach a field not the solid's**, inside the true surface: on (a) all
    931, on (c) all 410, on (b) 157 of 181, on (d) 2952 of 2958;
  - **the inner surface decides an outer crossing**: 24 on (b), 6 on (d), walls about a
    voxel thick where the mesh lies farther than t/2 from the true surface, so that `dual`
    takes −d − t there.
- **C2 brings every crossing of the first cause to the operand's, bit for bit**: none past
  5 × 10⁻¹⁰ rad on (a) and (c); on (b) the 24 and on (d) the 6 of the second cause alone
  are left, the worst `7.051385674512605e-1` and `1.4497233389767747e-1` rad.
- **C1 fixes fewer**: on (b) 54 are left, 30 of them reaching the inner surface's region
  inside the true surface, where `wall` and `dual`'s terms agree; on (d) 8, the worst
  `1.9903254388467642e-1` rad.
- **Nothing else changes** under C1 or C2: (e) and (f) keep C0's digests, and on every
  fixture the crossings not judged outer, the inner surface's among them, keep C0's digest.
- **By the rule, neither is chosen**: the second cause is no matter of the differences, and
  no change to them reaches it. What to do with it is the owner's.
- **Time**, each run of the seven fixtures through `timed.py`, as `OUTPUT.txt` now holds
  it: 12.88 s for HEAD's build, 27.80 s and 27.80 s for the copy's as C0 and C1, 26.11 s
  for C2 until it stopped at (g), and 28.57 s for C3, its recording searched at every
  crossing; the loads at their starts there.

## The fix's plan: the region held (C3)

Planning the fix by C2, the owner's choice, a blade through a shell's cavity was measured,
fixture (g): the blade thickened by 1.6 in a union with a hollowed cylinder its cavity
holds, as `src/main.rs` builds it, its crossings judged against the blade's alone. C2, the solid's φ in place of every wall, takes the cavity's crossings to the
solid's field: it fails as `NoNormal`. **C3** holds each shell in its region at the
crossing, `Pointwise::phi_frozen` in the copy: its wall where its inner surface decides
there, its solid's φ elsewhere. `OUTPUT.txt` holds the five builds of this run, HEAD's and
the copy's with `Q25_TERMS` unset, 1, 2 and 3:

- C3 gives C2's digests on (a) to (e), every crossing of the first cause the operand's;
- on (g) and (f) it gives HEAD's digests; C2 stops at (g) with `NoNormal`;
- (g) keeps 16 of its 354 judged crossings off under HEAD and C3 alike, at the wall.

The owner chose C3 (2026-11-23); the product holds the regions by the shells' steps, not
by the meshes' addresses as the copy does.

## Not measured

- How far the mesh lies from the true surface at the 30 crossings the inner surface
  decides, which the copy does not print: that it lies past t/2 is read from `dual`'s rule.
- Whether deciding the inner surface by the solid's φ, not the mesh's distance, would keep
  the crossings, the sources and the walls' values the tests hold.
- The second step of 10⁻² of the voxel, which no judged crossing took, under C2.
- Shells of operands found numerically under a pattern, a transform or a blend, and of a
  thickening whose law varies.
