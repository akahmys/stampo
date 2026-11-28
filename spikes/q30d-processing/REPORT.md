# Q30 from the consumers' side

Q30d (ROADMAP.md §3, Q30), run 2026-11-29 against stampino at the commit `OUTPUT.txt` names,
its plan approved by the owner in the session. It reads no code from outside the repository.
Every figure below is in `OUTPUT.txt`, one run of:

```bash
sh spikes/q30d-processing/run.sh >> spikes/q30d-processing/OUTPUT.txt 2>&1
```

## The question

Every path Q30 found taking φ for a distance is a dilation D or an erosion E: an outward
offset and a closing's first step dilate, an inward offset, an opening's first step, a
shell's wall and thin walls erode. D distributes over a union exactly, E over an
intersection and a difference (E(A ∖ B) = E(A) ∖ D(B)); a union eroded and an intersection
or a difference dilated do not. Where, then, is what is left, and how much of each
consumer's range is it? And is a thickening dilated by its thickness?

## The measures and the rule, set before measuring

**(A)** At every leaf voxel's centre within the band, Q30c's stages (`spikes/q30c-stages`):
φ shown to be the distance by the other terms' values or by a witness, or left unshown,
hidden or no distance. Counted in each consumer's range: inside, an erosion's sign within
0.5, a shell's within 1, its values over the band; outside, a dilation's sign within 0.5,
its values over the band. Q29a's six fixtures at h 0.25 at three placements (on, moved half
a voxel, off), M3's bracket at 0.5 and M1's impeller at 1.

**(B)** A plate thickened by 1 dilated by 0.5 as the same plate thickened by 2, and
`HEAD`'s offset of its SDF, each set against the dilation's membership by the distance to
the plate's mesh at an eighth of the voxel, where that lies past the mesh's error from r.

**The rule**: the design taken if what is left besides the shapes' own offsets is at most
5% of every range on the six fixtures and `m3`, and on M1 with its thickenings set apart;
and the dilation by thickness disagrees with the reference at no more than a thousandth of
its voxels.

## What it found

**(A) Inside, eroded**, what is left unshown, all hidden at seams:

| Fixture | Erosion's sign within 0.5 | Shell's within 1 | Over the band |
| :--- | :--- | :--- | :--- |
| `stack` | 26.928% | 27.699% | 27.699% |
| `ring` | 32.639% | 32.602% | 32.602% |
| `boss` | 9.640% | 10.039% | 10.039% |
| `m3` | 8.758% | 9.423% | 9.581% |
| `m1` hidden | 2.005% | 1.776% | 3.277% |
| `edge`, `flush`, `coplanar` | 0.000% | 0.000% | 0.000% |

M1 leaves besides, no distance, its blades' thickenings: 18.468%, 26.085% and 18.461%.

**Outside, dilated**, what is left: `flush` 2.951% within 0.5 and 2.557% over the band,
hidden at its pocket's rim; `m3` 0.342% and 0.659%; none on the other five; M1 none hidden,
19.692% and 32.989% no distance.

**(B)** The plate dilated by thickness: 0 of 30696 voxels wrong at 0.25, 0 of 12228 at 0.5;
`HEAD`'s offset: 0 of 19432 and 0 of 11204. Neither is wrong, so the measure does not part
them.

## What the rule chose

**Not taken as set.** Outside, what is left is within 5% everywhere: a dilation is almost
wholly shown, and a thickening's by its thickness is right. Inside it is not: a union eroded
leaves 9% to 33% of each range at its seams on `stack`, `ring`, `boss` and `m3`.

What is left is one thing: **a union's inside near its seams**, every consumer that erodes
it, an inward offset, an opening, a shell, thin walls. Its distance there is the distance to
the union's boundary from inside, the nearest point of a face not hidden in another operand.

## What it did not measure

- How a union's inside at its seams would be found, and at what cost.
- A blend, a TPMS sheet, a scroll or a shell among the fixtures.
- (B) parting a dilation by thickness from `HEAD`'s offset, at a plate's ends, where a
  dilation rounds them and a thicker plate does not.
