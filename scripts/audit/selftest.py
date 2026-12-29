#!/usr/bin/env python3
"""The guards, run against cases with a known answer (ADR-0007, ADR-0021).

A guard that matches nothing passes every call and every audit silently, so
`scripts/hooks/provenance_guard.py` (AGENTS.md S1, S2) is fed hook calls for Read, Grep,
Glob, WebFetch and Bash that it must block and that it must let through, with a made-up
name in a temporary local list; the exit code is checked, and for a block the rule its
message names. Each name in the guard's `COPYLEFT` adds its own cases. Then `--check`,
with no list, an empty one, and one, and the scan for listed names in a temporary tree.

The probes are built at run time. Written out, a path outside the project would fail
`paths.py` or betterleaks on this file, and the made-up name would be found by `--check`.
"""

import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

from common import ROOT
HOOKS = ROOT / "scripts" / "hooks"
GUARD = HOOKS / "provenance_guard.py"
sys.path.insert(0, str(HOOKS))
import provenance_guard  # noqa: E402

BLOCKED, PASSED = 2, 0

# Pieces the probes are assembled from.
SIBLING = ROOT.parent  # where another of the owner's repositories would sit
LISTED = "listed" + "project"  # a made-up name for the temporary local list
LIST_VARIABLE = provenance_guard.list_variable()
UP = ".." + "/"
HOME = "~" + "/"


def hook(call: dict, env: dict) -> tuple:
    result = subprocess.run([sys.executable, str(GUARD)], input=json.dumps(call),
                            capture_output=True, text=True, cwd=ROOT,
                            env={**os.environ, **env})
    return result.returncode, result.stderr


def local_cases() -> list:
    """(label, tool, tool_input, expected exit code, rule the message names), with `LISTED`
    in the local list."""
    listed = SIBLING / LISTED
    return [
        ("Read a listed project's source", "Read",
         {"file_path": str(listed / "src" / "x.rs")}, BLOCKED, "S2"),
        ("Read a listed project's design document", "Read",
         {"file_path": str(SIBLING / (LISTED + "-design.md"))}, BLOCKED, "S2"),
        ("Read a listed project's documentation", "Read",
         {"file_path": str(listed / "docs" / "other.md")}, BLOCKED, "S2"),
        ("Read a path inside the repository", "Read",
         {"file_path": str(ROOT / "crates" / LISTED / "src" / "lib.rs")}, PASSED, ""),
        ("Grep into a listed project", "Grep", {"pattern": "x", "path": str(listed)}, BLOCKED, "S2"),
        ("Grep the repository for a listed name", "Grep", {"pattern": LISTED, "path": str(ROOT)},
         PASSED, ""),
        ("Glob into a listed project", "Glob", {"pattern": "*.rs", "path": str(listed)},
         BLOCKED, "S2"),
        ("Glob pattern naming a listed project, no path", "Glob",
         {"pattern": "**/" + LISTED + "*/**"}, PASSED, ""),
        ("NotebookEdit in a listed project", "NotebookEdit",
         {"notebook_path": str(listed / "x.ipynb")}, BLOCKED, "S2"),
        ("WebFetch a listed project's source", "WebFetch",
         {"url": "https://github.com/someone/" + LISTED + "/blob/main/src/x.rs"}, BLOCKED, "S2"),
        ("Bash cat a listed project via the home directory", "Bash",
         {"command": "cat " + HOME + "projects/" + LISTED + "/src/x.rs"}, BLOCKED, "S2"),
        ("Bash cat a listed project via a relative path", "Bash",
         {"command": "cat " + UP + LISTED + "/src/x.rs"}, BLOCKED, "S2"),
        ("Bash grep inside the repository", "Bash",
         {"command": "grep -rn " + LISTED + " crates/" + LISTED + "/src"}, PASSED, ""),
        ("Bash ls a listed name", "Bash", {"command": "ls " + LISTED}, PASSED, ""),
    ]


def copyleft_cases() -> list:
    """The same shape, for each name in the guard's `COPYLEFT`."""
    out = []
    for name in provenance_guard.COPYLEFT:
        out += [
            (f"Read {name} source", "Read",
             {"file_path": "/usr/lib/" + name + "/src/x.c"}, BLOCKED, "S1"),
            (f"WebFetch {name} source", "WebFetch",
             {"url": "https://github.com/someone/" + name + "/blob/main/x.c"}, BLOCKED, "S1"),
            (f"WebFetch {name} documentation", "WebFetch",
             {"url": "https://www." + name + ".org/documentation"}, PASSED, ""),
            (f"Bash run {name}", "Bash", {"command": name + " --version"}, PASSED, ""),
            (f"Bash clone {name}", "Bash",
             {"command": "git clone https://github.com/someone/" + name}, BLOCKED, "S1"),
            (f"Bash fetch {name} documentation", "Bash",
             {"command": "curl -s https://www." + name + ".org/documentation"}, PASSED, ""),
        ]
    return out


def guard_cases(listing: Path) -> list:
    out = []
    env = {LIST_VARIABLE: str(listing)}
    for label, tool, tool_input, expected, rule in local_cases() + copyleft_cases():
        call = {"tool_name": tool, "tool_input": tool_input, "cwd": str(ROOT)}
        code, stderr = hook(call, env)
        if code != expected:
            out.append(f"{label}: exit {code}, expected {expected}")
        elif rule and f"(AGENTS.md {rule})" not in stderr:
            out.append(f"{label}: the message does not name {rule}")
    return out


def antigravity_provenance_cases(listing: Path) -> list:
    """`provenance_guard.py --antigravity` run from `.agents/` with known-answer payloads."""
    out = []
    listed = SIBLING / LISTED
    env = {**os.environ, LIST_VARIABLE: str(listing)}
    cases = [
        ("Antigravity read_file listed", "read_file",
         {"Path": str(listed / "src" / "x.rs")}, "deny", "S2"),
        ("Antigravity read_file copyleft", "read_file",
         {"Path": "/usr/lib/opencascade/src/x.c"}, "deny", "S1"),
        ("Antigravity read_file inside repo", "read_file",
         {"Path": str(ROOT / "crates" / LISTED / "src" / "lib.rs")}, "allow", ""),
        ("Antigravity run_command listed", "run_command",
         {"CommandLine": "cat " + UP + LISTED + "/src/x.rs"}, "deny", "S2"),
        ("Antigravity run_command clone copyleft", "run_command",
         {"CommandLine": "git clone https://github.com/someone/opencascade"}, "deny", "S1"),
        ("Antigravity run_command copyleft version", "run_command",
         {"CommandLine": "opencascade --version"}, "allow", ""),
        ("Antigravity MCP execute_command listed", "call_mcp_tool",
         {"ServerName": "core-utilities-mcp", "ToolName": "execute_command",
          "Arguments": {"command": "cat " + HOME + "projects/" + LISTED + "/src/x.rs"}},
         "deny", "S2"),
        ("Antigravity MCP web_fetch copyleft source", "call_mcp_tool",
         {"ServerName": "web-access-mcp", "ToolName": "web_fetch",
          "Arguments": {"url": "https://github.com/someone/cgal/blob/main/x.h"}},
         "deny", "S1"),
        ("Antigravity MCP web_fetch copyleft docs", "call_mcp_tool",
         {"ServerName": "web-access-mcp", "ToolName": "web_fetch",
          "Arguments": {"url": "https://www.cgal.org/documentation"}},
         "allow", ""),
    ]
    for label, name, args, expected, rule in cases:
        call = {"toolCall": {"id": "t1", "name": name, "args": args}, "cwd": str(ROOT)}
        result = subprocess.run(
            [sys.executable, UP + "scripts/hooks/provenance_guard.py", "--antigravity"],
            input=json.dumps(call), capture_output=True, text=True,
            cwd=ROOT / ".agents", env=env)
        if result.returncode != 0:
            out.append(f"{label}: exit {result.returncode}, expected 0")
            continue
        body = json.loads(result.stdout)
        if body.get("decision") != expected:
            out.append(f"{label}: decision {body.get('decision')!r}, expected {expected!r}")
        elif rule and f"(AGENTS.md {rule})" not in body.get("reason", ""):
            out.append(f"{label}: reason does not name {rule}")
    return out


ANTIGRAVITY_PROVENANCE_CASES = 9


def list_cases(listing: Path, tmp: Path) -> list:
    """Without the list a listed name passes, and `--check` fails; with it, `--check` passes."""
    out = []
    empty = tmp / "empty"
    empty.write_text("# nothing\n")
    call = {"tool_name": "Read", "cwd": str(ROOT),
            "tool_input": {"file_path": str(SIBLING / LISTED / "src" / "x.rs")}}
    code, _ = hook(call, {LIST_VARIABLE: str(tmp / "missing")})
    if code != PASSED:
        out.append(f"a listed name with no list: exit {code}, expected {PASSED}")
    for label, path, expected in (("no list", tmp / "missing", 1), ("an empty list", empty, 1),
                                  ("a list", listing, 0)):
        result = subprocess.run([sys.executable, str(GUARD), "--check"],
                                capture_output=True, text=True, cwd=ROOT,
                                env={**os.environ, LIST_VARIABLE: str(path)})
        if result.returncode != expected:
            out.append(f"--check with {label}: exit {result.returncode}, expected {expected}")
    return out


def scan_cases(tmp: Path) -> list:
    """The scan `--check` runs finds a listed name as a word in any case, and only as a word."""
    out = []
    tree = tmp / "tree"
    (tree / "docs").mkdir(parents=True)
    (tree / "docs" / "a.md").write_text("Built on " + LISTED.upper() + ".\n")
    (tree / "docs" / "b.md").write_text("Not a" + LISTED + "word.\n")
    (tree / "target").mkdir()
    (tree / "target" / "c.md").write_text(LISTED + "\n")
    found = provenance_guard.named_in(tree, [LISTED])
    if found != ["docs/a.md:1"]:
        out.append(f"the scan for listed names found {found}, expected ['docs/a.md:1']")
    return out


LIST_CASES = 5


CLAUDE_GUARD = HOOKS / "claude_guard.py"


COMMIT_MSG_CASES = 46


def commit_msg_cases() -> list:
    """`commit_msg_check.py` on staged changes with a known answer, in a scratch repository:
    a change to ARCHITECTURE.md without an ADR named and staged is refused (PLANNING.md §2),
    a change under `crates/` without a `Plan:` line of either form (PLANNING.md §1), a
    ROADMAP.md whose Done entry is rewritten without its count of units (PLANNING.md §7),
    and a change to `crates/`, ROADMAP.md or Cargo.lock, not a rule's, that neither
    rewrites the Done entry nor says `Unit: continues` (PLANNING.md §1); a unit's end that
    does not say what it redid or what was corrected, or says `Redone: none` past a failed run kept since the last
    unit's end, in a copy under `out/` too; a test added
    without its break's line (TESTING.md T3), a test removed without an ADR (T2), and a
    rule staged with the code it goes apart from, a golden image with its code let through
    (PLANNING.md §1); `=== AUDIT PASSED ===` quoted with no record of the gate's pass, or
    one of another tree, refused, and with the staged tree's let through (ADR-0021 G6)."""
    failures = []
    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tmp)
        run = lambda *args: subprocess.run(args, cwd=repo, capture_output=True, text=True)
        run("git", "init", "-q")
        (repo / "ARCHITECTURE.md").write_text("design\n")
        (repo / "notes.md").write_text("notes\n")
        (repo / "docs" / "adr").mkdir(parents=True)
        (repo / "docs" / "adr" / "0001-x.md").write_text("record\n")
        (repo / "crates").mkdir()
        (repo / "crates" / "x.rs").write_text("code\n")
        (repo / "Cargo.lock").write_text("lock\n")
        (repo / "scripts" / "audit").mkdir(parents=True)
        (repo / "scripts" / "audit" / "x.py").write_text("check\n")
        (repo / ".agents").mkdir()
        (repo / ".agents" / "hooks.json").write_text("{}\n")
        roadmap = ("- **Done**: {}\n- **Units since the last retrospective**: {}\n"
                   "- **Since the last retrospective**:\n  - {}\n")
        (repo / "ROADMAP.md").write_text(roadmap.format("a", 1, "x"))
        (repo / "crates" / "a" / "src").mkdir(parents=True)
        (repo / "crates" / "a" / "tests" / "golden").mkdir(parents=True)
        (repo / "crates" / "a" / "tests" / "old.rs").write_text("#[test]\nfn a() {}\n#[test]\nfn b() {}\n")
        # Test lists (T2): a test removed, renamed, moved, and a doctest removed.
        lists = {"removed": ("test old a\ntest old b\n", "test old a\n"),
                 "renamed": ("test old a\ntest old b\n", "test old a\ntest old b2\n"),
                 "moved": ("test old a\ntest old b\n", "test new b\ntest old a\n"),
                 "doc": ("doc a src/lib.rs - f #1\ntest old a\n", "test old a\n")}
        for name, (before, _) in lists.items():
            (repo / "crates" / name).mkdir(exist_ok=True)
            (repo / "crates" / name / "test-list.txt").write_text(before)
        run("git", "add", "ROADMAP.md", "crates/a/tests/old.rs", "crates")
        run("git", "reset", "-q", "crates/x.rs", "crates/a/src")
        run("git", "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "first")
        (repo / "crates" / "a" / "tests" / "old.rs").write_text("#[test]\nfn a() {}\n")
        (repo / "crates" / "a" / "tests" / "new.rs").write_text("#[test]\nfn c() {}\n")
        (repo / "crates" / "a" / "src" / "x.rs").write_text("code\n")
        (repo / "crates" / "a" / "tests" / "golden" / "g.png").write_text("image\n")
        for name, (_, after) in lists.items():
            (repo / "crates" / name / "test-list.txt").write_text(after)
        unit = "\n\nPlan: as approved\nUnit: continues — more"
        message = repo / "message"
        cases = [
            (["notes.md"], "Change notes", PASSED),
            (["ARCHITECTURE.md"], "Change the design", 1),
            (["ARCHITECTURE.md"], "Change the design (ADR-0001)", 1),
            (["ARCHITECTURE.md", "docs/adr/0001-x.md"], "Change the design (ADR-0001)", PASSED),
            (["crates/x.rs"], "Change code", 1),
            (["crates/x.rs"], "Change code\n\nPlan: as approved\nUnit: continues — its tests", PASSED),
            (["crates/x.rs"], "Change code\n\nPlan: changed — a step added, approved 2026-10-27\n"
             "Unit: continues — its tests", PASSED),
            (["crates/x.rs"], "Change code\n\nPlan: approved\nUnit: continues — its tests", 1),
            (["crates/x.rs"], "Change code\n\nPlan: as approved", 1),
            (["crates/x.rs"], "Change code\n\nPlan: as approved\nUnit: continues", 1),
            (["Cargo.lock"], "Raise a dependency", 1),
            (["Cargo.lock"], "Raise a dependency\n\nUnit: continues — its record", PASSED),
            (["crates/x.rs", "scripts/audit/x.py", "docs/adr/0001-x.md"],
             "Change a rule (ADR-0001)\n\nPlan: as approved", PASSED),
            (["crates/x.rs", "ROADMAP.md", ("c", 3)],
             "End a unit\n\nPlan: as approved\nRedone: none\nCorrected: none", PASSED),
            (["ROADMAP.md", ("b", 1)], "End a unit\n\nPlan: as approved", 1),
            (["ROADMAP.md", ("b", 2)],
             "End a unit\n\nPlan: as approved\nRedone: none\nCorrected: none", PASSED),
            (["ROADMAP.md", ("b", 2)], "End a unit\n\nPlan: as approved\nRedone: none", 1),
            (["ROADMAP.md", ("b", 2)], "End a unit\n\nPlan: as approved", 1),
            (["ROADMAP.md", ("b", 2)],
             "End a unit\n\nPlan: as approved\nRedone: the gate, a lock\nCorrected: a bound", PASSED),
            (["ROADMAP.md", ("a", 0)], "Close a retrospective\n\nPlan: as approved", 1),
            (["ROADMAP.md", ("r", 0)], "Close a retrospective\n\nPlan: as approved", PASSED),
            (["crates/x.rs", "ROADMAP.md", ("a", "1\n- [x] c")], "Tick a box" + unit, 1),
            (["ROADMAP.md", ("a", "1\n- [x] c")], "Tick a spike's box" + unit, PASSED),
            (["crates/x.rs", "ROADMAP.md", ("b", "2\n- [x] c")],
             "End a unit\n\nPlan: as approved\nRedone: none\nCorrected: none", PASSED),
            (["crates/a/tests/new.rs"], "Add a test" + unit, 1),
            (["crates/a/tests/new.rs"], "Add a test" + unit + "\n1 of 1 breaks as expected", PASSED),
            (["crates/a/tests/new.rs"], "Add a test" + unit + "\nBreaks: none — moved", 1),
            (["crates/a/tests/new.rs"], "Add a test" + unit + "\n1 of 2 breaks as expected", 1),
            (["crates/a/tests/old.rs", "crates/removed/test-list.txt"], "Remove a test" + unit, 1),
            (["crates/a/tests/old.rs", "crates/removed/test-list.txt", "docs/adr/0001-x.md"],
             "Remove a test (ADR-0001)" + unit, PASSED),
            (["crates/renamed/test-list.txt"], "Rename a test" + unit, 1),
            (["crates/doc/test-list.txt"], "Remove a doctest" + unit, 1),
            (["crates/moved/test-list.txt"], "Move a test" + unit, PASSED),
            (["scripts/audit/x.py", "crates/a/src/x.rs", "docs/adr/0001-x.md"],
             "Change a rule and code (ADR-0001)" + unit, 1),
            (["scripts/audit/x.py", "crates/a/tests/new.rs", "docs/adr/0001-x.md"],
             "Change a rule with its test (ADR-0001)" + unit + "\n1 of 1 breaks as expected", PASSED),
            (["crates/a/tests/golden/g.png", "crates/a/src/x.rs"], "Replace an image and code" + unit,
             PASSED),
            (["crates/a/tests/golden/g.png", "crates/a/tests/new.rs"],
             "Replace an image with its test" + unit + "\n1 of 1 breaks as expected", PASSED),
            ([".agents/hooks.json"], "Change Antigravity hooks", 1),
            ([".agents/hooks.json", "docs/adr/0001-x.md"], "Change Antigravity hooks (ADR-0001)",
             PASSED),
        ]
        for staged, text, expected in cases:
            run("git", "reset", "-q")
            if staged[-1:] and isinstance(staged[-1], tuple):
                (repo / "ROADMAP.md").write_text(roadmap.format(*staged.pop(), "x"))
            run("git", "add", *staged)
            message.write_text(text + "\n")
            got = subprocess.run([sys.executable, str(HOOKS / "commit_msg_check.py"), str(message)],
                                 cwd=repo, capture_output=True, text=True).returncode
            if got != expected:
                failures.append(f"commit_msg_check: {staged} with {text!r} gave {got}, not {expected}")
        run("git", "reset", "-q")
        run("git", "add", "notes.md")
        message.write_text("Change notes\n\n=== AUDIT PASSED ===\n")
        here = run("git", "write-tree").stdout.strip()
        (repo / "out").mkdir()
        for record, expected in [(None, 1), ("0" * 40, 1), (here, PASSED)]:
            if record:
                (repo / "out" / "gate-passed").write_text(record + "\n")
            got = subprocess.run([sys.executable, str(HOOKS / "commit_msg_check.py"), str(message)],
                                 cwd=repo, capture_output=True, text=True).returncode
            if got != expected:
                failures.append(f"commit_msg_check: a pass quoted, its record {record}, gave {got}, "
                                f"not {expected}")
        failures += redone_cases(repo, message, roadmap)
    return failures


def redone_cases(repo: Path, message: Path, roadmap: str) -> list:
    """A unit's end in `repo` against `redone.py`'s record (ADR-0040): `Redone: none` let
    through where a run failed before the last unit's end alone, refused where one failed
    since, in a copy under `out/`, the record the repository's, and what was redone let through."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import redone  # noqa: E402

    (repo / "AGENTS.md").write_text("rules\n")
    (repo / "ROADMAP.md").write_text(roadmap.format("b", 2, "x"))
    subprocess.run(["git", "reset", "-q"], cwd=repo)
    subprocess.run(["git", "add", "ROADMAP.md"], cwd=repo)
    failures = []
    for kept, says, expected in [("1\told: the gate failed\n", "none", PASSED), (None, "none", 1),
                                 (None, "the gate, a lock", PASSED), (None, "", 1)]:
        if kept:
            (repo / redone.RECORD).write_text(kept)
        elif len((repo / redone.RECORD).read_text().splitlines()) < 2:
            redone.add(repo / "out" / "copy", "the gate failed")
        message.write_text(f"End a unit\n\nPlan: as approved\nRedone: {says}\nCorrected: none\n")
        got = subprocess.run([sys.executable, str(HOOKS / "commit_msg_check.py"), str(message)],
                             cwd=repo, capture_output=True, text=True).returncode
        if got != expected:
            failures.append(f"commit_msg_check: 'Redone: {says}' with {kept or 'a copy failed'!r} "
                            f"kept gave {got}, not {expected}")
    return failures


PASSED_CASES = 3


def passed_cases() -> list:
    """`passed.py` (ADR-0021 G6) in a scratch repository: a tree unchanged from start to
    end is recorded as the hash `git add -A` then `git write-tree` give, the index left
    alone; one changed between is not, and its start removed the record before."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import passed  # noqa: E402

    failures = []
    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tmp)
        run = lambda *args: subprocess.run(args, cwd=repo, capture_output=True, text=True)
        run("git", "init", "-q")
        (repo / ".gitignore").write_text("/out/\n")
        (repo / "a.txt").write_text("a\n")
        run("git", "add", "a.txt")
        (repo / "b.txt").write_text("b\n")
        passed.start(repo)
        why = passed.end(repo)
        staged = run("git", "diff", "--cached", "--name-only").stdout.split()
        run("git", "add", "-A")
        whole = run("git", "write-tree").stdout.strip()
        kept = (repo / passed.RECORD).read_text().strip() if (repo / passed.RECORD).exists() else ""
        if why or kept != whole or staged != ["a.txt"]:
            failures.append(f"passed: an unchanged tree recorded {kept!r} ({why!r}), not {whole}, "
                            f"the index staging {staged}")
        passed.start(repo)
        if (repo / passed.RECORD).exists():
            failures.append("passed: its start left the last record")
        (repo / "b.txt").write_text("c\n")
        if not passed.end(repo) or (repo / passed.RECORD).exists():
            failures.append("passed: a tree changed while the gate ran was recorded")
    return failures


def claude_guard_cases() -> list:
    """`claude_guard.py` (ADR-0003, ADR-0039) on commands with a known answer: a failure
    for each that it blocks or lets through wrongly."""
    return run_claude_guard(claude_guard_list())


def claude_guard_list() -> list:
    # Pushes: the two forms allowed, redirections after them; anything else is blocked.
    cases = [
        ("git push origin main", PASSED), ("git push origin v0.1.0", PASSED),
        ("git push origin main 2>&1 | tail -3", PASSED), ("git push origin v1.2.3 > out/p.log 2>&1", PASSED),
        ("cd x && git push origin main", PASSED), ("echo git push --force", PASSED),
        ("git stash push -m x -- a.rs", PASSED),
        ("git push", BLOCKED), ("git push -q origin main", BLOCKED),
        ("git push -u origin main", BLOCKED), ("git push origin main --no-veri", BLOCKED),
        ("git push --force origin main", BLOCKED), ("git push origin +main", BLOCKED),
        ("git push origin :main", BLOCKED), ("git push origin main v0.1.0", BLOCKED),
        ("git push origin v1", BLOCKED), ("git push upstream main", BLOCKED),
        ("git -C x push origin main", BLOCKED), ("git push origin ''", BLOCKED),
    ]
    # Skipping the commit hooks, shortened or not; other options beginning `--no-` pass.
    cases += [
        ("git commit --no-verify -m x", BLOCKED), ("git commit --no-veri -m x", BLOCKED),
        ("git commit -nm x", BLOCKED), ("git merge --no-verify x", BLOCKED),
        ("git commit -q --amend --no-edit", PASSED), ("git commit -qm x", PASSED),
        ("git commit -q --no-gpg-sign -m x", PASSED),
    ]
    # core.hooksPath: installing the hooks and reading it pass; anything else is setting it.
    cases += [
        ("git config core.hooksPath scripts/hooks", PASSED), ("git config core.hooksPath", PASSED),
        ("git config --get core.hooksPath", PASSED), ("git -C x config core.hooksPath", PASSED),
        ("git config core.hooksPath /dev/null", BLOCKED),
        ("git config --unset core.hooksPath", BLOCKED),
        ("git -c core.hooksPath=x commit -m y", BLOCKED),
    ]
    # Writes under cargo's copies of other projects, built at run time (`HOME` + path).
    checkout = HOME + ".cargo/git/checkouts/x/src/lib.rs"
    registry = HOME + ".cargo/registry/src/x/lib.rs"
    cases += [
        ("touch " + checkout, BLOCKED), ("rm -rf " + HOME + ".cargo/registry/cache", BLOCKED),
        ("sed -i '' 's/a/b/' " + registry, BLOCKED), ("echo x > " + checkout, BLOCKED),
        ("ls " + HOME + ".cargo/git/checkouts", PASSED), ("grep -n pub " + checkout, PASSED),
        ("sed -n 1,9p " + registry, PASSED), ("cargo clean -p brodo", PASSED),
        ("ls " + registry + " 2>/dev/null", PASSED), ("echo x >> " + registry, BLOCKED),
        ("head -1 " + registry + " > /dev/nullx", BLOCKED),
    ]
    # An in-place edit by a pattern, on any path, in any of its spellings (ADR-0039 D2); a
    # sed that only reads, and the words as data, pass.
    cases += [
        ("sed -i '' 's/a/b/' ROADMAP.md", BLOCKED), ("cd x && sed -i.bak s/a/b/ y", BLOCKED),
        ("sed -E -i '' 's/a/b/' y", BLOCKED), ("sed --in-place s/a/b/ y", BLOCKED),
        ("X=1 sed -ni '/a/p' y", BLOCKED), ("perl -pi -e 's/a/b/' y", BLOCKED),
        ("perl -0pi -e 's/a/b/' y", BLOCKED), ("perl -0ne 'print' y", PASSED),
        ("perl -i -pe 's/a/b/' y", BLOCKED), ("ls; sed -i '' d /tmp/y", BLOCKED),
        ("sed -n 1,9p ROADMAP.md", PASSED), ("sed 's/a/b/' y > /tmp/z", PASSED),
        ("grep -n 'sed -i' ROADMAP.md", PASSED), ("perl -ne 'print' y", PASSED),
        ("sed -n '/-i/p' y", PASSED),
    ]
    # A write into the repository by the shell (ADR-0039 D2): a redirection or `tee` into the
    # working tree, from where a `cd` left it, and an inline Python script writing a file.
    cases += [
        ("cat >> ROADMAP.md <<'EOF'\nx\nEOF", BLOCKED), ("echo x | tee AGENTS.md", BLOCKED),
        ("echo x | tee -a crates/a/src/b.rs > /dev/null", BLOCKED),
        ("cat > x.md <<'EOF'\ngit push --force\nEOF", BLOCKED),
        ("cd crates && printf x > a.rs", BLOCKED), ("echo x>docs/a.md", BLOCKED),
        ("python3 -c \"open('x', 'a').write('y')\"", BLOCKED),
        ("python3 - <<'EOF'\np='a.rs'; s=open(p).read()\nopen(p,'w').write(s)\nEOF", BLOCKED),
        ("python3 -I - <<'EOF'\nfrom pathlib import Path\nPath('m.rs').write_text('')\nEOF",
         BLOCKED),
        ("python3 <<'EOF'\njson.dump(d, open(p, mode='w'))\nEOF", BLOCKED),
        ("{ echo a; cat out/r.txt; } > spikes/q/OUTPUT.txt", BLOCKED),
        ("sh spikes/a/run.sh >> spikes/b/OUTPUT.txt", BLOCKED),
        ("cat a.diff > spikes/q/copy.patch", BLOCKED),
    ]
    # Passing: a spike's run kept as its record, a path outside the tree or ignored by git, a
    # variable's, a descriptor, a script run from a file, and Python that only reads.
    cases += [
        ("sh spikes/q/run.sh >> spikes/q/OUTPUT.txt 2>&1", PASSED),
        (": > spikes/q/OUTPUT.txt && sh spikes/q/run.sh >> spikes/q/OUTPUT.txt 2>&1", PASSED),
        ("(cd $S && diff -ruN a/crates b/crates) > spikes/q/copy.patch", PASSED),
        ("./scripts/audit/verify_compliance.sh > /tmp/x/gate.log 2>&1", PASSED),
        ("cargo test > out/t.log 2>&1", PASSED), ("cd /tmp && echo x > y.txt", PASSED),
        ("echo x > $S/y", PASSED), ("ls 2>/dev/null; echo x >&2", PASSED),
        ("cat > /tmp/x.md <<'EOF'\ngit push --force\nEOF", PASSED),
        ("python3 -I - a.jsonl <<'EOF'\nimport json\nprint(open('a').read())\nEOF", PASSED),
        ("python3 scripts/audit/edit_all.py - <<'EOF'\n[]\nEOF", PASSED),
        ("python3 $S/x.py", PASSED), ("grep -n 'open(p, \"w\")' x.py", PASSED),
        ("cat <<'EOF' | sh\nx\nEOF\ngit push -f", BLOCKED),
        ("cat > /tmp/x <<'EOF' && git push -f\nx\nEOF", BLOCKED),
    ]
    # A time taken outside timed.py (TESTING.md T13); timed.py itself, and the word as data,
    # pass.
    cases += [
        ("/usr/bin/time -l cargo test", BLOCKED), ("time cargo build", BLOCKED),
        ("cd x && /usr/bin/time ./run", BLOCKED),
        ("python3 scripts/audit/timed.py --wait cargo test", PASSED),
        ("grep -n time ROADMAP.md", PASSED),
    ]
    return cases


def run_claude_guard(cases: list) -> list:
    failures = []
    for command, expected in cases:
        call = json.dumps({"tool_input": {"command": command}})
        got = subprocess.run([sys.executable, str(CLAUDE_GUARD)], input=call,
                             capture_output=True, text=True, cwd=ROOT).returncode
        if got != expected:
            failures.append(f"claude_guard: {command!r} gave {got}, not {expected}")
    return failures


def antigravity_claude_guard_cases() -> list:
    """`claude_guard.py --antigravity` run from `.agents/` on CommandLine, command, and MCP
    Arguments forms."""
    cases = [
        ("CommandLine blocked", {"CommandLine": "git push --force origin main"}, "deny"),
        ("CommandLine allowed", {"CommandLine": "git push origin main"}, "allow"),
        ("command blocked", {"command": "sed -i '' 's/a/b/' ROADMAP.md"}, "deny"),
        ("command allowed", {"command": "sed -n 1,5p ROADMAP.md"}, "allow"),
        ("MCP Arguments.command blocked",
         {"ServerName": "core-utilities-mcp", "ToolName": "execute_command",
          "Arguments": {"command": "time cargo test"}}, "deny"),
        ("MCP Arguments.CommandLine blocked",
         {"ServerName": "core-utilities-mcp", "ToolName": "execute_command",
          "Arguments": {"CommandLine": "echo x > ROADMAP.md"}}, "deny"),
        ("MCP Arguments.command allowed",
         {"ServerName": "core-utilities-mcp", "ToolName": "execute_command",
          "Arguments": {"command": "git status"}}, "allow"),
        ("MCP non-shell tool allowed",
         {"ServerName": "core-utilities-mcp", "ToolName": "read_file",
          "Arguments": {"path": "AGENTS.md"}}, "allow"),
    ]
    failures = []
    for label, args, expected in cases:
        call = {"toolCall": {"id": "t1", "name": "run_command", "args": args}, "cwd": str(ROOT)}
        result = subprocess.run(
            [sys.executable, UP + "scripts/hooks/claude_guard.py", "--antigravity"],
            input=json.dumps(call), capture_output=True, text=True, cwd=ROOT / ".agents")
        if result.returncode != 0:
            failures.append(f"claude_guard --antigravity ({label}): exit {result.returncode}, expected 0")
            continue
        body = json.loads(result.stdout)
        if body.get("decision") != expected:
            failures.append(
                f"claude_guard --antigravity ({label}): decision {body.get('decision')!r}, expected {expected!r}")
        elif expected == "deny" and not body.get("reason"):
            failures.append(f"claude_guard --antigravity ({label}): missing reason")
    return failures


ANTIGRAVITY_CLAUDE_GUARD_CASES = 8


EDIT_ALL_CASES = 5


def edit_all_cases() -> list:
    """`edit_all.py` (ADR-0022) in a scratch tree: a spec on stdin applies whole, one
    replacement that does not apply leaves every file as it was, a literal with code in
    it is refused, not run, and a run from outside the tree it writes into is refused."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import edit_all  # noqa: E402

    failures = []
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "a.md").write_text("one\ntwo\n")
        (root / "b.md").write_text("three\n")
        # Text across lines in triple quotes, and an escaped line end in plain ones.
        spec = edit_all.parse_literal('[("a.md", """one\ntwo""", "1\\n2"), ("b.md", "three", "3")]')
        if edit_all.apply(spec, root) or (root / "a.md").read_text() != "1\n2\n" \
                or (root / "b.md").read_text() != "3\n":
            failures.append("edit_all: a spec that applies was not written whole")
        spec = edit_all.parse_literal('[("a.md", "1", "one"), ("b.md", "absent", "x")]')
        if not edit_all.apply(spec, root) or (root / "a.md").read_text() != "1\n2\n":
            failures.append("edit_all: a spec with one failing replacement wrote something")
        for text in ['[(__import__("os").getcwd(), "a", "b")]', '[("a.md", "1")]']:
            try:
                edit_all.parse_literal(text)
                failures.append(f"edit_all: {text!r} was taken as a spec")
            except (ValueError, SyntaxError):
                pass
        run = subprocess.run([sys.executable, str(ROOT / "scripts" / "audit" / "edit_all.py"), "-"],
                             cwd=tmp, input='[("a.md", "1", "one")]', capture_output=True, text=True)
        if run.returncode != 1 or "outside" not in run.stdout or (root / "a.md").read_text() != "1\n2\n":
            failures.append("edit_all: run from outside the tree it writes into, it was not refused")
    return failures


BREAK_ONCE_CASES = 37


def break_once_cases() -> list:
    """`break_once.py` (ADR-0022) on a scratch file, with commands whose output is known: a
    quiet command is refused unrun, as is an `expect` naming no text, an output naming no
    test is unreadable, a named failure showing its text is read, and an expected test that
    passed, or failed elsewhere or with no report, or showing its text only as the value an
    assertion expected, or is never named, or a run past its
    memory, is a mismatch, as is a memory that is not a number, a mismatch showing the
    `left:` value its test got past a long panic line; a break failing by memory
    alone must pass it, with nothing expected of a test; a `compile_fail` doctest's report,
    headed without its FAILED line's ` - compile fail`, is read; a check that is not a Rust
    test passes failing with its text, and is a mismatch exiting 0 or without its text, and
    `<output>` is refused beside a test or for `cargo test`; a `cargo test` is given
    `--no-fail-fast`, another command left as it is. On the code unbroken, an expected test
    failing, or a check exiting other than 0, is a problem, a test passing or another
    failing none, and each command runs once. A spec naming a test its command never names
    there stops them all before the file is touched, one named rightly beside it too."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import break_once  # noqa: E402

    failures = []
    with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(io.StringIO()):
        break_once.ROOT = Path(tmp)
        (Path(tmp) / "f.rs").write_text("good\n")
        spec = lambda command, expect, memory=2, by_memory=False: {
            "file": "f.rs", "old": "good", "new": "bad", "expect": expect, "command": command,
            "memory": memory, "fails_by_memory": by_memory}
        report = "test t ... FAILED\n\n---- t stdout ----\nthread 't' panicked at f.rs:1:1:\n"
        cases = [
            (["touch", "ran", "-q"], {"t": "boom"}, "quiet"),
            (["touch", "ran"], ["t"], "does not map"),
            (["touch", "ran"], {"t": "boom"}, "positive number", "lots"),
            (["printf", report + "boom\n"], {"t": "boom"}, "past its limit", 1e-9),
            (["printf", "test u ... ok\n"], {"t": "boom"}, "never named"),
            (["true"], {"t": "boom"}, "unreadable"),
            (["printf", report + "boom\n"], {"t": "boom"}, None),
            (["printf", report + "unwrap\n"], {"t": "boom"}, "not showing"),
            (["printf", report + "  left: bang\n right: boom\n"], {"t": "boom"}, "not showing"),
            # A mismatch shows what the test got past a long panic line: its `left:` value.
            (["printf", "test t ... FAILED\n\n---- t stdout ----\nthread 't' (12345) panicked"
              f" at {'d/' * 40}f.rs:1:1:\nassertion `left == right` failed: it\n"
              "  left: Ok(Beyond)\n right: boom\n"], {"t": "boom"}, "left: Ok(Beyond)"),
            (["printf", "test t ... FAILED\n"], {"t": "boom"}, "no report"),
            (["printf", "test d - compile fail ... FAILED\n\n---- d stdout ----\n"
              "Test compiled successfully\n"], {"d - compile fail": "compiled"}, None),
            (["printf", "test t ... ok\n"], {"t": "boom"}, "passed"),
            (["printf", "test t ... ok\n"], {}, None, 1e-9, True),
            (["printf", "test t ... ok\n"], {}, "within its limit", 2, True),
            (["touch", "ran"], {"t": "boom"}, "empty `expect`", 2, True),
            (["touch", "ran"], {}, "true or false", 2, "yes"),
            # A check that is not a Rust test: its whole output, its exit other than 0.
            (["sh", "-c", "echo '  FAIL: boom'; exit 1"], {"<output>": "boom"}, None),
            # Its text shown, so that its exit alone tells the check passed.
            (["sh", "-c", "echo '  PASS: boom'"], {"<output>": "boom"}, "exited 0"),
            (["sh", "-c", "echo '  FAIL: bang'; exit 1"], {"<output>": "boom"},
             "not showing"),
            (["touch", "ran"], {"<output>": "boom", "t": "boom"}, "stands alone"),
            (["cargo", "test", "ran"], {"<output>": "boom"}, "stands alone"),
        ]
        for command, expect, problem, *memory in cases:
            got = break_once.run(spec(command, expect, *memory))
            if (problem is None) != (got == []) or (problem and not any(problem in g for g in got)):
                failures.append(f"break_once: {command} gave {got}, not {problem or 'no problem'}")
        # A `cargo test` runs on past a failing binary; another command is left as it is.
        for command, want in [
            (["cargo", "test", "-p", "x"], ["cargo", "test", "--no-fail-fast", "-p", "x"]),
            (["touch", "ran"], ["touch", "ran"]),
        ]:
            if break_once.unstopped(command) != want:
                failures.append(f"break_once: {command} ran as {break_once.unstopped(command)}")
        # The code unbroken: an expected test failing there, or a check exiting other than 0.
        runs = {}
        for command, expect, problem in [
            (["printf", report], {"t": "boom"}, "fails unbroken"),
            (["printf", "test t ... ok\n" + report.replace(" t ", " u ")], {"t": "boom"}, None),
            (["sh", "-c", "exit 1"], {"<output>": "boom"}, "exits 1 unbroken"),
            (["sh", "-c", "exit 0"], {"<output>": "boom"}, None),
            (["sh", "-c", "echo once >> runs"], {"<output>": "boom"}, None),
            (["sh", "-c", "echo once >> runs"], {"<output>": "boom"}, None),
        ]:
            got = break_once.unbroken(spec(command, expect), runs)
            if (problem is None) != (got == []) or (problem and not any(problem in g for g in got)):
                failures.append(f"break_once: unbroken {command} gave {got}, not "
                                f"{problem or 'no problem'}")
        if (Path(tmp) / "runs").read_text() != "once\n":
            failures.append("break_once: a command ran unbroken more than once")
        (Path(tmp) / "runs").unlink()
        # An expected test the command never names unbroken, and those not to be named.
        named = ["printf", "test a::t ... ok\n"]
        for command, expect, want in [
            (named, {"a::t": "boom"}, []),
            (named, {"t": "boom", "a::t": "boom"}, ["t"]),
            (named, {"<build>": "boom"}, []),
            (["true"], {"<output>": "boom"}, []),
        ]:
            got = break_once.misnamed(spec(command, expect), {})
            if got != want:
                failures.append(f"break_once: {command} misnamed {got}, not {want}")
        # The whole run: `a::t` passes until the file is broken, whose run leaves `touched`.
        shell = ("if grep -q good f.rs; then echo 'test a::t ... ok'; exit; fi; touch touched; "
                 "printf 'test a::t ... FAILED\n---- a::t stdout ----\nboom\n'")
        right = {**spec(["sh", "-c", shell], {"a::t": "boom"}), "label": "right"}
        wrong = {**spec(["sh", "-c", shell], {"t": "boom"}), "label": "wrong"}
        for specs, want in [([right, wrong], (1, False)), ([right], (0, True))]:
            (Path(tmp) / "spec.json").write_text(json.dumps(specs))
            argv, sys.argv = sys.argv, ["break_once.py", str(Path(tmp) / "spec.json")]
            try:
                got = (break_once.main(), (Path(tmp) / "touched").exists())
            finally:
                sys.argv = argv
            if got != want:
                failures.append(f"break_once: {[s['label'] for s in specs]} gave {got}, not {want}")
        if (Path(tmp) / "ran").exists() or (Path(tmp) / "f.rs").read_text() != "good\n":
            failures.append("break_once: a refused command ran, or the file was not restored")
    return failures


RETROSPECTIVE_CASES = 10


def retrospective_cases() -> list:
    """`retrospective.py` (PLANNING.md §1, §7) on texts given: a Done entry of one unit
    passes; one chaining an earlier unit, one past its lines, and a count past its limit
    fail; and against `HEAD`'s text, a count raised with the Done entry unchanged fails, with
    it rewritten or the count as it was passes."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import retrospective  # noqa: E402

    def roadmap(done: str, units: int = 0) -> str:
        return (f"## 1. Status\n\n- **Done**: {done}\n"
                f"- **Units since the last retrospective**: {units}\n\n## 2. Next\n")

    def milestone(box: str, held: tuple) -> str:
        return roadmap("a unit") + f"\n### M1. x\n\n- [{box}] a\n" + "".join(
            f"- [ ] {item}\n" for item in held) + "\n## 3. Open\n"

    long = "a unit\n" + "  more\n" * retrospective.MAX_DONE
    failures = []
    for text, problem in [(roadmap("a unit\n  more"), None),
                          (roadmap("a unit\n  Before it, another"), "chains"),
                          (roadmap(long.rstrip("\n")), "past 20"),
                          (roadmap("a unit", units=6), "6 units"),
                          (milestone(" ", retrospective.STANDING), None),
                          (milestone(" ", retrospective.STANDING[:2]), "lacks"),
                          (milestone("x", ()), None)]:
        got, _ = retrospective.problems(text)
        if (problem is None) != (got == []) or (problem and not any(problem in g for g in got)):
            failures.append(f"retrospective: {problem or 'a passing text'} gave {got}")
    for done, units, fails in [("a unit", 2, True), ("another", 2, False), ("a unit", 1, False)]:
        got = retrospective.unended(roadmap("a unit", units=1), roadmap(done, units=units))
        if bool(got) != fails:
            failures.append(f"retrospective: Done '{done}' at {units} units gave {got}")
    return failures


TIMED_CASES = 11


def timed_cases() -> list:
    """`timed.py` (TESTING.md T13) with the loads given: under both limits is quiet, at
    either limit is not, and a command on a machine that is not quiet is refused unrun,
    while one on a quiet machine runs; a `cargo` that says it compiles fails, one that does
    not passes; waiting, a machine quiet at the third look is waited for twice, and one never
    quiet is given up on; its log holds the command's output, standard error and the load
    line, which names the command, each path by its last name."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import timed  # noqa: E402

    failures = []
    looks = iter([(9.0, 9.0, 9.0), (9.0, 9.0, 9.0), (0.1, 0.1, 0.1)])
    slept = []
    if not timed.wait(loads=lambda: next(looks), sleep=slept.append) or len(slept) != 2:
        failures.append(f"timed: waiting for a quiet machine slept {len(slept)} times")
    if timed.wait(loads=lambda: (9.0, 9.0, 9.0), sleep=lambda _: None, most=3):
        failures.append("timed: waiting for a machine never quiet did not give up")
    for loads, quiet in [((2.49, 3.99, 9.0), True), ((2.5, 1.0, 1.0), False),
                         ((1.0, 4.0, 1.0), False)]:
        if (timed.problem(loads) is None) != quiet:
            failures.append(f"timed: loads {loads} taken as {'not ' if quiet else ''}quiet")
    with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stderr(io.StringIO()):
        for loads, status, ran in [((9.0, 9.0, 9.0), 2, False), ((0.1, 0.1, 0.1), 0, True)]:
            mark = Path(tmp) / f"ran{loads[0]}"
            got = timed.run(["touch", str(mark)], loads=lambda: loads, report=subprocess.DEVNULL,
                            log=Path(tmp) / "timed.log")
            if got != status or mark.exists() != ran:
                failures.append(f"timed: at loads {loads} gave {got}, ran {mark.exists()}")
        for says, status in [("   Compiling stampo v0.3.0", timed.COMPILED), ("    Finished", 0)]:
            cargo = Path(tmp) / "bin" / "cargo"
            cargo.parent.mkdir(exist_ok=True)
            cargo.write_text(f"#!/bin/sh\necho '{says}' >&2\n")
            cargo.chmod(0o755)
            got = timed.run([str(cargo)], loads=lambda: (0.1, 0.1, 0.1), report=subprocess.DEVNULL,
                            log=Path(tmp) / "timed.log")
            if got != status:
                failures.append(f"timed: a cargo saying {says.strip()!r} gave {got}, not {status}")
        log = Path(tmp) / "logs" / "timed.log"
        timed.run(["sh", "-c", "echo out; echo err >&2"], loads=lambda: (0.1, 0.2, 0.3),
                  report=subprocess.DEVNULL, log=log)
        kept = log.read_text() if log.exists() else ""
        if not ("out\n" in kept and "err\n" in kept and "real" in kept
                and kept.endswith("timed: load at the start 0.10 0.20 0.30, at the end 0.10 0.20 0.30, "
                                  "of sh -c echo out; echo err >&2\n")):
            failures.append(f"timed: its log held {kept!r}")
        if timed.named(["--", "/a/b/bin", "x/y.json", "time", "m1"]) != "bin y.json time m1":
            failures.append(f"timed: a command named {timed.named(['--', '/a/b/bin', 'x/y.json'])!r}")
    return failures


SECTIONS_CASES = 4


def sections_cases() -> list:
    """`documents.py`'s section check (ADR-0039) on a tree with a known answer: a reference
    to a section the document has passes, one to a section it lacks is found, one in an
    ADR or a spike, a record of its day, passes, and a subsection counts."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import documents  # noqa: E402

    # Built at run time: written out, a reference to a section PLANNING.md lacks would
    # fail the check on this file.
    cite = "PLANNING" + ".md \u00a7"
    cases = [
        ("notes.md", f"As {cite}1 says.", False),
        ("notes.md", f"As {cite}9 says.", True),
        ("docs/adr/0001-x.md", f"As {cite}9 said.", False),
        ("notes.md", f"As {cite}1.2 and {cite}1 say.", False),
    ]
    failures = []
    for name, text, found in cases:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "PLANNING.md").write_text("# Planning\n\n## 1. Units\n\n### 1.2 Ends\n")
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_text(text + "\n")
            got = documents.sections([root / name], root)
            if bool(got) != found:
                failures.append(f"documents: sections in {name} {text!r} gave {got}")
    return failures


TESTS_CASES = 17


COPY_GATE_CASES = 3


def copy_gate_cases() -> list:
    """`copy_gate.py`'s copy (AGENTS.md, "Changing the rules") of planted repositories: HEAD's
    tree committed first, then a tracked change and an untracked file, an ignored one left
    out; a commit its hook refuses stops; a directory with no repository makes no copy."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import copy_gate  # noqa: E402

    failures = []
    with tempfile.TemporaryDirectory() as tmp:
        base = Path(tmp)
        run = lambda cwd, *a: subprocess.run(a, cwd=cwd, capture_output=True, text=True)
        source, copy = base / "source", base / "copy"
        source.mkdir()
        (source / "a.txt").write_text("one\n")
        (source / ".gitignore").write_text("*.log\n")
        run(source, "git", "init", "-q")
        run(source, "git", "add", "-A")
        run(source, "git", "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "base")
        (source / "a.txt").write_text("two\n")
        (source / "b.txt").write_text("new\n")
        (source / "c.log").write_text("ignored\n")
        status, said = copy_gate.make(source, "The change\n", copy)
        tree = lambda cwd, rev: run(cwd, "git", "rev-parse", f"{rev}^{{tree}}").stdout
        made = (status == 0 and tree(copy, "HEAD~1") == tree(source, "HEAD")
                and (copy / "a.txt").read_text() == "two\n" and (copy / "b.txt").exists()
                and not (copy / "c.log").exists())
        if not made:
            failures.append(f"copy_gate: a change was not copied as committed: {status} {said}")
        hooks = source / "scripts" / "hooks"
        hooks.mkdir(parents=True)
        (hooks / "commit-msg").write_text("#!/bin/sh\nexit 1\n")
        (hooks / "commit-msg").chmod(0o755)
        run(source, "git", "add", "-A")
        run(source, "git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.hooksPath=/dev/null",
            "commit", "-qm", "hooks")
        (source / "a.txt").write_text("three\n")
        status, said = copy_gate.make(source, "The change\n", copy)
        if status != 1:
            failures.append(f"copy_gate: a commit its hook refuses gave {status}: {said}")
        none = base / "none"
        none.mkdir()
        status, said = copy_gate.make(none, "The change\n", copy)
        if status != 2:
            failures.append(f"copy_gate: no repository gave {status}: {said}")
    return failures


TOOLS_CASES = 4


def tools_cases() -> list:
    """`tools.py` (ADR-0003) on versions given: alike passes; another version, a tool saying
    none, and each of two tools differing are found."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import tools  # noqa: E402

    pinned = {"cargo-deny": "0.20.2", "betterleaks": "1.10.0"}
    failures = []
    for found, expected in [
        ({"cargo-deny": "0.20.2", "betterleaks": "1.10.0"}, []),
        ({"cargo-deny": "0.20.3", "betterleaks": "1.10.0"}, ["cargo-deny 0.20.3 runs"]),
        ({"cargo-deny": "0.20.2", "betterleaks": ""}, ["betterleaks none runs"]),
        ({"cargo-deny": "0.19.0", "betterleaks": "1.9.0"}, ["betterleaks 1.9.0", "cargo-deny 0.19.0"]),
    ]:
        got = tools.mismatched(pinned, found)
        if len(got) != len(expected) or any(e not in g for e, g in zip(expected, got)):
            failures.append(f"tools: {found} gave {got}")
    return failures


def tests_cases() -> list:
    """`tests.py`'s judgement (TESTING.md §4) on runs with a known answer: a run that
    passes, one that fails, and each limit just under and just past; and its summary."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import tests  # noqa: E402

    ok = "test result: ok. 3 passed; 0 failed"
    cases = [
        (tests.Run("a", 0, 1.0, 10**8, ok), 0),
        (tests.Run("b", 101, 1.0, 10**8, "test x ... FAILED\ntest x ... FAILED"), 1),
        (tests.Run("c", 0, tests.CPU_LIMIT, 10**8, ok), 0),
        (tests.Run("d", 0, tests.CPU_LIMIT + 0.1, 10**8, ok), 1),
        (tests.Run("e", 0, 1.0, int(tests.MEMORY_LIMIT * 1e9), ok), 0),
        (tests.Run("f", 0, 1.0, int(tests.MEMORY_LIMIT * 1e9) + 1, ok), 1),
    ]
    failures = []
    for run, expected in cases:
        found, passed = tests.judged([run])
        if len(found) != expected:
            failures.append(f"tests: run {run.label} gave {len(found)} failures, not {expected}")
    _, passed = tests.judged([run for run, _ in cases])
    if passed != 15:
        failures.append(f"tests: counted {passed} tests passed, not 15")
    # The three of the most CPU, most first, and the loads as given.
    runs = [tests.Run(label, 0, cpu, 10**8, ok) for label, cpu in [("a", 1), ("b", 3), ("c", 2), ("d", 5)]]
    said = tests.summary(runs, (1.0, 2.0, 3.0), (4.0, 5.0, 6.25))
    if said != "the most CPU: d 5.0 s, b 3.0 s, c 2.0 s; load at the start 1.00 2.00 3.00, at the end 4.00 5.00 6.25":
        failures.append(f"tests: the summary said {said!r}")
    # A run's own CPU limit, just under and just past.
    for cpu, expected in [(tests.VERSION_CPU_LIMIT, 0), (tests.VERSION_CPU_LIMIT + 0.1, 1)]:
        found, _ = tests.judged([tests.Run("g", 0, cpu, 10**8, ok, tests.VERSION_CPU_LIMIT)])
        if len(found) != expected:
            failures.append(f"tests: {cpu} s against its own limit gave {len(found)} failures")
    # The binaries needing DRAWEXE: which run again, under which limit, and what is said.
    built = [(f"{t} (test)", t, "d", ("stampo-brep", t))
             for t in ["acceptance", "acceptance_m2_parts", "acceptance_m4b", "names", "occt",
                       "read", "write"]]
    for version, present, runs, fails in [(False, True, 4, False), (False, False, 0, False),
                                          (True, True, 6, False), (True, False, 0, True)]:
        again, said = tests.opencascade(built, version, present)
        labels = [b[0] for b, _ in again]
        if len(again) != runs or said.startswith("FAIL") != fails or "write (test)" in labels:
            failures.append(f"tests: DRAWEXE runs at version {version}, present {present}: "
                            f"{labels}, {said!r}")
        limits = {b[3][1]: limit for b, limit in again}
        if version and present and any(limits.get(t) != tests.VERSION_CPU_LIMIT
                                       for t in ["acceptance", "acceptance_m2_parts"]):
            failures.append(f"tests: acceptance's limit at the version stage {limits}")
    again, said = tests.opencascade(built[1:], True, True)
    if again or not said.startswith("FAIL"):
        failures.append(f"tests: a binary named but not built gave {said!r}")
    # The binaries of the version stage alone: left out at the push stage, run under the
    # version's limit at the version stage, and a failure where one named is not built.
    slow = [(f"{s[1]} (test)", s[1], "d", s) for s in tests.VERSION_TESTS]
    built = [("a (test)", "a", "d", ("stampo", "a"))] + slow
    for version, labels, limit in [(False, ["a (test)"], None),
                                   (True, ["a (test)"] + [b[0] for b in slow],
                                    tests.VERSION_CPU_LIMIT)]:
        once, said = tests.version_only(built, version)
        limits = {b[3]: lim for b, lim in once}
        if [b[0] for b, _ in once] != labels or said.startswith("FAIL") or \
                limits.get(("stampo", "a")) != tests.CPU_LIMIT or \
                any(limits.get(b[3]) != limit for b in slow):
            failures.append(f"tests: version stage alone at {version}: {once}, {said!r}")
    once, said = tests.version_only(built[:1], False)
    if once or not said.startswith("FAIL"):
        failures.append(f"tests: a binary of the version stage alone not built gave {said!r}")
    # The test lists (T2): alike, a test not listed, and a test listed and not found.
    p = Path("crates/x")
    for actual, recorded, expected in [
        ({p: ["test a one", "test a two"]}, {p: ["test a one", "test a two"]}, []),
        ({p: ["test a one", "test a two"]}, {p: ["test a one"]}, ["not listed: test a two"]),
        ({p: ["test a one"]}, {p: ["test a one", "test a two"]}, ["listed, not found: test a two"]),
    ]:
        got = tests.compared(actual, recorded)
        if len(got) != len(expected) or any(e not in g for e, g in zip(expected, got)):
            failures.append(f"tests: lists {actual} against {recorded} gave {got}")
    return failures


def planted(root: Path, files: dict) -> None:
    """Writes `files`, a path under `root` to its text or bytes."""
    for name, content in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(content, bytes):
            path.write_bytes(content)
        else:
            path.write_text(content)


def known(check: str, cases: list, base: Path = None) -> list:
    """Each case is (label, files, run, expected): `files` planted in a fresh tree, `run`
    given its root, and what it finds must hold `expected`, or be empty for `None`."""
    failures = []
    for label, files, run, expected in cases:
        with tempfile.TemporaryDirectory(dir=base) as tmp:
            root = Path(tmp)
            planted(root, files)
            got = run(root)
            if (expected is None) != (got == []) or (expected and not any(expected in g for g in got)):
                failures.append(f"{check}: {label} found {got}, not {expected or 'nothing'}")
    return failures


def source_list() -> list:
    """`source.py` (CODING.md Rules 2, 8, 9, 15, 19) on a planted crate: untyped errors and
    errors filtered away across lines, by paths and nested, none in comments, strings or a
    type's other arguments, xtask's anyhow allowed; the cut at a test module, asserts,
    calls on a signature's line and below it, the bound's mark, and the lints an exception
    names, the print lints by crate."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import source  # noqa: E402

    def lib(text: str, crate: str = "planted") -> dict:
        return {f"{crate}/src/lib.rs": text}

    files = lambda root, crate="planted": [root / crate / "src" / "lib.rs"]
    asserts = lambda root: source.asserts(files(root))
    recursion = lambda root: source.recursion(root / "planted")
    excepted = lambda root: source.exceptions(root / "planted", files(root))
    printing = lambda root: source.exceptions(root / "xtask", files(root, "xtask"))
    errors = lambda root: source.errors(root / "planted", files(root))
    tool_errors = lambda root: source.errors(root / "xtask", files(root, "xtask"))
    untyped, filtered = "no type of its own (Rule 8)", "filtered away (Rule 9)"
    test_module = "fn f() {}\n\n#[cfg(test)]\nmod tests {\n    fn t() { assert!(true); t(); }\n}\n"
    # Rules 8 and 9: the retrospective's cases of 2026-11-21, where a grep line by line
    # missed the first five it must find and found four of the five it must not.
    rule_8_9 = [
        ("a Result<_, String> across lines", lib("fn f() -> Result<u8,\n    String> { Ok(0) }\n"),
         errors, untyped),
        ("a Result<_, String> by its paths",
         lib("fn f() -> std::result::Result<u8, std::string::String> { Ok(0) }\n"), errors, untyped),
        ("a filter_map of Result::ok across lines",
         lib("fn f() { v.into_iter().filter_map(\n    Result::ok).count(); }\n"), errors, filtered),
        ("a filter_map of Result::ok by its path",
         lib("fn f() { v.into_iter().filter_map(std::result::Result::ok).count(); }\n"), errors, filtered),
        ("a flat_map of a closure's .ok()", lib("fn f() { v.into_iter().flat_map(|r| r.ok()).count(); }\n"),
         errors, filtered),
        ("a Result<_, String> of nested types",
         lib("fn f() -> Result<Option<Vec<u8>>, String> { Ok(None) }\n"), errors, untyped),
        ("anyhow in a comment", lib("// anyhow is not used here\nfn f() {}\n"), errors, None),
        ("anyhow in a string", lib("fn f() -> &'static str { \"anyhow\" }\n"), errors, None),
        ("a String among a type's arguments", lib("fn f() -> Result<Foo<u8, String>, E> { g() }\n"),
         errors, None),
        ("a String in the ok type", lib("fn f() -> Result<HashMap<String, u8>, E> { g() }\n"), errors, None),
        ("a filter_map in a block comment", lib("/* filter_map(Result::ok) */\nfn f() {}\n"), errors, None),
        ("a typed error", lib("pub fn f() -> Result<(), Error> { Ok(()) }\n"), errors, None),
        ("anyhow in a library", lib("use anyhow::Result;\n"), errors, "anyhow (Rule 8)"),
        ("anyhow in xtask", lib("use anyhow::Result;\n", "xtask"), tool_errors, None),
        ("a filter_map in xtask", lib("fn f() { v.filter_map(Result::ok).count(); }\n", "xtask"),
         tool_errors, filtered),
    ]
    return rule_8_9 + [
        ("an assert after a #[cfg(test)] on a field",
         lib("struct S {\n    #[cfg(test)]\n    x: u8,\n}\nfn f() { assert!(true); }\n"),
         asserts, "assert in production code"),
        ("an assert in the test module", lib(test_module), asserts, None),
        ("an assert_eq!", lib("fn f() {\n    assert_eq!(1, 1);\n}\n"), asserts,
         "assert in production code"),
        ("a debug_assert!", lib("fn f() {\n    debug_assert!(true);\n}\n"), asserts, None),
        ("a call on the signature's line", lib("fn walk(n: u8) -> u8 { walk(n) }\n"),
         recursion, "recursion without a stated bound"),
        ("a call below the signature", lib("fn walk(n: u8) -> u8 {\n    walk(n)\n}\n"),
         recursion, "recursion without a stated bound"),
        ("a method calling itself",
         lib("impl S {\n    fn walk(\n        &mut self,\n    ) {\n        self.walk();\n    }\n}\n"),
         recursion, "recursion without a stated bound"),
        ("a method calling itself by Self", lib("impl S {\n    fn walk(&self) { Self::walk(self) }\n}\n"),
         recursion, "recursion without a stated bound"),
        ("a method and a function calling each other",
         lib("impl S {\n    fn walk(&self) { step(self) }\n}\nfn step(s: &S) { Self::walk(s) }\n"),
         recursion, "recursion without a stated bound"),
        ("a method calling a function of its name",
         lib("impl S {\n    fn walk(&'a self) { walk(1) }\n}\nfn walk(n: u8) {}\n"), recursion, None),
        ("a recursion marked bounded",
         lib("// Bounded recursion: the depth falls by one.\nfn walk(n: u8) -> u8 { walk(n) }\n"),
         recursion, None),
        ("a recursion in the test module", lib(test_module), recursion, None),
        ("an exception for unsafe_code", lib('#[expect(unsafe_code, reason = "x")]\nfn f() {}\n'),
         excepted, "unsafe_code may not be excepted"),
        ("an exception for clippy::panic",
         lib('#[expect(clippy::panic, reason = "x")]\nfn f() {}\n'), excepted, None),
        ("a print lint in a library",
         lib('#[expect(clippy::print_stdout, reason = "x")]\nfn f() {}\n'), excepted,
         "clippy::print_stdout may not be excepted"),
        ("a print lint in xtask",
         lib('#[expect(clippy::print_stdout, reason = "x")]\nfn f() {}\n', "xtask"), printing, None),
    ] + sealed_list(source)


def sealed_list(source) -> list:
    """Rule 23 on a planted crate whose module `grid` is sealed, `brodo` allowed: paths out
    by `crate::`, a `use` tree, `super::` from the module's root and from a file below it,
    and a crate of the manifest's, each found; paths within it, an allowed crate, comments,
    strings, the test module and a file outside the module passing; the module missing."""
    manifest = ('[package]\nname = "planted"\n\n[dependencies]\nbrodo.workspace = true\n'
                'stampo-param = { workspace = true }\n\n[dev-dependencies.rayon]\nworkspace = true\n')

    def tree(files: dict) -> dict:
        return {"planted/Cargo.toml": manifest, "planted/src/lib.rs": "mod grid;\n",
                **{f"planted/src/{name}": text for name, text in files.items()}}

    def run(root: Path) -> list:
        crate = root / "planted"
        return source.sealed(crate, sorted(crate.rglob("src/**/*.rs")), {"planted": ("grid", ["brodo"])})

    out, past, foreign = "`crate::` outside `grid`", "`super::` past `grid`", "the crate `stampo_param`"
    return [
        ("a crate:: path out of the sealed module", tree({"grid/mod.rs": "use crate::error::E;\n"}),
         run, out),
        ("a use tree reaching out", tree({"grid/a.rs": "use crate::{grid::b, error::E};\n"}), run, out),
        ("a crate:: path within the module", tree({"grid/a.rs": "use crate::grid::b::X;\n"}), run, None),
        ("a super:: from the module's root", tree({"grid/mod.rs": "use super::E;\n"}), run, past),
        ("a super:: from a file below it", tree({"grid/a.rs": "use super::OpError;\n"}), run, None),
        ("a super::super:: from a file below it", tree({"grid/a.rs": "use super::super::E;\n"}),
         run, past),
        ("a crate the manifest names", tree({"grid/a.rs": "use stampo_param::Graph;\n"}), run, foreign),
        ("a dev-dependency by its table", tree({"grid/a.rs": "fn f() { rayon::join(a, b); }\n"}),
         run, "the crate `rayon`"),
        ("an allowed crate", tree({"grid/a.rs": "use brodo::grid::Grid;\n"}), run, None),
        ("paths in a comment and a string",
         tree({"grid/a.rs": "// crate::error, stampo_param::X\nconst S: &str = \"super::super::x\";\n"}),
         run, None),
        ("a path out in the test module",
         tree({"grid/a.rs": "fn f() {}\n\n#[cfg(test)]\nmod tests {\n    use crate::error::E;\n}\n"}),
         run, None),
        ("a file outside the module",
         tree({"grid/mod.rs": "fn f() {}\n", "error.rs": "use crate::other::X;\nuse stampo_param::Y;\n"}),
         run, None),
        ("the sealed module missing", tree({"other/mod.rs": "fn f() {}\n"}), run,
         "the sealed module is missing"),
    ]


def source_cases() -> list:
    # Under the tree, since its findings name a path from the root.
    (ROOT / "target").mkdir(exist_ok=True)
    return known("source", source_list(), ROOT / "target")


MEMBER = """[package]
name = "{name}"
{version}

[lints]
workspace = true

[dependencies]
{dependencies}
"""
FUZZ_LOCK = ("# This file is automatically @generated by Cargo.\n"
             "# It is not intended for manual editing.\nversion = 4\n\n"
             "[[package]]\nname = \"{}\"\nversion = \"0.1.0\"\n")


def workspace_list() -> list:
    """`workspace.py` (CODING.md Rules 4, 11, 19, 20, L1; TESTING.md V3, V4, T6) on planted
    manifests: each check finding its fault and passing the form it allows."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import workspace  # noqa: E402

    def member(name="stampo", at=None, version="version.workspace = true",
               dependencies="stampo-param.workspace = true", lints=True, on=("stampo-param",)):
        text = MEMBER.format(name=name, version=version, dependencies=dependencies)
        if not lints:
            text = text.replace("[lints]\nworkspace = true\n", "")
        elif lints == "table":
            text += "\n[lints.rust]\nunsafe_code = \"allow\"\n"
        place = at or f"crates/{name}"
        package = lambda root: {"name": name, "manifest_path": str(root / place / "Cargo.toml"),
                                "dependencies": [{"name": d, "kind": None} for d in on]}
        return {f"{place}/Cargo.toml": text}, lambda root: workspace.check_package(package(root), root)

    releases = "## 5. Releases\n\n| Version | Date |\n| :-- | :-- |\n{}\n## 6. Next\n"
    release = lambda version, rows: {
        "Cargo.toml": f'[workspace.package]\nversion = "{version}"\n',
        "ROADMAP.md": releases.format("".join(f"| {r} | d |\n" for r in rows))}
    fuzz = ('[package]\nname = "f"\n\n[workspace]\n\n[[bin]]\nname = "x"\n\n'
            '[dependencies]\nstampo-param = { path = "../crates/stampo-param" }\n')
    fuzzer = lambda root: workspace.fuzzer(root, ["stampo-param"])
    tiny = '[package]\nname = "{}"\nversion = "0.1.0"\nedition = "2021"\n\n[workspace]\n'
    locks = lambda accepted: {
        "fuzz/Cargo.toml": tiny.format("f"), "fuzz/src/lib.rs": "",
        "fuzz/Cargo.lock": FUZZ_LOCK.format("f"),
        "fuzz/accepted/Cargo.toml": tiny.format("g"), "fuzz/accepted/src/lib.rs": "",
        "fuzz/accepted/Cargo.lock": accepted}
    held = lambda version: FUZZ_LOCK.format("f") + f'\n[[package]]\nname = "brodo"\nversion = "{version}"\n'
    versions = lambda version: {"Cargo.lock": held("1.1.0"), "fuzz/Cargo.lock": held(version),
                                "fuzz/accepted/Cargo.lock": FUZZ_LOCK.format("g")}
    members = [
        ("a member as allowed", member(), None),
        ("a member outside crates/", member(at="other/stampo"), "is outside crates/"),
        ("a member without [lints]", member(lints=False), "does not declare `[lints] workspace = true`"),
        ("a member with a [lints.*] table", member(lints="table"),
         "does not declare `[lints] workspace = true`"),
        ("a version of its own", member(version='version = "0.1.0"'),
         "does not declare `version.workspace = true`"),
        ("a dependency of its own", member(dependencies='serde = "1"'),
         "dependency serde is not inherited"),
        ("a dependency's table of its own", member(dependencies='\n[dependencies.serde]\nversion = "1"'),
         "dependency serde is not inherited"),
        ("a dependency's table inherited", member(dependencies="\n[dependencies.serde]\nworkspace = true"),
         None),
        ("a dependency up the layers", member(name="stampo-param", on=("stampo",)),
         "points up the layer order"),
        ("a dependency on tooling", member(on=("xtask",)), "nothing depends on tooling"),
        ("a crate not in the layers", member(name="stampo-new", on=()), "not in the layer order"),
    ]
    cases = [(label, files, run, expected) for label, (files, run), expected in members]
    cases += [
        ("rustflags in .cargo/config.toml", {".cargo/config.toml": '[build]\nrustflags = ["-A", "x"]\n'},
         workspace.cargo_config, "sets rustflags"),
        ("a .cargo/config.toml without rustflags", {".cargo/config.toml": "[build]\njobs = 2\n"},
         workspace.cargo_config, None),
        ("the version the release table ends with", release("0.5.0", ["0.4.0", "0.5.0"]),
         workspace.release_table, None),
        ("a version the release table does not end with", release("0.4.0", ["0.4.0", "0.5.0"]),
         workspace.release_table, "release table says 0.5.0"),
        ("0.0.0 with the release table empty", release("0.0.0", []), workspace.release_table, None),
        ("a version with the release table empty", release("0.1.0", []), workspace.release_table,
         "release table says 0.0.0"),
        ("the fuzzer as allowed", {"fuzz/Cargo.toml": fuzz}, fuzzer, None),
        ("no fuzzer", {}, fuzzer, "fuzz/Cargo.toml is missing"),
        ("a fuzzer without [workspace]", {"fuzz/Cargo.toml": fuzz.replace("[workspace]\n", "")},
         fuzzer, "no [workspace] table"),
        ("a fuzzer without a target", {"fuzz/Cargo.toml": fuzz.replace('[[bin]]\nname = "x"\n', "")},
         fuzzer, "declares no target"),
        ("a fuzzer not depending on the crate",
         {"fuzz/Cargo.toml": fuzz.replace("stampo-param = ", "other = ")}, fuzzer,
         "does not depend on it"),
        ("a fuzzer depending by a table",
         {"fuzz/Cargo.toml": fuzz.split("[dependencies]")[0]
          + '[dependencies.stampo-param]\npath = "../crates/stampo-param"\n'}, fuzzer, None),
        ("a workspace dependency's table", {"Cargo.toml": '[workspace.dependencies.serde]\nversion = "1"\n'},
         workspace.inline, "write each workspace dependency inline"),
        ("a workspace dependency inline", {"Cargo.toml": '[workspace.dependencies]\nserde = "1"\n'},
         workspace.inline, None),
        ("a workspace dependency at an exact version", {"Cargo.toml": '[workspace.dependencies]\nserde = "=1.0.0"\n'},
         workspace.exact_pins, "serde: a workspace dependency is asked by a range"),
        ("a workspace dependency's table at an exact version",
         {"Cargo.toml": '[workspace.dependencies]\nserde = { version = "=1", features = [] }\n'},
         workspace.exact_pins, "serde: a workspace dependency is asked by a range"),
        ("a workspace dependency by a range", {"Cargo.toml": '[workspace.dependencies]\nserde = "1"\n'},
         workspace.exact_pins, None),
        ("the fuzz lock files current", locks(FUZZ_LOCK.format("g")), workspace.fuzz_locks, None),
        ("a fuzz lock file not current", locks("version = 4\n"), workspace.fuzz_locks,
         "fuzz/accepted/Cargo.toml: its Cargo.lock is not current"),
        ("a fuzz lock at Cargo.lock's versions", versions("1.1.0"), workspace.fuzz_versions, None),
        ("a fuzz lock at another version", versions("1.0.0"), workspace.fuzz_versions,
         "brodo 1.0.0, where Cargo.lock holds 1.1.0"),
    ]
    two = release("0.2.0", ["0.1.0", "0.2.0"])
    cases += [
        ("every release tagged on its version", two, tagged([("0.1.0", "v0.1.0"), ("0.2.0", "v0.2.0")]), None),
        ("a release without its tag", two, tagged([("0.1.0", "v0.1.0"), ("0.2.0", None)]),
         "0.2.0 has no tag v0.2.0"),
        ("the last release untagged while changes wait", two,
         tagged([("0.1.0", "v0.1.0"), ("0.2.0", None)], pending=True), None),
        ("an earlier release untagged while changes wait", two,
         tagged([("0.1.0", None), ("0.2.0", "v0.2.0")], pending=True), "0.1.0 has no tag v0.1.0"),
        ("a tag on a commit stating another version", two,
         tagged([("0.1.0", "v0.1.0"), ("0.1.0", "v0.2.0")]), "tag v0.2.0 is on a commit whose Cargo.toml states 0.1.0"),
    ]
    return cases


def tagged(steps: list, pending: bool = False):
    """`workspace.py`'s tags (V4) on a planted tree made a repository: for each step, a
    commit whose Cargo.toml states its version, tagged as it says; then, if `pending`, a
    file left uncommitted."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import workspace  # noqa: E402

    def run(root: Path) -> list:
        git = lambda *args: subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *args],
                                           cwd=root, capture_output=True, text=True)
        git("init", "-q")
        for stated, tag in steps:
            (root / "Cargo.toml").write_text(f'[workspace.package]\nversion = "{stated}"\n')
            git("add", "-A")
            git("commit", "-q", "-m", stated)
            if tag:
                git("tag", tag)
        if pending:
            (root / "waiting").write_text("")
        return workspace.tags(root)
    return run


def tracked(root: Path, executable: tuple = ()) -> None:
    """Makes a planted tree a repository with every file added, `executable` marked so."""
    git = lambda *args: subprocess.run(["git", *args], cwd=root, capture_output=True, text=True)
    git("init", "-q")
    git("add", "-A")
    for path in executable:
        git("update-index", "--chmod=+x", path)


def documents_list() -> list:
    """`documents.py`'s checks but its sections' (AGENTS.md writing rules 1, 2 and 6, the ADR
    index, no CLAUDE.md) on planted trees."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import documents  # noqa: E402

    # Built at run time: written out, the Japanese and the dated past tense would be found in
    # this file, or a link in a document.
    japanese = chr(0x65E5) + chr(0x672C)
    every = lambda check: lambda root: check(sorted(p for p in root.rglob("*") if p.is_file()), root)
    present = {"AGENTS.md": "It is so.\n"}
    adr = lambda status="Accepted", rest="": f"# ADR\n\n- **Status**: {status}\n- **Date**: d\n{rest}"
    index = lambda *names: {"docs/adr/README.md": "".join(f"- [x]({n})\n" for n in names)}
    return [
        ("Japanese text", {"a.md": "Text " + japanese + ".\n"}, every(documents.language), "Japanese text"),
        ("English text", {"a.md": "Text.\n"}, every(documents.language), None),
        ("a dated past tense", {**present, "ARCHITECTURE.md": "It " + "was so on 2026-01-01.\n"},
         documents.tense, "dated past tense"),
        ("a dated past tense in a fence",
         {**present, "ARCHITECTURE.md": "```\nIt " + "was so on 2026-01-01.\n```\n"}, documents.tense, None),
        ("a link to nothing", {"a.md": "See [b](" + "b.md).\n"}, every(documents.links), "b.md does not exist"),
        ("a link to a file and a URL", {"a.md": "See [b](" + "b.md) and [c](" + "https://e.org).\n", "b.md": ""},
         every(documents.links), None),
        ("an ADR index as it should be", {**index("0001-a.md"), "docs/adr/0001-a.md": adr()},
         documents.adr_index, None),
        ("an ADR number missing", {**index("0001-a.md", "0003-c.md"), "docs/adr/0001-a.md": adr(),
                                   "docs/adr/0003-c.md": adr()}, documents.adr_index, "ADR-0002 is missing"),
        ("an ADR number used twice", {**index("0001-a.md", "0001-b.md"), "docs/adr/0001-a.md": adr(),
                                      "docs/adr/0001-b.md": adr()}, documents.adr_index,
         "ADR-0001 is used by more than one file"),
        ("an ADR not in the index", {**index(), "docs/adr/0001-a.md": adr()}, documents.adr_index,
         "0001-a.md is not in the index"),
        ("the index naming no ADR", {**index("0001-a.md", "0002-b.md"), "docs/adr/0001-a.md": adr()},
         documents.adr_index, "the index names 0002-b.md"),
        ("an ADR without a Status", {**index("0001-a.md"), "docs/adr/0001-a.md": "# ADR\n\n- **Date**: d\n"},
         documents.adr_index, "has no **Status**"),
        ("an amended ADR still Accepted",
         {**index("0001-a.md"), "docs/adr/0001-a.md": adr(rest="\n## Amendment 1\n")},
         documents.adr_index, "its Status is Accepted, not Amended"),
        ("an amended ADR marked so",
         {**index("0001-a.md"), "docs/adr/0001-a.md": adr("Amended", "\n## Amendment 1\n")},
         documents.adr_index, None),
        ("a CLAUDE.md", {"CLAUDE.md": ""}, documents.instruction_files, "would stop reading AGENTS.md"),
        ("no instruction file", {"AGENTS.md": ""}, documents.instruction_files, None),
        ("a script AUDITING does not name", {"AUDITING.md": "`scripts/audit/a.py`\n",
                                             "scripts/audit/a.py": "", "scripts/hooks/b": ""},
         documents.scripts, "scripts/hooks/b is not named"),
        ("every script named", {"AUDITING.md": "`a.py` and `b`\n", "scripts/audit/a.py": "",
                                "scripts/hooks/b": ""}, documents.scripts, None),
    ]


def png(*chunks: bytes) -> bytes:
    """A PNG's signature, then each chunk's kind and data, its CRC left as zeros."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import struct

    import paths  # noqa: E402
    out = paths.PNG_SIGNATURE
    for kind, data in chunks:
        out += struct.pack(">I", len(data)) + kind + data + bytes(4)
    return out


def paths_list() -> list:
    """`paths.py` (CODING.md Rule 14, L4) on planted trees: a relative path resolved against
    its file, inside the root and outside it; a PNG's text chunk; a script outside
    `scripts/`, by its suffix or its mode."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import paths  # noqa: E402

    relative = lambda root: paths.outside([root / "a" / "x.md"], root)
    image = lambda root: paths.png_text(root / "x.png", root)
    header = (b"IHDR", bytes(13))
    return [
        ("a relative path inside the root", {"a/x.md": "See " + UP + "b.md.\n"}, relative, None),
        ("a relative path outside the root", {"a/x.md": "See " + UP * 2 + "b.md.\n"}, relative,
         "leads outside the project"),
        ("a PNG with a text chunk", {"x.png": png(header, (b"tEXt", b"Author\0x"))}, image,
         "a tEXt chunk"),
        ("a PNG without text", {"x.png": png(header, (b"IEND", b""))}, image, None),
        ("a file named .png that is not one", {"x.png": b"GIF89a"}, image, "not a PNG"),
        ("a script in scripts/", {"scripts/audit/a.py": "", "tools/a.rs": ""}, scripts(), None),
        ("a Python script elsewhere", {"tools/a.py": ""}, scripts(), "tools/a.py: a script outside scripts/"),
        ("an executable elsewhere", {"tools/run": ""}, scripts(("tools/run",)),
         "tools/run: a script outside scripts/"),
        ("a spike's run.sh", {"spikes/s/run.sh": ""}, scripts(), None),
        ("a spike's run.sh executable", {"spikes/s/run.sh": ""}, scripts(("spikes/s/run.sh",)),
         "spikes/s/run.sh: a script outside scripts/"),
        ("a spike's other script", {"spikes/s/go.sh": ""}, scripts(), "spikes/s/go.sh: a script outside scripts/"),
        ("a run.sh deeper in a spike", {"spikes/s/a/run.sh": ""}, scripts(),
         "spikes/s/a/run.sh: a script outside scripts/"),
    ]


def scripts(executable: tuple = ()):
    """`paths.py`'s L4 check on a planted tree made a repository."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import paths  # noqa: E402

    def run(root: Path) -> list:
        tracked(root, executable)
        return paths.scripts_outside(root)
    return run


def provenance_list() -> list:
    """`provenance.py` (AGENTS.md S3) on planted trees: each file its one row, every cell
    filled."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import provenance  # noqa: E402

    table = "# Provenance\n\n## Files\n\n| File | Drew on | For |\n| :-- | :-- | :-- |\n{}\n## Other\n"
    row = "| `crates/x/src/{}` | {} | the crate |\n"
    tree = lambda *rows, files=("lib.rs",), text=None: {
        "PROVENANCE.md": text or table.format("".join(rows)),
        **{f"crates/x/src/{f}": "" for f in files}}
    good = row.format("lib.rs", "none")
    return [
        ("each file its row", tree(good), provenance.problems, None),
        ("a file without a row", tree(good, files=("lib.rs", "b.rs")), provenance.problems,
         "crates/x/src/b.rs has no row"),
        ("a row without a file", tree(good, row.format("b.rs", "none")), provenance.problems,
         "names crates/x/src/b.rs, which does not exist"),
        ("a blank cell", tree(row.format("lib.rs", " ")), provenance.problems, "leaves a cell blank"),
        ("two rows for a file", tree(good, good), provenance.problems, "has two rows"),
        ("no Files section", tree(text="# Provenance\n"), provenance.problems, "has no `## Files` section"),
    ]


def reports_list() -> list:
    """`reports.py` (PLANNING.md §6) on planted spikes: a report's decimal numbers, each
    printed or not, a version and a section not taken for one; the spikes exempted; a time
    and the `timed.py` load line after it, and the last `## run.sh` line before it, with
    `run.sh` beside the report (TESTING.md T13)."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import reports  # noqa: E402

    spike = lambda report, output=None: {"spikes/s/REPORT.md": report,
                                         **({} if output is None else {"spikes/s/OUTPUT.txt": output})}
    checked = lambda root: reports.problems(root, [])
    timed = lambda root: reports.times(root, [])
    quiet = "timed: load at the start 1.00 2.00 2.00, at the end 1.00 2.00 2.00\n"
    ran = lambda report, output: {**spike(report, output), "spikes/s/run.sh": "\n"}
    runs = lambda root: reports.runs(root, [])
    mark = "## run.sh 0123abc 2026-11-25\n"
    return [
        ("a figure printed", spike("It took 1.25 s.\n", "time 1.25s\n"), checked, None),
        ("a figure not printed", spike("It took 1.26 s.\n", "time 1.25s\n"), checked,
         "not printed in OUTPUT.txt: 1.26"),
        ("a version and a section", spike("brodo 0.7.0, as §5.1 says.\n", "\n"), checked, None),
        ("a report without its output", spike("It took 1.25 s.\n"), checked, "REPORT.md without OUTPUT.txt"),
        ("a report exempted", spike("It took 1.25 s.\n"), lambda root: reports.problems(root, ["s"]), None),
        ("an exemption naming no report", spike("x\n", "\n"), lambda root: reports.problems(root, ["t"]),
         "names t, which has no report"),
        ("a time timed on a quiet machine", spike("It took 1.25 s.\n", "time 1.25s\n" + quiet), timed, None),
        ("a time with no load line", spike("It took 1.25 s.\n", "time 1.25s\n"), timed,
         "1.25 (no timed.py load line after it)"),
        ("a time printed after the load line", spike("It took 1.25 s.\n", quiet + "time 1.25s\n"), timed,
         "1.25 (no timed.py load line after it)"),
        ("a time timed on a loaded machine",
         spike("It took 1.25 s.\n", "time 1.25s\n" + quiet.replace("1.00 2.00", "2.60 2.00")), timed,
         "1.25 (started at load 2.6 2.0)"),
        ("a decimal that is no time", spike("A ratio of 1.25.\n", "ratio 1.25\n"), timed, None),
        ("a spike's times exempted", spike("It took 1.25 s.\n", "time 1.25s\n"),
         lambda root: reports.times(root, ["s"]), None),
        ("a time after the run.sh line", ran("It took 1.25 s.\n", mark + "time 1.25s\n" + quiet), runs, None),
        ("a time before the run.sh line", ran("It took 1.25 s.\n", "time 1.25s\n" + quiet + mark), runs,
         "not printed after the last run.sh line: 1.25"),
        ("a time before the last of two run.sh lines",
         ran("It took 1.25 s.\n", mark + "time 1.25s\n" + quiet + mark), runs,
         "not printed after the last run.sh line: 1.25"),
        ("times without run.sh", spike("It took 1.25 s.\n", mark + "time 1.25s\n" + quiet), runs,
         "quotes times without run.sh"),
        ("run.sh printing no line", ran("It took 1.25 s.\n", "time 1.25s\n" + quiet), runs,
         "no `## run.sh <hash> <date>` line"),
        ("a run.sh line without its hash", ran("It took 1.25 s.\n", "## run.sh\ntime 1.25s\n" + quiet), runs,
         "no `## run.sh <hash> <date>` line"),
        ("a report quoting no time", spike("A ratio of 1.25.\n", "ratio 1.25\n"), runs, None),
        ("a spike's run exempted", spike("It took 1.25 s.\n", "time 1.25s\n"),
         lambda root: reports.runs(root, ["s"]), None),
        ("an exemption from the run naming no report", spike("x\n", "\n"),
         lambda root: reports.runs(root, ["t"]), "names t, which has no report"),
        ("a time timed before the run.sh line only",
         ran("It took 1.25 s.\n", "time 1.25s\n" + quiet + mark + "time 1.25s\n"), timed,
         "1.25 (no timed.py load line after it)"),
    ]


def fuzz_list() -> list:
    """`fuzz.py`'s judgement (TESTING.md T6) on runs given: a clean run passes; an exit
    other than 0, an artifact, no run named, an uncounted corpus and none accepted fail."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import fuzz  # noqa: E402

    done, counted = "#2 INITED\nDone 805981 runs in 11 second(s)\n", "t: 412 of 22018 accepted\n"
    judge = lambda status, output, found, count: lambda root: fuzz.judged("t", status, output, found, count)[0]
    return [
        ("a clean run", {}, judge(0, done, set(), counted), None),
        ("a run exiting 1", {}, judge(1, done, set(), counted), "libFuzzer exited 1"),
        ("a run writing an artifact", {}, judge(0, done, {"crash-1"}, counted), "a finding written"),
        ("a run naming no run", {}, judge(0, "error: no such command\n", set(), counted),
         "names no run"),
        ("a corpus not counted", {}, judge(0, done, set(), "accepted: no target t\n"), "were not counted"),
        ("another target's count", {}, judge(0, done, set(), "u: 3 of 9 accepted\n"), "were not counted"),
        ("none accepted", {}, judge(0, done, set(), "t: 0 of 9 accepted\n"), "none of its corpus"),
    ]


def boundary_list() -> list:
    """`boundary.py`'s judgement (TESTING.md T10) on runs given: a result passes, a
    run refused, failed or naming no result fails; a case past twice its accepted figure,
    stopped, or without a figure, fails; and its limits, at and past each."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import boundary  # noqa: E402

    report = ("        0.14 real         0.01 user         0.01 sys\n"
              "            21430272  maximum resident set size\n"
              "timed: load at the start 1.00 1.00 1.00, at the end 1.00 1.00 1.00\n")
    judge = lambda status, output: lambda root: boundary.judged("b1 5", status, output, report)[0]
    timed_at = lambda seconds, gigabytes: report.replace("0.14 real", f"{seconds} real").replace(
        "21430272", str(int(gigabytes * 1e9)))
    figured = lambda label, output, seconds, gigabytes: lambda root: boundary.judged(
        label, 0, output, timed_at(seconds, gigabytes))[0]
    halt = lambda seconds, resident: lambda root: [why] if (why := boundary.stopped(seconds, resident)) else []
    most, held = boundary.MOST_SECONDS, boundary.MOST_BYTES
    return [
        ("a result", {}, judge(0, "RESULT ok 26 leaves\n"), None),
        ("a refusal", {}, judge(0, "RESULT refused: 300 points\n"), None),
        ("a case stopped", {}, judge(0, "STOPPED past 60 s\n"), "stopped, its accepted time 0.46 s"),
        ("a case refused on load", {}, judge(2, ""), "exited 2"),
        ("xtask failing", {}, judge(1, "xtask: no case zz\n"), "exited 1"),
        ("no result named", {}, judge(0, "thread 'main' panicked\n"), "names no result"),
        ("within twice its figure", {}, figured("m4 10000", "RESULT ok\n", 14.8, 3.47), None),
        ("past twice its time", {}, figured("m4 10000", "RESULT ok\n", 14.9, 1.0), "past twice its accepted 7.44 s"),
        ("past twice by less than the slack", {}, figured("b1 5", "RESULT ok\n", 1.4, 0.02), None),
        ("past twice its memory", {}, figured("m4 10000", "RESULT ok\n", 1.0, 3.5), "past twice its accepted 1.74 GB"),
        ("stopped against a time", {}, figured("m4 10000", "STOPPED past 60 s\n", 60.1, 1.0), "stopped, its accepted time"),
        ("no figure", {}, figured("zz 1", "RESULT ok\n", 0.1, 0.01), "no accepted figure"),
        ("at the time", {}, halt(most, held), None),
        ("past the time", {}, halt(most + 0.1, 0), "past 60 s"),
        ("past the memory", {}, halt(1.0, held + 1), "past 4 GB"),
    ]


KNOWN = [("source", source_cases, source_list), ("fuzz", None, fuzz_list),
         ("boundary", None, boundary_list), ("workspace", None, workspace_list),
         ("documents", None, documents_list), ("paths", None, paths_list),
         ("provenance", None, provenance_list), ("reports", None, reports_list)]


def known_cases() -> list:
    """The hand-written checks on planted trees (ADR-0039 D5)."""
    return [f for check, run, cases in KNOWN for f in (run() if run else known(check, cases()))]


def main() -> int:
    with tempfile.TemporaryDirectory() as tmp:
        listing = Path(tmp) / "forbidden-sources"
        listing.write_text("# a comment\n" + LISTED + "\n")
        failures = guard_cases(listing) + antigravity_provenance_cases(listing) \
            + list_cases(listing, Path(tmp)) + scan_cases(Path(tmp))
    pushes = claude_guard_cases() + antigravity_claude_guard_cases() + commit_msg_cases() \
        + edit_all_cases() + break_once_cases() \
        + timed_cases() + passed_cases() + retrospective_cases() + sections_cases() + tests_cases() + tools_cases() + copy_gate_cases() \
        + known_cases()
    if failures or pushes:
        print("\n".join(f"  FAIL: provenance_guard: {f}" for f in failures))
        print("\n".join(f"  FAIL: {f}" for f in pushes))
        return 1
    total = len(local_cases()) + len(copyleft_cases()) + ANTIGRAVITY_PROVENANCE_CASES + LIST_CASES
    print(f"  PASS ({total} cases, {len(claude_guard_list()) + ANTIGRAVITY_CLAUDE_GUARD_CASES} for claude_guard, {COMMIT_MSG_CASES} for commit_msg_check, "
          f"{EDIT_ALL_CASES} for edit_all, {BREAK_ONCE_CASES} for break_once, {TIMED_CASES} for timed, {PASSED_CASES} for passed, "
          f"{RETROSPECTIVE_CASES} for retrospective, {SECTIONS_CASES} for documents' sections, {TESTS_CASES} for tests, {TOOLS_CASES} for tools, {COPY_GATE_CASES} for copy_gate, "
          + ", ".join(f"{len(cases())} for {check}" for check, _, cases in KNOWN) + ")")
    return 0


if __name__ == "__main__":
    sys.exit(main())
