# ADR-0030: B-reps are written by truck, and STEP is read by OpenCASCADE

- **Status**: Accepted
- **Date**: 2026-10-27

## Context

Q2 asked how the B-rep is built and STEP written and read (ROADMAP.md §3): truck if its
spikes passed, otherwise an external process exchanging files, reading as well as writing.
Two spikes measured it, against truck's released crates (truck-modeling 0.6.0,
truck-stepio 0.3.0, truck-topology 0.6.0, truck-meshalgo 0.4.0, all Apache-2.0, published
2024-09-20) and OpenCASCADE 7.9.3 (LGPL-2.1), run as a program, its source never read
(AGENTS.md S1).

Writing (`spikes/q2-truck-write/REPORT.md`, 2026-10-27), verified there:

- A thickened blade is 42 bicubic patches fitted through its zero set, within 3.3 × 10⁻⁶
  of it at 33 × 65 points; truck's solid is valid and its triangulation closed. truck fits
  nothing through points: the spike's own fit is 111 lines.
- OpenCASCADE reads truck's STEP as valid solids, the plate's volume 19.9142 against the
  known 19.914 085, and finds a face missing or turned over. An impeller is written as
  eight solids apart, which OpenCASCADE fuses into one valid solid; truck's own union,
  truck-shapeops, brings C back through `vtk`.
- truck writes every face's name empty, `FILE_NAME`'s author and organization as lists of
  lists, no curve of an edge on its surface, and the millimetre alone. Names written into
  the text after truck survive OpenCASCADE's reading.
- truck's tree adds 45 crates to stampino's 35 and compiles no C; it links CoreFoundation
  on macOS through chrono; the project's cargo deny fails its advisories on two
  unmaintained crates under truck's base, `cgmath` (RUSTSEC-2026-0196) and
  `proc-macro-error` (RUSTSEC-2024-0370).

Reading (`spikes/q2-truck-read/REPORT.md`, 2026-10-27), verified there: of 19 files, 16
written by OpenCASCADE, truck reads 10 as it should. It refuses every face with a seam, a
cylinder, a cone, a torus, a loft, a round hole (`Two same vertices cannot construct an
edge`); it reads no unit and no placement; it drops faces' names. Of 1000 broken files it
panics in 52, drops faces without an error in 75, and names no entity in 806 errors.
OpenCASCADE reads all 19 as valid, in millimetres.

Measured for this record (2026-10-27): OpenCASCADE's DRAWEXE, from a Tcl script, writes
each face of a file read as its own triangulation; joined, they are closed and oriented
for the cylinder, the torus, the round hole and the named box, which truck refused or read
without names, each face's name read from the document's labels, the inch file's in
millimetres. Whether the labels' order is the faces' order was not checked.

## Decision

The owner's:

1. **Writing is truck's.** `stampino-brep` builds the B-rep with truck and writes it with
   truck-stepio: surfaces fitted through points by its own interpolation, faces' names and
   the header's `FILE_NAME` written into the text after truck, parts written as solids
   apart, no union.
2. **Reading is OpenCASCADE's, as an external process.** `stampino-brep` runs OpenCASCADE's
   DRAWEXE with its own Tcl as a child process, exchanging files: each face's triangles
   and name come back and become ADR-0018's mesh. What the program cannot read, or a file
   it gives back that the reader cannot take, is refused by a structured error; the
   reader checks the faces, the closure and the size it gets. ADR-0018 moves reading with
   writing only when writing moves; reading alone moves here, both kernels still in
   `stampino-brep` alone.
3. **truck's exceptions are allowed.** The two unmaintained crates under truck's base join
   `deny.toml`'s advisories as exceptions, with their reason, and CoreFoundation, linked on
   macOS, is ADR-0005's exception. Being a rule change, it lands whole with the unit that
   adds truck to the workspace, its check shown to fire then (AGENTS.md, "Changing the
   rules"); until then nothing in the workspace needs it.
4. **OpenCASCADE is the user's to install.** stampino neither ships nor links it; reading
   without it is refused by a structured error naming what is missing. `stampino-brep`
   joins `UNTRUSTED_INPUT`: what it reads from the child's files is fuzzed (TESTING.md
   T6). Only macOS with Homebrew's 7.9.3 is measured; other systems and versions are not.

## Consequences

- ARCHITECTURE.md §6 states truck for writing and OpenCASCADE for reading; ADR-0018's
  decision that a file read gives a B-rep holds for truck's B-rep built from what
  OpenCASCADE gives back, or is revisited by the plan of `stampino-brep`'s reading.
- A user who reads STEP installs a 166 MB program under LGPL-2.1; one who only writes does
  not.
- truck has had no release since 2024-09-20 though its repository moves (its last commit
  2026-10-26): a fix stampino needs in truck waits for a release, or is worked round.
- An external program's output varies with the user's installation; the reader's checks
  of faces, closure and size are what stand against that.
