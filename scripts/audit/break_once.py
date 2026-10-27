#!/usr/bin/env python3
"""Breaks the code once, runs the tests, and restores it (TESTING.md T3, ADR-0022).

A spec is a JSON list of breaks, each:

    {"label": "...", "file": "path from the root", "old": "exact text", "new": "its break",
     "expect": {"the test that must fail": "text its failure must show", ...},
     "command": ["cargo", "test", ...]}

`command` is optional; by default the whole workspace's tests run, none stopping the
others. For each break, in order:

1. `expect` must map each test to the text its failure shows where the check it guards
   fails, a part of the assertion's message, or the break is refused and nothing runs: a
   test that fails at an earlier step, an `unwrap` or another check, shows not its own.
2. `old` must occur in `file` exactly once, or the break is refused and nothing runs: a
   break that does not apply would report a pass that checked nothing.
3. The file's bytes are kept in memory with their SHA-256, `old` is replaced by `new`, and
   the command runs.
4. The file's bytes are written back, whatever happened, and their SHA-256 compared with
   the one kept; a difference stops everything.
5. The tests that failed are read from the output (`test <name> ... FAILED`, and a build
   that failed as `<build>`), and set against `expect`: every expected test must be among
   them, its failure (the output between `---- <name> stdout ----` and the next such line,
   or the whole output for `<build>`) holding its text. A failure not expected is
   reported, not refused.

A command with `-q` or `--quiet` is refused before it runs: cargo then prints no test's
name, and every break would read as passing. An output that names no test, run or failed,
and shows no failed build, is unreadable, and its break fails.

The exit code is 0 only if every break applied, every expected test failed where its text
says, and every file was restored.
"""

import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
DEFAULT = ["cargo", "test", "--workspace", "--no-fail-fast"]
FAILED = re.compile(r"^test (.+?) \.\.\. FAILED$", re.MULTILINE)
NAMED = re.compile(r"^test .+ \.\.\. (ok|FAILED|ignored)", re.MULTILINE)
QUIET = {"-q", "--quiet"}
BUILD = re.compile(r"^error\[E\d+\]|^error: could not compile", re.MULTILINE)
STDOUT = re.compile(r"^---- (.+?) stdout ----$", re.MULTILINE)


def failures(output: str) -> set[str]:
    found = set(FAILED.findall(output))
    if BUILD.search(output):
        found.add("<build>")
    return found


def reports(output: str) -> dict[str, list[str]]:
    """Each failed test's report: the output from its `---- <name> stdout ----` line to the
    next, one per test binary that failed it."""
    found: dict[str, list[str]] = {}
    marks = list(STDOUT.finditer(output))
    for mark, after in zip(marks, marks[1:] + [None]):
        end = after.start() if after else len(output)
        found.setdefault(mark.group(1), []).append(output[mark.end():end])
    return found


def where(report: str) -> str:
    """Where a report says its test failed: the panic's line and the one after it."""
    lines = report.strip().splitlines()
    for i, line in enumerate(lines):
        if " panicked at " in line:
            return " ".join(lines[i:i + 2])[:160]
    return (lines[0] if lines else "nothing")[:160]


def run(spec: dict) -> list[str]:
    """One break: the problems found, none if it went as expected."""
    expect = spec["expect"]
    if not isinstance(expect, dict) or not all(isinstance(t, str) and t for t in expect.values()):
        return ["`expect` does not map each test to the text its failure must show: "
                "nothing was run"]
    command = spec.get("command", DEFAULT)
    if QUIET & set(command):
        return ["the command is quiet, so names no test: refused, nothing was run"]
    path = ROOT / spec["file"]
    original = path.read_bytes()
    digest = hashlib.sha256(original).hexdigest()
    text = original.decode()
    count = text.count(spec["old"])
    if count != 1:
        return [f"`old` occurs {count} times in {spec['file']}, not once: nothing was run"]
    try:
        path.write_text(text.replace(spec["old"], spec["new"]))
        result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
    finally:
        path.write_bytes(original)
    if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
        print(f"  RESTORE FAILED: {spec['file']} differs from its original", file=sys.stderr)
        sys.exit(3)
    output = result.stdout + result.stderr
    if not NAMED.search(output) and not BUILD.search(output):
        return ["the output names no test and shows no failed build: unreadable"]
    failed = failures(output)
    found = reports(output)
    problems = []
    for test, shows in expect.items():
        if test not in failed:
            problems.append(f"expected to fail, but passed: {test}")
            continue
        texts = [output] if test == "<build>" else found.get(test, [])
        if not any(shows in t for t in texts):
            at = "; ".join(where(t) for t in texts) or "no report"
            problems.append(f"{test} failed, but not showing `{shows}`: {at}")
    extra = sorted(failed - set(expect))
    if extra:
        print(f"    also failed: {', '.join(extra)}")
    return problems


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: break_once.py SPEC.json", file=sys.stderr)
        return 2
    breaks = json.loads(Path(sys.argv[1]).read_text())
    bad = 0
    for spec in breaks:
        print(f"== {spec['label']} ({spec['file']})")
        problems = run(spec)
        for p in problems:
            print(f"  MISMATCH: {p}")
        if problems:
            bad += 1
        else:
            print(f"  ok: {', '.join(spec['expect'])} failed where expected; restored")
    print(f"{len(breaks) - bad} of {len(breaks)} breaks as expected")
    return 0 if bad == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
