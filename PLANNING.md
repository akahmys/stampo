# Planning

> **Phase: planning.** How work is sized, started, stopped and decided. The rules for the
> code itself are in [CODING.md](CODING.md). The checklists a piece of work is done by are
> in [docs/templates/](docs/templates/plan.md); this document holds the rules they serve.

## 1. A unit of work

1. **Start** by reading [ROADMAP.md](ROADMAP.md) §1 (status). `AGENTS.md` is already loaded.
   brodo is raised to a release on crates.io alone, never to an unreleased commit, and no
   plan relies on what brodo has not released (ADR-0011, ADR-0005); its record is checked
   at a retrospective and before a version ([retrospective](docs/templates/retrospective.md),
   [version](docs/templates/version.md)).
2. **Size** a unit as about one test made to pass.
3. **End** by overwriting ROADMAP.md §1: what was done, the next step, and every
   unresolved problem. It is a snapshot, not a log; history is in git: the Done entry holds
   this unit alone, and `scripts/audit/retrospective.py` fails one chaining an earlier unit
   (`Before it,`) or longer than 20 lines (ADR-0004). A commit of a unit that does not end
   it, a spike before its decision, says so by a line `Unit: continues — <what is left>`;
   any other commit changing `crates/`, `spikes/`, ROADMAP.md or Cargo.lock, but a rule's,
   and any that changes `crates/` and ticks a box of §2, rewrites the Done entry, which
   `scripts/hooks/commit_msg_check.py` holds. The count of units
   since the last retrospective is kept, not overwritten, and raised (§7). A commit raising it
   says `Corrected: <what>`, each claim a measurement corrected and each check found passing
   without checking, or `Corrected: none`, whose truth **nothing** checks; and `Redone: <what>`, each gate, break and
   procedure run again and why, the prototype's among them, or `Redone: none`, which
   `commit_msg_check.py` refuses past a gate or breaks failed since the last unit's end
   (`scripts/audit/redone.py`).
4. **Commit and push** once the gate passes, for a unit whose plan the human approved
   (ADR-0021, ADR-0023):
   - Approving the plan approves its commit, and only what the plan holds: a change outside
     it is put to the human before the commit. A planned test made stronger (a check added,
     its checks reordered) is within the plan and named in the unit's report; a new public
     item (an error's variant) or a new test is outside it, as is a planned break replaced
     and a place changed beyond those the plan counts. Enforced by **nothing**.
   - A commit touching `crates/`, `spikes/` or ROADMAP.md holds a line `Plan: as approved`,
     or `Plan: changed — <what>, approved <YYYY-MM-DD>` for a change the human approved
     outside the plan; `scripts/hooks/commit_msg_check.py` refuses one without it. The line
     records the approval; it is no evidence of it, and whether the human approved,
     **nothing** checks.
   - Before the commit, each item of the approved plan is set against the diff. An item
     left undone is put to the human before the commit, and the line is then
     `Plan: changed — <item> not done, approved <YYYY-MM-DD>` (ADR-0023). Enforced by
     **nothing**.
   - The message ends with the gate's last line, from a run on the tree committed:
     `scripts/hooks/commit_msg_check.py` refuses `=== AUDIT PASSED ===` unless the record
     the gate's pass leaves, by `scripts/audit/passed.py`, is the staged tree's (ADR-0021
     G6). That a message without the line should hold it, **nothing** checks.
   - A change of rule and an ADR's acceptance go in commits of their own: a rule's commit
     may hold its own tests, not `crates/*/src/`. Enforced by `commit_msg_check.py` but
     for an ADR's acceptance, held by **nothing** (ADR-0039 D6). A golden file goes in the
     commit of the code that changes it, so that each commit passes its tests alone;
     enforced by **nothing**.
   - Each such commit is pushed; the pre-push hook runs the gate.
5. **Stop when stuck.** After three attempts that fail to explain a failure or a mismatch,
   stop. Record in ROADMAP.md §1 what fails, where, by how much, what was tried, and the
   hypothesis. Do not loosen the tolerance or the test.
6. **A vulnerability found here**, a defect in [SECURITY.md](SECURITY.md)'s scope, is told to
   the owner when found and kept in `out/private-findings/`, git-ignored: no document, commit
   message, test or issue says so until the commit that mends it, whose message does. Nor
   does a public record let one be told by what it leaves out, as a file read and missing
   from those said to have no defect: before a commit to such a record, the files and functions
   it names or leaves out are set against those of `out/private-findings/`. It is mended before
   other defects (ADR-0061). Enforced by **nothing**.

## 2. What needs an ADR

An ADR ([docs/adr/README.md](docs/adr/README.md)) is written, and accepted by the human,
before any of these:

1. **A change to the design** ([ARCHITECTURE.md](ARCHITECTURE.md)).
2. **Answering an open question** (ROADMAP.md §3). Only a spike's measurement answers one;
   an implementation that settles it in passing is a defect.
3. **An exception** that a rule in CODING.md or TESTING.md says needs one.
4. **A second mechanism for a purpose one already serves.** The ADR removes one of them.
5. **A change to a rule** (AGENTS.md, "Changing the rules").

Enforced by `commit_msg_check.py` for items 1 and 5, which refuses a commit touching
ARCHITECTURE.md or a rule's file without an ADR named and staged, and by **nothing** for
the rest.

## 3. Spikes

A spike is a throwaway prototype that answers an open question by measurement. It lives in
`spikes/`, and is never imported by `crates/`. Its deliverables are a measurement report and
the ADR built on it (ADR-0023). The agent decides when one is due, and runs it only once
the human approves its plan in the session; it is done by
[docs/templates/spike.md](docs/templates/spike.md). Enforced by **nothing**, but its report's
figures, by `scripts/audit/reports.py` (§6).

## 4. Keeping it small

Before adding a decision, a type or a mechanism, look for an existing one it can join; a
second mechanism for one purpose needs the ADR of §2 item 4.

## 5. Writing a plan

Before a unit of work begins, its plan goes to the human, in the session, and the work
waits for the human's approval (ADR-0023). It covers each line of
[docs/templates/plan.md](docs/templates/plan.md) that applies, and says of each that does
not why not. Each item is worked out or measured before the plan goes to the human: a
quantity not measured is written "not measured", with no figure guessed for it, and a
figure names the command that measured it. Decisions go to `docs/adr/`, sequencing to
ROADMAP.md; there is no standing plan file. Enforced by **nothing**: the human reads the
plan.

## 6. Finding out how something works

Never guess at an implementation, a schema, an API, or a library's behaviour.

1. **Run something.** Names, doc comments and documents are claims about the code.
2. **Read the source** of a library or reference before relying on or describing it, and
   cite the file and version, within AGENTS.md S1: a source whose licence is not on
   `deny.toml`'s allow-list is not read, and its behaviour is found by running it.
3. **Say where you looked.** A search feels exhaustive from inside its own boundary.
4. **Make a search find something before trusting that it finds nothing.** A wrong
   pattern and an absent thing look the same. A result that found nothing states the range
   it covered (the shapes, sizes and settings run), and a reason given for it that no
   measurement showed is marked **unverified** (ADR-0023).
5. **Read whole definitions**: structs, enums and traits entire, and what `lib.rs`
   exports and `Cargo.toml` declares.
6. **Look up, never recall, anything outside the repository** (a release, an image, a
   package, a file's header) **and compute any figure** (a size, a count, a magnitude)
   before writing it. A spike's report quotes only the totals its program prints, kept
   beside it as `OUTPUT.txt`; `scripts/audit/reports.py` fails a decimal number the report
   writes that the output does not print; that a printed number is the right one,
   **nothing**.
7. **Compare results as numbers** (by bits, or within a tolerance), never as text: how a
   number is printed differs between languages and formats.
8. **Keep what a program or library showed in one place.** What running a program or a
   library from outside the repository showed of its behaviour, past its own
   documentation, is written in `docs/tools/<name>.md`
   ([OpenCASCADE's](docs/tools/opencascade.md), [arris's](docs/tools/arris.md)), each entry
   with its version, date and where it was seen; the page is read before the program is
   run again or a plan relies on the library, and added to after (ADR-0023).
9. **Verify only what was read as written.** A document outside the repository read in
   part, or through a summary a tool gave of it, verifies a claim only where its text was
   read word for word; the rest is **unverified**, and says which part was not read
   (ADR-0023).

Enforced by **nothing** but item 6's `reports.py`: these are the human's to see kept in a
plan and a report.

## 7. Retrospective and refactoring

A unit of work that looks back, then tidies up (ADR-0004), done by
[docs/templates/retrospective.md](docs/templates/retrospective.md). It is due:

- before a milestone closes;
- when ROADMAP.md §1 counts more than 5 units since the last retrospective: `scripts/audit/retrospective.py` fails the audit, so the next unit is the
  retrospective;
- for refactoring alone, when a unit leaves duplication behind, or a test binary's time or
  a test process's memory passes TESTING.md §4's limit, on which the audit fails.

1. **The retrospective** sets what happened since the last one against the rules: every
   claim a measurement later corrected, every check found passing without checking, every
   procedure that had to be redone. Each becomes a proposal for a rule, a check or a
   procedure, and the human decides it (AGENTS.md, "Changing the rules"). What is decided
   rewrites the ADR on its topic (ADR-0039); the rest is not recorded, since history is in
   git. The retrospective sets ROADMAP.md §1's count of units to 0.
2. **Refactoring changes no behaviour and no public API.** Behaviour is every output and
   every error for every input, bit for bit; the public API is every item a user of a
   crate can name, its paths, signatures, public fields, enum variants and trait items. A
   change to either is planned as its own unit. Tests are not changed (TESTING.md T2) and
   the gate passes before and after; a grid's and Hermite data's bits are shown kept as
   the template's item 4 shows them. What it reads is the template's.

Enforced by `scripts/audit/retrospective.py` past the count above, and the gate past
TESTING.md §4's time and memory; that a unit's commit rewriting the Done entry changes the
count of units and says what it redid, by `commit_msg_check.py`;
that it raises the count by one, that what it says is true, and refactoring's reading and the public API, by **nothing** but review (ADR-0004). Each
milestone's checklist in ROADMAP.md lists it, the input boundary's review and the fuzz
round, which `scripts/audit/retrospective.py` holds while a box of it is unticked.
