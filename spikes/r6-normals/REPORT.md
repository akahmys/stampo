# One way to find a crossing's normal

Q49, whether the normal of a Hermite crossing can be found one way, with Q48, the normal of
a crossing exactly on a profile's edge or corner. Measured before the whole review's R6
(`docs/review/rework.md`) against stampo at `6d246f8`, the plan approved by the owner in the
session. Every figure below is in `OUTPUT.txt`. Run it again:

```bash
sh spikes/r6-normals/run.sh >> spikes/r6-normals/OUTPUT.txt 2>&1
```

- The last section of `OUTPUT.txt`, the times of `B-o`, was run by itself after the rest, by
  the commands `run.sh` now holds.
- `OUTPUT-1.txt` is the first run, stopped after its times. It led to three changes: the
  bracket's ends in place of a look 1e-6 of a voxel to either side; the operand's gradient at
  the foot in place of a threshold on its distance; and a reference for M4's housing.

## The ways compared

`stampo.patch` puts them in the product's code, chosen by a mode.

| | |
| :--- | :--- |
| A | today: the field's gradient where its length is 1, the face's normal, a difference of a thousandth of a voxel, then of a hundredth |
| B | the exact gradient of the term that decides the crossing. An offset's or a shell's is its operand's at the crossing's foot, found by a projected and accelerated search. Where it points against the edge, the term at either end of the crossing's own bracket is taken; failing that, the component along the edge is set to zero |
| C | B without a map's second derivatives and without the feet, one difference kept |

A letter after `B-` takes a part out: `e` the exact gradients, `m` the map's, `f` the
acceleration, `o` the feet, `n` the bracket's ends, `r` the zeroing. `B-g` differs by a
search for feet on edges, and `B-s` by exact slopes elsewhere; neither is in B.

## The rule, set before measuring

B is chosen when all hold:

1. a crossing on a smooth place is within 1e-6 rad of the reference;
2. near an edge, within 1e-6 rad of either face's normal;
3. a zeroed crossing is off by at most the component taken out;
4. every shape that passes today passes, `NoNormal` rises nowhere, and a cylinder less a
   gyroid passes;
5. the SDF has `HEAD`'s bits;
6. the Hermite data takes at most 1.1 times `HEAD`'s time on every shape.

If only the map's derivatives or a blend's gradient through an offset fail 1, 2 or 6, C.
Otherwise the part that fails is kept as today and shown with its figures.

## What it chose

**B does not meet the rule.** It fails 1 and 2 at a few crossings, 5 and 6.

| | A | B |
| :--- | :--- | :--- |
| 1. smooth crossings past 1e-6 rad, offsets and shells (14 shapes) | 4839 of 16504 | 6 |
| 1. the same, nested (14 shapes) | 1469, 4 shapes refused | 4 |
| 1. the same, on shapes no constant was chosen on (10) | 1474, 1 refused | 6, of which 3 zeroed |
| 2. crossings at an edge past 1e-6, offsets and shells | 125 | 28 |
| 3. zeroed crossings off by more than the component | none zeroed | none |
| 4. shapes refused | 8 | 0 |
| 5. the SDF's bits | | differ on shells, offsets and blends of curved operands, and on M4's housing |
| 6. time, the worst shape | 1 | 2.398 |

The part that fails 6 is the search for feet. Kept as today, that is `B-o`:

- its time is at most 1.032 times A's;
- but it leaves today's errors on shells and offsets, 2573 smooth crossings past 1e-6 rad
  where B leaves 2 and A 3101 (17 shapes);
- and it does not meet 5 either.

C is not chosen: the part that fails is not one of the two that choose it. It leaves the same
errors as `B-o` (4547 on the first row).

**No way meets 5 but today's.** A shell's, an offset's or a blend's SDF is worked out from
its operand's mesh, which is made from the operand's normals: a right normal moves it.

**The owner chose B** with these figures shown (2026-12-28, ADR-0020).

## Findings

**Today's normals are wrong on a part of the repository's own.** On the fillets of M4's
housing, against a reference worked out apart from the product:

| voxel | crossings on the fillets | turned by B | the most | B's worst against the reference |
| :--- | ---: | ---: | ---: | ---: |
| 1.0 | 540 | 476 | 9.6e-1 rad | 4.1e-8 |
| 0.5 | 2168 | 1640 | 9.6e-1 rad | 4.1e-8 |

**Primitives, cuts, blends and sheets.** B is within 3.0e-7 rad at every smooth crossing.
A sheet's 27 shapes are off by up to 3.6e-1 rad today.

**Q48.** Of 200 whole-number polygons at a voxel of 0.5, today refuses 18 extruded and 66
turned; of 200 others, 23 and 68. B refuses none, there or at a voxel of 1, moves and
renames no crossing of a shape today makes, and its vertices lie no further from the surface
at the mean (3.66e-3 against 3.89e-3 extruded, 1.03e-2 against 1.07e-2 turned). In two
sets 4 and 7 smooth crossings of B's have a wrong normal, the one printed within 1e-7 of the
axis; today has 4 and 2 there, on fewer shapes.

**M1's impeller.** Its 5826 crossings by differences become exact. The volute keeps its
crossings; with `B-s` it gains 78, so that part is left out.

**Each part taken out alone** (17 shapes, B: none refused, 2 smooth crossings past 1e-6):

| | |
| :--- | :--- |
| `e` | 12 shapes refused |
| `m` | 1 refused |
| `f` | the same normals, up to 16.264 times A's time |
| `o` | 2573 past 1e-6 |
| `n` | 7 past 1e-6, the worst 8.0e-1; 7 of 200 whole-number polygons turned refused |
| `r` | sheets refused (1, 1 and 2 in three of the four sets), and 36 of 200 whole-number polygons turned |

**Time.** On shapes without an offset or a shell B takes 0.940 to 1.003 of A's, and on the
parts 0.950 to 1.017. On offsets and shells: `shell:block` 0.804, `offset:block` 1.075,
`shell:loft` 1.160, `shell:scroll` 1.214, `inset:loft` 1.334, `offset:scroll` 1.448,
`offset:loft` 1.663, `offset:sweep` 2.398. A against itself is within 1.046, and each run
started under a load of 2.46 at most.

**The comparison can fail.** Three deliberate breaks each show: a thickening's weights (A,
920 to 1462 past 1e-6), a shell's direction (B, 357) and a foot 1e-5 aside (B, 1049). Today
the shell's direction shows nothing when broken: it is overwritten.

**The B-rep** uses its copy of a thickening's field for a sign only: its cosine with the
side's normal is 1.000000 or -1.000000 at every side of its tests.

**The existing tests** pass by B but one, `a_scroll_has_its_sides_and_ends`: at a point on
the edge of two faces it expects the mean of their normals, and B gives one face's. **The
input boundary's probe** ends alike by A and B, 41 cases.

## The constants left

Five are set by hand, all in the search for feet. Each was multiplied and divided by ten
(the moves by three), on the 10 shapes they were chosen on and on 10 others:

| | larger | smaller |
| :--- | :--- | :--- |
| rounding on a face | the same | the same |
| the sine at which a foot is found | the same | the same |
| the turns before a search to and fro is given up | the same, `offset:sweep` 3.676 times A | **225 and 610 past 1e-6, where 5 and 6 are** |
| the angle that counts as a turn | the same | 5 and **12** |
| the moves at most | the same | the same |

"The same" is of the smooth crossings. So they are limits on work, not values that make the
normals agree, but the turns and the angle are **fitted to these shapes and unconfirmed** on
the side where they are smaller.

The counts at an edge and unjudged change by a few between runs of the same binary: the
reference's search is limited to 12 crossings a case.

## Not settled

- **A foot on an edge of the operand** still takes the mesh's direction, as today.
- **An offset's smooth misses** in B are up to 8.6e-2 rad, at one to three crossings a
  shape. Those looked at lie near a path's end, where the field itself differs from the
  reference; not every one was traced.
- **Crossings whose distance the reference does not share** (72 of B's on the 10 other
  shapes, 648 of A's) are counted apart and judge neither.
- **Crossings the reference could not judge** (2232 of 17884 there, a gyroid's shell most of
  them) are no evidence for B. Nor is any opening or closing at 0.5, none of it judged.

## Not measured

- Whether a STEP file changes when the B-rep takes the product's gradient: only its sign.
- Q45's shapes, and what B changes in them.
- What the golden files become. The product's change needs its own plan.
- The face's name worked out twice: no crossing was renamed, which allows one place for it,
  but none was built.
