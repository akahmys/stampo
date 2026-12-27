# ADR-0021: A unit ends in a commit, pushed through the gate

- **Status**: Amended
- **Date**: 2026-10-24, rewritten 2026-12-18 and 2026-12-27

## Context

The repository gained a remote, a private GitHub repository, with no hosted CI. Commits
had been made when the human asked, and `claude_guard.py` blocked every push "until the
human decides the repository has a remote". Whether a commit passed the gate was checked
by nothing.

## Decision

The human decided:

- **G1.** A unit of work ends in a commit the agent makes without asking, once the gate
  passes and ROADMAP.md §1 is updated, for a unit whose plan the human approved: approving
  the plan approves its commit. The commit message ends with the gate's last line.
- **G2.** A change of rule, an ADR's acceptance, and golden images are committed apart from
  code.
- **G3.** Work is committed on `main`; there are no branches or pull requests.
- **G4.** Each commit that passed the gate is pushed. The pre-push hook runs the gate on a
  working tree with nothing uncommitted, and refuses the push unless it passes, so nothing
  reaches the remote unchecked. A push never rewrites or deletes the remote's history:
  `claude_guard.py` blocks one that is forced, mirrored or deleting, or has a refspec
  starting `+` or `:`; that the remote refuses forced pushes on `main` is the human's
  setting.
- **G5.** The only tags are versions (TESTING.md V4), pushed with their commit.
- **G6.** The gate's last line quoted in a commit is from a run on the tree committed. The
  gate notes the working tree it starts on and, every step passing and the tree
  unchanged, records its hash in `out/gate-passed` (`scripts/audit/passed.py`);
  `commit_msg_check.py` refuses a message quoting `=== AUDIT PASSED ===` unless the
  record is the staged tree's. ADR-0025's acceptance (`7bb6dee`) had quoted the line from
  the gate run on a prototype's tree, not its own (the retrospective of 2026-12-18, the
  owner deciding). A commit staging part of the tree the gate passed on is refused the
  line, the gate having judged another tree; a copy's commit by `copy_gate.py`, made
  before its gate runs, quotes none.
- **G7.** The gate runs its tests, and at a version the fuzz round and the probe, only once
  every step before them has passed. A gate failed by an earlier step fails whatever they
  say, and is run whole again on the tree mended: a fuzz lock file, a recursion misread and
  a self-test's case had each been waited for through the tests (the retrospective of
  2026-12-27, the owner deciding). What a failed gate no longer shows is a test failing
  beside the step, found by the run after.
- Rejected: pushing in batches, or only when asked; a push without the hook, which left
  the gate's passing to nothing.

## Consequences

A push takes as long as the gate. `claude_guard.py`'s cases are in the audit's self-test,
so a pattern that stops matching fails the audit. A commit made while the gate fails, as
the one landing a check that the work so far fails, is not pushed until the gate passes.

## Amendment (2026-11-19, the retrospective before M4b's implementation)

A push of dc460ec was refused by the pre-push hook, the gate's last line
`=== AUDIT FAILED ===`, and the hook kept nothing else: the gate run by hand on the same
commit passed, and the push made again went through, the cause unknown. The human decided
that the hook writes the gate's whole output to `out/pre-push.log`, which git ignores, and
names it in its refusal, held by the hook.
