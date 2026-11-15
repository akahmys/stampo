# ADR-0003: Commits are scanned for secrets, personal data and outside paths, and the hooks are guarded

- **Status**: Amended
- **Date**: 2026-10-16

## Context

A secret, the owner's name or an absolute path into a home directory, once committed,
stays in the history. Commit hooks are skipped with one flag, and an agent skips them
readily when they fail.

## Decision

- betterleaks scans the staged change (`pre-commit`), the message (`commit-msg`), and in
  the audit the working tree and the whole history. Its default rules are extended, not
  replaced, and the audit fails when fewer than 100 load.
- The owner's name is matched by rules kept outside the repository, since a committed
  rule naming a person leaks the name.
- A relative path is resolved against the file holding it and fails when it leads outside
  the project (`scripts/audit/paths.py`).
- Everything fails closed: a missing scanner or rule file stops the commit.
- The audit fails while the hooks are not installed, and a Claude Code hook blocks
  `--no-verify`, a change to `core.hooksPath`, and `git push`.

## Consequences

A command written to evade the Claude Code hook can pass it; the history scan in the
audit is the backstop.

## Amendment (2026-10-20)

When stampo started from the project template, the human asked that no directory outside the
project and not the owner's name reach any file.

- A second betterleaks rule, `home-path-outside-project`, catches `~/<dir>`, which showed
  the owner's layout where the absolute-path rule saw nothing. A tool's configuration
  directory (`~/.config`, `~/.cargo`, `~/.rustup`) is allowed, since the rules name the
  files kept there.
- The `commit-msg` hook also scans the author and committer with the personal rules, so a
  wrong identity stops the commit instead of reaching the history and failing the audit.
- File names, branches and tags are scanned too (staged names in `pre-commit`, all of them in
  the audit), since a content scan never reads a name.
- betterleaks does not read binary files, so `paths.py` fails a PNG with a text chunk: golden
  images are committed, and an encoder can write a path or a name into one.
- `out/` and the fuzzer's corpus, findings and coverage are skipped by the scan, as CODING.md
  L2 already said of the audit.

Shown to fire: the new rule found a path from the home directory to a projects folder in a
test file, and passed `~/.config`; the hook refused a commit with the owner's name as author
and passed one without; a file named after the owner and a PNG with a text chunk both
failed.

## Amendment (2026-10-24)

The repository gained a remote, so `claude_guard.py` no longer blocks a push; it blocks a
push that rewrites or deletes the remote's history (ADR-0021). A pre-push hook runs the
gate. The guard's cases joined the audit's self-test.

## Amendment (2026-10-24, other projects' copies)

The second retrospective found a `touch` on a file in cargo's copy of brodo, made while
measuring. The human decided that `claude_guard.py` blocks a shell command writing under
`.cargo/git/checkouts` or `.cargo/registry` (touch, rm, mv, cp, sed -i, a redirection and
the like), with cases in the self-test; a command written another way can pass.

## Amendment (2026-10-24, the design)

The third retrospective found a change to ARCHITECTURE.md committed without its ADR. The
human decided that `commit_msg_check.py` treats ARCHITECTURE.md as it treats a rule file:
its change names an ADR and stages one. The self-test runs it on four staged changes in a
scratch repository; with the check removed, two of them failed.

## Amendment (2026-11-08, the configuration the audit scans with)

The audit's scan of the working tree and its count of rules ran betterleaks without `-c`,
and betterleaks 1.10.0 loads no configuration it is not given ("automatic config loading
disabled, using default config"): the scan ran the default rules alone, without the two
rules for paths outside the project or the allowlist of build output, and the count read
466 rules whether `[extend]` was there or not. It came to light when rustdoc's search index
under `target/doc` matched a default rule the allowlist is meant to skip. The hooks named
the file and were not affected. The human decided that both name `.betterleaks.toml` with
`-c`, as the hooks do; the count then reads 468, and fails with `[extend]` taken out.

## Amendment (2026-11-08, checks that pass on a tool's failure)

Asked whether other checks passed without checking, as the scan above did, the agent read
the audit and the hooks and found four. The audit's scan of the history ran betterleaks
without `-c`, the default rules alone: in a scratch repository a path outside the project,
committed, passed it, and was found with `-c`; the project's history, scanned with `-c`,
holds none. Three more took a tool's failure for a pass: `cargo tree` for a target it
cannot read (status 101) found no `cc`; grep unable to read the sources (status 2) found
no error filtered away; and the provenance guard read no commit message when `git log`
failed. The human decided that the history is scanned with `-c .betterleaks.toml`, and
that each of the three fails when its tool does.

## Amendment (2026-11-09, M3's retrospective: the checks run on known cases)

The five checks above had passed without checking for milestones, found only when a scan
matched what it should have skipped, and then by reading; of the audit's 23 steps one, the
`png` check, had been shown once to find what it looks for. The human decided that each
check that runs a tool becomes a function of its inputs in `scripts/audit/checks.sh`,
returning 0, 1 for a finding, or 2 for its tool not running, and that
`scripts/audit/controls.sh`, a step of the audit, runs each on planted cases: what it must
find, what it must pass, and where it can, its tool failing. Moving the checks there found
five more of the same kind: Rule 8's grep, T1's grep and `find`, and the `png` check's
`cargo tree` each took their tool's failure for a pass, and the scan of file names took
`git ls-files` failing for no name. Writing the cases found a sixth: BSD grep with
`--include` skips a directory that is not there, silently and with status 1, "none found",
so Rules 8 and 9 and T1 passed on a source directory misnamed; each check now looks at its
directories first. Each fails now. `cargo deny` and betterleaks give 1 for a finding and
for their own failure alike, so for them a failure is a finding.

## Amendment (2026-11-14, the retrospective after M4's)

`claude_guard.py` blocked a command that only read under `.cargo/registry`, its errors sent
to `/dev/null`: any `>` in a segment naming cargo's copies counted as a write. The human
decided that a redirection to `/dev/null`, `>` or `>>` with any descriptor before it, is
not counted; `>>` to a file there and `> /dev/nullx` still are. `selftest.py` holds the
three cases. The whole gate, run on a copy of the tree at 3936f58 with the change applied,
passed (2026-11-14).
