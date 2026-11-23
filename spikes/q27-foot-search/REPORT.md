# One foot search for a TPMS sheet and a shell

Q27 (ROADMAP.md §3), run 2026-11-23 against stampino at the commit `OUTPUT.txt` names, its
plan approved by the owner in the session. It reads no code from outside the repository.

## The question

Two searches find a surface's point nearest a point from the mesh's nearest point, by
Newton's steps onto the surface and moves along it: a TPMS sheet's, `Sheet::foot` in
`tpms.rs`, for its gradient, and a shell's inner surface's, `inner_normal` in `hermite.rs`,
for its normal. They differ: the sheet's moves half the way, stops on an absolute move of
10⁻¹² of the period, takes up to 200 moves and checks nothing; the shell's moves the whole
way, stops on a move of 10⁻¹² of the distance, takes up to 20 and checks that the direction
lies within 10⁻⁶ rad of the surface's normal. A second mechanism for one purpose is
removed (PLANNING.md §2): which one search serves both as well as each serves now?

## The rule for deciding, set before measuring

- **Candidates**, each used for both: **T**, the sheet's search; **S**, the shell's;
  **U**, the two joined, half moves, a stop relative to the distance, 200 moves and the
  check.
- **The measure**, for each use: the angle of each crossing's normal to the exact one, the
  searches that found no foot or whose foot the check refused, and the moves taken. For
  the sheets, a gyroid, Schwarz's P and Schwarz's D, period 10 and thickness 1 in a cube of
  10 at a voxel of 0.5, the exact normal from the foot worked out apart, the nearest of
  seven searches as `tests/tpms.rs` makes it; for the shells, `hermite_shell.rs`'s cylinder
  and L hollowed to 1 at 0.25, the exact normal the exact distance's gradient where steady.
- **The reference's error**, measured first: the foot at a stop of 10⁻¹⁵ from seven starts
  twice as far, and its certificate, f there and the angle of p − x to ∇f.
- **The choice**: the simplest candidate whose worst angle on each use is no more than the
  present search's there, within twice its error, and whose failures are no more.
  Otherwise the figures go to the owner.

## How

`q27-foot-search` asks each fixture's Hermite data and sets each sheet crossing and each
shell's inner crossing against its exact normal. Built against HEAD's crates, and with the
feature `instrumented` against a copy of the workspace (`git archive HEAD`) patched by
`copy.patch`, in which `Q27` picks the shape of both searches and `stampino::q27::take`
counts what they did.

```bash
cd spikes/q27-foot-search && cargo build && cd ../..
python3 scripts/audit/timed.py --wait spikes/q27-foot-search/target/debug/q27-foot-search
# then in a copy: git archive HEAD | tar -x -C <copy>; cd <copy>; patch -p1 < copy.patch;
# cp -R spikes/q27-foot-search there, cargo build --features instrumented, run it with Q27
# set to T, S and U
```

## Findings

- **The reference holds far below what is set against it**: its two settings
  `5.807140568134302e-12` rad apart at most, its certificate `3.9603756695959875e-12` at
  most, where the crossings' normals lie `4.0583314123803865e-8` rad off at most.
- **T meets the rule on both uses.** On the sheets it is HEAD's search, every figure the
  same; on the shells every figure is HEAD's too: the cylinder's 4610 inner normals within
  `3.974164509294206e-8` rad, the L's worst `5.897913687563544e-2` rad and 16 past 10⁻³,
  its failures the same. It takes more moves on the cylinder, 27.59 on average against
  9.53, for no change of time (0.34 s against 0.33 s).
- **S fails on the sheets**: 20 moves are too few, its searches finding no foot 54, 228
  and 1991 times, and the normals lying up to `2.417410021242917e-1` rad off, 1769 past
  10⁻³ on Schwarz's D.
- **U fails on the sheets too**: as accurate, but a stop relative to the distance never
  settles near the surface, 6, 19 and 222 searches finding none within 200 moves.
- **By the rule, T is chosen**: one search, the sheet's, half moves, an absolute stop of
  10⁻¹² of a length its caller gives, up to 200 moves and no check, the mesh's direction
  where it finds none.
- **Time**: 16.15 s for HEAD's build and 16.42 s, 16.24 s and 16.09 s for the copy's as T, S
  and U, the loads at their starts in `OUTPUT.txt`.

## Not measured

- Why the L's first Newton step fails at 2048 of its 2534 inner searches, under every
  candidate and at HEAD alike, the mesh's direction taken there, as ADR-0036 records.
- The shell's stop under T at another length than 10⁻¹² of the search's reach, the copy's.
