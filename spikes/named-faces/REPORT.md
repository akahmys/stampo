# Q19: how is a mesh's triangle named by the face that made it?

The spike of ROADMAP.md §3, Q19, run 2026-11-19 against stampino at 79c567f, in the release
profile. Its plan was approved by the human in the session, the rules, the reference and
the measure set before anything was measured. Every figure below is printed in
[OUTPUT.txt](OUTPUT.txt), the run timed by `scripts/audit/timed.py`. Nothing from outside
the repository was read; OpenCASCADE's DRAWEXE was run as a program, its source never
read (AGENTS.md S1).

## How it runs

The face deciding the field at a point is stampino's own (PLANNING.md §3 item 4), through
[probe.rs](probe.rs), which is put into a copy of the tree and never into the repository's
crates:

```bash
mkdir -p out/named-faces/copy
git archive HEAD | tar -x -C out/named-faces/copy
cp spikes/named-faces/probe.rs out/named-faces/copy/crates/stampino/src/probe.rs
# then, from out/named-faces/copy, its own edit_all.py adds to crates/stampino/src/lib.rs,
# after `pub mod stl;`: `#[doc(hidden)]` and `pub mod probe;`
cargo build --release --manifest-path spikes/named-faces/Cargo.toml
./scripts/audit/timed.py --wait spikes/named-faces/target/release/named-faces
```

`probe.rs` names a face as Hermite data names its group (`hermite.rs`, `cross`), and gives
the edges where the SDF changes sign in the order `surface_nets` makes its quads, two
triangles each; the program asserts that count against the mesh's.

## Summary

- **The rule set before measuring picks R1**, the face deciding the crossing on the edge
  the quad is made from. No rule names a triangle lying farther than a voxel from every
  edge otherwise than the reference does (far-wrong 0 for each). The largest error in a
  face's area, over the cylinder, the box and the tube, is R1 9.4652e-2, R2 1.0965e-1 and
  R3 1.7201e-1 at a voxel of 0.5, and R1 4.4124e-2, R2 5.2660e-2 and R3 8.7097e-2 at 0.25:
  R1's is the smallest at both, and each rule's falls as the voxel halves.
- **The mesh's own area is short** by 3.1803e-2 of the cylinder's to 7.3859e-2 of the
  box's at 0.5, and 1.5174e-2 to 3.6589e-2 at 0.25: surface nets cut the edges. The
  naming's error lies on top of it.
- **Every B-rep face read back lies on one face of the SDF.** Of 14 shapes written as STEP
  and read back by DRAWEXE, each triangle's centroid named by stampino's deciding face, no
  B-rep face holds triangles of two SDF faces. 12 are one to one. A thickening is not: the
  plate's 42 B-rep faces lie on 4 SDF faces. Nor is a scroll whose law has knots inside:
  its 18 B-rep faces lie on 10, each side cut in two. A scroll whose laws have none is one
  to one (26 faces).
- **The numbers differ**: the same face is numbered otherwise by the SDF and the B-rep.
  A clockwise rectangle's B-rep faces f1 and f3 are its sides 2 and 0; a revolution's f0
  is its edge 3; a grid's copies c1 and c2 are the SDF's `copy 1 of #2/copy 0 of #1` and
  `copy 0 of #2/copy 1 of #1`. A name matching the B-rep's is so not the SDF's face number
  renamed.
- **R1 costs about a microsecond a quad** (1.1114 at 0.5 to 1.0653 µs at 0.0625), its time
  in proportion to the mesh: 151.923 ms for 285232 triangles, against 89.905 ms to
  evaluate and mesh them. Not run at the evaluation's budget.
- **The whole run:** 5.19 s, its largest resident memory 98123776 bytes, the load 1.71 at
  its start.

## A: three rules against the exact solid

| Rule | A triangle's name |
| :--- | :--- |
| R1 | the face deciding the crossing on its quad's edge, found by bisection between the two voxel centres as Hermite data finds one (160 steps at most, until the bracket is below an `f32`'s spacing); both triangles of a quad alike |
| R2 | the face deciding its centroid |
| R3 | the face deciding most of its three vertices; where all three differ, the one of the lowest shape's place and face number |

The reference (TESTING.md T8) is worked out in closed form, apart from the code: the face
of the exact solid, each a bounded plane, cylinder or annulus, nearest the triangle's
centroid. The fixtures are a cylinder of radius 5 from z = 0 to 10, a box 8 × 6 × 4 about
the origin, and that cylinder less one of radius 3 from z = −1 to 11, each at a voxel of
0.5 and 0.25; a triangle is near an edge where its centroid lies within a voxel of one.

Set before measuring, from the plan:
1. A rule naming any triangle not near an edge otherwise than the reference is dropped.
2. Of the rest, the one whose largest |A_named − A_exact| / A_exact over every face of
   every fixture is the smaller at both voxels is taken; one whose error does not fall as
   the voxel halves is dropped.
3. Within 10 % of each other, R1, which is Hermite data's own search.

| Voxel | Triangles (cylinder, box, tube) | Near an edge | R1 | R2 | R3 |
| :--- | :--- | :--- | :--- | :--- | :--- |
| 0.5 | 4464, 1664, 5936 | 556, 528, 916 | 9.4652e-2 | 1.0965e-1 | 1.7201e-1 |
| 0.25 | 17856, 6656, 23744 | 1148, 1104, 1884 | 4.4124e-2 | 5.2660e-2 | 8.7097e-2 |

Not near an edge, every rule agrees with the reference. Near one, R2 always does (near-wrong
0): the reference and R2 both take the centroid, which is why the plan measured areas, not
agreement. R1 differs from it on 16, 0 and 36 triangles at 0.5, R3 on 64, 144 and 84. R1
and R2 name the box alike, its area by face the same; R1's lead is on the round faces,
the cylinder's ends 3.9883e-2 against 4.3988e-2 and the tube's 9.4652e-2 against
1.0965e-1. R3 gives an end of the box 1.7201e-1 too little, a vertex on the edge taking the
side.

## B: the B-rep's faces and the SDF's

Each shape is built by `stampino_brep::brep`, written by `Brep::step` and read back by
`stampino_brep::read` through DRAWEXE, at the deflection the program states; each
triangle's centroid is named by the face deciding the field there, and the triangles are
counted by their B-rep face's name. The table gives what OUTPUT.txt prints whole.

| Shape | B-rep faces | Triangles | One to one |
| :--- | :--- | :--- | :--- |
| cylinder | 3 | 196 | yes |
| box (anticlockwise) | 6 | 12 | yes |
| box clockwise | 6 | 12 | yes, sides renumbered |
| ring (a polygon turned) | 4 | 260 | yes, edges renumbered |
| curve extrusion | 6 | 188 | yes |
| sphere | 2 | 6074 | yes |
| tube (a difference) | 4 | 356 | yes |
| common (an intersection) | 3 | 152 | yes |
| circular pattern of 3 | 18 | 36 | yes |
| grid, two linear patterns | 12 | 496 | yes, copies renumbered |
| transform | 8 | 20 | yes |
| plate (a thickening) | 42 | 1232 | no: on 4 SDF faces |
| scroll | 26 | 2566 | yes |
| scroll, a law with knots inside | 18 | 880 | no: on 10 SDF faces |

A difference's and an intersection's faces keep the operand's name on both sides: the
tube's inner face is `n1/c0/f1` in the B-rep and the inner cylinder's side in the SDF.

## C: R1's time

| Voxel | Triangles | Evaluate and mesh (ms) | R1 (ms) | R1 a quad (µs) |
| :--- | :--- | :--- | :--- | :--- |
| 0.5 | 4464 | 1.657 | 2.481 | 1.1114 |
| 0.25 | 17856 | 5.424 | 9.372 | 1.0497 |
| 0.125 | 71296 | 22.528 | 38.144 | 1.0700 |
| 0.0625 | 285232 | 89.905 | 151.923 | 1.0653 |

One run each, timed inside the program; the run as a whole by `timed.py`.

## What it did not measure

- A shape at the evaluation's budget, 2²² regions.
- Blends, shells and TPMSs, which have no B-rep: R1 names their fillet, inner surface and
  sheet by the deciding step, as Hermite data does, untested here.
- Whether a solver reads names given this way: no solver was run.
