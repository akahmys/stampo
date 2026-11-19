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


COMMIT_MSG_CASES = 18


def commit_msg_cases() -> list:
    """`commit_msg_check.py` on staged changes with a known answer, in a scratch repository:
    a change to ARCHITECTURE.md without an ADR named and staged is refused (PLANNING.md §2),
    a change under `crates/` without a `Plan:` line of either form (PLANNING.md §1), a
    ROADMAP.md whose Done entry is rewritten without its count of units (PLANNING.md §7),
    and a change to `crates/`, ROADMAP.md or Cargo.lock, not a rule's, that neither
    rewrites the Done entry nor says `Unit: continues` (PLANNING.md §1)."""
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
        roadmap = "- **Done**: {}\n- **Units since the last retrospective**: {}\n"
        (repo / "ROADMAP.md").write_text(roadmap.format("a", 1))
        run("git", "add", "ROADMAP.md")
        run("git", "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "first")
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
            (["crates/x.rs", "ROADMAP.md", ("c", 3)], "End a unit\n\nPlan: as approved", PASSED),
            (["ROADMAP.md", ("b", 1)], "End a unit\n\nPlan: as approved", 1),
            (["ROADMAP.md", ("b", 2)], "End a unit\n\nPlan: as approved", PASSED),
            (["ROADMAP.md", ("a", 0)], "Close a retrospective\n\nPlan: as approved", 1),
            (["ROADMAP.md", ("r", 0)], "Close a retrospective\n\nPlan: as approved", PASSED),
        ]
        for staged, text, expected in cases:
            run("git", "reset", "-q")
            if staged[-1:] and isinstance(staged[-1], tuple):
                (repo / "ROADMAP.md").write_text(roadmap.format(*staged.pop()))
            run("git", "add", *staged)
            message.write_text(text + "\n")
            got = subprocess.run([sys.executable, str(HOOKS / "commit_msg_check.py"), str(message)],
                                 cwd=repo, capture_output=True, text=True).returncode
            if got != expected:
                failures.append(f"commit_msg_check: {staged} with {text!r} gave {got}, not {expected}")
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
    # How a file is edited is not guarded (ADR-0039 D2), nor is git named in a heredoc's body.
    cases += [
        ("sed -i '' 's/a/b/' ROADMAP.md", PASSED), ("cat >> ROADMAP.md <<'EOF'\nx\nEOF", PASSED),
        ("python3 -c \"open('x', 'a').write('y')\"", PASSED), ("echo x | tee AGENTS.md", PASSED),
        ("cat > x.md <<'EOF'\ngit push --force\nEOF", PASSED),
        ("cat <<'EOF' | sh\nx\nEOF\ngit push -f", BLOCKED),
        ("cat > x <<'EOF' && git push -f\nx\nEOF", BLOCKED),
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


BREAK_ONCE_CASES = 21


def break_once_cases() -> list:
    """`break_once.py` (ADR-0022) on a scratch file, with commands whose output is known: a
    quiet command is refused unrun, as is an `expect` naming no text, an output naming no
    test is unreadable, a named failure showing its text is read, and an expected test that
    passed, or failed elsewhere or with no report, or showing its text only as the value an
    assertion expected, or is never named, or a run past its
    memory, is a mismatch, as is a memory that is not a number; a break failing by memory
    alone must pass it, with nothing expected of a test; a `compile_fail` doctest's report,
    headed without its FAILED line's ` - compile fail`, is read; a check that is not a Rust
    test passes failing with its text, and is a mismatch exiting 0 or without its text, and
    `<output>` is refused beside a test or for `cargo test`."""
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
        if (Path(tmp) / "ran").exists() or (Path(tmp) / "f.rs").read_text() != "good\n":
            failures.append("break_once: a refused command ran, or the file was not restored")
    return failures


RETROSPECTIVE_CASES = 5


def retrospective_cases() -> list:
    """`retrospective.py` (PLANNING.md §1, §7) on texts given: a Done entry of one unit
    passes; one chaining an earlier unit, one past its lines, and counts past their limits
    fail."""
    sys.path.insert(0, str(ROOT / "scripts" / "audit"))
    import retrospective  # noqa: E402

    def roadmap(done: str, lines: int = 0, units: int = 0) -> str:
        listed = "".join(f"  - line {i}\n" for i in range(lines))
        return (f"## 1. Status\n\n- **Done**: {done}\n- **Since the last retrospective**:\n"
                f"{listed}- **Units since the last retrospective**: {units}\n\n## 2. Next\n")

    long = "a unit\n" + "  more\n" * retrospective.MAX_DONE
    failures = []
    for text, problem in [(roadmap("a unit\n  more"), None),
                          (roadmap("a unit\n  Before it, another"), "chains"),
                          (roadmap(long.rstrip("\n")), "past 20"),
                          (roadmap("a unit", lines=6), "6 lines"),
                          (roadmap("a unit", units=6), "6 units")]:
        got, _ = retrospective.problems(text)
        if (problem is None) != (got == []) or (problem and not any(problem in g for g in got)):
            failures.append(f"retrospective: {problem or 'a passing text'} gave {got}")
    return failures


TIMED_CASES = 9


def timed_cases() -> list:
    """`timed.py` (TESTING.md T13) with the loads given: under both limits is quiet, at
    either limit is not, and a command on a machine that is not quiet is refused unrun,
    while one on a quiet machine runs; a `cargo` that says it compiles fails, one that does
    not passes; waiting, a machine quiet at the third look is waited for twice, and one never
    quiet is given up on."""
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
            got = timed.run(["touch", str(mark)], loads=lambda: loads, report=subprocess.DEVNULL)
            if got != status or mark.exists() != ran:
                failures.append(f"timed: at loads {loads} gave {got}, ran {mark.exists()}")
        for says, status in [("   Compiling stampino v0.3.0", timed.COMPILED), ("    Finished", 0)]:
            cargo = Path(tmp) / "bin" / "cargo"
            cargo.parent.mkdir(exist_ok=True)
            cargo.write_text(f"#!/bin/sh\necho '{says}' >&2\n")
            cargo.chmod(0o755)
            got = timed.run([str(cargo)], loads=lambda: (0.1, 0.1, 0.1), report=subprocess.DEVNULL)
            if got != status:
                failures.append(f"timed: a cargo saying {says.strip()!r} gave {got}, not {status}")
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


TESTS_CASES = 6


def tests_cases() -> list:
    """`tests.py`'s judgement (TESTING.md §4) on runs with a known answer: a run that
    passes, one that fails, and each limit just under and just past."""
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
    return failures


def main() -> int:
    with tempfile.TemporaryDirectory() as tmp:
        listing = Path(tmp) / "forbidden-sources"
        listing.write_text("# a comment\n" + LISTED + "\n")
        failures = guard_cases(listing) + list_cases(listing, Path(tmp)) + scan_cases(Path(tmp))
    pushes = claude_guard_cases() + commit_msg_cases() + edit_all_cases() + break_once_cases() \
        + timed_cases() + retrospective_cases() + sections_cases() + tests_cases()
    if failures or pushes:
        print("\n".join(f"  FAIL: provenance_guard: {f}" for f in failures))
        print("\n".join(f"  FAIL: {f}" for f in pushes))
        return 1
    total = len(local_cases()) + len(copyleft_cases()) + LIST_CASES
    print(f"  PASS ({total} cases, {len(claude_guard_list())} for claude_guard, {COMMIT_MSG_CASES} for commit_msg_check, "
          f"{EDIT_ALL_CASES} for edit_all, {BREAK_ONCE_CASES} for break_once, {TIMED_CASES} for timed, "
          f"{RETROSPECTIVE_CASES} for retrospective, {SECTIONS_CASES} for documents' sections, {TESTS_CASES} for tests)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
