#!/usr/bin/env python3
"""Breaks the code once, runs the tests, and restores it (TESTING.md T3, ADR-0022).

A spec is a JSON list of breaks, each:

    {"label": "...", "file": "path from the root", "old": "exact text", "new": "its break",
     "expect": {"the test that must fail": "text its failure must show", ...},
     "command": ["cargo", "test", ...], "memory": 6}

`command` is optional; by default the whole workspace's tests run, none stopping the
others, as do those of a `cargo test` command given, `--no-fail-fast` added where it lacks
it. `memory` is optional, the most resident memory in GB the run may hold, 2 by
default. `fails_by_memory` is optional, `true` for a break that only the memory catches, as
the gate's 2 GB does (TESTING.md §4): its `expect` is then `{}`, and the run must hold more
than `memory` (ADR-0022, M2's retrospective). For each break, in order:

1. `expect` must map each test to the text its failure shows where the check it guards
   fails, a part of the assertion's message, or the break is refused and nothing runs: a
   test that fails at an earlier step, an `unwrap` or another check, shows not its own.
2. `old` must occur in `file` exactly once, or the break is refused and nothing runs: a
   break that does not apply would report a pass that checked nothing.
3. The file's bytes are kept in memory with their SHA-256, `old` is replaced by `new`, a
   `cargo test` command is built first with `--no-run`, unmeasured, so that the memory is
   the tests' and not rustc's (ADR-0004), and the command runs under `/usr/bin/time -l`,
   which gives its largest resident memory,
   printed with its time; a run holding more than `memory`, or whose memory is not read,
   fails its break, so that a run larger than foreseen is seen (`docs/templates/spike.md` item 5).
4. The file's bytes are written back, whatever happened, and their SHA-256 compared with
   the one kept; a difference stops everything.
5. The tests that failed are read from the output (`test <name> ... FAILED`, and a build
   that failed as `<build>`), and set against `expect`: every expected test must be among
   them, its failure (the output between `---- <name> stdout ----` and the next such line,
   or the whole output for `<build>`) holding its text. An assertion's `right:` line, the
   value the test expected, which it shows whatever the test got, is left out of a failure
   before its text is looked for: a test asserting with `assert_eq!` puts what it got on
   the left (ADR-0022). A `compile_fail` doctest's FAILED line ends ` - compile fail`, its
   report's heading not, and its report is read under the name without it (ADR-0022).
   An expected test the output never
   names, run or failed, is reported as such, a name misspelt or a test not run, rather
   than as passing. A failure not expected is reported, not refused.

A check that is not a Rust test, one of `scripts/audit/`'s run by its `command` (the
self-test, an audit script), is broken so too: its `expect` is `{"<output>": "text"}`
alone, its `command` is given and is not `cargo test`, and the break passes when the
command exits other than 0 with the text in its output, the restoring and the memory as
above (the retrospective after M4's acceptance: P2's and P5's breaks of the self-test ran by
hand on a copy).

A command with `-q` or `--quiet` is refused before it runs: cargo then prints no test's
name, and every break would read as passing. An output that names no test, run or failed,
and shows no failed build, is unreadable, and its break fails.

Before any break, each command the spec names runs once on the code unbroken, built first
and unmeasured: a break whose expected test fails there, or whose check that is not a Rust
test exits other than 0 there, fails, since its failure under the break shows nothing (the
retrospective of 2026-12-02: a test failing on the code as planned was reported as failing
where its break expected). A `fails_by_memory` break is not run so. Every spec's command is
run so before the first break, and where any expected test is never named there, a name
misspelt or without its module, each such is printed and no break runs (ADR-0041).

The exit code is 0 only if every break applied, every expected test failed where its text
says, and every file was restored; at 1, `redone.py` keeps that the breaks were not as
expected (ADR-0040).
"""

import hashlib
import json
import re
import subprocess
import sys
import time
from pathlib import Path

from common import ROOT
import redone

DEFAULT = ["cargo", "test", "--workspace", "--no-fail-fast"]
FAILED = re.compile(r"^test (.+?) \.\.\. FAILED$", re.MULTILINE)
NAMED = re.compile(r"^test (.+?) \.\.\. (?:ok|FAILED|ignored)", re.MULTILINE)
MEASURED = ["/usr/bin/time", "-l"]
RESIDENT = re.compile(r"^\s*(\d+)\s+maximum resident set size$", re.MULTILINE)
MEMORY = 2.0
QUIET = {"-q", "--quiet"}
BUILD = re.compile(r"^error\[E\d+\]|^error: could not compile", re.MULTILINE)
STDOUT = re.compile(r"^---- (.+?) stdout ----$", re.MULTILINE)
EXPECTED = re.compile(r"^\s*right: .*$", re.MULTILINE)
COMPILE_FAIL = " - compile fail"
OUTPUT = "<output>"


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
    """Where a report says its test failed and what it got: the panic's place and the three
    lines after it, an assertion's message and its `left:` value among them, so that a text
    to expect is read from one run (the retrospective of 2026-11-22: two breaks were run
    again, the panic's long first line having cut its message off)."""
    lines = report.strip().splitlines()
    for i, line in enumerate(lines):
        if " panicked at " in line:
            place = line.split(" panicked at ", 1)[1]
            return " / ".join([place, *(l.strip() for l in lines[i + 1:i + 4])])[:400]
    return (lines[0] if lines else "nothing")[:160]


def unstopped(command: list) -> list:
    """`command`, a `cargo test` given `--no-fail-fast` where it lacks it, so that a test
    binary failing first does not leave an expected test in a later one unrun (the
    retrospective after R1: a break's expected test was never run, a library's tests
    failing before it)."""
    if command[:2] == ["cargo", "test"] and "--no-fail-fast" not in command:
        return [*command[:2], "--no-fail-fast", *command[2:]]
    return command


def run(spec: dict) -> list[str]:
    """One break: the problems found, none if it went as expected."""
    expect = spec["expect"]
    by_memory = spec.get("fails_by_memory", False)
    if not isinstance(by_memory, bool):
        return ["`fails_by_memory` is not true or false: nothing was run"]
    if by_memory and expect != {}:
        return ["`fails_by_memory` takes an empty `expect`: nothing was run"]
    if not isinstance(expect, dict) or not all(isinstance(t, str) and t for t in expect.values()):
        return ["`expect` does not map each test to the text its failure must show: "
                "nothing was run"]
    command = unstopped(spec.get("command", DEFAULT))
    whole = OUTPUT in expect
    if whole and (len(expect) != 1 or by_memory or "command" not in spec
                  or command[:2] == ["cargo", "test"]):
        return [f"`{OUTPUT}` stands alone in `expect`, for a `command` given that is not "
                "`cargo test`: nothing was run"]
    memory = spec.get("memory", MEMORY)
    if isinstance(memory, bool) or not isinstance(memory, (int, float)) or not memory > 0:
        return ["`memory` is not a positive number of GB: nothing was run"]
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
        if command[:2] == ["cargo", "test"]:
            # Built first, unmeasured, so that the memory read is the tests', not rustc's
            # (ADR-0004); a build that fails fails again below, where it is read.
            subprocess.run([*command[:2], "--no-run", *command[2:]], cwd=ROOT,
                           capture_output=True, text=True)
        start = time.monotonic()
        result = subprocess.run(MEASURED + command, cwd=ROOT, capture_output=True, text=True)
        seconds = time.monotonic() - start
    finally:
        path.write_bytes(original)
    if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
        print(f"  RESTORE FAILED: {spec['file']} differs from its original", file=sys.stderr)
        sys.exit(3)
    output = result.stdout + result.stderr
    problems = []
    resident = RESIDENT.search(result.stderr)
    if resident is None:
        problems.append("its largest resident memory was not read")
    else:
        held = int(resident.group(1)) / 1e9
        print(f"    held {held:.2f} GB at most, in {seconds:.0f} s")
        if held > memory and not by_memory:
            problems.append(f"it held {held:.2f} GB, past its limit of {memory} GB")
        if held <= memory and by_memory:
            problems.append(f"it held {held:.2f} GB, within its limit of {memory} GB, which "
                            "it was to pass")
    if whole:
        if result.returncode == 0:
            problems.append("the command exited 0: the check passed the break")
        elif expect[OUTPUT] not in output:
            tail = (output.strip().splitlines() or ["nothing"])[-1][:160]
            problems.append(f"the command failed, but not showing `{expect[OUTPUT]}`: {tail}")
        return problems
    named = set(NAMED.findall(output))
    if not named and not BUILD.search(output):
        return problems + ["the output names no test and shows no failed build: unreadable"]
    failed = failures(output)
    found = reports(output)
    for test, shows in expect.items():
        if test != "<build>" and test not in named:
            problems.append(f"never named in the output, misspelt or not run: {test}")
            continue
        if test not in failed:
            problems.append(f"expected to fail, but passed: {test}")
            continue
        reported = found.get(test) or found.get(test.removesuffix(COMPILE_FAIL), [])
        texts = [output] if test == "<build>" else [EXPECTED.sub("", t) for t in reported]
        if not any(shows in t for t in texts):
            at = "; ".join(where(t) for t in texts) or "no report"
            problems.append(f"{test} failed, but not showing `{shows}`: {at}")
    extra = sorted(failed - set(expect))
    if extra:
        print(f"    also failed: {', '.join(extra)}")
    return problems


def unbroken(spec: dict, runs: dict) -> list[str]:
    """What `spec`'s command shows on the code unbroken: a problem for each expected test
    that fails there, or for a check that is not a Rust test exiting other than 0; `runs`
    keeps each command's output, so that each runs once."""
    if spec.get("fails_by_memory", False) or not isinstance(spec.get("expect"), dict):
        return []
    command = unstopped(spec.get("command", DEFAULT))
    key = tuple(command)
    if key not in runs:
        if command[:2] == ["cargo", "test"]:
            subprocess.run([*command[:2], "--no-run", *command[2:]], cwd=ROOT,
                           capture_output=True, text=True)
        result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
        runs[key] = (result.returncode, result.stdout + result.stderr)
    code, output = runs[key]
    if OUTPUT in spec["expect"]:
        return [] if code == 0 else [f"the command exits {code} unbroken: its failure under "
                                     "the break shows nothing"]
    failed = failures(output)
    return [f"{test} fails unbroken: its failure under the break shows nothing"
            for test in spec["expect"] if test in failed]


def misnamed(spec: dict, runs: dict) -> list[str]:
    """The expected tests `spec`'s command never names on the code unbroken; `runs` as
    `unbroken` keeps it. A spec refused on its own (`run`), a build expected to fail and a
    check that is not a Rust test name none."""
    command, expect = unstopped(spec.get("command", DEFAULT)), spec.get("expect")
    if (spec.get("fails_by_memory", False) or not isinstance(expect, dict) or OUTPUT in expect
            or QUIET & set(command)):
        return []
    unbroken(spec, runs)
    named = set(NAMED.findall(runs[tuple(command)][1]))
    return [test for test in expect if test != "<build>" and test not in named]


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: break_once.py SPEC.json", file=sys.stderr)
        return 2
    breaks = json.loads(Path(sys.argv[1]).read_text())
    bad, runs = 0, {}
    unnamed = [(spec["label"], test) for spec in breaks for test in misnamed(spec, runs)]
    if unnamed:
        for label, test in unnamed:
            print(f"  MISNAMED: {label}: its command never names {test}")
        print("no break was run")
        return 1
    for spec in breaks:
        print(f"== {spec['label']} ({spec['file']})")
        problems = unbroken(spec, runs) or run(spec)
        for p in problems:
            print(f"  MISMATCH: {p}")
        if problems:
            bad += 1
        elif spec.get("fails_by_memory"):
            print(f"  ok: held more than {spec.get('memory', MEMORY)} GB, as expected; restored")
        else:
            print(f"  ok: {', '.join(spec['expect'])} failed where expected; restored")
    print(f"{len(breaks) - bad} of {len(breaks)} breaks as expected")
    return 0 if bad == 0 else 1


if __name__ == "__main__":
    status = main()
    if status == 1:
        redone.add(ROOT, f"breaks not as expected ({Path(sys.argv[1]).name})")
    sys.exit(status)
