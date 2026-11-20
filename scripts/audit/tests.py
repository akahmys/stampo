#!/usr/bin/env python3
"""The gate's tests (TESTING.md §4, ADR-0039 D3): every test binary of the workspace run
on its own, then the doctests as one, each judged on what the machine's load leaves alone.

    tests.py [--version]

The binaries are built first, unmeasured (`cargo test --no-run`), so that what is measured
is the tests', not rustc's. Each runs from its package's directory, as `cargo test` runs
it, and is judged on:

- its exit status: a test that fails fails the step, its `FAILED` lines printed;
- its CPU time, user and system, it and its children: past `CPU_LIMIT` it fails. CPU
  time rather than wall time, since a loaded machine stretches a run's wall time (twice,
  measured 2026-11-20) but not the work it does; it counts every thread, so the limit
  holds for this machine's ten cores;
- its largest resident memory: past `MEMORY_LIMIT` GB of 10^9 bytes it fails.

The tests ignored for needing OpenCASCADE's DRAWEXE run too, each binary of
`project.OPENCASCADE_TESTS` again with `--ignored` (ADR-0040): at the push stage when
`DRAWEXE` is on the PATH, a line saying so when it is not; at the version stage
(`--version`) always, with `OPENCASCADE_VERSION_TESTS` under `OPENCASCADE_CPU_LIMIT`, a
missing `DRAWEXE` failing the step. Nothing else ran them, and four failed unseen for three
weeks (the retrospective of 2026-11-21).

It prints the three runs of the most CPU and the load before and after the runs, so that a
figure the gate gives can be traced (the retrospective of 2026-11-20), then the number of
tests that passed. It fails, status 2, when the build or a run
does not happen, which must not pass (ADR-0003).
"""

import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

from project import OPENCASCADE_TESTS, OPENCASCADE_VERSION_TESTS

ROOT = Path(__file__).resolve().parent.parent.parent
# Seconds of CPU a test binary may take (TESTING.md §4): the slowest took 47.7 to 56.2 s
# (scroll, 2026-11-20), its runs varying by a third.
CPU_LIMIT = 80.0
MEMORY_LIMIT = 2.0
# Seconds of CPU a binary of `OPENCASCADE_VERSION_TESTS` may take at the version stage.
OPENCASCADE_CPU_LIMIT = 300.0
DRAWEXE = "DRAWEXE"
PASSED = re.compile(r"test result: ok\. (\d+) passed")
FAILED = re.compile(r"^test .* FAILED$|^error|panicked", re.MULTILINE)


class Run:
    """One binary's run: what it is, its exit status, CPU seconds, largest resident
    memory in bytes, its output, and the CPU seconds it may take."""

    def __init__(self, label: str, status: int, cpu: float, memory: int, output: str,
                 limit: float = CPU_LIMIT):
        self.label, self.status, self.cpu, self.memory, self.output, self.limit = \
            label, status, cpu, memory, output, limit


def judged(runs: list) -> tuple:
    """The failures among `runs`, and the number of tests that passed."""
    failures = []
    passed = 0
    for run in runs:
        passed += sum(int(n) for n in PASSED.findall(run.output))
        if run.status != 0:
            lines = FAILED.findall(run.output)[:20]
            failures.append(f"{run.label} failed" + "".join(f"\n    {x}" for x in lines))
        if run.cpu > run.limit:
            failures.append(f"{run.label} took {run.cpu:.1f} s of CPU, past {run.limit:.0f} s "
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
    """(label, executable, package directory, (package, target)) for each test binary,
    built; a package named by its directory, as `project.py` names crates."""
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
            package = Path(message["manifest_path"]).parent
            out.append((f"{target['name']} ({target['kind'][0]})", message["executable"],
                        str(package), (package.name, target["name"])))
    if not out:
        raise RuntimeError("cargo test --no-run named no test binary")
    return sorted(out)


def opencascade(built: list, version: bool, present: bool) -> tuple:
    """The binaries of `built` to run again with `--ignored`, each with its CPU limit, and
    what to say: at the push stage those of `OPENCASCADE_TESTS` if DRAWEXE is `present`,
    at the version stage those of `OPENCASCADE_VERSION_TESTS` too, under
    `OPENCASCADE_CPU_LIMIT`. A failure where the version stage finds no DRAWEXE, or a binary
    named that is not built, which must not pass unrun (ADR-0003)."""
    wanted = {key: CPU_LIMIT for key in OPENCASCADE_TESTS}
    if version:
        wanted.update({key: OPENCASCADE_CPU_LIMIT for key in OPENCASCADE_VERSION_TESTS})
    found = {b[3]: b for b in built}
    missing = sorted(set(wanted) - set(found))
    if missing:
        return [], f"FAIL: named in project.py but not built: {missing}"
    if not present:
        if version:
            return [], f"FAIL: {DRAWEXE} is not on the PATH, and the version stage runs the " \
                       f"{len(wanted)} binaries needing it"
        return [], f"{DRAWEXE} is not on the PATH: the tests of {len(wanted)} binaries " \
                   "needing it were not run"
    return [(found[key], limit) for key, limit in sorted(wanted.items())], \
        f"{len(wanted)} binaries' tests needing {DRAWEXE} run with --ignored"


def main() -> int:
    version = sys.argv[1:] == ["--version"]
    if sys.argv[1:] not in ([], ["--version"]):
        print("usage: tests.py [--version]")
        return 2
    try:
        built = binaries()
    except (RuntimeError, OSError, ValueError) as error:
        print(f"  FAIL: the tests were not built: {error}")
        return 2
    again, said = opencascade(built, version, shutil.which(DRAWEXE) is not None)
    print(f"  {said}")
    if said.startswith("FAIL"):
        return 2
    start = os.getloadavg()
    runs = []
    for label, executable, package, _ in built:
        env = {**os.environ, "CARGO_MANIFEST_DIR": package}
        runs.append(measured(label, [executable, "--quiet"], package, env))
    for (label, executable, package, _), limit in again:
        env = {**os.environ, "CARGO_MANIFEST_DIR": package}
        run = measured(f"{label} --ignored", [executable, "--quiet", "--ignored"], package, env)
        run.limit = limit
        runs.append(run)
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
