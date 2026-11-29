#!/usr/bin/env python3
"""PreToolUse hook on reading tools and the shell (`.claude/settings.json`, `.agents/hooks.json`).
Exit 2 blocks the call in Claude Code; with `--antigravity`, writes a JSON decision and exits 0.

It stops an agent from reading what AGENTS.md S2 forbids: the source and design documents
of the projects in the owner's local list, one name a line, `#` starting a comment, at
`$<NAME>_FORBIDDEN_SOURCES` or `~/.config/<NAME>/forbidden-sources`, `NAME` being the one in
`scripts/audit/project.py`. As a backstop for S1 it also stops reads of the copyleft
projects in `COPYLEFT`. The list stays outside the repository, which names no other project
of its owner's. It matches names, never a directory on this machine. A path segment that
starts with a forbidden name is blocked: `<home>/x/<name>/src`, `../<name>-design.md`,
`github.com/<org>/<name>/...`. A project site (`www.<name>.org`) is a host, not such a
segment, so its public documentation stays readable. A path inside this repository passes.

Read: the path fields of Read, Grep, Glob and NotebookEdit (and Glob's pattern), WebFetch's
URL, and Bash's command. In a command only a segment after a `/` counts, so that text
mentioning a name passes, and only the local list is matched, since the shell also runs
the tools `COPYLEFT` names, but in a URL (`://`), which a command fetches as WebFetch
does, where both are (ADR-0039 D1). A name written another way, or a copyleft project not listed,
passes; the rules bind regardless. The message names the rule that applies: S2 for the
local list, S1 for the rest.

With `--check`, the audit's: fails unless the local list exists and names a project, and
fails when a text file in the repository or a commit message names one of them, as a word
in any case (S2: the repository names no other project of its owner's).
"""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "scripts" / "audit"))
import common  # noqa: E402
import project  # noqa: E402  (the one place the project's name is written)

# Copyleft (GPL, LGPL, AGPL, MPL, EPL) projects an agent might reach for in this project's
# domain, as the start of a path segment, matched case-insensitively. A name here is a third
# party's, never one of the owner's projects, which go in the local list. Each licence was
# read from the project's licence file or README on 2026-10-20.
COPYLEFT = [
    "opencascade", "occt",  # LGPL-2.1
    "cgal",                 # GPL-3.0 or LGPL-3.0, by file
    "openscad",             # GPL
    "libfive",              # MPL-2.0 and GPL-2.0
    "freecad",              # LGPL-2.1
    "blender",              # GPL
    "meshlab", "vcglib",    # GPL-3.0
    "libigl",               # MPL-2.0 and GPL-3.0
    "netgen",               # LGPL-2.1
    "solvespace",           # GPL-3.0
]
TOKEN = re.compile(r"[^\s'\"`;|&()<>=,]+")
PATH_FIELDS = ("file_path", "path", "notebook_path")
# The audit's text files, and lock files, which name the crates the build reaches.
SCANNED = common.TEXT | {".lock"}


def list_variable() -> str:
    return re.sub(r"[^A-Z0-9]", "_", project.NAME.upper()) + "_FORBIDDEN_SOURCES"


def local_list() -> Path:
    named = os.environ.get(list_variable())
    return Path(named) if named else Path.home() / ".config" / project.NAME / "forbidden-sources"


def local_names() -> list:
    try:
        lines = local_list().read_text().splitlines()
    except OSError:
        return []
    names = (line.split("#", 1)[0].strip() for line in lines)
    return [n for n in names if n]


def pattern(names: list):
    if not names:
        return None
    return re.compile("^(" + "|".join(re.escape(n) for n in names) + ")", re.IGNORECASE)


def inside_project(token: str, cwd: str) -> bool:
    if "://" in token:
        return False
    path = Path(os.path.expanduser(token))
    if not path.is_absolute():
        path = Path(cwd) / path
    return Path(os.path.normpath(path)).is_relative_to(ROOT)


def forbidden(token: str, cwd: str, names: list, whole_path: bool) -> str:
    """The forbidden segment `token` names, or an empty string."""
    segments = token.split("/")
    candidates = segments if whole_path else segments[1:]
    hits = [s for s in candidates if any(n.match(s) for n in names)]
    if not hits or inside_project(token, cwd):
        return ""
    return hits[0]


def named_in(root: Path, names: list) -> list:
    """`file:line` for each line of a text file under `root` that names one of `names`."""
    if not names:
        return []
    word = re.compile(r"(?<![A-Za-z0-9])(" + "|".join(re.escape(n) for n in names) + r")(?![A-Za-z0-9])",
                      re.IGNORECASE)
    out = []
    for path in common.walk(root, lambda n: Path(n).suffix in SCANNED or n in common.EXTRA_FILES):
        for number, line in enumerate(path.read_text(errors="replace").split("\n"), 1):
            if word.search(line):
                out.append(f"{path.relative_to(root)}:{number}")
    return out


def check() -> int:
    names = local_names()
    if not names:
        print(f"  FAIL: no names in the local list of forbidden sources at {local_list()}; "
              f"set ${list_variable()} or write the default (AGENTS.md S2)")
        return 1
    hits = named_in(ROOT, names)
    log = subprocess.run(["git", "log", "--format=%B"], cwd=ROOT, capture_output=True, text=True)
    if log.returncode != 0:
        # No log read is no message checked, which must not pass (ADR-0003).
        print(f"  FAIL: git log did not run, so no commit message was checked: {log.stderr.strip()}")
        return 1
    if any(re.search(rf"(?<![A-Za-z0-9]){re.escape(n)}(?![A-Za-z0-9])", log.stdout, re.IGNORECASE)
           for n in names):
        hits.append("a commit message")
    if hits:
        # The name itself is not printed: the output may be pasted somewhere.
        print("  FAIL: a project in the local list is named in " + ", ".join(hits) + " (AGENTS.md S2)")
        return 1
    print(f"  PASS ({len(names)} names in the local list, none named in the repository)")
    return 0


SHELL_TOOLS = {"run_command", "execute_command"}


def iter_strings(value):
    """Yield every non-empty string nested inside `value` (dicts, lists, strings)."""
    if isinstance(value, str):
        if value:
            yield value
    elif isinstance(value, dict):
        for item in value.values():
            yield from iter_strings(item)
    elif isinstance(value, list):
        for item in value:
            yield from iter_strings(item)


def is_antigravity_shell(tool_call: dict) -> bool:
    """Whether an Antigravity `toolCall` invokes a shell command."""
    name = tool_call.get("name", "")
    if name in SHELL_TOOLS:
        return True
    if name == "call_mcp_tool":
        args = tool_call.get("args")
        if isinstance(args, dict) and args.get("ToolName") in SHELL_TOOLS:
            return True
    return False


def main() -> int:
    if sys.argv[1:] == ["--check"]:
        return check()
    antigravity = sys.argv[1:] == ["--antigravity"]
    call = json.load(sys.stdin)
    local = pattern(local_names())
    copyleft = pattern(COPYLEFT)
    own = [local] if local else []
    every = own + ([copyleft] if copyleft else [])
    checks = []
    if antigravity:
        tool_call = call.get("toolCall", {})
        args = tool_call.get("args", {})
        cwd = call.get("cwd") or str(ROOT)
        if is_antigravity_shell(tool_call):
            for text in iter_strings(args):
                checks += [(t, every if "://" in t else own, False)
                           for t in TOKEN.findall(text)]
        else:
            for text in iter_strings(args):
                if "://" in text:
                    checks += [(t, every, False) for t in TOKEN.findall(text)]
                else:
                    checks.append((text, every, True))
    else:
        tool = call.get("tool_name", "")
        tool_input = call.get("tool_input", {})
        cwd = call.get("cwd") or os.getcwd()
        if tool == "Bash":
            # A URL in a command is a fetch, `git clone` or `curl`, checked as WebFetch's is.
            checks += [(t, every if "://" in t else own, False)
                       for t in TOKEN.findall(tool_input.get("command", ""))]
        elif tool == "WebFetch":
            checks.append((tool_input.get("url", ""), every, False))
        else:
            values = [tool_input.get(f, "") for f in PATH_FIELDS]
            if tool == "Glob":
                values.append(tool_input.get("pattern", ""))
            checks += [(v, every, True) for v in values if isinstance(v, str) and v]
    for token, names, whole_path in checks:
        hit = forbidden(token, cwd, names, whole_path)
        if hit:
            rule = "S2" if local and local.match(hit) else "S1"
            reason = (f"Blocked by scripts/hooks/provenance_guard.py: {hit} is a source "
                      f"{project.NAME} may not read (AGENTS.md {rule}). Ask the human.")
            if antigravity:
                print(json.dumps({"decision": "deny", "reason": reason}))
                return 0
            print(reason, file=sys.stderr)
            return 2
    if antigravity:
        print(json.dumps({"decision": "allow"}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
