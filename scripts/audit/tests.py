#!/usr/bin/env python3
"""The gate's tests (TESTING.md §4, ADR-0039 D3): every test binary of the workspace run
on its own, then the doctests as one, each judged on what the machine's load leaves alone.

    tests.py

The binaries are built first, unmeasured (`cargo test --no-run`), so that what is measured
is the tests', not rustc's. Each runs from its package's directory, as `cargo test` runs
it, and is judged on:

- its exit status: a test that fails fails the step, its `FAILED` lines printed;
- its CPU time, user and system, it and its children: past `CPU_LIMIT` it fails. CPU
  time rather than wall time, since a loaded machine stretches a run's wall time (twice,
  measured 2026-11-20) but not the work it does; it counts every thread, so the limit
  holds for this machine's ten cores;
- its largest resident memory: past `MEMORY_LIMIT` GB of 10^9 bytes it fails.

It prints the three runs of the most CPU and the load before and after the runs, so that a
figure the gate gives can be traced (the retrospective of 2026-11-20), then the number of
tests that passed. It fails, status 2, when the build or a run
does not happen, which must not pass (ADR-0003).
"""

import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
# Seconds of CPU a test binary may take (TESTING.md §4): the slowest took 47.7 to 56.2 s
# (scroll, 2026-11-20), its runs varying by a third.
CPU_LIMIT = 80.0
MEMORY_LIMIT = 2.0
PASSED = re.compile(r"test result: ok\. (\d+) passed")
FAILED = re.compile(r"^test .* FAILED$|^error|panicked", re.MULTILINE)


class Run:
    """One binary's run: what it is, its exit status, CPU seconds, largest resident
    memory in bytes, and its output."""

    def __init__(self, label: str, status: int, cpu: float, memory: int, output: str):
        self.label, self.status, self.cpu, self.memory, self.output = \
            label, status, cpu, memory, output


def judged(runs: list) -> tuple:
    """The failures among `runs`, and the number of tests that passed."""
    failures = []
    passed = 0
    for run in runs:
        passed += sum(int(n) for n in PASSED.findall(run.output))
        if run.status != 0:
            lines = FAILED.findall(run.output)[:20]
            failures.append(f"{run.label} failed" + "".join(f"\n    {x}" for x in lines))
        if run.cpu > CPU_LIMIT:
            failures.append(f"{run.label} took {run.cpu:.1f} s of CPU, past {CPU_LIMIT:.0f} s "
                            f"(TESTING.md §4)")
        if run.memory / 1e9 > MEMORY_LIMIT:
            failures.append(f"{run.label} held {run.memory / 1e9:.2f} GB, past "
                            f"{MEMORY_LIMIT:.0f} GB (TESTING.md §4)")
    return failures, passed


def summary(runs: list, start: tuple, end: tuple) -> str:
    """The three runs of the most CPU, most first, and the loads at the start and end."""
    slowest = sorted(runs, key=lambda r: -r.cpu)[:3]
    loads = lambda values: " ".join(f"{x:.2f}" for x in values)
    return (f"the most CPU: {', '.join(f'{r.label} {r.cpu:.1f} s' for r in slowest)}; "
            f"load at the start {loads(start)}, at the end {loads(end)}")


def resident(usage) -> int:
    """`ru_maxrss` in bytes: macOS gives bytes, Linux kibibytes."""
    return usage.ru_maxrss if sys.platform == "darwin" else usage.ru_maxrss * 1024


def measured(label: str, argv: list, cwd: str, env: dict) -> Run:
    with open(os.devnull, "rb") as nothing:
        proc = subprocess.Popen(argv, cwd=cwd, env=env, stdin=nothing, stdout=subprocess.PIPE,
                                stderr=subprocess.STDOUT)
    output = proc.stdout.read().decode(errors="replace")
    _, status, usage = os.wait4(proc.pid, 0)
    return Run(label, os.waitstatus_to_exitcode(status), usage.ru_utime + usage.ru_stime,
               resident(usage), output)


def binaries() -> list:
    """(label, executable, package directory) for each test binary, built."""
    build = subprocess.run(["cargo", "test", "--workspace", "--no-run", "--quiet",
                            "--message-format=json"], cwd=ROOT, capture_output=True, text=True)
    if build.returncode != 0:
        raise RuntimeError("cargo test --no-run failed:\n" + build.stderr[-2000:])
    out = []
    for line in build.stdout.splitlines():
        message = json.loads(line)
        if message.get("reason") == "compiler-artifact" and message.get("executable") \
                and message["profile"]["test"]:
            target = message["target"]
            out.append((f"{target['name']} ({target['kind'][0]})", message["executable"],
                        str(Path(message["manifest_path"]).parent)))
    if not out:
        raise RuntimeError("cargo test --no-run named no test binary")
    return sorted(out)


def main() -> int:
    try:
        built = binaries()
    except (RuntimeError, OSError, ValueError) as error:
        print(f"  FAIL: the tests were not built: {error}")
        return 2
    start = os.getloadavg()
    runs = []
    for label, executable, package in built:
        env = {**os.environ, "CARGO_MANIFEST_DIR": package}
        runs.append(measured(label, [executable, "--quiet"], package, env))
    runs.append(measured("doctests", ["cargo", "test", "--workspace", "--doc", "--quiet"],
                         str(ROOT), dict(os.environ)))
    end = os.getloadavg()
    failures, passed = judged(runs)
    heaviest = max(runs, key=lambda r: r.memory)
    print("  " + summary(runs, start, end))
    if failures:
        print("\n".join(f"  FAIL: {f}" for f in failures))
        return 1
    print(f"  PASS ({passed} tests in {len(runs)} runs; the most memory "
          f"{heaviest.memory / 1e9:.2f} GB, {heaviest.label})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
