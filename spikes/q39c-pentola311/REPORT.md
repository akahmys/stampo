# Offsets, shells and the nearest point against pentola 3.1.1's

Q39 (ROADMAP.md §3), measured a third time as ADR-0060 item 3 asked, against stampo at
`4e693fb` and `pentola` 3.1.1 as released on crates.io (its licence on `deny.toml`'s
allow-list), its plan approved by the owner in the session (2026-12-26). Every figure below
is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q39c-pentola311/run.sh >> spikes/q39c-pentola311/OUTPUT.txt 2>&1
```

## The question

The second measurement (`spikes/q39b-pentola31`) left offsets, shells and the search for a
mesh's nearest point with stampo, for their memory on 3.1.0. Does stampo hand them to 3.1.1,
which was asked to need less? The program is the second's, built from its own source, with
`src/rows.rs` beside it; `stampo.patch` is its switch, written against `4e693fb`.

## The rule, set before measuring

Handed over when all three hold:

| Measure | Bound |
| :--- | :--- |
| Error against closed forms, 252 cases | none worse than stampo's by over a millionth of a voxel |
| Every row of the input boundary's probe (`scripts/audit/boundary.py`), 41 | each passes the probe's check against its accepted figure; `xtask boundary s3 10000` under 4 GB and 60 s |
| That row of 10000 cubes offset and closed | under 4 GB, or no more than stampo's where that is over |

The last two were added to the second's rule: it had run one row of the 41, and the probe
holds no large row offset or closed. The 4 GB is where the probe stops a run, a line set to
keep a measurement safe; no record derives it from what a user's machine must hold.

## What it chose

| Measure | Result |
| :--- | :--- |
| Error | met: worse in none |
| The probe's rows | 39 of 41 met; `s2 16` and `s2 16 h`, 16 shells nested, not |
| The row offset and closed | met |

**By the rule as set they are not handed over.** The owner took them all the same
(2026-12-26), for the reasons under "Shells nested".

That result led to the nested shells being run to their end, and the whole to be run again
with them. The first run's output is `OUTPUT-1.txt`; it failed the same two rows.

## Findings

**Accuracy.** Over 252 cases, 7 solids in 3 placements at 2 voxels under 6 operations,
pentola was worse than stampo in none, with as many voxels on the wrong side and as many
normals over 0.1 rad off. A fault of a hundredth of a voxel made it worse in 110 of 126 cases
at a voxel of 1 and 117 of 126 at 0.5, so the comparison sees one. Parts' offsets and shells,
and the search's other users, lay at 0 from stampo's in 15 comparisons of 16 and at 1.490e-8
voxels in the other. Against every triangle in turn neither search was over 1.266e-14 voxels
off. A point at the search's cap is still found by `Nearest::within`: taken as it is, 88 of
40160 normals of M4's housing turned, by up to 0.898 rad, and none with it left out.

**The row of 10000 cubes**, in the release profile:

| | stampo | pentola |
| :--- | :--- | :--- |
| hollowed (`s3`) | 12.54 s, 3488514048 B | 9.36 s, 3081273344 B |
| offset outwards 0.3 | 18.88 s, 3919790080 B | 9.59 s, 3489136640 B |
| offset inwards 0.3 | 12.04 s, 3443113984 B | 9.30 s, 3090808832 B |
| closed by 0.3 | 60.43 s, 6336987136 B | 28.47 s, 5765398528 B |

Closed, it is past the probe's 4 GB by both, and past its 60 s by stampo's: a finding about
stampo as it stands, which no row of the probe shows.

Hollowed with pentola's Dual Contouring alone it took 10.96 s and 2453782528 B, and with its
search too 9.31 s and 2947039232 B, so neither step on the way costs more than stampo's.

**Shells nested.** The probe's accepted memory for `s2 16` is that of a run stopped at 60 s,
in the dev profile, which stampo does not end. pentola ends it, and holds more than twice
that figure. Run to their end, in the release profile:

| Shells | stampo | pentola |
| :--- | :--- | :--- |
| 4 | 3.50 s, 124780544 B | 1.15 s, 138903552 B |
| 8 | 11.90 s, 201801728 B | 3.40 s, 218595328 B |
| 16 | 43.80 s, 281477120 B | 11.45 s, 391610368 B |

Each level holds its search while the levels above are made; that this is why the memory
grows so is **unverified**. 16 is the most a graph nests (`Shell::MOST_NESTED`).

**The rest of the probe.** Every other row passed by both, and by pentola none took a
twentieth of a second more than by stampo, nor more memory as printed.

**Whole routes** through the graph, a box at a voxel of 1, its operand's evaluation counted:

| Route | stampo | pentola |
| :--- | :--- | :--- |
| 60, outwards 4.3 | 0.1613 s, 28082176 B | 0.0570 s, 26558464 B |
| 60, shell 2.3 | 0.1139 s, 23478272 B | 0.0516 s, 24952832 B |
| 60, opening 3 | 0.3250 s, 28295168 B | 0.0975 s, 27082752 B |
| 60, closing 3 | 0.4328 s, 34553856 B | 0.1339 s, 34947072 B |
| 200, outwards 4.3 | 1.8870 s, 234766336 B | 0.5987 s, 222855168 B |
| 200, inwards 50 | 17.3964 s, 219758592 B | 0.8630 s, 204996608 B |
| 200, shell 2.3 | 0.9866 s, 204079104 B | 0.5529 s, 209895424 B |

pentola is faster in each, and its memory within a tenth of stampo's.

**Dual Contouring and the area** are as on 3.1.0: the area the same to 3.8e-16 of itself,
every facet with its triangles' area, repaired vertices at most 1.00e-14 voxels apart, 12
quads of the bracket and 6 of the housing split on their other diagonal.

**`solid::Solid`.** None of the 20490 normals of the cylinder's offset points into the solid,
where 4 did on 3.1.0. More of its normals than stampo's still lay over 0.1 rad off in 19 of
252 cases, so it is still not used.

## What it did not measure

- stampo's test suite under the switch, and its bits with pentola's operations.
- Why nested shells' memory grows faster by pentola.
- A row closed below 4 GB: how many cubes that is.
- Dual Contouring's own time and memory apart from the routes, measured on 3.1.0.
- Parts' offsets against closed forms: they have none, and are set against stampo's alone.
