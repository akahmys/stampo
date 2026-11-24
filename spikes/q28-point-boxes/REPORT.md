# The point field by its shapes' boxes

Q28 (ROADMAP.md §3), run 2026-11-24 and 2026-11-25 against stampino at the commit
`OUTPUT.txt` names, its plan approved by the owner in the session. It reads no code from
outside the repository. Every time and memory below, in both parts, was measured again by
`run.sh`, one run on one copy at b5e0e76 (2026-11-25), the last part of `OUTPUT.txt`:

```bash
sh spikes/q28-point-boxes/run.sh >> spikes/q28-point-boxes/OUTPUT.txt 2>&1
```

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
# cargo build --features instrumented in spikes/q28-point-boxes, then
python3 scripts/audit/timed.py --wait <copy>/spikes/q28-point-boxes/target/debug/q28-point-boxes digests
```

The times are `run.sh`'s.

## Findings

- **Every output is HEAD's**: on all twelve fixtures the Hermite data's and the named
  mesh's digests are the same under B1, M1's impeller's 20268 crossings and 34300 faces
  among them.
- **No skipped value lies below the widened band**: the least, at a voxel of 0.25 and a
  band of three voxels, was `7.65625e-1`; on M1's impeller at 1, `3.9970510451081926e0`.
- **The row of 1000 is about three times as fast**: 43.052 s, 43.840 s and 44.074 s at
  HEAD, 14.718 s, 14.409 s and 14.482 s under B1, holding `126861312` to `129843200` bytes
  at HEAD and `133382144` to `133545984` under B1. M1's impeller's Hermite data took
  25.835 s, 27.909 s and 25.425 s at HEAD and 25.510 s, 25.425 s and 25.247 s under B1, the
  load rising during each run: no difference shown.
- **The row of 10 000 is still slow**: 1401.339 s under B1, holding `1249574912` bytes at most; each point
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

## Extended: R1 and the edges in parallel

Run 2026-11-25 against stampino at 41ce383, its plan approved by the owner in the session,
after B1's figures and a profile showed that each point still sets itself against every
shape, so that a named mesh's time grows as the square of the shapes' number.

### The question

Can the point field's work at a point be made to grow with the logarithm of the shapes'
number, not the number, its outputs unchanged (R1); and the named mesh's edges be taken
in parallel, its output unchanged?

### The rule for deciding, set before measuring

- **R1**: each step holds a reach, outside which its value is at least the widened band:
  a shape's B1 box; a union's or a pattern's the box of its parts'; a difference's its
  first's; an intersection's the two's common box; a blend's as its hard Boolean's; a
  shell's its solid's; a TPMS's its body's. The field is taken from the root down, a
  step whose reach does not hold the point +∞ and not entered; a union of many parts
  finds those whose reach holds the point by a tree of their reaches, and joins them in
  their order.
- **In parallel**: the named mesh's edges split among the threads, their groups joined in
  the edges' order.
- **R1 is put to the owner as the fix** if (1) every fixture's Hermite data and named
  mesh keep HEAD's digests under R1, in parallel and under both; (2) on one thread a row
  of 10 000 takes at most fifteen times a row of 1000's time (ten for work linear in the
  number, about thirteen for its logarithm too, about a hundred for its square); (3) on
  one thread a row of 1000 takes no longer than B1's; (4) M1's impeller's Hermite data is
  not slower than HEAD's by a tenth, medians of three; (5) the most memory is within a
  fifth more than HEAD's. **The edges in parallel are put to the owner** if the digests
  are the same and a row of 1000 is twice as fast at least. Each test whose assertion
  either reverses is named.

### How

The same spike, `copy.patch` now holding R1 and the parallel edges beside B1, each set by
`stampino::q28::set_r1` and `set_par` (`Q28R1` and `Q28PAR` from the environment for the
suite). Six fixtures are added: 10 000 unions nested, each of the one before and the same
cube; 200 nested along a row; a row of rings of pins; a row of a union of each join (the
three blends, a shell, a difference, an intersection) beside a TPMS, which is not placed;
that union in a composite, in a pattern; and 16 shells nested, `Shell::MOST_NESTED`. The
new fixtures' planes lie off the lattice.

```bash
# in a copy: git archive HEAD | tar -x -C <copy>; cd <copy>; patch -p1 < copy.patch;
# cargo build --features instrumented in spikes/q28-point-boxes, then
Q28R1=1 python3 scripts/audit/timed.py --wait cargo test -q --workspace --no-fail-fast
Q28R1=1 Q28PAR=1 python3 scripts/audit/timed.py --wait cargo test -q --workspace --no-fail-fast
<copy>/spikes/q28-point-boxes/target/debug/q28-point-boxes chain 10000 0
```

The times, the digests' among them (`digests2`), are `run.sh`'s.

### What the profile showed first

HEAD's row of 1000, sampled for 5 s: the named mesh's edges are taken on the main thread
alone, the others waiting (`__psynch_cvwait`, 41640 samples against the main thread's
4164); on it, 3571 samples in the bisection's φ and 587 in finding the decider, the
shapes' own fields the largest part, then turning the point back (`Placement::invert`,
423 at the top of the stack) and walking the steps.

### Findings

- **Every output is HEAD's**: on all eighteen fixtures the Hermite data's and the named
  mesh's digests are the same under R1, in parallel and under both.
- **The suite under R1, and under both, fails one test**, as under B1:
  `gradients_in_closed_form_are_the_field_s`, which compared 8092 points where it asks
  for more than 20 000. 418 pass.
- **The work grows about linearly with the shapes' number**: on one thread a row of 1000
  took 1.154 s, 1.142 s and 1.151 s, a row of 10 000 12.837 s, about eleven times as long,
  and a row of 30 000 40.695 s, about three times that; HEAD's row of 1000 took 43.052 s
  to 44.074 s and B1's 14.409 s to 14.718 s. A row of 100 000 was not run: 10 000 held
  `1382744064` bytes at most, nearly all the mesh, and 30 000 `3969957888`.
- **M1's impeller's Hermite data is slower under R1 in this run, by more than a tenth on
  the medians**: 25.835 s, 27.909 s and 25.425 s at HEAD, 35.120 s, 28.837 s and 26.037 s
  under R1, the medians 25.835 s and 28.837 s, the load over one minute rising during each
  run to between 4.63 and 5.58 at its end. The runs' ranges overlap; in `digests2`, one run setting the modes side by
  side, the impeller's Hermite data and named mesh took 91.53 s at HEAD and 92.99 s under
  R1. The first run of this spike had R1's medians below HEAD's.
- **Memory**: a row of 1000 held `133644288` to `133726208` bytes under R1, against
  `126861312` to `129843200` at HEAD.
- **In parallel**: a row of 1000 took 7.796 s, 7.815 s and 7.765 s on ten threads with
  HEAD's field, more than five times as fast as HEAD on one thread; under R1 and in
  parallel 0.542 s, 0.542 s and 0.538 s, a little over twice as fast as R1 on one thread,
  the rest of a named mesh's work (the SDF, its mesh) now as large as the edges'. The
  first run had the second ratio a little under twice.
- **What it took for R1 to be linear**: nested unions are opened into the outermost's
  parts, each part once, a union kept whole should opening it pass four times the steps'
  number. Before opening, 10 000 unions of one cube were slower under R1 than at HEAD,
  each step walked down to (a run before the change, not kept); opened, 2.33 s against
  4.09 s.
- **Where R1's time goes**: a row of 10 000, sampled for 5 s, its top of stack the trees'
  queries (`Tree::query`, 236 and 216 samples), allocations by the walk's and the
  values' lists, and the shapes' fields little (57 for `polygon_to`).
- **Limits**: 10 000 unions nested along a row are refused by HEAD's budget before the
  point field (`JoinsOverBudget`, 4196700 regions of 4194304); 1000 took 2.739 s under R1
  and `415186944` bytes. 16 shells nested are not faster under R1 (7.10 s against
  6.98 s), their own meshes' searches the larger part, but in parallel (2.68 s).
- **By the rule**, the edges in parallel are put to the owner, more than twice as fast as
  HEAD on one thread and, under R1, as R1 on one thread. R1 meets (1), (2), (3) and (5);
  (4) it met in the first run and fails in this one, so R1 goes to the owner with that
  failure, and with that test's change.

### Not measured

- A release build's times.
- `faces_at`, and the shells' and the sheets' own searches, which R1 leaves as they are.
- A row of 100 000, for its memory; the lists the walk allocates at each point, which the
  profile puts first among R1's costs, not reduced.
