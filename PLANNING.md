# Planning

> **Phase: planning.** How work is sized, started, stopped and decided. The rules for the
> code itself are in [CODING.md](CODING.md).

## 1. A unit of work

1. **Start** by reading [ROADMAP.md](ROADMAP.md) §1 (status). `AGENTS.md` is already loaded.
   Then compare brodo's remote `HEAD` with the one ROADMAP.md §1 records as last
   checked; only if it moved, read its ROADMAP.md §1, CHANGELOG.md and ADR index, its
   documents only, and record in ROADMAP.md §1 the new `HEAD` and what bears on stampino.
   That `HEAD` is notice only: brodo is raised to a release on crates.io alone, never to
   an unreleased commit, and no plan relies on what brodo has not released (ADR-0011,
   ADR-0005).
2. **Size** a unit as about one test made to pass.
3. **End** by overwriting ROADMAP.md §1: what was done, the next step, and every
   unresolved problem. It is a snapshot, not a log; history is in git: the Done entry holds
   this unit alone, and `scripts/audit/retrospective.py` fails one chaining an earlier unit
   (`Before it,`) or longer than 20 lines (ADR-0004). A commit of a unit that does not end
   it, a spike before its decision, says so by a line `Unit: continues — <what is left>`;
   any other commit changing `crates/`, `spikes/`, ROADMAP.md or Cargo.lock, but a rule's,
   rewrites the Done entry, which `scripts/hooks/commit_msg_check.py` holds. The two
   retrospective entries are kept, not overwritten: add a line for each claim a
   measurement corrected, each check found passing without checking, and each procedure
   redone, and raise the count of units (§7).
4. **Commit and push** once the gate passes, for a unit whose plan the human approved
   (ADR-0021, ADR-0023):
   - Approving the plan approves its commit, and only what the plan holds: a change outside
     it is put to the human before the commit. A planned test made stronger (a check added,
     its checks reordered) is within the plan and named in the unit's report; a new public
     item (an error's variant) or a new test is outside it.
   - A commit touching `crates/`, `spikes/` or ROADMAP.md holds a line `Plan: as approved`,
     or `Plan: changed — <what>, approved <YYYY-MM-DD>` for a change the human approved
     outside the plan; `scripts/hooks/commit_msg_check.py` refuses one without it, and
     whether the human approved, **nothing** checks.
   - Before the commit, each item of the approved plan is set against the diff. An item
     left undone is put to the human before the commit, and the line is then
     `Plan: changed — <item> not done, approved <YYYY-MM-DD>` (ADR-0023). Enforced by
     **nothing**.
   - The message ends with the gate's last line.
   - A change of rule, an ADR's acceptance and golden images go in commits of their own.
   - Each such commit is pushed; the pre-push hook runs the gate.
5. **Stop when stuck.** After three attempts that fail to explain a failure or a mismatch,
   stop. Record in ROADMAP.md §1 what fails, where, by how much, what was tried, and the
   hypothesis. Do not loosen the tolerance or the test.

## 2. What needs an ADR

An ADR ([docs/adr/README.md](docs/adr/README.md)) is written, and accepted by the human,
before any of these:

1. **A change to the design** ([ARCHITECTURE.md](ARCHITECTURE.md)).
2. **Answering an open question** (ROADMAP.md §3). Only a spike's measurement answers one;
   an implementation that settles it in passing is a defect.
3. **An exception** that a rule in CODING.md or TESTING.md says needs one.
4. **A second mechanism for a purpose one already serves.** The ADR removes one of them.
5. **A change to a rule** (AGENTS.md, "Changing the rules").

## 3. Spikes

A spike is a throwaway prototype that answers an open question by measurement. It lives in
`spikes/`, and is never imported by `crates/`. Its deliverables are a measurement report and
the ADR built on it (ADR-0023).

1. **The agent decides when one is due**, and runs it only once the human approves its plan
   (§5) in the session.
2. **It measures the failure** the decision would prevent, not only a quantity that stands
   for it.
3. **A spike weighing a replacement for a mechanism** measures it at each limit the code it
   replaces holds (`grep -rn 'const MAX_\|const DEFAULT' crates/*/src`: a B-rep's faces, its
   solids, a profile's points, `ReadLimits::DEFAULT`), along the whole path the product
   takes it, built, checked and written, its time and memory stated.
4. **A spike whose answer the product will rely on** runs through the product's own code
   where it exists (a solid held apart by `stampino-brep`, not the library's body written
   alone), not the library alone.

Enforced by **nothing**.

## 4. Keeping it small

- Before adding a decision, a type or a mechanism, look for an existing one it can join.
- No two mechanisms serve one purpose (§2, item 4).

## 5. Writing a plan

Before a structural change, a plan states what follows (ADR-0023). Each item is worked out
or measured before the plan goes to the human, a quantity not measured is written "not
measured" with no figure guessed for it, and a figure in the plan names the command
that measured it (enforced by **nothing**).

1. **The goal**, and what outcome counts as reaching it.
2. **What needs a decision** (§2), as a question for the human, each option first checked
   against the phase documents' rules, and one that a rule forbids said so, naming the rule.
3. **The changes**, by crate, marked `[NEW]`, `[MODIFY]` or `[DELETE]`, naming each rule
   file touched (AGENTS.md, "Changing the rules") and each ADR the lines of
   ARCHITECTURE.md changed need (§2).
4. **The check that would fail if the change were wrong.** A verification plan that
   cannot fail is a list of commands.
5. **What makes each test's property hold**, measured by running the fixture before the
   plan goes to the human, its command named (that a shape is deep enough for a tile, that
   a plane cuts a blade, that a spacing swaps rows): reasoning alone does not establish
   it. The test asserts each such property of its fixture that
   a break relies on, where it is cheap to (that tiles lie within the offset's reach, not
   only that there are tiles).
6. **Each break the test is expected to fail**, the other routes that could give the result
   the test looks for all the same (a later check, a fallback taking the same input, a
   symmetry or a flatness of the fixture), and why the test fails anyway. One break for
   each transform, operation or part the test claims to check, in each crate that builds
   it, named by its file and by the label it takes in `break_once.py`'s spec.
7. **For a change replacing a mechanism with another**, the property the old one held, and a
   break of the new one, undoing that property, that a test must fail; and the replacement
   measured at the limits as a spike does (§3), unless its spike has.
8. **Each claim about anything outside the repository** (a library, a format, a file, a
   standard), marked **verified**, with where it was looked up, or **unverified**. No
   decision rests on an unverified claim; it is verified first, or the decision waits. An
   ADR marks so too each claim it makes about what its decision changes in an output (a
   file's bytes, an image, a hash).
9. **Each outside API relied on**, with its signature quoted as read: a type's
   constructors, the method used, what it returns.
10. **Each property of a dependency's output** that the plan's checks rely on (how a mesh's
    edges are shared, an order, a range), verified by running the dependency on a small
    case.
11. **For a dependency added**, a spike's too, what `cargo deny check` under `deny.toml`
    finds in the tree with it, and what its dependencies' default features turn on
    (`cargo tree -e features`).
12. **Each test added, its time** in the dev profile and its largest resident memory,
    measured on a smaller case first and scaled to the test's (ADR-0004).
13. **Each bound set on a test**, measured by the comparison the test will make, against the
    same reference and by the same formula, as is each figure the plan quotes for the
    test, and that comparison's own error first measured
    on a case whose answer is exact (a vector against itself), so that the bound lies
    above it. A bound applied to a part of a test's input (the voxels near an edge) names
    that part, its size measured, and the test asserts its size bounded.
14. **Work whose cost grows faster than its input** (a loop over pairs), run at the
    largest input the readers accept (`ReadLimits::DEFAULT`), its time stated; a test at
    that size holds it where one is written. It covers work the plan adds, and work already
    there that the plan gives a larger input or one of a new kind (a new node's copies
    passed through the existing join, a limit raised).
15. **For a limit added**, which existing tests pass it, found by running the tests with the
    limit in place.
16. **For a defect fixed**, the other code of the same shape (a walk, a check, a conversion
    doing the same elsewhere), each measured in the unit or said why not.
17. **Each claim that no input reaches a case**, naming the check in the code that bounds
    it, never a resource that would run out first: a value the API's types accept is
    reachable.
18. **Each decision resting on a measurement** covers only the range the measurement did
    (inside a solid, not outside it; lattice points, not crossings): where the change
    applies it further, that part is measured first, or marked **unverified** and no
    decision rests on it (item 8).
19. **A node that takes shapes as operands** (a Boolean, a blend, a shell, a pattern, a
    transform) is checked, for each output it makes (the SDF, Hermite data, sources), with
    an operand of each kind of field: one in closed form, one whose gradient is found
    numerically (a thickening, a scroll), one valued from a mesh (a TPMS's sheet, a
    shell). A form of input a reader newly accepts is checked in each form its check lets
    through (one run, several, one across a closed curve's seam).
20. **For work planned to make something faster**, where its time goes, by a profile of
    a whole run (macOS `sample`), its largest frames with their counts, before the plan
    names what to change: a quantity that stands for the cost (triangles tested a search)
    does not place it (ADR-0023).

Enforced by **nothing**, but item 14 where a test holds it; nor are a plan's bounds checked
on a commit.

Decisions go to `docs/adr/`, sequencing to ROADMAP.md. There is no standing plan file.

## 6. Finding out how something works

Never guess at an implementation, a schema, an API, or a library's behaviour.

1. **Run something.** Names, doc comments and documents are claims about the code.
2. **Read the source** of a library or reference before relying on or describing it, and
   cite the file and version. Memory is not a source.
3. **Say where you looked.** A search feels exhaustive from inside its own boundary.
4. **Make a search find something before trusting that it finds nothing.** A wrong
   pattern and an absent thing look the same. A result that found nothing states the range
   it covered (the shapes, sizes and settings run), and a reason given for it that no
   measurement showed is marked **unverified** (ADR-0023). Enforced by **nothing**.
5. **Read whole definitions**: structs, enums and traits entire, and what `lib.rs`
   exports and `Cargo.toml` declares.
6. **Look up, never recall, anything outside the repository** (a release, an image, a
   package, a file's header) **and compute any figure** (a size, a count, a magnitude)
   before writing it. A spike's report quotes only the totals its program prints, never a
   tally made by hand from its output, nor a figure converted by hand (ADR-0023). Its
   program's output, as run for the report, is kept beside it as `OUTPUT.txt`.
   `scripts/audit/reports.py` fails a decimal number the report writes that the output
   does not print; that a printed number is the right one, **nothing**.
7. **Compare results as numbers** (by bits, or within a tolerance), never as text: how a
   number is printed differs between languages and formats.
8. **Measure what a run holds.** A spike's or a probe's run records its time and its
   largest resident memory by `scripts/audit/timed.py`, which runs it under
   `/usr/bin/time -l` on a quiet machine (TESTING.md T13), and one that may pass a minute
   or 2 GB is run first on a smaller case (ADR-0023). Enforced by
   `scripts/audit/break_once.py` for a break, which fails a run past its spec's memory,
   2 GB by default (ADR-0022), and otherwise by **nothing**.
9. **Copy the whole tree.** A spike or a probe that works on a copy of the workspace takes
   every committed file, `git archive HEAD | tar -x -C <dir>`, never directories chosen by
   hand, and a copied file it damages is copied again, not rebuilt (ADR-0023). One built
   as a workspace of its own, outside the repository's, takes the repository's build at
   `HEAD`: its `rust-toolchain.toml`, its `Cargo.lock` as the start of its own, and its
   `Cargo.toml`'s `[profile.*]` sections, so that what it times and builds is what the
   repository's code does (ADR-0023). Enforced by **nothing**.
10. **Keep what a program or library showed in one place.** What running a program or a
    library from outside the repository showed of its behaviour, past its own
    documentation, is written in `docs/tools/<name>.md`
    ([OpenCASCADE's](docs/tools/opencascade.md), [arris's](docs/tools/arris.md)), each entry
    with its version, date and where it was seen; the page is read before the program is
    run again or a plan relies on the library, and added to after (ADR-0023). Enforced by
    **nothing**.
11. **Verify only what was read as written.** A document outside the repository read in
    part, or through a summary a tool gave of it, verifies a claim only where its text was
    read word for word; the rest is **unverified**, and says which part was not read
    (ADR-0023). Enforced by **nothing**.

## 7. Retrospective and refactoring

A unit of work that looks back, then tidies up (ADR-0004). It is due:

- before a milestone closes;
- when ROADMAP.md §1 holds more than 5 lines since the last retrospective, or more than 5
  units: `scripts/audit/retrospective.py` fails the audit, so the next unit is the
  retrospective;
- for refactoring alone, when a unit leaves duplication behind, or a test binary's time or
  a test process's memory passes TESTING.md §4's limit, on which the audit fails.

1. **The retrospective** sets what happened since the last one against the rules: every
   claim a measurement later corrected, every check found passing without checking, every
   procedure that had to be redone. Each becomes a proposal for a rule, a check or a
   procedure, and the human decides it (AGENTS.md, "Changing the rules"). What is
   decided lands in the ADR on its topic; the rest is not recorded, since history is in
   git. The retrospective empties ROADMAP.md §1's list and sets its count of units to 0.
   It also checks ROADMAP.md §1's record of brodo against its tags (`git fetch --tags`)
   and crates.io. A dependency's version and source are stated in `Cargo.toml` and that
   record alone; other documents link there (ADR-0004). Enforced by **nothing**.
2. **Refactoring changes no behaviour and no public API.** It reads the code the
   milestone has changed so far (`git diff <the last version's tag>..HEAD` over
   `crates/*/src` and `xtask/src`) for five things: duplication; names that do not say
   what a thing is or does; shapes that hide what code does (an overlong or deeply nested
   function, a bare value threaded where a type would say what it is, a flag argument, a
   case that cannot happen reported as an unrelated error); code nothing needs; and
   comments the code no longer bears out. Behaviour is every output and every error for
   every input, bit for bit; the public API is every item a user of a crate can name, its
   paths, signatures, public fields, enum variants and trait items. Refactoring changes
   neither: a change to either is planned as its own unit. Tests are not changed
   (TESTING.md T2) and the gate passes before and after. The reading, its scope and the
   public API are held by **nothing** but review (ADR-0004).

Enforced by `scripts/audit/retrospective.py` past the counts above, and the gate past
TESTING.md §4's time and memory; that a unit's commit rewriting the Done entry
changes the count of units, by `commit_msg_check.py`; that it raises it by one and records
its lines, by **nothing**. Each
milestone's checklist in ROADMAP.md lists it.

## 8. Editing several places at once

An edit made of several replacements runs through `scripts/audit/edit_all.py`, which
writes nothing unless every replacement occurs exactly once at its turn, so that no edit
stops halfway (ADR-0022). `edit_all.py -` takes the spec from standard input, a Python
literal of (file, old, new) tuples that a heredoc holds unescaped. Its paths are its own
tree's: run from outside it, it refuses, so that a copy is edited by the copy's own script.
Enforced by the tool; that it is used, by `scripts/hooks/claude_guard.py` against `sed -i`
and `perl -i` on the repository's files, and otherwise by **nothing**.
