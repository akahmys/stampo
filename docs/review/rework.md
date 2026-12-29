# The rework register

The whole code's rework (ROADMAP.md §1, set by the owner on 2026-11-25), its register: each
place where the code handles a thing ad hoc, then each place where work could run in
parallel and does not. It is the rework's working record, removed when the review closes;
what it finds lands as units of their own, each planned and approved, each change tested
and one that breaks a user in CHANGELOG.md.

Read on 2026-11-25 by the session, at commit 141fd16: every production file of
`stampo-param`, `stampo` and `stampo-brep` and of `xtask`, test modules left out,
11 996 lines of code once comments and blank lines are left out. `stampo-brep`'s
`kernel.rs`, `read.rs`, `step.rs`, `fuse.rs`, `intersection.rs`, `cylinder.rs`,
`extrusion.rs`, `difference.rs` and `fit.rs` were read by their functions and constants
alone, `xtask` as the measuring program it is. Line numbers are those of the files at
141fd16.

## Criteria

| Mark | Handling counted as ad hoc |
| :--- | :--- |
| **C1** | One purpose served by two mechanisms or more: two helpers, two constants of one meaning, one rule written in two places |
| **C2** | A constant or tolerance with no derivation stated, or absolute where the unit of length makes it relative |
| **C3** | A case decided by kind where a general rule would do, or one rule applied differently to two forms of one thing |
| **C4** | A case that cannot happen reported by a made-up error, whose fields say nothing true |
| **C5** | A fallback or a retry that hides a failure |
| **C6** | Work done and discarded at each call: a value built to be dropped, a buffer allocated, a walk repeated |
| **P** | Work on one thread that could run on several, its share of a whole run measured by `sample` (ADR-0023) |

A finding marked **to verify** is read from the code and not yet shown by a run; its
unit first writes the test that fails.

## Measurements

Whole runs profiled with macOS `sample` in the dev profile, by `out/named-par` and
`out/profile` (2026-11-25, uncommitted):

- **M1's impeller's named mesh at 1**, 40 s sampled before its edges ran in parallel: all
  29 048 of the main thread's samples under `Asked::face`, 25 934 under `Ruled::ends`,
  10 007 with an `EvalError`'s drop at the top of the stack.
- **M1's impeller's Hermite data at 1** (23.3 s, 218 s of CPU, already in parallel): of
  56 796 samples, 5716 waiting, 9422 dropping an `EvalError` and 21 265 in allocation
  (`malloc`, `free`, a `Vec`'s growth, and `mach_absolute_time` under `free`).
- **A row of 10 000 cubes' named mesh**: 4.641 s, of which `surface_nets` took 1.442 s
  on one thread, until R10.
- Already parallel or not costly, so no unit: M1's impeller's SDF at 0.5, 3.197 s with
  25.72 s of CPU; its B-rep, 0.116 s.

## What it finds, by the unit proposed

### R1. A node's role in one place

**Done (2026-11-25).** `Node::role` decides once what a node does in making a solid, and
the fourteen places that decided it apart take their cases from it, among them
`Node::kind`, `Node::has_brep` and `stampo-brep`'s `difference::counts`, which the
register missed. A node's operands are one list, each with the kind it must make, which
`Node::operands` and `Graph::add` read; `Node::operand_kind` is removed (ADR-0012, amended
2026-11-25).

### R2. Errors and the cost of each point

- **C4, to verify.** `stampo-brep`'s `solid` and `instance::instances` refuse as
  `BrepError::Unsupported` the roles a `Brepable` holds none of: a blend, a TPMS, a shell,
  a node making no solid (ADR-0012, amended 2026-11-25).
- **C6.** 48 `ok_or(Error::…)` build their error at each call, 10 in `curve.rs`'s de Boor
  loop (49–53, 111–160).
- **C6.** Each evaluation allocates a buffer:
  - `curve.rs` `point` 23–25, `law.rs` `value` 29–37 and `path.rs`'s `point` and
    `tangent`, each a de Boor buffer;
  - a thickening's nearest point evaluates both paths at each step of its search
    (`surface.rs` 66–72, 115–126).
- **C6.** `field.rs` `Memo` 414–433 is a `Mutex<BTreeMap>` keyed by a point's bits. It is
  never emptied and shared by every thread that evaluates a profiled shape. Its hits are
  not measured.
- **C6.** `curve.rs` `outward_off_axis` 505–570 runs a whole search (512), then a second
  over the spans off the axis (548). It does this for every point of a revolved curve
  touching the axis, a sphere's among them. Not measured.
- **C4.** A case that cannot happen is reported as `UnknownNode` or `NoNormal { at: [0; 3] }`:
  - `point.rs` `placed`, `two`, `mesh_step`;
  - `instance.rs` 82–83, 183, 273, 382, 385;
  - `hermite.rs` 124; `named.rs` 218;
  - `graph.rs` 93–97, where a number's error is mapped to `UnknownNode`.
- **Done (R2a, 2026-11-26):** de Boor's rows are held on the stack, room for
  `MAX_DEGREE + 1`, so a point, a tangent and a law's value allocate nothing; `point_into`
  and the two `Cell<Vec>` buffers of `nearest` and the axis search are removed. M1's
  impeller's Hermite data at 1 (`sample`, release): allocation was 66% of the samples
  (129 740 of 195 239), from `curve::point` and `blend`, and is 2.7% (2 850 of 106 690);
  unsampled, 15.7, 18.8 and 16.3 s were 13.6, 13.9 and 14.0 s, and in the dev profile
  23.3, 28.8 and 30.6 s were 21.4, 22.3 and 22.3 s. An error's drop is 16% of the dev
  profile's samples but 1.4% of release's at HEAD, 3.1% after. Filling the rows with zero
  (`memset`) is 4.4%, left. A test evaluates a curve and a law of degree `MAX_DEGREE`,
  which none did; one degree more, unchecked, is refused as `InvalidCurve`. That no
  evaluation allocates is held by no test, the profile being its check (the owner,
  2026-11-26). Left for R2b to R2d: the `ok_or` sites, `Ruled::nearest`'s allocation and
  the search on both paths; `Memo` and `outward_off_axis`, measured first; the cases that
  cannot happen.
- **Done (R2b, 2026-11-26):** de Boor's `blend` reads its knots and rows through `Option`,
  one `EvalError` made only where the spline does not fit, by `match`, since `ok_or` makes
  and drops one at every point; a search's brackets are a sorted `Vec`, in a set's order,
  and its samples' room is taken first. M1's impeller's Hermite data at 1 (`sample`,
  release): an error's drop was 3.1% of the samples and is none, allocation 2.6% and is
  0.5%; by `timed.py`, one after the other, 14.83, 14.50 and 14.43 s were 12.70, 12.89 and
  12.62 s, CPU 132.5 to 133.3 s 117.3 to 117.6 s. The eighteen fixtures' digests are
  unchanged. `git grep -cE "ok_or\((EvalError|Error)::"` over `crates/*/src/*.rs` gives
  27 at HEAD, 18 after; the 48 counted here was not found again, and the 18 left cost no
  sample. The search on both paths is not waste: `Ruled::nearest` is 89% of the samples,
  `Ruled::ends` 77%, but S(s, t) needs both paths at every t, and fewer steps or a cache
  of them changes the bits. Left: the rows' zeroing (`memset`, 4.4%),
  `Meridional::parameter`'s Clenshaw (16%), `Memo` and `outward_off_axis`.

**Check:** the bits unchanged; the profiles above, taken again. The plan of the unit sets
the share it must remove.

### R3. One profile, one axis rule, one crossing rule

**C1.** A profile is a polygon or a curve. A polygon is a curve of degree 1
(`Curve::polyline`). Each form has its own field and faces:

- `field.rs`: `Closed` 67–134 against `Profiled` 147–234;
- `scroll.rs` `Shape` 48–140;
- `sweep.rs`, a sweep's `Shape` and a loft's `Blended`, each at its distance and its nearest
  edge;
- `sdf.rs` 15–149 against `curve.rs` 446–570.

**C3.** The two forms are checked apart, and differently:

- **Crossing:** a polygon is refused when added (`check_profile`, `GraphError::Crossing`).
  A curve is refused only when evaluated, on its samples (`curve.rs` `orientation`
  387–406, `EvalError::Crossing`).
- **Axis:** a curve meeting the axis in two runs is refused when added
  (`meets_axis_in_one_run`). A polygon doing so is accepted by the graph and by the SDF,
  and refused by the B-rep (`stampo-brep` `revolution.rs` `off_axis` 108–128). Both as
  said here (`spikes/r3-profile`, 2026-12-27).

The shoelace sum was written twice since R8, in `sdf.rs`'s `turn` and `stampo-brep`
`profile.rs`'s `turns_anticlockwise`.

Whether one form can serve both was Q47, answered by `spikes/r3-profile` (ADR-0012, amended
2026-12-27): one type in front, a polygon evaluated as before and a curve by its spans.

- **Done (2026-12-27):** `region.rs` stands in front of every profile; both forms are checked for
  crossing and at the axis when added; the shoelace sum is `sdf::turn` alone; a curve's
  sensitivity past a corner is mended, a loft's and a bent span's among them.

### R4. One placement

**C1, C3.**

- A placement is an angle about z and a row of `Affine`s (`instance.rs` `Place` 27–42,
  `transform.rs` `Rotation`, `Affine` and `Placement`). A circular pattern keeps the
  angle; a linear pattern and a transform fold into a row.
- A TPMS refuses a row but not an angle (`instance.rs` 177–179).
- `Placement::bounds` takes the band off and puts it back for an `Affine` (264–266), but
  not for a rotation alone (261–262).
- `Rotation::bounds` and `Affine::bounds` each turn a box's corners.
- The matrix helpers `product`, `times` and `times_transposed` sit beside `vector.rs`.

**Check:** the bits unchanged, unless the unit's plan shows a change and its ADR.

- **Done (2026-12-27, ADR-0017):** `Place` and `Placement` serve the SDF and the B-rep; a
  shape's box is placed one way; a transform's map and its tangents are one formula; a TPMS is
  placed as a shape is. The angle beside the general part stays, by ADR-0017's measurement.
  The matrix helpers stay in `transform.rs`, their one user, generic over the dual number.

### R5. One walk of the instances

**C6.** One evaluation walks a graph's instances several times:

- `instance.rs` `uses`; `parts`, again in `within_budget`;
- `band.rs` `widened`;
- `point.rs`'s `uses` and `paths`;
- `bounds.rs` `reached_bounds`.

Within it, `uses` 232–237 takes a circular pattern's copies apart from `parts`, which
gives the same. **C1:** `stampo-brep` `instance.rs` `instances` 102–155 walks them a
second way, with its own `Instance`, kept in step by a comment (87–88).

**C3, to verify.** `Source::Shape` names the node and the angle but not the row
(`source.rs` 16–27, 48–56). So two copies of a linear pattern give the same `Source`.
(Removed with the sources' grid, 2026-12-25, ADR-0060.)
`source_at` and `placement_at` look the voxel up alike; `evaluate_with_sources` repeats
`evaluate`.

- **Done (2026-12-27, ADR-0017):** `Placements::parts` says what a node's parts are, to the SDF
  and the B-rep; `Walked` holds one walk, read by the budget, the band, the grid, the kept
  meshes, the pointwise field and the names. A box followed down every path took about three
  times as long at each level of nested offsets, and is made once an instance; `sensitivity` found its meshes
  by another walk's places, giving a TPMS's body's value for its sheet's, and is mended.

### R6. Normals found numerically, and their fallbacks

- **C5, C2.** A crossing's normal (`hermite.rs` `cross` 198–231) is tried in turn:
  1. the dual gradient, if it is a unit;
  2. else the face's normal;
  3. else differences at 1e-3·h;
  4. else differences at 1e-2·h (`DIFFERENCE_STEPS` 422).
- **C5.** `inner_normal` 412–415 falls back to the mesh's nearest point.
- **C1.** A crossing's group and name are worked out in `cross` (223–230) and again in
  `group` (287–299). `asked` and `kept` are one constructor twice (47–57, 324–332).
- **C1.** `stampo-brep` `blade.rs` writes a thickening's field again (`phi` 103–106,
  beside `field.rs` 40–43). Its gradient and frame are differences at 1e-5 and 1e-6
  (109–119, 78–95).
- **C1.** A TPMS sheet's face normal comes from the mesh, its dual gradient from the
  analytic foot (`tpms.rs` 171–196).

- **Untested, found by R8a's breaks:** a ruling's derivative with its two weights
  swapped (`surface.rs` `along`) and a shell's `away` reversed (`shell.rs`) fail no test;
  they keep their hand-written arithmetic until a test holds them.

Whether one normal can serve every output was Q49, answered with Q48 by `spikes/r6-normals`
(ADR-0020, amended 2026-12-28): the exact gradient of the deciding term, an offset's or a
shell's at its foot, the mesh's direction kept for a foot on an edge alone.

- **Found with R4 (2026-12-27), a defect.** A TPMS's crossings' normals are now and then the
  mesh's, not the surface's: of unplaced sheets at five periods off the
  lattice, voxel 0.5, at most 6 of 3567 on the gyroid of period 10.37, by up to 0.193 rad on
  the diamond of 7.3 (`tests/tpms.rs`'s check). Two causes, by trials before
  R6's spike whose output was not kept: at those crossings the foot is found, but the edge
  grazes the surface and the right normal points slightly against it, so it is dropped for the
  mesh's; and a sheet nearly as thick as its radius of curvature allows settles too slowly for
  the 200 moves.
  A cylinder less a gyroid sheet of period 4 and thickness 1.23, at a voxel of 0.25, is
  refused Hermite data by `NoNormal` at one crossing, before R4 as after.
- **Done (2026-12-28, ADR-0020):** the four ways are one, the exact gradient at the foot; the
  group is worked out once; the two swaps above now fail a test. `blade.rs`'s own field is left:
  only the sign of its gradient is used, to orient a patch.

### R7. Searches and their tolerances

**C1, C2.** Five searches, each with its own stopping rule, the sixth, `offset.rs`
`Nearest`'s rings, `pentola`'s since 2026-12-27 (ADR-0060):

- `curve.rs` golden section and `refined`;
- `map.rs` `solve`;
- `foot.rs`;
- `hermite.rs` `bisect`;
- `stampo-param` `interpolate.rs` `eliminate`.

Constants with no derivation stated:

- `curve.rs`: `Search::DEFAULT` (16 samples, 200 steps, 1e-10); `refined`'s 1e-4, 60
  steps and 1e3·ε.
- `stampo-brep`: `SAME_POINT` 1e-9, four times (`nurbs.rs` 18, `blade.rs` 47,
  `scroll.rs` 48, `sweep.rs` 45); `CELL` 1e-6; `SAME_KNOT` 1e-12; `clear.rs`'s `MARGIN` 1e-7 and
  `BELOW` 1e-12.

**C2.** These are absolute, in the graph's unit or in millimetres, where ADR-0019's unit
makes a length relative. Spline evaluation is written four times: `interpolate.rs`
`basis`, `curve.rs` de Boor, `clear.rs`'s blossoms, and arris. Which constants follow
from the unit was measured by `spikes/r7-nearest` (ADR-0012, amended 2026-12-28), lengths
scaled by powers of two: `foot.rs`'s `ON_FACE` alone changes an output, set against 1 + |x|;
the B-reps are the same from 2^-16 to 2^16 and refused past that. `foot.rs`'s `NEAR` 1e-9 is an
absolute length too, and changed none.

- **Found with it, a defect.** `curve.rs`'s 16 samples a span miss nearest points at high
  degrees and uneven weights, with no error, and so do the searches along a path on a map or a
  ruled surface. For a curve the spike measured a search that misses none, which the owner
  chose; the others' was measured by Q51's spike and mended with it (ADR-0012).
- **Done (2026-12-28):** a curve's nearest point by its slope's Bernstein coefficients, 16
  samples, 200 steps and 1e-10 left to the other searches until Q51's unit; `ON_FACE` set against the shape's
  own length; `SAME_POINT` written once; `clear.rs`'s blossoms and products in
  `stampo_param::bernstein`, which both use. The B-rep's tolerances keep their values;
  `refined`'s went with Q51's unit.

### R8. Small shared pieces

**C1.**

- **Done (R8a, 2026-11-25):** the vector helpers and √3 in `stampo::vector`, which
  `stampo-brep` uses, and 8 hand-written sites of 3 components in 4 files through them,
  each the same arithmetic in the same order; the 15 files counted here were not found
  again by any search. A box's hull was gathered at the retrospective after R1. A voxel's
  place in space was left: `Settings` while evaluating and a grid's `meta` once read are
  two inputs, not one purpose served twice.
- **Done (R8b, 2026-11-26):** a grid's shared operations. `LEAF_VOXELS` is brodo's;
  `LEAF_EDGE` stays, brodo's `TileLevel::Lower.edge()` being no `const`, a test holding
  them equal, and two literals found by `git grep -nwE "512|8|7"` over
  `crates/stampo/src/*.rs` go through it (`region_origin`'s 7, `tpms.rs`'s
  `step_by(8)`). A leaf's fate: three of the four already called `layers::fate`, and
  `offset.rs`'s `prune` does now. Each tile set: the six of `git grep -nE
  "tile_numbers\(\)"`'s 15 lines that set every tile of a grid go through
  `layers::set_tiles`. An inner grid is meshed by `mesh::grid_mesh` with a transform, no
  `Sdf` dressed; `nets` and `world` take the transform. The eighteen fixtures' digests
  are unchanged. A leaf's flags keep their `Mutex<BTreeMap>`: brodo has no update writing
  two fields at once, `par_reduce` only reads, and a second pass would search the mesh
  twice; the map is keyed by origin, so its result does not depend on the threads.
- **Done (R8c, 2026-11-26):** sources and shells. Sources on or off are an `Option`:
  `layers::Tag` and `layers::Sources` name `Option<u32>` and `Option<Box<Grid<u32>>>`,
  `layers::Kept` is removed and `Layers::new` takes whether to keep them; the 28 lines of
  `git grep -nP '(Sources|Tag|Kept)::(On|Off|Sdf|SdfAndSources)\b|\.kept\(\)|Layers::(new|empty)\('`
  over `crates/*/src/*.rs` at 37caed0 changed. `lib.rs`'s `Kept`, a mesh kept for
  Hermite data, is another purpose and keeps its name. A shell's wall and its dual take
  where a point lies from `Hollow::side`, its two bounds written once. A B-rep's faces
  are counted by one `Written`, before any solid is built and again as each is: a comb
  less a box across its teeth is counted 60 faces and built with 78, so the second
  count stays, and a test of 1024 such copies holds it, which none did. The eighteen
  fixtures' digests are unchanged.
- **Done (R8d, 2026-11-26):** `stampo-param`'s checks. Every number a node holds, and
  every list of them, is checked finite by one `node::finite_number`, by name through
  `finite`, in a list through `finite_all`: `git grep -nE "is_finite\(\)"` over
  `crates/stampo-param/src/` found 9 lines in `node.rs` and 19 in the crate at d2c1ff4,
  and leaves one checking a node; those of `expr.rs`, `interpolate.rs` and `law.rs`'s
  interpolation check other inputs. A Transform names its part not finite. `lipschitz ≥
  1` is checked by one `at_least_one_lipschitz` (`git grep -n "lipschitz < 1.0"`: 2, now
  1). A reader's limit on a list, which held every list of a curve and a law already, is
  named for them, `ListEntries` (ADR-0043), a test holding those lists to it. The breaks found that no test held a
  curve's points finite; `tests/finite.rs` holds every value and every list.

**Check:** the bits unchanged.

### R9. The public API

**C3.** What reads as internal is public:

- `Placements`, `MAX_PLACEMENTS`, `Affine`, `copy_angle` and `pub use brodo`;
- the modules `curve`, `law`, `map`, `path`, `surface`, `scalar` and `sdf`, whole.

The unit decides what a user needs and records each removal in CHANGELOG.md.

- **Done (2026-12-28, ADR-0062):** what `stampo-brep` and the tests alone take is in
  `stampo::internal` and `stampo_param::internal`, hidden from the documentation, whose items
  are 47 where they were 77, and 74 where they were 91. The evaluators of curves, laws, maps,
  paths and ruled surfaces stay, in `f64`, and `brodo`, whose types `Sdf` holds.

### R10. Work in parallel

- **P.** `mesh.rs` `nets` 66–83 makes the whole mesh on one thread, its vertices found
  through a `BTreeMap` of cells. On the row of 10 000 it takes 1.442 s of 4.641 s.
- **P, not measured:** each needs its share measured first.
  - `raster.rs` `rasterize` 54–61 evaluates each region's centre in turn;
  - `thickness.rs` `splits` visits each leaf's neighbours in turn, as `offset.rs`'s
    `grown` did;
  - `thickness.rs` `thin_walls` 40–54 reads every voxel and its 26 neighbours;
  - `stampo-brep` `brep` 179–199 builds each instance's solid in turn.
- **Done (2026-12-28, ADR-0014, ADR-0025):** profiled in the release profile, `nets` took 2 to
  90 % of making a mesh, `rasterize`'s centres 28 % for M1's impeller, `thin_walls`' medial
  axis up to 47 %, each now in parallel; `splits` took 10 s of 15 for a cube of 200 voxels
  and a thickness past it, its search about each leaf replaced by a walk from the leaves.
  `brep`'s instances took 0.05 s and stay in turn.

## Order proposed

R1 first, since R3 to R6 change the matches it gathers. Then R8, small pieces that the
later units share. Then R2, the largest share of a whole run measured. Then R3 to R7,
each open part a spike before its unit. Then R9, and R10 last.
