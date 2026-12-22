# ADR-0039: Guards stop what cannot be undone, and checks read what was written

- **Status**: Accepted
- **Date**: 2026-11-19, rewritten 2026-11-22, 2026-11-25, 2026-11-26, 2026-11-27 and 2026-11-29

## Context

The owner asked on 2026-11-19 for the checks to be reviewed as a whole, the ADRs' reasons
set aside, for what was unnecessary, meaningless, not fitting its intent, duplicated and
missing. Measured that day (the gate at 91187a5, run once on a quiet machine, each line
timed):

- **The gate took 163 s,** 50 s of it betterleaks over the whole history, which the commit
  hooks had already scanned commit by commit.
- **The tests' 10 s limit failed by load.** It is judged at a 1-minute load under 6, where
  TESTING.md T13 calls a machine quiet under 2.5. It failed 22 times in the sessions'
  transcripts, and once that day at a load of 5.9.
- **The rule documents ran to 8997 words,** and the ADRs held 206 amendments: ADR-0023 34,
  ADR-0004 23, ADR-0022 16 and ADR-0024 15. 31 rules said nothing enforced them.
- **The guards listed forbidden ways of writing a command, and ordinary ones got through:**
  - `git push --no-verify`, and `--no-veri` shortened as git takes it;
  - a heredoc written before its redirection, and `tee`;
  - `cd` before an in-place edit;
  - a copyleft URL fetched by `git clone`.

  Each hole closed had added a rule and an amendment. The guards on how a file was edited
  refused 39 commands in the transcripts, and refused harmless ones too.
- **The hand-written checks had holes that no case showed.** `source.py` read 81 of
  `point.rs`'s 715 lines, stopping at a `#[cfg(test)]` on a field, and missed a function
  calling itself on its signature's line. Of the hand-written checks, only the shell ones
  were run on planted cases.
- **A fix to any file under `scripts/audit/` counted as a rule change and needed an ADR,**
  a tool's bug fix among them.
- **The same rule stood in two to four documents,** in about ten cases. Tools' manuals
  stood among the rules.

The review is in `out/inventory-checks.md`, `out/findings-checks.md` and
`out/shape-proposal.md`, outside the repository's history.

## Decision

The owner decided (2026-11-19), each the proposal put:

1. **D1. A guard stops only what cannot be undone after it,** and it lists what it allows,
   not what it forbids:
   - a push, only `git push origin main` and `git push origin v<version>`;
   - skipping a hook, any option of a commit beginning `--no-v` or `-n`, and setting
     `core.hooksPath` to anything but `scripts/hooks`, reading it passing;
   - reading a forbidden source, by its path or its URL, a shell command's URL among them;
   - writing into cargo's copies of other projects.

   The pre-push hook pushes HEAD alone.
2. **D2. How a file was edited is not guarded, but for an in-place edit by a pattern and
   a write into the repository by the shell.** What was written is read in the diff by
   the gate and review. `edit_all.py` stays as a tool. The guard on `time` stays, since
   how a time was taken leaves no trace. `sed -i` and `perl -i` are refused on any path
   (2026-11-26, the owner deciding at the retrospective after R2a): a pattern can match
   where it was not meant to, a destructive mistake nothing shows until the diff is read,
   and the owner's agreement that files are edited by the Edit and Write tools or
   `edit_all.py`, kept on 2026-11-20 with no check, was broken by 33 in-place `sed` edits
   of the repository's files in the session records from 2026-11-20 to 2026-11-26, against
   the two the agent reported. A redirection or `tee` into the working tree, not ignored
   by git, and an inline Python script that opens a file for writing are refused
   (2026-11-27, the owner deciding at the retrospective after Q29c): the agreement was
   broken again after the guard on `sed -i`, by an inline Python script rewriting
   `spikes/q29c-bounds/src/main.rs` and two heredocs writing spikes' `Cargo.toml`. A
   spike's run kept as its record passes, `sh spikes/<name>/run.sh` into its `OUTPUT.txt`
   and `diff` into its patch.
3. **D3. The gate is three stages:**
   - **commit**, the hooks: the staged change and the message;
   - **push**, the pre-push hook: the whole gate, betterleaks over the commits not yet
     pushed, the tests' limit judged on their CPU time;
   - **version**, before a version is set: the history whole, the fuzz round and the
     input boundary's review, its probe kept in the repository.
4. **D4. The rule documents are rewritten, each fact in one place:**
   - AGENTS.md: precedence, sources and principles, with precedence between the phase
     documents;
   - CODING.md and TESTING.md: their rules, each naming what holds it;
   - PROCESS.md in place of PLANNING.md: units, plans, spikes and retrospectives as
     principles;
   - `docs/templates/`: a plan's, a spike report's, a retrospective's and a version's
     checklists;
   - AUDITING.md: the gate's stages and one line for each script;
   - each tool: its use, in its docstring.
5. **D5. Rules and tools are apart.**
   - **A rule** needs the owner and an ADR: the documents, the lint and scanner
     configuration, and what a guard allows.
   - **A check's code** changes without one while what it holds does not change, its
     known-answer cases passing.
   - **A tool** is code like any other, its self-test passing.
   - Every hand-written check has known-answer cases.
6. **D6. A rule enforced by nothing goes one of three ways:**
   - **Checked by a machine**, where that is cheap:
     - a time's load lines in a report, and the `run.sh` that ran it;
     - a test's break named in its commit;
     - a version's tag;
     - scripts outside `scripts/`;
     - commits kept apart;
     - a test removed or ignored.
   - **A checklist's line**: a plan's items, halved, and a retrospective's record.
   - **The human's check, named as such**: approval, and reading within S1.
7. **D7. The ADRs most amended, 0004, 0022, 0023 and 0024, are superseded** by records of
   the rules as they then stand. Later decisions rewrite the ADR on their topic rather than
   add amendments.

The owner's working agreement, that files are edited by the Write and Edit tools or
`edit_all.py`, is the owner's to keep or drop; the guard of D2 holds its in-place pattern
edits and its writes by the shell into the tree, and nothing holds `cp`, `mv`, a script
run from a file, or a target named by a variable.

## Consequences

- **Done so far:**
  - `documents.py` finds a `<DOCUMENT>.md §N` naming no section of the document, outside
    the ADRs and spikes, records of their day, with 4 known-answer cases; at b8c9dba it
    found none of 226 references (2026-11-19).
  - PLANNING.md keeps its name, the owner's choice over PROCESS.md, so that the 45 ADRs and
    spikes naming it still name a file; its sections keep their numbers, but §8, removed.
    It went from 2863 words to 1521, its procedures to four checklists in
    `docs/templates/` of 1563 words between them (`wc -w`, 2026-11-19). Its 47 numbered
    items went:
    - §1's five stay, but the check of brodo's remote `HEAD` at each unit's start, which
      decided nothing and repeated the retrospective's, the owner's choice: it is the
      retrospective's and the version's;
    - §2's five stay, its enforcement named; §4's second bullet, the same as §2 item 4,
      joins the first;
    - §3's four, a spike's, and §6 items 8 and 9, a run measured and a copy built, go to
      `spike.md`, which also states what a report holds, which no rule did;
    - §5's twenty go to `plan.md` as eleven, the owner's choice: items 4 to 7 as one, 8, 9,
      10 and 18 as one, 12 and 13 as one, and 14, 15 and 17 as one, none dropped;
    - §6's other nine stay, shortened;
    - §7's two stay as their definitions, their procedures and brodo's record going to
      `retrospective.md`;
    - §8, edit_all.py's use, was its docstring already.

    Whether every item's sense survived is held by **nothing** but review. `version.md`
    names TESTING.md's rules and adds CHANGELOG.md's check, which no rule held.
  - D1 and D2 (2026-11-20), the owner choosing each as proposed:
    - a push passes only as `git push origin main` or `git push origin v<version>`,
      redirections after it allowed, `-q` not; of 6854 shell commands in the session
      records, the 52 now refused were all `git push` with `-q` or no refspec;
    - `core.hooksPath` passes only installed as `scripts/hooks` or read, so that
      `git -c core.hooksPath=… commit`, which passed, is refused;
    - the guards on `sed -i`, inline interpreters, redirections and `tee` are removed,
      248 of those commands passing that were refused;
    - a command inside quotes or a variable is not seen, a limit accepted and written in
      AUDITING.md §2;
    - a URL in a shell command is checked against `COPYLEFT`, as WebFetch's is;
    - the pre-push hook refuses a ref that is not HEAD, a tag peeled to its commit.

    The owner's working agreement on how files are edited stays, the owner's choice; no
    check held it until D2's guard on `sed -i` and `perl -i` (2026-11-26), whose 13
    known-answer cases in `selftest.py` a guard never matching fails 8 of. Of 17 523 shell
    commands in the session records, it refuses 123, 75 of them on the repository's files.
    A `perl -0pi`, its options holding a digit, passed it once in a prototype's copy, and
    is refused since M6's retrospective (2026-12-22).
    D2's guard on writes by the shell (2026-11-27): of 9879 shell commands in this
    project's session records it refuses 437 more, none passing that was refused. 160 are
    redirections and `tee` into the tree: `crates` 62, `docs` 46, `spikes` 43 (an
    `OUTPUT.txt` put together by hand among them), `fuzz` 7, `PROVENANCE.md` 2. 277 are
    inline Python scripts writing a file: 132 name no path outside the tree, nearly all
    rewriting its files, and 145 name the scratchpad or a temporary directory, many of them
    writing only there, which a script run from a file or the Write tool does instead. Its
    13 known-answer cases that block fail under the guard without it.
  - D3's push and version stages (2026-11-20), the owner choosing each as proposed:
    - `tests.py` runs each test binary on its own, the doctests as one, and judges each on
      its CPU time, at most 80 s on this machine's ten cores, and its memory, at most
      2 GB, with 6 known-answer cases; the wait for a load under 6 and `timed.py
      --settle` go. Run on their own (`cputimes.py`, a scratch script), the slowest
      binary, scroll, took 47.7 to 56.2 s of CPU and 5.2 to 6.1 s of wall time quiet,
      and 49.8 to 50.2 s of CPU and 10.4 to 10.5 s of wall time with a second run beside
      it, a load of 12.17 at the end, made so on purpose and not a quiet machine
      (2026-11-20);
    - the history is read by betterleaks from `origin/main` on at a push, whole with
      `--version` or no `origin/main`;
    - the fuzz round and the input boundary's probe are left to a unit of their own,
      before the next version.
  - D5's known-answer cases (2026-11-20), the owner approving the plan: `selftest.py`
    runs `source.py` on 12 planted crates, `workspace.py` on 32 planted manifests,
    `documents.py` on 16 trees beside its sections' 4, `paths.py` on 5, `provenance.py`
    on 6 and `reports.py` on 6, each check taking its root, and each breaks once
    (`break_once.py`, one break for each script, two for `source.py`). `source.py` cuts a
    file only at a `#[cfg(test)]` opening a `mod`, and counts the calls of a body begun on
    its signature's line: it reads 14833 lines of production code where it read 14496,
    `point.rs`'s 418 where 81, and finds 261 calls in `stampino` where 240, no new
    finding.
  - The retrospective after these five units (2026-11-20), the owner choosing each as
    proposed:
    - `tests.py` prints the three runs of the most CPU and the load before and after the
      runs. scroll had taken 66.0 and 68.0 s of CPU in two gates on 2026-11-19, where 47.7
      to 56.2 s alone, a figure the gate's line, naming only the most, left untraceable;
      in five gates on 2026-11-20 the most was blend_chain's, 51.2 to 53.4 s, scroll's
      47.5 and 49.4 s in the two that named it. Why the figure grew is not known;
    - a break a report claims names its `break_once.py` run, joining D6's checks: one was
      reported as not failing with no run of it, and a time taken on a loaded machine was
      set in a table as quiet.
  - The retrospective after M4b (2026-11-21), on brodo's audit practices, the owner
    approving its plan: Rules 8 and 9 are read by `source.py --errors`, a hand-written
    check with known-answer cases (D5), each file's strings and comments blanked by a
    lexer taken from brodo's `source.py`, in place of `checks.sh`'s grep line by line,
    which on the cases set before measuring missed five of the six it must find, across
    lines, by paths and of a closure, and found four of the five it must not, in comments
    and strings and among a type's other arguments; 15 cases and 4 breaks. The audit's
    tools run the versions `project.py`'s `TOOL_VERSIONS` states, cargo-deny 0.20.2 and
    betterleaks 1.10.0, and cargo-fuzz 0.13.2 at the version stage (`tools.py`): a tool's
    version changes what the gate finds on one commit, and with no CI to install them,
    as brodo's workflow does, `project.py` is their one home; rustc's stays
    `rust-toolchain.toml`'s. The fuzzer's nightly is not pinned, the owner choosing
    (2026-11-21) to watch cargo-fuzz's version alone, a pin making each nightly a rule's change;
    4 cases and 2 breaks.
  - The short retrospective opening the whole review (2026-11-21), the owner choosing
    each as proposed: `copy_gate.py` makes a rule's copy as AGENTS.md says, HEAD's tree
    committed before its hooks, the working tree's change, tracked and untracked, through
    them, outside the tree, and runs the gate there, a copy's gate having run once in the
    working tree when a shell left a list of paths one word; 3 cases and 2 breaks.
    `docs/templates/plan.md` gained three lines, in ADR-0042. A gate failing on
    `cargo fmt` changed nothing, the gate having caught it.
  - The whole review's register of claims (2026-11-22), the owner approving its place:
    `docs/review/claims.md`, in AGENTS.md's table while the review lasts and removed
    when it closes, its findings landing as tests, document changes and ADRs.
  - The register's findings in five groups (2026-11-22), the owner approving the order
    and four decisions as proposed: features not built taken out of ARCHITECTURE.md, which
    points to ROADMAP.md §2 for them; a claim the code does not meet reworded to what it
    does rather than built; an error no input reaches kept, named as an invariant with the
    check that bounds it; each documented default asserted by a test. The first group
    took out or reworded the register's eleven rows marked absent and corrected three
    more: `thiserror` unstated twice, and that a face's name does not say its composite,
    false since names became paths. The second brought six errors about in tests, 7
    breaks, and documented four as a defect's guards in ADR-0043.
  - D3's version stage, its fuzz round (2026-11-20), the owner approving the plan:
    `verify_compliance.sh --version` runs `fuzz.py`, every target 900 s by TESTING.md
    §3's command, then `fuzz/accepted` on its corpus, failing on an exit other than 0, an
    artifact, no run named and none accepted, with 7 known-answer cases and 3 breaks. The
    input boundary's probe is a unit of its own, the owner choosing its place as proposed:
    an example in `crates/stampino`, run by a script through `timed.py`, its times
    reported and judged by no limit.
  - The probe (2026-11-20): an example of a library crate may not print (CODING.md Rule
    18), so the owner chose `xtask` instead, which `project.py` names as tooling that may.
    `xtask boundary` builds M4's and M4a's review cases, recovered from their sessions'
    records; `boundary.py` runs the 12 at the version stage, with 9 known-answer cases
    and 2 breaks. The push stage, timed on copies, took 118.57 s with it and 119.36 s
    without.
  - D4's first part (2026-11-20), the owner approving the plan: AUDITING.md holds the
    gate's stages, moved from TESTING.md §4, and one line for each step; what a tool does
    is its docstring's or its configuration's comments', each fact checked there before
    its paragraph went. It went from 1961 words to 1257 and TESTING.md from 2174 to 2055
    (`wc -w`); a line saying the fuzzer ran outside the gate, wrong since its round joined
    the version stage, went, as did a table header TESTING.md §4 had left empty. D4's
    second part rewrites TESTING.md, CODING.md and AGENTS.md, and D6's checks follow.
  - With it, the owner approving (2026-11-20), `documents.py` fails a file in
    `scripts/audit/` or `scripts/hooks/` that AUDITING.md does not name, so that a check
    added is listed where checks are looked for. On the tree it found `edit_all.py`, now
    named; it has 2 known-answer cases.
  - D4's second part (2026-11-20), the owner approving the plan: in TESTING.md,
    CODING.md and AGENTS.md a rule that review held says so, as the human's review,
    approval or decision, D6's third way; T10's review and V2 point to the version's
    checklist, its second; the rules a machine can check (T2's removed test, T3's run,
    T13's loads, V4, L4) still say **nothing** until D6 checks them. What `break_once.py`,
    `tests.py` and `fuzz.py` do left the rules for their docstrings, each fact found there
    first, and the gate is pointed to in AUDITING.md §1. TESTING.md went from 2055 words
    to 1873; CODING.md and AGENTS.md grew from 1097 to 1112 and 1234 to 1238 (`wc -w`),
    "the human's review" being longer than "nothing". With PLANNING.md's part, above, D4
    is done.
  - D6's commit stage (2026-11-20), the owner approving the plan and both its choices as
    proposed: `commit_msg_check.py` refuses a commit adding more `#[test]`s under
    `crates/` than it removes unless its message holds `break_once.py`'s last line, `N of
    N breaks as expected` (T3), `Breaks: none — <why>` passing there until the
    retrospective of 2026-12-17: five tests of a face's slope (8d4ae1e) had landed with it,
    the only commit of the 38 holding it to add a test, and one of seven breaks run on them
    after failed no test; one removing more than it adds
    unless it names and stages an ADR (T2); a rule's change staged with `crates/*/src/`,
    its own tests allowed; and a golden image staged with anything but `crates/*/tests/`,
    ROADMAP.md and ADRs (PLANNING.md §1). A test `#[ignore]`d stays T1's, the 23 added
    in the last 400 commits each an acceptance test needing local files. Over those 400
    commits none removed a test, no golden image went with other files, and 11 joined a
    rule and `crates/`, 6 of them `crates/*/src/`: a retrospective's refactoring, a
    rename, the first commit; such a commit is now two. A lint tightened whose code must
    change first lands that code in a commit before it. 10 known-answer cases and 5
    breaks. D6's other checks, the push and version stages', are a unit of their own.
    The golden image's part was withdrawn at the second retrospective of 2026-11-22, the
    owner deciding: a graph's four golden files, kept apart from the code writing them
    (985cb7c after 3c29fe2), left that code's commit failing the three tests comparing
    them, and a golden file now goes with its code. Of the seven commits touching a golden
    file, that one alone had been split by it.
  - The retrospective after these five units (2026-11-20), the owner choosing each
    proposal as made:
    - a plan reads the record of its decision first (`docs/templates/plan.md` item 1):
      a unit was planned to rename PLANNING.md from D4's text, the owner having chosen
      on 2026-11-19 to keep its name, and the plan's record said the opposite until
      corrected;
    - a plan lists the lines of the documents its change makes untrue, found by
      searching for the names of what it changes (`plan.md` item 3): the fuzz round
      joined the version stage while AUDITING.md still said it ran outside the gate;
    - a rule's copy is two commits, HEAD's tree before the copy's hooks are installed and
      then the change through them (AGENTS.md, "Changing the rules"): with D6's commit
      checks, a commit of the whole tree stages a rule's file with `crates/*/src/` and is
      refused, which made the copy twice.
    No check had passed without checking. No code under `crates/*/src` changed since
    0.6.0, so nothing was refactored; brodo's record held (2026-11-20).
  - D6's push and version stages (2026-11-20), the owner approving the plan and both its
    choices as proposed: `workspace.py --tags`, at the version stage, fails a release in
    ROADMAP.md §5 without its tag `v` + the version on a commit whose `Cargo.toml` states
    it, the last row's tag excused while changes wait uncommitted, since the version
    stage runs before the commit that sets a version (V4). It was planned for the push
    stage; the gate on a `git archive` copy failed it there, a copy having no tags, and
    the owner moved it to the version stage, so a version's tag is checked at the next; `paths.py` fails a tracked file outside `scripts/`
    that is a script by its suffix or mode (L4); `reports.py` fails a time a spike's
    report quotes that its output does not print before a quiet `timed.py` load line
    (T13). On the tree they found nothing but the times of two spikes whose programs
    timed themselves, nearest-search's 4 and q11-arris-common's 26, listed in
    `project.py` as written before. A break a report claims is held by the commit
    stage's check of a test's break; the spikes' four reports mentioning a break name
    none of `break_once.py`'s, so no check of them was made. 14 known-answer cases and
    8 breaks. With this D6 is done.
  - D7's first part (2026-11-20), the owner approving the plan and its choices as
    proposed: ADR-0040 supersedes ADR-0004 and ADR-0041 ADR-0022, each stating the rules
    in force with what made them and those retired, every one of the 23 and 16
    amendments placed on a line of one or the other; 2842 and 2173 words to 746 and 652
    (`wc -w`). Citations of the old numbers stay, their records naming the new. AGENTS.md
    writing rule 5 and `docs/adr/README.md` say a later decision rewrites the record on
    its topic in place, records amended before keeping their amendments. ADR-0023 and
    ADR-0024 are the second part.
  - D7's second part (2026-11-20), as the first: ADR-0042 supersedes ADR-0023 and
    ADR-0043 ADR-0024, every one of the 34 and 15 amendments placed; 4264 and 4137
    words to 1032 and 637 (`wc -w`), the input boundary's limits each found still in
    the code. With this D7 is done, and ADR-0039's reorganisation with it.
  - The retrospective after Q28 (2026-11-25), the owner choosing each proposal as made:
    a spike's report quoting a time has `spikes/<name>/run.sh`, which makes the copy,
    first prints `## run.sh <HEAD's hash> <date>` and runs every command it times one
    after the other, and `reports.py` fails a report whose times are not printed after
    the last such line in its `OUTPUT.txt`, their load lines read there (T13). Q28's
    extension set R1's row of 1000 against HEAD's and B1's times from the first Q28 run,
    not run one after the other, which no check held; and a set of timed commands held in
    a zsh variable ran nothing, one word, unseen until its results were read. CODING.md
    L4 allows a spike's `run.sh`, not executable, the owner choosing it over a place in
    `scripts/`. On the tree it found q28-point-boxes alone, corrected by its own run; the
    13 other spikes quoting times are listed in `project.py`'s `REPORTS_BEFORE_RUN`. 14
    known-answer cases and 4 breaks.
  - Antigravity `PreToolUse` hooks (2026-11-29), the owner approving: `.agents/hooks.json`
    registers `claude_guard.py --antigravity` and `provenance_guard.py --antigravity` by
    relative paths from `.agents/`, sharing the guards' logic with `.claude/settings.json`
    without duplicating it. Under `--antigravity`, both scripts read `toolCall.args`
    (`CommandLine`, `command`, and MCP `Arguments.CommandLine`/`Arguments.command` for
    `claude_guard.py`; all nested strings recursively for `provenance_guard.py`) and write
    `{"decision": "deny", "reason": "..."}` or `{"decision": "allow"}` on stdout with exit
    0, leaving the Claude Code mode (exit 2 / 0) unchanged. `.agents/hooks.json` is listed
    as a rule file alongside `.claude/settings.json` in `AGENTS.md`, `CODING.md`,
    `AUDITING.md`, `ARCHITECTURE.md` §3 and `commit_msg_check.py`, with 19 new
    known-answer cases in `selftest.py` (9 for `provenance_guard.py --antigravity`, 8 for
    `claude_guard.py --antigravity`, and 2 for `commit_msg_check.py`).
- **The work is done in units of its own** before M4b, which waits. They are listed in
  ROADMAP.md §1, and estimated at 8 to 11 units, by M4a's pace of about an hour a unit,
  not measured.
- **The fixes made during the review are redone in the new shape,** not committed as they
  stood (kept in `git stash`):
  - `source.py`'s cut at a test module;
  - its calls on a signature's line;
  - the guards' and the pre-push hook's, redone in the second unit.
- **Not measured, and so not claimed:**
  - the length of the documents rewritten.
