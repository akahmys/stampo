#!/usr/bin/env python3
"""Claude Code PreToolUse hook on Bash (`.claude/settings.json`). Exit 2 blocks the call.

It stops what would get round the commit hooks or leave the machine (AUDITING.md §2):
`--no-verify` or `-n` on a commit, any change to `core.hooksPath` other than installing
the hooks, and a push that rewrites or deletes the remote's history: forced, mirrored,
deleting, or with a refspec starting `+` or `:` (ADR-0021). A plain push passes; the
pre-push hook runs the gate on it.

It also stops a shell command that writes under cargo's copies of other projects,
`.cargo/git/checkouts` and `.cargo/registry` (touch, rm, mv, cp, sed -i, a redirection and
the like): those are other projects' files (ADR-0003). A redirection to `/dev/null` writes
nothing there, and passes.

And it stops an in-place edit (`sed -i`, `perl -i`) of a file in the repository: an edit
there goes through `scripts/audit/edit_all.py`, which writes nothing unless every
replacement applies (ADR-0022). A word of such a command is a file in the repository when,
taken from the command's working directory, it names a file under the repository's root.
Nor does an interpreter (python, perl, ruby, node) given its code in the command, on
standard input, a heredoc or `-c`/`-e`, write a file there: `open` for writing,
`write_text`, `write_bytes`, `File.write`, perl's `open` to `>`, anywhere in the command,
wherever the file is (ADR-0022, the tenth retrospective). A script run from its own file,
`edit_all.py` among them, passes, as does inline code that only reads; inline code
holding such text as data, a string it searches for, is blocked too, and goes in a file.
Nor does text written by hand, `cat`, `echo` or `printf` redirected (`>`, `>>`), go
into a file in the repository that git does not ignore, from the command's working
directory: a heredoc appended to an ADR got round the edit's rule so (ADR-0022, the
retrospective before M4b's implementation). A program's output, a spike's `OUTPUT.txt`
among it, passes, as does a redirection into `out/`, `target/` or outside the
repository, `/dev/null` among them; a target named through a variable is not resolved,
and passes.

And it stops a time taken outside `scripts/audit/timed.py`: a segment run by `time` or
`/usr/bin/time`, which takes no account of the machine's load (TESTING.md T13, ADR-0004,
the twenty-third retrospective).

Of git, only an invocation is read: once heredoc bodies and quoted strings are removed, a
segment of the command, split at `;`, `&`, `|` and line ends, whose first word is `git`.
Text that merely mentions git is not one. A command written another way (`sh -c`, a variable) can pass; the audit's history
scan is the backstop.
"""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent

SEGMENT = re.compile(r"[^;&|\n]+")
# Cargo's copies of other projects, and the commands that write a file they name.
CHECKOUTS = re.compile(r"\.cargo/(git/checkouts|registry)\b")
WRITES = re.compile(r"^\s*(touch|rm|mv|cp|chmod|chown|ln|tee|truncate|install|mkdir)\b"
                    r"|\bsed\s+(-[A-Za-z]*i|--in-place)|(?<!>)>(?!>?\s*/dev/null\b)")
# An in-place edit: sed's -i or --in-place, perl's -i, as the segment's command.
IN_PLACE = re.compile(r"^\s*(sed\s+(\S+\s+)*?(-[A-Za-z]*i|--in-place)|perl\s+(\S+\s+)*?-[A-Za-z]*i)\b")
GIT = re.compile(r"^\s*(?:\w+=\S*\s+)*git\b(.*)$", re.DOTALL)
# Text written by hand, as the segment's command, and a redirection's target: `>` or `>>`,
# a descriptor's or `&`'s, not one to a descriptor.
HAND = re.compile(r"^\s*(?:\w+=\S*\s+)*(?:cat|echo|printf)\b")
REDIRECT = re.compile(r"(?<![<>])(?:&|\d)?>>?(?!&)\s*([^\s;&|<>()]+)")
# A segment run by `time`, the shell's or the program.
TIME = re.compile(r"^\s*(?:\w+=\S*\s+)*(?:/usr/bin/)?time\b")
# An interpreter as the segment's command, and code that writes a file.
INTERPRETER = re.compile(r"^\s*(?:\w+=\S*\s+)*(?:\S*/)?(python3?|perl|ruby|node)\b(.*)$", re.DOTALL)
INLINE_FLAGS = {"-", "-c", "-e", "-E", "-p"}
WRITE_CODE = re.compile(
    r"\bopen\s*\([^)]*,\s*(?:mode\s*=\s*)?[rb]?['\"][^'\"]*[wax]"
    r"|\.write_(?:text|bytes)\s*\(|\bFile\.write\b|\bopen\s*\(?[^;)]*['\"]\+?>"
)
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


def inline_code(segment: str) -> bool:
    """Whether `segment` runs an interpreter on code in the command rather than a file."""
    run = INTERPRETER.match(segment)
    if not run:
        return False
    for word in run.group(2).split():
        if word in INLINE_FLAGS or word.startswith("<"):
            return True
        if not word.startswith("-"):
            return False
    return True


def repository_file(segment: str, cwd: Path) -> bool:
    """Whether a word of `segment`, from `cwd`, names a file under the repository's root."""
    for word in segment.split():
        if word.startswith("-") or word == "''":
            continue
        path = (cwd / os.path.expanduser(word)).resolve()
        if path.is_file() and path.is_relative_to(ROOT):
            return True
    return False


def redirected_file(segment: str, cwd: Path) -> bool:
    """Whether `segment` writes text by hand into a path under the repository's root that
    git does not ignore."""
    if not HAND.match(segment):
        return False
    for target in REDIRECT.findall(segment):
        if target == "''" or "$" in target:
            continue
        path = (cwd / os.path.expanduser(target)).resolve()
        if not path.is_relative_to(ROOT):
            continue
        ignored = subprocess.run(["git", "check-ignore", "-q", str(path)], cwd=ROOT,
                                 capture_output=True).returncode
        if ignored != 0:
            return True
    return False


def main() -> int:
    call = json.load(sys.stdin)
    command = call.get("tool_input", {}).get("command", "")
    cwd = Path(call.get("cwd") or os.getcwd())
    for segment in SEGMENT.findall(code_only(command)):
        if inline_code(segment) and WRITE_CODE.search(command):
            print("Blocked by scripts/hooks/claude_guard.py: an interpreter given its code in "
                  "the command writes a file; use scripts/audit/edit_all.py, or the Write and "
                  "Edit tools (ADR-0022).", file=sys.stderr)
            return 2
        if IN_PLACE.search(segment) and repository_file(segment, cwd):
            print("Blocked by scripts/hooks/claude_guard.py: an in-place edit of a file in "
                  "the repository; use scripts/audit/edit_all.py (ADR-0022).", file=sys.stderr)
            return 2
        if redirected_file(segment, cwd):
            print("Blocked by scripts/hooks/claude_guard.py: a redirection writes a file in "
                  "the repository; use the Write and Edit tools, or "
                  "scripts/audit/edit_all.py (ADR-0022).", file=sys.stderr)
            return 2
        if TIME.match(segment):
            print("Blocked by scripts/hooks/claude_guard.py: a time taken outside "
                  "scripts/audit/timed.py, which checks the load (TESTING.md T13, ADR-0004).",
                  file=sys.stderr)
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
