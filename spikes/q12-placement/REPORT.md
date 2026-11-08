# Q12: how is an instance placed by a rigid transform keyed and walked?

The spike of ROADMAP.md §3, Q12, run 2026-11-08 against stampino at 6246e70, in the dev
profile. Its plan, keys `a` and `b`, was approved by the human in the session; key `c` was
added, with the human's approval, once `a` and `b` were measured past the gate's 2 GB.
Every figure below is printed in [OUTPUT.txt](OUTPUT.txt), the times by
`scripts/audit/timed.py`.

## Summary

**Today's walk keyed by a 3 × 4 matrix does not fit the gate.** Walking the 2^22 instances
the budget allows, today's key, a node and an angle's bits, held 383287296 bytes; a key
holding a matrix held 2139291648 (`a`) and 1947516928 (`b`), where the gate allows 2 GB to
a whole test run.

**Key `c` fits where the copies are a pattern's**: a node, the angle about z, and the
number of a row of a table holding each transform's general part once. It held 521502720
bytes, its table one row; but where each of the 2^22 copies passes through a transform,
every row differs and it held 1884307456, as `a` does (2139275264).

**Keeping the angle about z apart keeps today's names and bits.** On M1's impeller and
volute, and on every fixture without a transform, keys `a` and `c` number each node's
copies as today does, and hold today's angle; key `b`, one matrix composed in the walk's
order, renumbers 6 of the impeller's 8 paths, which renames their faces, and differs from
today's turn in its bits on 852 of 1024 paths of nested patterns, by at most
`2.4424906541753444e-15` and 44 ulps.

**No key finds every coincident placement.** Today's key already keeps 70 instances of 1024
paths that lie at 16 places (nested patterns about one axis), and 10 of 16 at 8 (two routes
to the same eighths); `b` keeps 304 of the first. A third turn about (1, 1, 1) three times
is not the identity in either `a` or `b`; a quarter turn about z by a transform is not the
pattern's copy in `a`, which keeps the angle apart, and is in `b`.

## How

`q12-placement` copies the walk of `crates/stampino/src/instance.rs` and the B-rep's, its
key replaced. stampino has no transform node yet: a union of one operand, repeated as a
union takes two at least, named in a table, stands for one, its matrix built by Rodrigues'
formula from `sin_cos` of its angle, a translation or a scale.

| Key | Placement | A pattern's copy | A transform T |
| :--- | :--- | :--- | :--- |
| `k0` | an angle α about z | α + 2πk/n, `copy_angle` | none |
| `a` | G · Rz(α), G a 3 × 4 matrix | α + 2πk/n | G · Rz(α) · T the new G, α zero |
| `b` | one 3 × 4 matrix M | M · Rz(2πk/n) | M · T |
| `c` | `a`'s, G kept once in a table, its row's number in the key | as `a` | as `a`, a new G a new row |

`fixtures` enumerates every path from each fixture's root to a shape and counts the
distinct keys; numbers each path's copy among its node's keys in order, as `c<j>` is, and
compares the numbering with today's; and compares `b`'s matrix with today's turn,
`Rz(α)`, entry by entry, in ulps where today's entry is 1/1000 or more. `limit` walks a
pattern of 2^22 + 1 copies as `uses` does, a map of uses and a set seen, stopping past 2^22;
`limit-turned` passes each copy through a quarter turn about x.

## Measured

| Fixture | Paths | Places | `k0` | `a`, `c` | `b` | `c<j>` moved, `a` | `c<j>` moved, `b` |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| M1's impeller | 8 | | 8 | 8 | 8 | 0 | 6 |
| M1's volute | 3 | | 3 | 3 | 3 | 0 | 0 |
| nested, 16 × 8 × 8 | 1024 | 16 | 70 | 70 | 304 | 0 | 1023 |
| eighths, two routes | 16 | 8 | 10 | 10 | 10 | 0 | 13 |

`b`'s matrix differs in its bits from today's turn on 2 of the impeller's paths, 3 of the
volute's (a zero's sign alone, no entry differing), 852 of the nested, 3 of the eighths'.

With transforms, the places worked out by construction:

| Fixture | Paths | Places | `a`, `c` | `b` | `c<j>` of `b` against `a` |
| :--- | ---: | ---: | ---: | ---: | ---: |
| a quarter turn about x twice, and a half | 2 | 1 | 1 | 1 | 0 |
| 2 then 1 along x, and 3 | 2 | 1 | 1 | 1 | 0 |
| a third turn about (1, 1, 1) three times, and none | 2 | 1 | 2 | 2 | 0 |
| a scale of 1/2 then 2, and none | 2 | 1 | 1 | 1 | 0 |
| a quarter turn about z by a transform, and four copies | 5 | 4 | 5 | 4 | 2 |
| a transform over a pattern of six | 6 | 6 | 6 | 6 | 4 |
| four copies of a transform over three | 12 | 12 | 12 | 12 | 11 |

The walk of 2^22 instances, at loads under 1.43 over 1 minute and 1.49 over 5 at each start:

| Key | Bytes a key | Time | Resident at most |
| :--- | ---: | ---: | ---: |
| `k0` | 16 | 8.26 s | 383287296 |
| `a` | 112 | 9.72 s | 2139291648 |
| `b` | 104 | 11.11 s | 1947516928 |
| `c`, one row | 24 | 9.84 s | 521502720 |
| `a`, each copy through a transform | 112 | 16.12 s | 2139275264 |
| `c`, each copy through a transform, 4194305 rows | 24 | 18.69 s | 1884307456 |

## Not measured

- A voxel's value: the spike cannot hand a turn to stampino's rasterizer. Where `b`'s matrix
  differs from today's turn its voxels may differ; where `a`'s and `c`'s hold today's angle
  they are made as today.
- The B-rep's walk, which takes the same keys at 1024 solids at most: far under the
  budget's 2^22.
- Where a transform should take the angle about z into `a`'s α rather than G, and how a
  coincident placement reached two ways should be found, if at all.
- A release build.
