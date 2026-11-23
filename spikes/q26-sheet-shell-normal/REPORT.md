# A sheet's shell reaching NoNormal

Q26 (ROADMAP.md §3), run 2026-11-23 against stampino at the commit `OUTPUT.txt` names, its
plan approved by the owner in the session. It reads no code from outside the repository.

## The question

The pairings' Hermite probe found a gyroid's sheet, period 4 and thickness 1 in a box 10
by 10 by 7, hollowed to 0.2, refused as `EvalError::NoNormal` at a voxel of 0.5, which
`error.rs` says no input known reaches (ROADMAP.md §1). By which route is the normal lost,
and what would give every crossing one?

## The rule for deciding, set before measuring

- **The failure's measure**: each fixture's crossings that would be `NoNormal`, counted
  in a patched copy that records them and goes on, by where the normal is lost in
  `hermite.rs`'s `cross` (the own face of a fillet or an inner surface, a shape with no
  face, a shape's normal or name) and what decided the crossing.
- **The cause's measure**, every route counted: at each such crossing the decider's value
  and gradient, `inner_normal`'s direction and whether it points against the edge, the
  shell's solid's φ and the distance to its mesh; a crossing none of these explains is
  counted so.
- **A candidate fix** is tried, in this spike's extension, once the cause is measured and
  the owner has chosen it: chosen if (a) to (d) have no crossing `NoNormal` and every other
  fixture keeps its bits; otherwise the figures go to the owner.
- No reference: the spike counts normals missing, not their values.

## How

`q26-sheet-shell-normal` asks each fixture's Hermite data at a band of 3 and 160 steps.
Built against HEAD's crates it prints whether the data is made or refused; built with the
feature `instrumented` against a copy of the workspace (`git archive HEAD`) patched by
`copy.patch`, each crossing that would be `NoNormal` is recorded with its evidence and given
a stand-in normal, and the program prints them counted. The fixtures:

- (a) the finding's gyroid hollowed to 0.2 at a voxel of 0.5, and (b) at 0.25;
- (c) the gyroid hollowed to 0.1 and to 0.4, at 0.5;
- (d) Schwarz's D and Schwarz's P sheets alike, hollowed to 0.2, at 0.5;
- (e) `hermite_shell.rs`'s cylinder, radius 5, 8 high, moved off the lattice, hollowed to
  1, at 0.25.

```bash
cd spikes/q26-sheet-shell-normal && cargo build && cd ../..
python3 scripts/audit/timed.py --wait spikes/q26-sheet-shell-normal/target/debug/q26-sheet-shell-normal
# then in a copy: git archive HEAD | tar -x -C <copy>; cd <copy>; patch -p1 < copy.patch;
# cp -R spikes/q26-sheet-shell-normal there, cargo build --features instrumented, run it
```

## Findings

- **HEAD refuses two fixtures**: (a) as `NoNormal` at [−9, −8, −2] along x, and Schwarz's D
  at [−7, −8, 9] along z. (b), the gyroid at 0.4, Schwarz's P and the cylinder are made.
- **Every crossing lost has one cause**: 258 on (a) and 46 on Schwarz's D, none elsewhere,
  each an inner surface's own face. At each, the solid's φ is within
  `1.4901161193847656e-8` of zero, the crossing on the solid's true surface; the mesh lies
  past t/2 from it, `1.0017656928669726e-1` at least on (a) and `1.2519237132311015e-1` on
  D, all 258 and 46; and `inner_normal`'s direction points against the edge, all of them.
  None is left unexplained.
- **The mechanism**: inside the solid the wall is max(d, −d − t), d the mesh's distance
  negated. Where the mesh lies farther than t/2 inside the true surface, the wall jumps
  there, from the solid's φ near zero outside to −d − t inside; the bisection settles on the
  jump, `dual` takes the inner surface there, and its normal, into the cavity, points
  against the edge, so that none is found. It is the root of Q25's second cause, an inner
  surface deciding an outer crossing, which there gave a wrong normal and here none.
- **A wall thinner than the voxel vanishes**: the gyroid hollowed to 0.1 at 0.5 has 0
  crossings, its SDF no sign change, made without a word.
- **Time**: 9.81 s for HEAD's build and 10.41 s for the copy's, the loads at their starts in
  `OUTPUT.txt`.

## The extension: a wall without its jump

The owner chose a fix at the root, the wall's jump (2026-11-23), and approved measuring
**K2f**: the solid's φ, not the mesh's distance, within t/2 of the solid's surface, in
`Hollow::wall` and `Hollow::dual` alike, the inner surface's place left to the mesh. Its
rule, set before measuring: chosen if (a) and Schwarz's D have no crossing `NoNormal`,
Q25's thin blade and scroll have no outer crossing off their operand's, and the copy's
whole suite of `stampino` passes; the voxels whose value changes counted. The plan named a
thinner layer as the next to discuss should K2f fail; **K2g**, the solid's φ within a
thousandth of t of its surface, was measured beside it for that, its choice the owner's.
The copy's `copy.patch` switches between them, and the program's `--k2f` sets HEAD's wall
against each on six shells, `OUTPUT.txt`'s last runs:

- **K2f fails its rule.** The copy's suite fails `shell.rs`'s seam of the L, a voxel at
  −0.375 where the exact wall is −0.4696699141100894, φ shallower than the depth there; on
  (a) the crossings `NoNormal` grow from 258 to 424; and it changes the walls' values, 1400
  voxels on (a) by up to `1.7308416217565536e-1`, 7575 on the cylinder.
- **K2g meets K2f's rule.** On (a) and Schwarz's D no crossing is `NoNormal`; the outer
  crossings off their operand's, 158 of 1277 on (a), 126 of 683 on D, 24 of 181 on Q25's
  blade and 6 of 2958 on its scroll, are none; the copy's suite passes, its 54 binaries.
  The walls keep their values but within a thousandth of t of the surface: none changes on
  (a), D, the blade or the L, 2 voxels on the scroll by up to `1.3586011482402682e-4` and 32
  on the cylinder by up to `4.820255271624774e-4`.
- **The sheets' outer normals were off at HEAD too**, 158 and 126 crossings past
  5 × 10⁻¹⁰ rad of the sheet's own on (a) and D, their inner surface deciding where the
  mesh lies past t/2: the same root, not seen before.

## Not measured

- How far the mesh lies from the true surface across the whole shell, not only at the
  crossings lost; where the sheet's sharp cuts by its box are among them.
- K2g's layer at other parts of t than a thousandth, and its sources, which follow `wall`'s
  inner flag, set against HEAD's voxel by voxel.
