# Planning

> **Phase: planning.** How work is sized, started, stopped and decided. The rules for the
> code itself are in [CODING.md](CODING.md).

## 1. A unit of work

1. **Start** by reading [ROADMAP.md](ROADMAP.md) §1 (status). `AGENTS.md` is already loaded.
   Then compare brodo's remote `HEAD` with the one ROADMAP.md §1 records as last
   checked; only if it moved, read its ROADMAP.md §1, CHANGELOG.md and ADR index, its
   documents only, and record in ROADMAP.md §1 the new `HEAD` and what bears on stampino.
   That `HEAD` is notice only: the pin is raised to a release tag alone, never to an
   untagged commit, and no plan relies on what brodo has not released (ADR-0011, ADR-0005).
2. **Size** a unit as about one test made to pass.
3. **End** by overwriting ROADMAP.md §1: what was done, the next step, and every
   unresolved problem. It is a snapshot, not a log; history is in git: the Done entry holds
   this unit alone, and `scripts/audit/retrospective.py` fails one chaining an earlier unit
   (`Before it,`) or longer than 20 lines (ADR-0004). The two
   retrospective entries are kept, not overwritten: add a line for each claim a
   measurement corrected, each check found passing without checking, and each procedure
   redone, and raise the count of units (§7).
4. **Commit and push** once the gate passes, for a unit whose plan the human approved:
   approving the plan approves its commit, and only what the plan holds: a change outside
   it is put to the human before the commit (ADR-0023). A commit touching `crates/`,
   `spikes/` or ROADMAP.md holds a line `Plan: as approved`, or
   `Plan: changed — <what>, approved <YYYY-MM-DD>` for a change the human approved
   outside the plan; `scripts/hooks/commit_msg_check.py` refuses one without it, and whether
   the human approved, **nothing** checks. A planned test made stronger (a check added,
   its checks reordered) is within the plan and named in the unit's report; a new public
   item (an error's variant) or a new test is outside it (ADR-0023). The message ends with
   the gate's last line. A change of rule, an ADR's acceptance and golden images go in
   commits of their own. Push each such commit; the pre-push hook runs the gate
   (ADR-0021).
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

A spike is a throwaway prototype that answers an open question by measurement. The agent
decides when one is due, and runs it only once the human approves its plan (§5) in the
session (ADR-0023). It lives in `spikes/`, and is never imported by `crates/`. Its
deliverables are a measurement report and the ADR built on it. It measures the failure
the decision would prevent, not only a quantity that stands for it (ADR-0023). A spike
weighing a replacement for a mechanism measures it at each limit the code it replaces holds
(`grep -rn 'const MAX_\|const DEFAULT' crates/*/src`: a B-rep's faces, its solids, a
profile's points, `ReadLimits::DEFAULT`), along the whole path the product takes it, built,
checked and written, its time and memory stated (ADR-0023). A spike whose answer the
product will rely on runs through the product's own code where it exists (a solid held
apart by `stampino-brep`, not the library's body written alone), not the library alone
(ADR-0023). Enforced by **nothing**.

## 4. Keeping it small

- Before adding a decision, a type or a mechanism, look for an existing one it can join.
- No two mechanisms serve one purpose (§2, item 4).

## 5. Writing a plan

Before a structural change, state:

1. **The goal**, and what outcome counts as reaching it.
2. **What needs a decision** (§2), as a question for the human, each option first checked
   against the phase documents' rules, and one that a rule forbids said so, naming the rule
   (ADR-0023).
3. **The changes**, by crate, marked `[NEW]`, `[MODIFY]` or `[DELETE]`.
4. **The check that would fail if the change were wrong.** A verification plan that
   cannot fail is a list of commands. It states, worked out, what makes each test's
   property hold (that a shape is deep enough for a tile, that a plane cuts a blade), and
   the test asserts each such property of its fixture that a break relies on, where it is
   cheap to (that tiles lie within the offset's reach, not only that there are tiles),
   held by **nothing** (ADR-0023); and
   for each break the test expected to fail, and the other routes that could give the
   result the test looks for all the same (a later check, a fallback taking the same input,
   a symmetry or a flatness of the fixture), and why the test fails anyway (ADR-0023). A
   change that replaces a mechanism with
   another names the property the old one held and a break of the new one, undoing that
   property, that a test must fail (ADR-0023).

Every claim the plan makes about anything outside the repository (a library, a format, a
file, a standard) is marked **verified**, with where it was looked up, or **unverified**.
The plan lists each outside API it relies on, with its signature quoted as read before the
plan is put to the human: a type's constructors, the method used, what it returns.
A property of a dependency's output that the plan's checks rely on (how a mesh's edges
are shared, an order, a range) is such a claim, verified by running the dependency on a
small case before the plan goes to the human.
A plan that adds a dependency, a spike's too, states what `cargo deny check` under
`deny.toml` finds in the tree with it, and what its dependencies' default features turn on
(`cargo tree -e features`), both measured before the plan goes to the human.
No decision rests on an unverified claim; it is verified first, or the decision waits
(ADR-0023). A plan states, for each test it adds, its time in the dev profile and its largest
resident memory, measured on a smaller case first and scaled to the test's (ADR-0004).
A bound the plan sets on a test is measured by the comparison the test will make, against
the same reference and by the same formula, and that comparison's own error is first
measured on a case whose answer is exact (a vector against itself), so that the bound lies
above it (ADR-0023).
Work a plan adds whose cost grows faster than its input (a loop over pairs) is
run at the largest input the readers accept (`ReadLimits::DEFAULT`) before the plan goes
to the human, and the plan states its time; a test at that size holds it where one is
written, and otherwise **nothing** (ADR-0023). A plan that adds a limit states which
existing tests pass it, found by running the tests with the limit in place before the plan
goes to the human (ADR-0023). A plan replacing a mechanism measures the replacement at the
limits as a spike does (§3), unless its spike has, before it goes to the human (ADR-0023).
A plan fixing a defect names the other code of the same shape (a walk, a check, a
conversion doing the same elsewhere) and, for each, measures it in the unit or says why
not (ADR-0023). A claim that no input reaches a case names the check in the code that
bounds it, never a resource that would run out first: a value the API's types accept is
reachable (ADR-0023).
An ADR marks so too each claim it makes
about what its decision changes in an output (a file's bytes, an image, a hash). This section and the plan's bounds on a commit are enforced by **nothing**.

Decisions go to `docs/adr/`, sequencing to ROADMAP.md. There is no standing plan file.

An edit made of several replacements runs through `scripts/audit/edit_all.py`, which
writes nothing unless every replacement occurs exactly once at its turn (ADR-0022), so
that no edit stops halfway; `edit_all.py -` takes the spec from standard input, a Python
literal of (file, old, new) tuples that a heredoc holds unescaped. Its paths are its own
tree's: run from outside it, it refuses, so that a copy is edited by the copy's own
script. Enforced by the tool;
that it is used, by `scripts/hooks/claude_guard.py` against `sed -i` and `perl -i` on the
repository's files, and otherwise by **nothing**.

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
   largest resident memory (`/usr/bin/time -l`), and one that may pass a minute or 2 GB is
   run first on a smaller case (ADR-0023). Enforced by `scripts/audit/break_once.py` for a
   break, which fails a run past its spec's memory, 2 GB by default (ADR-0022), and
   otherwise by **nothing**.
9. **Copy the whole tree.** A spike or a probe that works on a copy of the workspace takes
   every committed file, `git archive HEAD | tar -x -C <dir>`, never directories chosen by
   hand, and a copied file it damages is copied again, not rebuilt (ADR-0023). Enforced by
   **nothing**.
10. **Keep what a program or library showed in one place.** What running a program or a
    library from outside the repository showed of its behaviour, past its own
    documentation, is written in `docs/tools/<name>.md`
    ([OpenCASCADE's](docs/tools/opencascade.md), [truck's](docs/tools/truck.md)), each entry
    with its version, date and where it was seen; the page is read before the program is
    run again or a plan relies on the library, and added to after (ADR-0023). Enforced by
    **nothing**.

## 7. Retrospective and refactoring

A unit of work that looks back, then tidies up (ADR-0004). It is due:

- before a milestone closes;
- when ROADMAP.md §1 holds more than 5 lines since the last retrospective, or more than 5
  units: `scripts/audit/retrospective.py` fails the audit, so the next unit is the
  retrospective;
- for refactoring alone, when a unit leaves duplication behind, a test binary takes
  more than 10 s in the dev profile (stampino's crates at opt-level 1, its dependencies
  optimized), or a test process of the gate holds more than 2 GB (10⁹ bytes) of resident
  memory, by `/usr/bin/time -l` around the tests alone, built first, on each of which the
  audit fails.

1. **The retrospective** sets what happened since the last one against the rules: every
   claim a measurement later corrected, every check found passing without checking, every
   procedure that had to be redone. Each becomes a proposal for a rule, a check or a
   procedure, and the human decides it (AGENTS.md, "Changing the rules"). What is
   decided lands in the ADR on its topic; the rest is not recorded, since history is in
   git. The retrospective empties ROADMAP.md §1's list and sets its count of units to 0.
2. **Refactoring changes no behaviour.** Tests are not changed (TESTING.md T2) and the
   gate passes before and after. A change that alters an output is not refactoring and
   is planned as its own unit.

Enforced by `scripts/audit/retrospective.py` and the gate's test timing and memory, past
the counts, the time and the memory above; that a unit's commit rewriting the Done entry
changes the count of units, by `commit_msg_check.py`; that it raises it by one and records
its lines, by **nothing**. Each
milestone's checklist in ROADMAP.md lists it.
