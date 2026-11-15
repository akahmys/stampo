# The agent's shell, as run

What the shell Claude Code runs commands in has shown of its behaviour, past its
documentation. It is read before a search's result is trusted, and added to after
(PLANNING.md §6). Each entry names the shell or program it was seen on, the date and where.

## zsh's globbing

- An unquoted word holding `*` that matches no file stops the whole command before it
  runs: `grep -rn "fn quoted" --include=*.rs crates` printed
  `no matches found: --include=*.rs` and nothing else, which a reader can take for a
  search that found nothing. Quoted, `--include='*.rs'`, it found `step.rs`'s `quoted`
  (zsh 5.9, macOS, 2026-11-14, the stampino repository; first seen in the unit of the
  review's defect #1, 2026-11-12).

## grep

- In this shell `grep` is a function, not `/usr/bin/grep`: it runs ugrep with `-G
  --ignore-files --hidden -I` and the `.git`-like directories excluded (`which grep`,
  ugrep 7.8.4, 2026-11-14). The audit's scripts run under `sh` and `bash`, where `grep` is
  BSD grep (ADR-0003). `command grep` runs BSD grep here.
- ugrep refuses a pattern past its complexity limits with an error, `exceeds complexity
  limits`, where a long text copied from a document was searched for as a regular
  expression (the units of the review's defects #1 and #4, 2026-11-12, as their session's
  transcript shows; the pattern was not kept). Whether `-F` avoids it was not measured.
