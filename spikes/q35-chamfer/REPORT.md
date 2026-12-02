# A chamfer's distance, field and band (part 1)

Q35 (M9's chamfer), its plan approved by the owner in the session (2026-12-02), with three
meanings of the chamfer's distance `c` measured side by side (the owner's option A). Part 1
measures the field on analytic operands; part 2, Hermite data and `dual_contouring`'s bevel
edges through the product, is not run yet. It reads no code from outside the repository.

## The question

How should a chamfer join two solids: what `c` means, what its field is, what band its
operands need, and whether the field stays sound where the operands' gradients are found
on a grid or jump?

## What `c` means in practice

Read word for word on 2026-12-02 (PLANNING.md §6 item 9):

- Onshape's Chamfer help (updated 2026-11-20): the distance is measured along a face from
  the selected edge; for non-planar faces "Offset" measures from the edge, "Tangent" from
  the intersection of the faces' tangents, the two alike for planar faces.
- SOLIDWORKS 2020's Chamfer PropertyManager: Distance-Distance takes a value on either side
  of the edge, Symmetric or Asymmetric, without saying from where it is measured; its
  Offset Face type offsets the faces, intersects them and drops normals to each face.
- Fusion's "Create a chamfer": Equal Distance, Two Distance, Distance And Angle, an equal
  distance "to each side", without saying from where.

Drafting standards (ISO, ASME Y14.5) were not read: their text is sold. **Unverified**: that
a drawing's chamfer callout is a length along a face.

## The candidates

Every chamfer is written in the union's form, union(a, b) = min(a, b, (a + b − c·k)/√2),
an intersection as −union(−a, −b) and a difference as intersection(a, −b); `k` is computed
from the operands' unit gradients, n_a·n_b = −cos α for an empty wedge of angle α:

| Meaning | k | Length along each face, two planes |
| :--- | :--- | :--- |
| `distance`: `c` from the other face | 1 | c / sin α |
| `setback`: `c` along each face from the edge (Onshape's) | sin α | c |
| `offset`: faces offset by `c`, feet dropped (SOLIDWORKS's Offset Face) | 1 + cos α | c · cot(α/2) |

All three agree at α = 90°.

## Decision rule (set in the plan before measuring)

For each meaning: its zero set within 10⁻⁴ mm of its reference; no sign error where the
reference's distance passes 10⁻³; the band at which clamping the operands commutes with
the chamfer, against the one derived, k/(2 − √2) times `c`; in part 2, Hermite normals on
the bevel and `dual_contouring`'s vertices within a tenth of a voxel of the bevel's edges.
Which meaning stampino takes is the owner's.

Two measures were changed after a first run, before the run reported here: the band was
first taken as the largest operand value where the chamfer differs from the hard Boolean,
which counts points deep inside both operands where clamping changes nothing, and is now
the smallest band at which clamping commutes; and fixture F3 and its zero set's step were
added once the first run showed the meanings differ only through the gradients.

## Fixtures

| Fixture | Property | Figure printed |
| :--- | :--- | :--- |
| F1 two half-planes, α 60°, 90°, 120°, edge off the lattice | the meanings differ by angle | n_a·n_b and each meaning's length along a face |
| F2 a cylinder of radius 2 cut by a plane tilted 30°, intersection | the angle varying along a curved edge | the material angle along it, 60° to 120° |
| F3 a box cut by z ≤ 0.6 + 0.3x, past its vertical edge | an operand's gradient jumping inside it | the material angle on its two faces, `73.3008` and `90.0000` |

F1's reference is the exact distance to the half-planes' union with its wedge's corner cut
by the bevel. F2's is each meaning with the operands' gradients exact, its lengths along
the cylinder by two march steps agreeing within `2.288e-7` of `c` at most. F3's is each
meaning's own field from either side of the box's medial plane.

## How to run it

Every figure below is in `OUTPUT.txt`, one run (`## run.sh 61369d3 2026-12-02`) of:

```bash
sh spikes/q35-chamfer/run.sh >> spikes/q35-chamfer/OUTPUT.txt 2>&1
```

## Findings

### F1: two planes

Every meaning's zero set lies on its reference's within `6.661e-16`, with no sign error
among the 14627 to 14640 points judged per case, union and intersection alike. Its length
along a face, as a multiple of `c`:

| α | distance | setback | offset |
| :--- | :--- | :--- | :--- |
| 60° | `1.154701` | `1.000000` | `1.732051` |
| 90° | `1.000000` | `1.000000` | `1.000000` |
| 120° | `1.154701` | `1.000000` | `0.577350` |

|∇φ| reaches `1.224745` at 120° under the fixed √2, `1.000000` at 60° and 90°. The band
measured, in steps of a hundredth of `c`, lies at the derived k/(2 − √2) or the step past
it (`1.710000` against `1.707107`), but for offset at 60°, `2.460000` against `2.560660`,
where the lattice sampled no point at the bound.

### F2: a curved edge whose angle varies

The length along each face, as a multiple of `c`:

| Meaning | on the plane | on the cylinder |
| :--- | :--- | :--- |
| distance | `1.000000` to `1.154701` | `1.000352` to `1.154701` |
| setback | `0.997274` to `1.000000` | `0.993828` to `1.006264` |
| offset | `0.577350` to `1.732051` | `0.577350` to `1.732051` |

With the operands' values rounded to f32 and their gradients by central differences of a
grid's spacing h, the bevel's zero set moves by at most:

| Meaning | h 0.25 | h 0.125 |
| :--- | :--- | :--- |
| distance | `1.192e-8` | `1.192e-8` |
| setback | `1.081e-4` | `2.730e-5` |
| offset | `4.314e-4` | `1.089e-4` |

distance takes no gradient, so its shift is f32's rounding; setback's and offset's fall by
about four when h halves. The band is `1.71` of `c` for distance and setback and `2.57`
for offset (its k largest at 60°, `1.500000` on F1).

### F3: past an operand's own edge

Where the box's gradient jumps across its medial plane x = y, the bevel's zero set steps
by at most `6.000000e-10` under distance (the bisection's own width), `7.920520e-4`
(`0.001760` of `c`) under setback and `3.817612e-3` (`0.008484` of `c`) under offset.

## What the rule finds (part 1)

1. **distance** meets every bound on every fixture: its field needs no gradient, so it is
   continuous wherever its operands are, and its band is (1 + 1/√2)·c at every angle. Its
   length along a face is `c` only at 90°, `1.154701`·c at 60° and 120°.
2. **setback** gives Onshape's meaning on F2, its length along a face between `0.993828` and
   `1.006264` of `c`, but its zero set
   moves by `1.081e-4` with a grid's gradients at h 0.25, past 10⁻⁴, and steps by
   `7.920520e-4` where an operand's gradient jumps (F3), past 10⁻⁴ at any h.
3. **offset** fails both: `4.314e-4` and `3.817612e-3`.

## What was not measured

- Part 2: Hermite data, its normals on the bevel, and `dual_contouring`'s bevel edges,
  which need the chamfer in the product (a patch on a copy).
- A chamfer whose operands are redistanced through their Hermite-QEF surface (ADR-0035's
  structural choice), and the time any meaning costs.
- Asymmetric distances (c₁, c₂); two planes at angles other than 60°, 90° and 120°.
- A union's operand jumping in gradient: for a union the bevel lies outside both operands,
  where a convex operand's distance is smooth, so F3 was set up as an intersection only.
