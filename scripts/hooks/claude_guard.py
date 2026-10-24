#!/usr/bin/env python3
"""Claude Code PreToolUse hook on Bash (`.claude/settings.json`). Exit 2 blocks the call.

It stops what would get round the commit hooks or leave the machine (AUDITING.md §2):
`--no-verify` or `-n` on a commit, any change to `core.hooksPath` other than installing
the hooks, and a push that rewrites or deletes the remote's history: forced, mirrored,
deleting, or with a refspec starting `+` or `:` (ADR-0021). A plain push passes; the
pre-push hook runs the gate on it.

It also stops a shell command that writes under cargo's copies of other projects,
`.cargo/git/checkouts` and `.cargo/registry` (touch, rm, mv, cp, sed -i, a redirection and
the like): those are other projects' files (ADR-0003).

And it stops an in-place edit (`sed -i`, `perl -i`) of a file in the repository: an edit
there goes through `scripts/audit/edit_all.py`, which writes nothing unless every
replacement applies (ADR-0022). A word of such a command is a file in the repository when,
taken from the command's working directory, it names a file under the repository's root.

Of git, only an invocation is read: once heredoc bodies and quoted strings are removed, a
segment of the command, split at `;`, `&`, `|` and line ends, whose first word is `git`.
Text that merely mentions git is not one. A command written another way (`sh -c`, a variable) can pass; the audit's history
scan is the backstop.
"""

import json
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent

SEGMENT = re.compile(r"[^;&|\n]+")
# Cargo's copies of other projects, and the commands that write a file they name.
CHECKOUTS = re.compile(r"\.cargo/(git/checkouts|registry)\b")
WRITES = re.compile(r"^\s*(touch|rm|mv|cp|chmod|chown|ln|tee|truncate|install|mkdir)\b"
                    r"|\bsed\s+(-[A-Za-z]*i|--in-place)|>")
# An in-place edit: sed's -i or --in-place, perl's -i, as the segment's command.
IN_PLACE = re.compile(r"^\s*(sed\s+(\S+\s+)*?(-[A-Za-z]*i|--in-place)|perl\s+(\S+\s+)*?-[A-Za-z]*i)\b")
GIT = re.compile(r"^\s*(?:\w+=\S*\s+)*git\b(.*)$", re.DOTALL)
BLOCKED = [
    (re.compile(r"\b(commit|merge|rebase|cherry-pick|am|revert)\b.*"
                r"(--no-verify\b|\s-[a-zA-Z]*n[a-zA-Z]*\b)"),
     "skipping the commit hooks"),
    (re.compile(r"core\.hookspath(?!\s+scripts/hooks\s*$)", re.IGNORECASE),
     "changing core.hooksPath"),
    (re.compile(r"^(\s+(-C\s+\S+|-c\s+\S+|--\S+))*\s+push\b.*?"
                r"\s(--force\S*|--mirror|--delete|--prune|-[A-Za-z]*[fd][A-Za-z]*|[+:]\S*)(\s|$)"),
     "a push that rewrites or deletes the remote's history (ADR-0021)"),
]


HEREDOC = re.compile(r"<<-?\s*(['\"]?)(\w+)\1[^\n]*\n.*?\n\s*\2\s*(?=\n|$)", re.DOTALL)
QUOTED = re.compile(r"'[^']*'|\"(?:\\.|[^\"\\])*\"")


def code_only(command: str) -> str:
    """The command without heredoc bodies and quoted strings, which are data, not commands."""
    return QUOTED.sub("''", HEREDOC.sub("", command))


def repository_file(segment: str, cwd: Path) -> bool:
    """Whether a word of `segment`, from `cwd`, names a file under the repository's root."""
    for word in segment.split():
        if word.startswith("-") or word == "''":
            continue
        path = (cwd / os.path.expanduser(word)).resolve()
        if path.is_file() and path.is_relative_to(ROOT):
            return True
    return False


def main() -> int:
    call = json.load(sys.stdin)
    command = call.get("tool_input", {}).get("command", "")
    cwd = Path(call.get("cwd") or os.getcwd())
    for segment in SEGMENT.findall(code_only(command)):
        if IN_PLACE.search(segment) and repository_file(segment, cwd):
            print("Blocked by scripts/hooks/claude_guard.py: an in-place edit of a file in "
                  "the repository; use scripts/audit/edit_all.py (ADR-0022).", file=sys.stderr)
            return 2
        if CHECKOUTS.search(segment) and WRITES.search(segment):
            print("Blocked by scripts/hooks/claude_guard.py: a write under cargo's copies of "
                  "other projects (ADR-0003). Ask the human.", file=sys.stderr)
            return 2
        invocation = GIT.match(segment)
        if not invocation:
            continue
        for pattern, what in BLOCKED:
            if pattern.search(invocation.group(1)):
                print(f"Blocked by scripts/hooks/claude_guard.py: {what}. Ask the human.",
                      file=sys.stderr)
                return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
