#!/usr/bin/env python3
"""Claude Code PreToolUse hook on Bash (`.claude/settings.json`). Exit 2 blocks the call.

It stops what cannot be undone after it, and an in-place edit by a pattern; of git it
names what it allows rather than what it forbids (ADR-0039 D1 and D2, AUDITING.md §2):

- **A push** passes only as `git push origin main` or `git push origin v<major>.<minor>.<patch>`,
  redirections after it allowed; any other push is blocked, so a shortened option or a
  form not foreseen cannot get past it. The pre-push hook runs the gate on the push and
  refuses a ref that is not HEAD (ADR-0021).
- **Skipping the commit hooks**: an option beginning `--no-v` (git takes any unique
  prefix of `--no-verify`) or a short option holding `n`, on a commit, merge, rebase,
  cherry-pick, am or revert.
- **`core.hooksPath`**, named anywhere in a git invocation, passes only as
  `git config core.hooksPath scripts/hooks`, which installs the hooks, or as a read
  (`git config core.hooksPath`, `git config --get core.hooksPath`); `-c core.hooksPath=…`
  on another command is setting it.
- **A write under cargo's copies of other projects**, `.cargo/git/checkouts` and
  `.cargo/registry` (touch, rm, mv, cp, sed -i, a redirection and the like): those are
  other projects' files (ADR-0003). A redirection to `/dev/null` writes nothing there.
- **A time taken outside `scripts/audit/timed.py`**: a segment run by `time` or
  `/usr/bin/time`, which takes no account of the machine's load (TESTING.md T13). How a
  time was taken leaves no trace in what was written, so it is stopped here.

- **An in-place edit by a pattern**: `sed -i` (`--in-place`) or `perl -i`, on any path. A
  pattern can match where it was not meant to, and nothing shows what it changed until the
  diff is read: files are edited by the Edit and Write tools or `edit_all.py` (ADR-0039 D2).

How a file is otherwise edited is not guarded (ADR-0039 D2): what was written is read in
the diff by the gate and by review.

Only an invocation is read: once heredoc bodies and quoted strings are removed, a segment
of the command, split at `;`, `&`, `|` and line ends, whose first word is `git` (after
variable assignments). Text that merely mentions git is not one. A command inside quotes
(`sh -c "…"`) or a variable is not seen and passes; that limit is accepted (ADR-0039).
"""

import json
import re
import sys

SEGMENT = re.compile(r"[^;&|\n]+")
# Cargo's copies of other projects, and the commands that write a file they name.
CHECKOUTS = re.compile(r"\.cargo/(git/checkouts|registry)\b")
WRITES = re.compile(r"^\s*(touch|rm|mv|cp|chmod|chown|ln|tee|truncate|install|mkdir)\b"
                    r"|\bsed\s+(-[A-Za-z]*i|--in-place)|(?<!>)>(?!>?\s*/dev/null\b)")
GIT = re.compile(r"^\s*(?:\w+=\S*\s+)*git\b(.*)$", re.DOTALL)
# A segment editing a file in place by a pattern: `sed -i`, `sed --in-place`, `perl -i`,
# its short options joined or not (`-pi`, `-i.bak`).
IN_PLACE = re.compile(r"^\s*(?:\w+=\S*\s+)*(?:sed\s+(?:\S+\s+)*?(?:-[A-Za-z]*i|--in-place)"
                      r"|perl\s+(?:\S+\s+)*?-[A-Za-z]*i)")
# A segment run by `time`, the shell's or the program.
TIME = re.compile(r"^\s*(?:\w+=\S*\s+)*(?:/usr/bin/)?time\b")
# A redirection and its target: `>`, `>>`, `2>`, `2>&1`. The segments are split at `&`,
# so `2>&1` leaves `2>` with no target.
REDIRECTION = re.compile(r"(?:\d|&)?>>?\s*(?:&\d+|[^\s<>]*)")

PUSHES = [["origin", "main"]]
VERSION_TAG = re.compile(r"^v\d+\.\d+\.\d+$")
HOOKED = {"commit", "merge", "rebase", "cherry-pick", "am", "revert"}
SKIPS_HOOKS = re.compile(r"^(--no-v\S*|-[A-Za-z]*n[A-Za-z]*)$")
HOOKS_PATH = re.compile(r"core\.hookspath", re.IGNORECASE)
HOOKS_PATH_ALLOWED = [["core.hooksPath", "scripts/hooks"], ["core.hooksPath"],
                      ["--get", "core.hooksPath"]]

HEREDOC = re.compile(r"<<-?\s*(['\"]?)(\w+)\1([^\n]*)\n.*?\n\s*\2\s*(?=\n|$)", re.DOTALL)
QUOTED = re.compile(r"'[^']*'|\"(?:\\.|[^\"\\])*\"")


def code_only(command: str) -> str:
    """The command without heredoc bodies and quoted strings, which are data, not commands.
    What follows a heredoc's marker on its line is the command's."""
    return QUOTED.sub("''", HEREDOC.sub(lambda m: m.group(3), command))


def split_invocation(rest: str) -> tuple:
    """Git's options before its subcommand, the subcommand, and its arguments, redirections
    left out."""
    words = REDIRECTION.sub(" ", rest).split()
    options = []
    while words and words[0].startswith("-"):
        option = words.pop(0)
        options.append(option)
        if option in ("-C", "-c") and words:
            options.append(words.pop(0))
    if not words:
        return options, "", []
    return options, words[0], words[1:]


def refusal(rest: str) -> str:
    """What a git invocation does that is not allowed, or an empty string."""
    options, command, arguments = split_invocation(rest)
    if HOOKS_PATH.search(rest):
        if command != "config" or arguments not in HOOKS_PATH_ALLOWED \
                or any(HOOKS_PATH.search(o) for o in options):
            return "changing core.hooksPath; only `git config core.hooksPath scripts/hooks` " \
                   "and reading it pass"
    if command == "push":
        allowed = arguments in PUSHES or (
            len(arguments) == 2 and arguments[0] == "origin" and VERSION_TAG.match(arguments[1]))
        if options or not allowed:
            return "a push other than `git push origin main` or `git push origin v<version>` " \
                   "(ADR-0039)"
    if command in HOOKED and any(SKIPS_HOOKS.match(a) for a in arguments):
        return "skipping the commit hooks"
    return ""


def main() -> int:
    call = json.load(sys.stdin)
    command = call.get("tool_input", {}).get("command", "")
    for segment in SEGMENT.findall(code_only(command)):
        if TIME.match(segment):
            print("Blocked by scripts/hooks/claude_guard.py: a time taken outside "
                  "scripts/audit/timed.py, which checks the load (TESTING.md T13).",
                  file=sys.stderr)
            return 2
        if IN_PLACE.match(segment):
            print("Blocked by scripts/hooks/claude_guard.py: an in-place edit by a pattern "
                  "(sed -i, perl -i); edit with the Edit or Write tool or edit_all.py "
                  "(ADR-0039 D2).", file=sys.stderr)
            return 2
        if CHECKOUTS.search(segment) and WRITES.search(segment):
            print("Blocked by scripts/hooks/claude_guard.py: a write under cargo's copies of "
                  "other projects (ADR-0003). Ask the human.", file=sys.stderr)
            return 2
        invocation = GIT.match(segment)
        if not invocation:
            continue
        what = refusal(invocation.group(1))
        if what:
            print(f"Blocked by scripts/hooks/claude_guard.py: {what}. Ask the human.",
                  file=sys.stderr)
            return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
