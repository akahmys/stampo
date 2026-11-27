# A test bed of where operands meet, and HEAD measured on it

Q29a (ROADMAP.md §3, Q29 and Q30), run 2026-11-27 against stampino at the commit
`OUTPUT.txt` names, its plan approved by the owner in the session, one item of it not done
(below). It reads no code from outside the repository. Every figure below is in
`OUTPUT.txt`, one run of:

```bash
sh spikes/q29a-tie-bed/run.sh >> spikes/q29a-tie-bed/OUTPUT.txt 2>&1
```

**Corrected by Q29b** (`spikes/q29b-ties/REPORT.md`, 2026-11-27): M's side below, by six
axis neighbours and outside by the point alone, took a point on a concave edge for inside
and counted its own rounding as outside. By the 27 points of a cube about the point, `edge`
and `flush` have no wrong sign, not 25 and 100, `boss` 143 and `m3` 16288 SDF signs wrong,
and Hermite's signs `boss` 143 and `m3` 493. The figures below are left as run.

## The question

Where, and how often, does HEAD go wrong where operands meet, on each path that reads the
field, at placements on the lattice and off it, against references written apart from the
code? It decides no remedy: it sets what a remedy must make right, and whether the
references can be trusted to say so.

## The rule for deciding, set before measuring

- **The acceptance set**: every fixture and path on which HEAD goes wrong at any placement.
- **The references' fitness**: M's side the same at margins of 10⁻⁶·h and 10⁻⁷·h; and R's
  and N's errors none at the control placements, where every plane face lies at least
  10⁻³ of a voxel from a lattice point. Otherwise the reference is mended first.

## How

Eight fixtures (`src/main.rs`): `stack`, two boxes on one another; `edge`, two touching
along an edge alone; `flush`, a box less a box whose top is the first's; `coplanar`, two
boxes sharing three face planes, intersected; `ring`, a block's four copies about z,
touching side to side at a rounded quarter turn; `row`, five cubes in a row, each its own
width, a decimal, from the last; `boss`, a cylinder standing on a box; `m3`, M3's bracket.
Each at its voxels, M3's fourteen and 0.25, 0.5 and 1 for the rest, and at ten placements:
on the lattice, moved alike along the axes by 0.5, 0.25 and 0.6180339887498949 of a voxel,
and moved unlike by six seeded SplitMix64 fractions. Then a series with no tie but one:
two boxes overlapping by 0, 0.2, 0.6, 0.9 and 1.2, off the lattice.

- **M**, each fixture's intended solid as a closed set (a difference's second taken open),
  in exact arithmetic but for its own rounding: a point inside with its six neighbours
  10⁻⁶·h away is inside, outside if not in the set, else on the boundary and not compared.
- **R**, the same solid with no meeting of faces: `stack`, `coplanar`, `ring` and `row` one
  box; `flush` its cut taken past the top; `boss` its cylinder from below the box's top;
  `m3` the upright's box and the bosses' cones taken down into the plate. `edge` has none.
- **N**, at a Hermite crossing where M finds a plane face across the edge (its side flips
  10⁻⁷ of a voxel either way at the crossing and a quarter voxel beside it), the normal is
  ±e of the edge's axis within 10⁻⁶ rad.
- A **skin** is a mesh vertex in a cell whose eight voxel centres M finds all inside.

The paths: the SDF's signs at voxel centres and its mesh; Hermite data, refused or made, its
signs at corners and its normals; a named mesh, refused or made; a shell of a wall of 1, an
offset by 0.5 out and in, a closing and an opening by 0.5, and thin walls under 1, each set
against R's; `faces_at` at a point of a shared face; each fixture's B-rep.

**Not done, the owner approving**: a named mesh's groups counted against R's. A union names
each operand's faces apart, so the count differs from one box's by construction.

## What it found

**The references.** M changes no side between its margins: `M unsure` none. Skins and N
are none at the control placements, after two corrections made while running it: a skin
was first a vertex a quarter voxel inside along each axis, which took a convex corner's
own vertices for one, then a whole voxel, which took those beside a concave crease; N's
plane was first judged 10⁻³ of a voxel either way, which took a cylinder's side for a
plane. R is not none at the control placements, for the second problem below.

The figures part into two problems.

**I. Where φ is zero off the solid's boundary.** Where operands touch on a face, φ is zero
along it though it lies inside; where a cut is flush with a face, zero over the cut though
it lies outside. A sample or a bisection's point on such a face goes wrong, so only at the
placements whose faces meet lattice points:

- The SDF's signs are wrong on `stack` (283), `edge` (25), `flush` (100), `ring` (70),
  `boss` (151) and `m3` (16475), and a skin is meshed inside on all but `edge`, `coplanar`
  and `row` (`m3` 34696 vertices over 12 runs).
- Hermite data is refused on `flush` (3 runs), `ring` (3) and `m3` (10), and its signs are
  wrong on `stack` (283), `edge` (25), `boss` (151) and `m3` (519).
- No normal N checks is wrong, on any fixture or placement.

**II. Where φ is no distance.** A union's φ inside is the depth in its deepest operand,
shallower than the solid's near where operands meet; a difference's outside is shallower
near its cut. Every path that takes φ for a distance within the band goes wrong there, at
any placement, with no tie: two boxes overlapping by 0.2 hold their middle at φ −0.1637
though the solid is 2 deep there, and an inward offset by 0.5 parts them, as it does
overlapping by 0 and 0.6, not by 0.9 or 1.2; one box keeps its middle inside. Touching is
its extreme, φ zero, where it meets I.

- An inward offset and an opening differ from R on `stack`, `ring`, `boss` and `m3` at
  every placement kind: at the shared face's middle the inward offset is outside in all 30
  runs of `stack`, `ring` and `boss` and in 123 of M3's 140, R's at most in 6 of `ring`'s,
  where the voxel nearest lies within the offset of a face.
- An outward offset and a closing lid a flush cut: `flush` differs from R in 29 runs and 25.
- A shell differs from R in 76 of M3's runs, and in 63 runs of the control placements over
  all fixtures, by 1470 voxels. Why is **unverified**: the shell takes the solid's φ within a
  thousandth of its wall of the surface.
- Thin walls under 1 are fewer than R's in 10 runs of `row`, unexplained.

ADR-0032 measured a union's φ within the band as near the distance, within a voxel, on a
union whose operands neither touched nor met shallowly; its decision to take φ for the
distance within the band covers that range alone.

**The rest.** A named mesh is made at every run. Every fixture's B-rep is made; a union's
parts are written apart (ARCHITECTURE.md §6), so its faces are not set against R's.
`faces_at` names a face for a point inside the solid on a shared face, as
`extrusion#0:top` on `stack`'s.

## What it decides

**The acceptance set**, by its rule: for I, the SDF's signs and skins and Hermite data's
refusal and signs on the fixtures above; for II, the offsets, opening and closing on
`stack`, `ring`, `boss`, `flush` and `m3`, the shell on those and `row`, and the overlap
series.

**The references' fitness**: M, the skins and N are fit. R's errors at the control
placements are II's, not the reference's: found directly at the shared face's middle, over
the flush cut and in the overlap series; the shell's and thin walls' are not explained.
A rule for a sample's sign leaves II wrong, and a remedy for II that measures distance
from the mesh needs I right first, the mesh holding a skin.

## What it did not measure

Normals where M finds no plane face, and so a cylinder's, a cone's or a torus's; normals at
the runs refused; thickenings, scrolls and TPMS; `faces_at`'s right answer, which nothing
defines; a fused B-rep; a difference's or an intersection's overlap series; any time.
