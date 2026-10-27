# Q2, reading: does truck read STEP that another program wrote?

The spike of ROADMAP.md M2 on reading (ADR-0018), in a time box of its own from 2026-10-27,
against stampino at 4b3393c and truck's released crates, as the writing spike pins them:
truck-stepio 0.3.0 with its default features (`in`, `derive`), truck-topology 0.6.0,
truck-meshalgo 0.4.0 without `vtk`, ruststep 0.4.0, all Apache-2.0, published 2024-09-20.
**Measured**: the plan's steps, below.

## Summary

truck reads half the corpus as it should. It cannot read a face bounded by a closed edge,
so no cylinder, cone, torus or loft as OpenCASCADE writes them; it reads no unit and no
placement, so a file in inches or metres, or an assembly, comes out the wrong size; it
keeps no face's name. On broken files it panics in 52 of 1000, drops faces without an error
in 75, and names no entity in any error.

| | corpus files | what truck does |
| :--- | ---: | :--- |
| read, closed, the size OpenCASCADE gives | 10 | boxes, a fillet, three schemas, two solids, faces named, truck's own blade and impeller |
| refused: `Two same vertices cannot construct an edge` | 5 | cylinder, cone, torus, loft, a plate with a round hole: every face with a seam |
| read, the wrong size | 3 | inches (÷ 25.4), metres (÷ 1000): no unit read; an assembly, its second placement lost |
| read, its triangulation not oriented | 1 | sphere: 4 directed edges twice |

What a reader built on truck would need besides, each found below:

| | what | measured |
| :--- | :--- | :--- |
| 1 | closed edges: faces with a seam | 5 of 19 files refused |
| 2 | the length unit, `CONVERSION_BASED_UNIT` and SI prefixes | 2 of 19 files the wrong size |
| 3 | placements of an assembly (`NEXT_ASSEMBLY_USAGE_OCCURRENCE`, `ITEM_DEFINED_TRANSFORMATION`) | 1 of 19 files, one instance of two |
| 4 | faces' names: truck reads a face's name and drops it | all names recovered by reading the text beside truck, in the shells' order |
| 5 | faces dropped without an error: truck's `filter_map` and `eprintln!` | 75 of 1000 broken files; caught by counting faces read against faces listed |
| 6 | panics on broken input, all in truck-topology's `Shell::extract` | 52 of 1000 broken files |
| 7 | an error naming the entity (ADR-0018) | 0 of 806 errors name one |

OpenCASCADE 7.9.3, the reference, reads all 19 files as valid, in millimetres, the
assembly 15 × 5 × 5.

## How it is run

From this directory, OpenCASCADE's `DRAWEXE` installed (the writing spike's step 3):

```
DRAWEXE -b -f gen.tcl          # the corpus, into target/corpus/
cp ../q2-truck-write/target/step/{plate-17x33-named,blade-17x33,impeller}.stp target/corpus/
DRAWEXE -b -f check.tcl        # OpenCASCADE's reading, target/occt.tsv
cargo run --release -- read    # truck's reading, set against it
cargo run --release -- breaks  # the checks shown to catch a dropped face
cargo run --release -- mutants 1000
```

Each file is read by truck in a child process, so that a panic or a run past 10 s is
counted rather than ending the spike; truck's lines on standard error, each a record or a
face it skipped, are counted too. The writing spike's lockfile was copied and cargo
resolved only what reading needs: 16 crates fewer, none other moved.

## Step 1: the corpus

`gen.tcl` has OpenCASCADE write 16 files, each one model, since one session's writes
otherwise accumulate (found when a cylinder's file held two solids): a box; a box with a
fillet, in AP214, AP203 and AP242; a cylinder, a cone, a sphere, a torus; a loft of three
circles, its faces B-splines; a plate with a round hole; two solids apart; an assembly, one
box placed twice; a box whose faces are named `face 0` to `face 5`; and a 1 × 2 × 3 mm box
written in millimetres, inches and metres. Three files of the writing spike join them: the
plate with named faces, the blade and the impeller.

## Step 2: OpenCASCADE's reading

`DRAWEXE -b -f check.tcl` (2026-10-27, 5.3 s, 0.08 GB): every file valid; the box
6000, the fillet 5974.25, the cylinder 1570.8 = π · 5² · 20, the sphere 268.083
= 4π · 4³/3; the three small boxes 1 × 2 × 3, the unit converted; the assembly two solids,
15 × 5 × 5; the impeller eight solids, 184.673.

## Step 3: truck's reading

`cargo run --release -- read` (2026-10-27, 0.8 s, 0.36 GB at most):

| file | outcome | faces read / listed | holes | size against OpenCASCADE's | names |
| :--- | :--- | :--- | :--- | :--- | ---: |
| assembly | read | 6/6 | none | 5 × 5 × 5 against 15 × 5 × 5 | 0 |
| blade-17x33 | read | 42/42 | none | same | 0 |
| box | read | 6/6 | none | same | 0 |
| box_fillet, AP214, AP203, AP242 | read | 7/7 | none | same | 0 |
| cone | refused | 3/3 | | | |
| cylinder | refused | 3/3 | | | |
| holed | refused | 7/7 | | | |
| impeller | read | 299/299 | none | same | 0 |
| loft | refused | 3/3 | | | |
| named | read | 6/6 | none | same | 6 |
| plate-17x33-named | read | 42/42 | none | same | 42 |
| small_inch | read | 6/6 | none | 0.0394 × 0.0787 × 0.1181 against 1 × 2 × 3 | 0 |
| small_m | read | 6/6 | none | 0.001 × 0.002 × 0.003 against 1 × 2 × 3 | 0 |
| small_mm | read | 6/6 | none | same | 0 |
| sphere | read | 1/1 | 4 twice | same | 0 |
| torus | refused | 1/1 | | | |
| two_solids | read | 12/12 | none | same | 0 |

"Same" is within 1 % in each direction; holes are the writing spike's count, edges without
their reverse and edges twice, at a mesh tolerance of 0.01. Every refusal is
`Shell::extract`'s `Two same vertices cannot construct an edge`: a seam's edge runs from a
vertex to itself. truck's reader (`src/in/mod.rs`) has no entry for a unit, a solid, an
assembly or a placement among the entities it reads, and its compressed faces hold no
name; the names are read from the text, each shell's list of faces in order, which truck's
faces follow when none is dropped.

## Step 4: the checks shown to catch what they look for

`cargo run --release -- breaks` removes the first `PLANE` record of a file, so that one
face loses its surface while its shell still lists it: the fillet's box reads 6 faces of
7, the named box 5 of 6 with 6 names, truck writing 5 lines to standard error; both end in
`This wire is not closed`. A face dropped is caught by counting faces read against faces
listed, which also catches names no longer in step with the faces. The size check catches
the inches and the metres, OpenCASCADE converting the unit where truck does not.

## Step 5: broken files

`cargo run --release -- mutants 1000` (2026-10-27, 30 s, 0.36 GB at most, no run past
0.9 s): each a corpus file broken one of four ways in turn, by a seed fixed in the code;
two runs gave the same counts.

| broken by | parse error | other error | no shell | panic | read, faces dropped | read, records skipped | read |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 to 8 bytes changed | 228 | 14 | 0 | 1 | 1 | 0 | 6 |
| a record's entity renamed | 0 | 151 | 2 | 28 | 35 | 12 | 22 |
| a record removed | 5 | 158 | 2 | 23 | 39 | 0 | 23 |
| cut short | 250 | 0 | 0 | 0 | 0 | 0 | 0 |
| all | 483 | 323 | 4 | 52 | 75 | 12 | 51 |

"Read" is a file read with as many faces as listed and nothing on standard error, its
geometry not checked. The 52 panics are all index bounds in truck-topology 0.6.0's
`src/compress.rs`, lines 27, 28, 66 and 67, where `Shell::extract` follows a compressed
shell's indices. No error, of 806, names an entity's `#` number: truck's error is a
`Box<dyn Error>` of text.
