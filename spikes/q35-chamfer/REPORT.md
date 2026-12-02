# A chamfer's distance, field, band, Hermite data and mesh

Q35 (M9's chamfer), its plan approved by the owner in the session (2026-12-02), with three
meanings of the chamfer's distance `c` measured side by side (the owner's option A). Part 1
measures the field on analytic operands. Part 2 runs the `distance` meaning alone through
the product, by the owner's choice after part 1 (2026-12-02): `setback` and `offset` need
the operands' gradients where the product joins grids and evaluates a point, which take
values alone, a mechanism the spike does not build. It reads no code from outside the
repository.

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

Every figure below is in `OUTPUT.txt`, the last run (`## run.sh aa134c8 2026-12-02`) of
the three, part 1's figures the same in all and part 2's in the last two; the last ran
once ADR-0053 had moved the grid join to `grid/csg.rs`, `csg.patch` rewritten to match:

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

### What part 1 found

1. **distance** meets every bound on every fixture: its field needs no gradient, so it is
   continuous wherever its operands are, and its band is (1 + 1/√2)·c at every angle. Its
   length along a face is `c` only at 90°, `1.154701`·c at 60° and 120°.
2. **setback** gives Onshape's meaning on F2, its length along a face between `0.993828` and
   `1.006264` of `c`, but its zero set
   moves by `1.081e-4` with a grid's gradients at h 0.25, past 10⁻⁴, and steps by
   `7.920520e-4` where an operand's gradient jumps (F3), past 10⁻⁴ at any h.
3. **offset** fails both: `4.314e-4` and `3.817612e-3`.

## Part 2: the distance meaning through the product

`csg.patch` and `band.patch`, applied by `run.sh` to its copy, make `Node::Blend`'s round
join the chamfer min(a, b, (a + b − c)/√2), its rolling ball's region the bevel's
((a + b − c)/√2 below the smaller), and its band (1 + 1/√2)·c; the rest of the blend's path
is the product's, operands redistanced by ADR-0035's structural choice among it. Every
fixture is built twice, chamfered and by the hard Boolean, at h 0.25 and c 0.45, with
Hermite data, and meshed by `dual_contouring`. The reference is the chamfer, or the hard
Boolean, of the operands' exact distances in f64:

| Fixture | Operation | Property |
| :--- | :--- | :--- |
| L | union of two boxes, no face of one in the other's | concave edges, a bevel adding material |
| slot | a box less a slot through it | convex edges of 90° |
| slab | a box and a slab turned 30° about z | edges of 60° and 120° |
| cylinder | a cylinder cut by a half-space tilted 30° | a curved edge whose angle varies |

Each edge vertex is one where two of the union form's three terms (the operands' and the
bevel's) lie within h/2, the bevel one of them for the chamfer; one clear of corners also
has the third term past h, and each operand's gradient within h of it turning by less than
an edge's would (a cylinder of radius 2 turns by far less, `part2.rs` states the bound). A vertex's
distance from the zero set is |φ|/|∇φ| of the reference.

| Fixture | Sign errors | Fraction off | Bevel crossings, in the fillet group | Bevel normal off (rad) |
| :--- | :--- | :--- | :--- | :--- |
| L | 0 | `5.742e-8` | 341, 341 | `6.144e-8` |
| slot | 0 | `5.722e-8` | 202, 202 | `2.980e-8` |
| slab | 0 | `5.874e-8` | 489, 489 | `2.107e-8` |
| cylinder | 0 | `5.945e-8` | 183, 183 | `4.215e-8` |

`dual_contouring`'s vertices, off the zero set in voxels, the hard Boolean's beside:

| Fixture | All, chamfer | Edges clear of corners, chamfer | All, hard | Edges, hard |
| :--- | :--- | :--- | :--- | :--- |
| L | `0.1750` (20 past 0.1 h) | `0.0000` at 134 | `0.0000` | `0.0000` |
| slot | `0.0683` | `0.0000` at 104 | `0.0000` | `0.0000` |
| slab | `0.2690` (5 past 0.1 h) | `0.0877` at 281 | `0.0000` | `0.0000` |
| cylinder | `0.0992` | `0.0992` at 130 | `0.2113` | `0.2113` |

The vertices past a tenth of a voxel lie where no edge is clear: the slab's farthest at
(`1.9349`, `-1.6011`, `1.4700`), on the box's top where a bevel ends against it beside the
box's own edge, more planes than a cell's one vertex meets; the L's farthest at
(`-2.1279`, `-2.1565`, `1.1250`), outside the first box's own convex edge, `0.1307` from
it and `0.4051` from the second box's corner, where the bevel joins two distances that are
not a plane's and its zero set is curved.

## What the rule finds

1. **distance** meets every bound on every fixture: its field needs no gradient, so it is
   continuous wherever its operands are, and its band is (1 + 1/√2)·c at every angle. Its
   length along a face is `c` only at 90°, `1.154701`·c at 60° and 120°. Through the
   product its Hermite data's signs, fractions and normals on the bevel match the
   reference to f32's rounding, every bevel crossing in the fillet group, and
   `dual_contouring` keeps each bevel edge clear of corners within a tenth of a voxel
   (`0.0992` at most, the cylinder's, where the hard Boolean's own edge is `0.2113`).
   Where a bevel ends against a third face, or joins an operand's own edge or corner, a
   vertex lies up to `0.2690` of a voxel off, as one vertex per cell gives there.
2. **setback** and **offset**: as part 1 found; not run through the product.

## What was not measured

- `setback` and `offset` through the product: they need the operands' gradients in the
  grids' join and the pointwise field, which take values alone.
- The time a chamfer costs against a blend's.
- Asymmetric distances (c₁, c₂); two planes at angles other than 60°, 90° and 120°.
- A union's operand jumping in gradient: for a union the bevel lies outside both operands,
  where a convex operand's distance is smooth, so F3 was set up as an intersection only.
