# ADR-0021: A unit ends in a commit, pushed through the gate

- **Status**: Amended
- **Date**: 2026-10-24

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
