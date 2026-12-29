# A plan's checklist

What a plan covers (PLANNING.md §5). Each line that applies is worked out or measured
before the plan goes to the human, a figure naming the command that measured it; a line
that does not apply says why not.

1. [ ] **The goal**, and what outcome counts as reaching it, after reading the record of the
   decision the unit belongs to (its ADR's "Done so far", ROADMAP.md §1): nothing already
   done, or decided otherwise, is planned.
2. [ ] **What needs a decision** (PLANNING.md §2), as a question for the human, each option
   first checked against the phase documents' rules, one that a rule forbids said so,
   naming the rule.
3. [ ] **The changes**, by crate, marked `[NEW]`, `[MODIFY]` or `[DELETE]`, naming each rule
   file touched (AGENTS.md, "Changing the rules"), each commit they land in, a rule's and
   the code's apart (PLANNING.md §1), and each ADR the lines of
   ARCHITECTURE.md changed need; and each line of the documents the change makes untrue,
   found by searching them for the names of what it changes, fixed in the same commit;
   for a claim or a figure an ADR rewrites, the search is for the old claim's own words
   over `docs/`, `ARCHITECTURE.md` and `crates/*/src`, and the commit names the words
   searched and what each found; and each existing test whose assertion the change reverses, found by running the whole
   gate (`verify_compliance.sh`) in the prototype's copy, a repository committed from
   `HEAD`'s tree, before the plan goes to the human, named with what it will assert
   instead, and the gate's last line quoted. The copy is made under the git-ignored
   `out/<name>`, `git archive HEAD | tar -x -C out/<name>` and the repository's `.git`
   copied into it, so that it stands at `HEAD` with its hooks; nothing in it is committed
   with the hooks skipped.
4. [ ] **The check that would fail if the change were wrong**; a verification plan that
   cannot fail is a list of commands.
   - What makes each test's property hold, measured by running the fixture, its command
     named (a shape deep enough for a tile, a plane that cuts a blade, a spacing that swaps
     rows); reasoning alone does not establish it. The test asserts each such property a
     break relies on, where it is cheap to. A fixture whose signs, crossings or normals
     are set against a reference keeps its plane faces and radii off the lattice, where a
     closed set's reference takes a sample on a face for inside, unless the reference is
     M_d, the solid at the sample moved along d, decided exactly, which judges no sample
     within rounding of a face and not on it (ADR-0044).
   - A test of a mechanism holds a fixture at each end of what the checks before it let
     through, or the plan says why not: for a curve the greatest degree, uneven weights, a
     corner, a cusp, at a knot and within a span, and control points repeated at an end and
     at a corner, and knots not clamped, held once too often at an end and inside, and leaving
     no domain; for a path its ends, its corners and a closed one's seam; for a law a kink;
     for a loft a section shrunk to a point; for a shape one small and far from the origin;
     for a sample one on a face or a corner, and beside an end; for a length one no multiple of
     the voxel; for a number 0, −0, and the sizes whose products and differences leave f64's
     range, 1e200 and 1e-200. A slope or a derivative is set, at each of these the mechanism
     reaches, against the value's differences on the side it is taken towards, the parameter
     moving either way (ADR-0042).
   - Each break the test is expected to fail, named by its file and its label in
     `break_once.py`'s spec, one for each transform, operation or part the test claims to
     check, in each crate that builds it; the other routes that could give the same result
     (a later check, a fallback, a symmetry or a flatness of the fixture), and why the test
     fails anyway. Each break is run through `break_once.py` on the prototype before the
     plan goes to the human, and the tests it fails, with the text they show, are named
     from that run.
   - For a mechanism replaced, the property the old one held, a break of the new one
     undoing it that a test must fail, and the replacement measured at the limits as a
     spike does ([spike.md](spike.md)), unless its spike has.
   - For a grid's or Hermite data's bits claimed unchanged, `xtask bits compare` of
     `HEAD`'s build's records and the prototype's, `the same` on each fixture the plan
     names, its leaves, tiles and crossings quoted as it prints them, some fixture holding
     each kind the change makes or reads, each fixture shown to reach the code changed by a break of that code which the
     comparison finds differing (ADR-0042).
   - For a value claimed over a region (every voxel inside, every face), a test that reads
     it across the region, every voxel along a line through it, not at one point: a
     thickness field claimed at every voxel inside and tested at one point each had read
     its walls' surface voxels near zero, unseen until Q42's spike read every voxel across them (ADR-0042).
5. [ ] **Each claim about anything outside the repository** (a library, a format, a file, a
   standard), marked **verified**, with where it was looked up, or **unverified**; no
   decision rests on an unverified claim.
   - Each outside API relied on, its signature quoted as read.
   - Each property of a dependency's output the checks rely on (how a mesh's edges are
     shared, an order, a range), verified by running it on a small case.
   - A decision resting on a measurement covers only the range measured; past it, the
     part is measured first or marked **unverified**.
   - A figure from a test bed or a spike names the reference it is set against; one a
     later spike mended is taken from that spike's reference, not the first.
   - An ADR marks so too each claim it makes about what its decision changes in an output
     (a file's bytes, an image, a hash).
6. [ ] **For a dependency added**, what `cargo deny check` finds in the tree with it, and
   what its dependencies' default features turn on (`cargo tree -e features`).
7. [ ] **Each test added, its time** in the dev profile and its largest resident memory,
   measured on a smaller case first and scaled to the test's (ADR-0004); **each bound**,
   measured by the comparison the test makes, against the same reference and by the same
   formula, as is each figure the plan quotes for the test, the comparison's own error
   first measured on a case whose answer is exact, so that the bound lies above it. A
   bound on a part of a test's input names that part, its size measured, and the test
   asserts its size bounded. A bound is measured on every fixture the test holds, not some
   of them. A test added to a binary whose CPU the gate judges states that binary's whole
   CPU after it, against the binary's limit.
8. [ ] **Work whose cost grows faster than its input** (a loop over pairs), run at the
   largest input the readers accept (`ReadLimits::DEFAULT`), its time stated, a test at
   that size holding it where one is written, for work the plan adds or gives a larger or
   new kind of input; **for a limit added**, the existing tests it fails, found by running
   them with it; **each claim that no input reaches a case**, naming the check in the code
   that bounds it, never a resource that would run out first.
9. [ ] **For a defect fixed**, the other code of the same shape (a walk, a check, a
   conversion doing the same elsewhere), each measured in the unit or said why not. **For
   places gathered into one mechanism**, the places found by a search, its command named
   with the count it gives, not by reading alone: one by what makes the value and one by
   what takes it, its writers as well as its spelling (a grid's values by `sampled(`).
10. [ ] **A node that takes shapes as operands** (a Boolean, a blend, a shell, a pattern, a
    transform), checked for each output it makes (the SDF, Hermite data) with an
    operand of each kind of field: one in closed form, one whose gradient is found
    numerically (a thickening, a scroll), one valued from a mesh (a TPMS's sheet, a
    shell); a form of input a reader newly accepts, in each form its check lets through.
11. [ ] **For work planned to make something faster**, where its time goes, by a profile of
    a whole run (macOS `sample`), its largest frames with their counts, before the plan
    names what to change (ADR-0023); taken in the build the claim is about, the release
    profile for a user's time, and a figure from the dev profile named so (ADR-0042).
