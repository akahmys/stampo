#!/usr/bin/env python3
"""PreToolUse hook on shell commands (`.claude/settings.json`, `.agents/hooks.json`).
Exit 2 blocks the call in Claude Code; with `--antigravity`, writes a JSON decision and exits 0.

It stops what cannot be undone after it, an in-place edit by a pattern, and a write into
the repository by the shell; of git it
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

- **A write into the repository by the shell**: a redirection (`>`, `>>`) or `tee` whose
  target lies in the working tree and is not ignored by git, and an inline Python script
  (`python3 -c`, or one read from standard input) that opens a file for writing, wherever
  it points. A heredoc written by `cat >` or a file rewritten by a script is a pattern's
  edit by other means: files are edited by the Edit and Write tools or `edit_all.py`
  (ADR-0039 D2). A spike's run kept as its record passes: `sh spikes/<name>/run.sh` into
  that spike's `OUTPUT.txt`, `:` emptying it, and `diff` into a spike's `*.patch`. A
  relative target is taken from the call's working directory, moved by a `cd` before it
  outside parentheses; a target or a `cd` named by a variable is not seen and passes.

How a file is otherwise edited is not guarded (ADR-0039 D2): `cp`, `mv`, a script run from
a file, and what a program writes of its own. What was written is read in the diff by the
gate and by review.

Only an invocation is read: once heredoc bodies and quoted strings are removed, a segment
of the command, split at `;`, `&`, `|` and line ends, whose first word is `git` (after
variable assignments). Text that merely mentions git is not one. A command inside quotes
(`sh -c "…"`) or a variable is not seen and passes; that limit is accepted (ADR-0039).
"""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

SEGMENT = re.compile(r"[^;&|\n]+")
# Cargo's copies of other projects, and the commands that write a file they name.
CHECKOUTS = re.compile(r"\.cargo/(git/checkouts|registry)\b")
WRITES = re.compile(r"^\s*(touch|rm|mv|cp|chmod|chown|ln|tee|truncate|install|mkdir)\b"
                    r"|\bsed\s+(-[A-Za-z]*i|--in-place)|(?<!>)>(?!>?\s*/dev/null\b)")
GIT = re.compile(r"^\s*(?:\w+=\S*\s+)*git\b(.*)$", re.DOTALL)
# A segment editing a file in place by a pattern: `sed -i`, `sed --in-place`, `perl -i`,
# its short options joined or not (`-pi`, `-0pi`, `-i.bak`).
IN_PLACE = re.compile(r"^\s*(?:\w+=\S*\s+)*(?:sed\s+(?:\S+\s+)*?(?:-[A-Za-z]*i|--in-place)"
                      r"|perl\s+(?:\S+\s+)*?-[A-Za-z0-9]*i)")
# A segment run by `time`, the shell's or the program.
TIME = re.compile(r"^\s*(?:\w+=\S*\s+)*(?:/usr/bin/)?time\b")
# A redirection and its target: `>`, `>>`, `2>`, `2>&1`. The segments are split at `&`,
# so `2>&1` leaves `2>` with no target.
REDIRECTION = re.compile(r"(?:\d|&)?>>?\s*(?:&\d+|[^\s<>]*)")

# A redirection that writes, `>` or `>>` after an optional descriptor, and its target;
# `2>&1` and `>&2` name a descriptor, not a file.
WRITE_TARGET = re.compile(r"(?:^|[^<>&\d])\d?>>?\|?\s*([^\s<>&;|()]+)")
TEE = re.compile(r"^\s*tee\b(.*)$")
ASSIGNMENTS = re.compile(r"^\s*\(?\s*(?:\w+=\S*\s+)*")
PYTHON = re.compile(r"^python(?:3(?:\.\d+)?)?$")
# A Python call that writes a file: `open` with a mode that writes, `Path.open`,
# `write_text`, `write_bytes`, and the calls that move or replace a file.
PYTHON_WRITE = re.compile(r"\bopen\([^)]*,\s*(?:mode\s*=\s*)?['\"][rbt+]*[wax]"
                          r"|\.open\(\s*['\"][rbt+]*[wax]|\.write_(?:text|bytes)\("
                          r"|\bshutil\.(?:copy\w*|move)\(|\bos\.(?:replace|rename)\(")
RUN_INTO_OUTPUT = re.compile(r"^(?:\S*/)?spikes/([^/\s]+)/run\.sh$")
SPIKE_FILE = re.compile(r"^spikes/([^/]+)/(OUTPUT\.txt|[\w.-]+\.patch)$")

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


def moved(cwd, segment: str):
    """The working directory after `segment`: a `cd` outside parentheses moves it, one to a
    variable or to `-` leaves it unknown (None)."""
    if segment.lstrip().startswith("("):
        return cwd
    words = ASSIGNMENTS.sub("", segment).split()
    if not words or words[0] != "cd":
        return cwd
    if len(words) < 2:
        return Path.home()
    target = words[1]
    if target.startswith(("$", "`", "''", "-")):
        return None
    path = Path(target).expanduser()
    if not path.is_absolute():
        if cwd is None:
            return None
        path = cwd / path
    return Path(os.path.normpath(path))


def in_tree(target: str, cwd):
    """`target`'s path relative to the repository's root, or None when it lies outside or
    is not known (a variable, a quoted string)."""
    if target.startswith(("$", "`", "''", "~", "/dev/")):
        return None
    path = Path(target)
    if not path.is_absolute():
        if cwd is None:
            return None
        path = cwd / path
    try:
        return Path(os.path.normpath(path)).relative_to(ROOT)
    except ValueError:
        return None


def spike_record(path: Path, segment: str) -> bool:
    """Whether `segment` writes a spike's record as its run keeps it: `sh
    spikes/<name>/run.sh` or `:` into its `OUTPUT.txt`, `diff` into a `*.patch` of it."""
    record = SPIKE_FILE.match(path.as_posix())
    if not record:
        return False
    words = ASSIGNMENTS.sub("", segment).split()
    if record.group(2) != "OUTPUT.txt":
        return words[:1] == ["diff"]
    if words[:1] == [":"]:
        return True
    run = RUN_INTO_OUTPUT.match(words[1]) if len(words) > 1 and words[0] == "sh" else None
    return bool(run) and run.group(1) == record.group(1)


def ignored(path: Path) -> bool:
    return subprocess.run(["git", "-C", str(ROOT), "check-ignore", "-q", str(path)],
                          capture_output=True).returncode == 0


def written_in_tree(segment: str, cwd) -> str:
    """The first path in the working tree, not ignored, that `segment` writes by a
    redirection or `tee`, a spike's record aside, or an empty string."""
    targets = WRITE_TARGET.findall(segment)
    tee = TEE.match(ASSIGNMENTS.sub("", segment))
    if tee:
        targets += [w for w in tee.group(1).split() if not w.startswith("-")]
    for target in targets:
        path = in_tree(target, cwd)
        if path is None or spike_record(path, segment) or ignored(path):
            continue
        return path.as_posix()
    return ""


def inline_python(segment: str) -> bool:
    """Whether `segment` runs a Python script given inline: `-c`, `-`, or none named, so
    that it reads standard input."""
    words = ASSIGNMENTS.sub("", segment).split()
    if not words or not PYTHON.match(words[0]):
        return False
    for word in words[1:]:
        if word in ("-c", "-"):
            return True
        if word == "-m" or not word.startswith("-"):
            return False
    return True


def extract_antigravity_command(call: dict) -> str:
    """Shell command from an Antigravity PreToolUse payload, or an empty string."""
    args = call.get("toolCall", {}).get("args")
    if not isinstance(args, dict):
        return ""
    for key in ("CommandLine", "command"):
        value = args.get(key)
        if isinstance(value, str) and value:
            return value
    nested = args.get("Arguments")
    if isinstance(nested, dict):
        for key in ("CommandLine", "command"):
            value = nested.get(key)
            if isinstance(value, str) and value:
                return value
    return ""


def check_command(command: str, cwd: Path) -> str:
    """Why `command` is blocked, or an empty string when it passes."""
    for segment in SEGMENT.findall(code_only(command)):
        written = written_in_tree(segment, cwd)
        if written or (inline_python(segment) and PYTHON_WRITE.search(command)):
            what = f"`{written}`" if written else "a file, by an inline Python script"
            return (f"Blocked by scripts/hooks/claude_guard.py: a write into {what} by the "
                    "shell; edit with the Edit or Write tool or edit_all.py, and write "
                    "scratch files outside the repository by a path named in full "
                    "(ADR-0039 D2).")
        cwd = moved(cwd, segment)
        if TIME.match(segment):
            return ("Blocked by scripts/hooks/claude_guard.py: a time taken outside "
                    "scripts/audit/timed.py, which checks the load (TESTING.md T13).")
        if IN_PLACE.match(segment):
            return ("Blocked by scripts/hooks/claude_guard.py: an in-place edit by a pattern "
                    "(sed -i, perl -i); edit with the Edit or Write tool or edit_all.py "
                    "(ADR-0039 D2).")
        if CHECKOUTS.search(segment) and WRITES.search(segment):
            return ("Blocked by scripts/hooks/claude_guard.py: a write under cargo's copies of "
                    "other projects (ADR-0003). Ask the human.")
        invocation = GIT.match(segment)
        if not invocation:
            continue
        what = refusal(invocation.group(1))
        if what:
            return f"Blocked by scripts/hooks/claude_guard.py: {what}. Ask the human."
    return ""


def main() -> int:
    antigravity = sys.argv[1:] == ["--antigravity"]
    call = json.load(sys.stdin)
    command = extract_antigravity_command(call) if antigravity else call.get("tool_input", {}).get("command", "")
    cwd = Path(call["cwd"]) if call.get("cwd") else ROOT
    reason = check_command(command, cwd)
    if antigravity:
        decision = {"decision": "deny", "reason": reason} if reason else {"decision": "allow"}
        print(json.dumps(decision))
        return 0
    if reason:
        print(reason, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
