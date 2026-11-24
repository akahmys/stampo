# The point field by its shapes' boxes

Q28 (ROADMAP.md §3), run 2026-11-24 and 2026-11-25 against stampino at the commit
`OUTPUT.txt` names, its plan approved by the owner in the session. It reads no code from
outside the repository.

## The question

Hermite data and a named mesh find each crossing by the point field, which evaluates every
shape of the graph at each step of a bisection: a row of 1000 cubes' named mesh took some forty times its SDF's time
(ADR-0043). Can a shape whose box does not hold the
point be left unevaluated, the outputs unchanged, and how much faster?

## The rule for deciding, set before measuring

- **B1**: each shape's step holds its box, `bounds.rs`'s, grown by the band the evaluation
  widens to for blends (ADR-0035), placed; where the point lies outside it, the shape's
  value is taken as +∞, its gradient 0, and not evaluated.
- **The measures**: (1) each fixture's Hermite data and named mesh, their bits folded into
  digests, at HEAD and under B1, and the whole suite with B1 on; (2) the least value a
  skipped shape held, evaluated anyway in a checking mode, set against the widened band;
  (3) a row of 1000 cubes' named mesh and M1's impeller's Hermite data, three runs each,
  and a row of 10 000 under B1.
- **B1 is put to the owner as the fix** if every digest is HEAD's, no skipped value lies
  below the widened band and the row of 1000 is twice as fast at least; otherwise the
  figures go to the owner. Each existing test whose assertion it reverses is named.

## How

`q28-point-boxes` builds the fixtures: M1's impeller and volute, M3's bracket and M4's
housing from their golden graphs, at voxels of 1 and 2, and at 0.25 a union with a far
box, a difference, an intersection, a blend by 1, a shell, a TPMS in a box, a row of 10
boxes and a scaled cylinder with a box. Built with the feature `instrumented` against a
copy of the workspace (`git archive HEAD`) patched by `copy.patch`, it sets B1 off, on or
on and checking (`stampino::q28::set_mode`); the suite reads `Q28` from the environment.

```bash
# in a copy: git archive HEAD | tar -x -C <copy>; cd <copy>; patch -p1 < copy.patch;
# cp -R spikes/q28-point-boxes there, cargo build --features instrumented, then
python3 scripts/audit/timed.py --wait <copy>/spikes/q28-point-boxes/target/debug/q28-point-boxes digests
python3 scripts/audit/timed.py --wait <copy>/spikes/q28-point-boxes/target/debug/q28-point-boxes row 1000 0
python3 scripts/audit/timed.py --wait <copy>/spikes/q28-point-boxes/target/debug/q28-point-boxes m1 1
```

## Findings

- **Every output is HEAD's**: on all twelve fixtures the Hermite data's and the named
  mesh's digests are the same under B1, M1's impeller's 20268 crossings and 34300 faces
  among them.
- **No skipped value lies below the widened band**: the least, at a voxel of 0.25 and a
  band of three voxels, was `7.65625e-1`; on M1's impeller at 1, `3.9970510451081926e0`.
- **The row of 1000 is more than three times as fast**: 41.644 s, 42.577 s and 43.311 s at HEAD,
  12.593 s, 12.781 s and 12.840 s under B1, its memory the same, about 121 MB. M1's
  impeller's Hermite data took 27.718 s, 27.560 s and 28.761 s at HEAD and 24.141 s,
  32.995 s and 22.831 s under B1, the load rising during the runs: no difference shown.
- **The row of 10 000 is still slow**: 1248.848 s under B1, holding `1248034816` bytes at most; each point
  still sets itself against every shape's box, so the work still grows with their number.
- **The suite under B1 fails one test**: `point.rs`'s
  `gradients_in_closed_form_are_the_field_s`, which sets the point field's gradient
  against its differences on a lattice reaching far from the shapes, compared 8092 points
  where it asks for more than 20 000: far from a shape the field is now +∞. No output the
  product makes changes.
- **By the rule, B1 is put to the owner**, with that test's change.

## Not measured

- A spatial index of the boxes, which the row of 10 000 calls for.
- B1 for `faces_at` and the shells' and sheets' own searches, which keep their meshes.
