# ADR-0038: A mesh's triangle is named by the face deciding its edge's crossing

- **Status**: Accepted
- **Date**: 2026-11-19

## Context

A solver given a mesh needs its boundaries: which triangles lie on which face. stampino's
mesh (`surface_nets`, ARCHITECTURE.md §5.1) named none, and binary STL holds no name.
Hermite data already named each crossing by the face deciding it (§5.4), and
`stampino-brep` named each B-rep face `n<node>/c<j>/f<k>` (§6). ROADMAP.md §3 asked, as
Q19, how a triangle where faces meet is named, and how its names match the STEP faces.

The human approved the plan on 2026-11-19. It put the mesh's names in the B-rep's scheme
(N1), named by stampino, with no new file format: a mesh for each face, each written as
binary STL. It fixed, before measuring, how a rule is chosen (REPORT.md §A).

Q19's spike measured on 2026-11-19 (`spikes/named-faces/REPORT.md`):
- **R1 was chosen** by the rule set before: the face deciding the crossing on the edge a
  quad is made from. Its largest error in a face's area was 9.4652e-2 at a voxel of 0.5
  and 4.4124e-2 at 0.25, against R2's 1.0965e-1 and 5.2660e-2 and R3's 1.7201e-1 and
  8.7097e-2. No rule named a triangle farther than a voxel from every edge wrongly.
- **Every B-rep face read back lay on one SDF face**, of 14 shapes. 12 were one to one; a
  thickening's 42 faces lay on 4, and a scroll whose law had knots inside, 18 on 10.
- **The two schemes number alike faces otherwise.** A clockwise rectangle's f1 and f3 were
  its sides 2 and 0; a revolution's f0 was its edge 3; a grid's c1 and c2 were
  `copy 1 of #2/copy 0 of #1` and `copy 0 of #2/copy 1 of #1`. `stampino-brep` winds a
  profile anticlockwise and orders a node's copies by angle, then general part; the SDF
  keeps the profile's order and the graph's path.
- **R1 cost 1.0653 to 1.1114 µs a quad**, 151.923 ms for 285232 triangles, against 89.905 ms to
  evaluate and mesh them.

So N1 needs the B-rep's winding and ordering in stampino, beneath `stampino-brep`
(ARCHITECTURE.md §2): either a second copy of them, which PLANNING.md §2 item 4 forbids,
or moving them down.

## Decision

The human decided (2026-11-19):

1. **A triangle is named by R1**: both triangles of a quad by the face deciding the
   crossing on the quad's edge, found as Hermite data finds it and named as its group is.
2. **A face has one name, the SDF's**, in the mesh, in Hermite data and in the STEP:
   `stampino-brep` writes each B-rep face under the name of the SDF face it was built
   from, in place of `n<node>/c<j>/f<k>`. Of the three proposals put, this one (C) was
   chosen as the cleanest: one scheme, and no table between two. The others were the
   mesh taking the B-rep's names, its winding and ordering moved down into `stampino`
   (A, the plan's N1), and the mesh keeping the SDF's names with `stampino-brep` giving a
   table from its faces to them (B, the one recommended, which broke no output).

## Consequences

- **The STEP's face names change**, a break for a user reading them (CHANGELOG.md). Its
  bytes for the same graph are otherwise unchanged, the order of its solids and faces
  among them.
- **`stampino-brep` names each face as it builds it**: the face of the shape it comes
  from, numbered as the SDF numbers it, through a winding or an ordering of its own, and
  the path of the instance it is a copy of, as Hermite data takes it. Pieces of one face,
  a difference's, a fusion's, a thickening's patches and a scroll's pieces between its
  laws' knots, share its name, so Q19's many-to-one shapes are named with no exception.
- **The mesh's faces with no B-rep** (a blend's fillet, a shell's inner surface, a TPMS
  sheet) are named as Hermite data names them, and no STEP holds them.
- **Done so far** (2026-11-20). The SDF names a face from its number alone
  (`ShapeField::face_name`), and one function makes every name (`named::face_name`).
  `stampino::FaceNames` gives each shape instance's names, its path the SDF's walk's,
  found by the node and its placement's value, so that the B-rep's walk, which numbers its
  placements in another order, never decides a path. The builders number their faces by
  the SDF's numbers: a profile wound the other way by its edges' given numbers, a
  revolution of a polygon by the edge arris records each face was turned from, a
  thickening's 42 patches by a table. The human chose (2026-11-20) to keep the SDF's
  names for a thickening's ends, its sides + and −, over making the SDF name its edges t0
  and t1, which it numbers but never decides, its nearest point's t found by a search that
  stops short of 0 and 1: Hermite data's names stay as they were. Since 2026-12-29 the search
  gives an end as itself (ADR-0012), and the SDF names what lies past it `edge t0` or `edge
  t1`: the owner chose anew that the B-rep's half-cylinder at each end be named so too, 8 of a
  thickening's 42 faces. Every triangle of Q19's
  14 shapes, read back by OpenCASCADE, carried the name of the face deciding the field at
  its centroid (`crates/stampino-brep/tests/names.rs`), and every name, `−` among them, read
  back whole (`tests/occt.rs`).
- **Accepted** (2026-11-21, ROADMAP.md): at voxels of 0.5 and 0.25, each named face's area
  lies within 0.1 and 0.05 of the exact face's for a cylinder, a box and a tube, largest
  9.4652e-2 and 4.4124e-2, and within 0.25 and 0.15 for three copies of a small box
  turned off the voxels' axes, 2.0096e-1 and 1.2913e-1, the owner choosing a bound for
  each (`crates/stampino/tests/acceptance_m4b.rs`); a STEP read back names its faces as
  the named mesh does, alike for those four shapes, and for M1's volute and M3's bracket
  the mesh's names among the STEP's, 48 of 50 and 30 of 37, their narrowest faces crossed
  by no quad's edge at 0.5 (`crates/stampino-brep/tests/acceptance_m4b.rs`). M1's
  impeller, whose named mesh took 230 s at 0.5, is left out (ADR-0043).
- **Not measured, and so not claimed:**
  - a B-rep face's name on shapes past Q19's 14 and their deflections, where a centroid
    near an edge may lie on the other face's side;
  - a shape at the evaluation's budget; R1 on TPMSs; R1 on blends and shells against a
    reference worked out apart, the first unit having only found a blend's fillet and a
    shell's inner surface among the mesh's names (2026-11-20,
    `crates/stampino/tests/named.rs`);
  - whether any solver reads the names.
