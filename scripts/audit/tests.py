#!/usr/bin/env python3
"""The gate's tests (TESTING.md §4, ADR-0039 D3): every test binary of the workspace run
on its own, then the doctests as one, each judged on what the machine's load leaves alone.

    tests.py [--version]
    tests.py --update    rewrites each package's `test-list.txt`

Every test is in its package's `test-list.txt` (TESTING.md T2), one line each,
`<kind> <target> <test>`, by each binary's `--list`, ignored ones included, and its
doctests by `cargo test --doc -- --list` as `doc <crate> <file> - <item> #<k>`, the k-th of
that item's, without the line rustdoc names, so that an edit above one does not rename it;
the step fails when the lists and the tests differ, either way. A test renamed, swapped or
left out by `cfg`, and a doctest removed, had passed `commit_msg_check.py`'s count of
`#[test]` lines (the retrospective of 2026-11-21); a line removed from a list now needs an
ADR there. The listing is taken from brodo's `scripts/audit/tests.py` (MIT OR Apache-2.0,
PROVENANCE.md).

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
(`--version`) always, with `OPENCASCADE_VERSION_TESTS` under `VERSION_CPU_LIMIT`, a
missing `DRAWEXE` failing the step. Nothing else ran them, and four failed unseen for three
weeks (the retrospective of 2026-11-21).

The binaries of `project.VERSION_TESTS`, needing nothing the repository lacks but past
`CPU_LIMIT`, are left unrun at the push stage, a line naming them, and run at the version
stage under `VERSION_CPU_LIMIT` (ADR-0040).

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

from project import OPENCASCADE_TESTS, OPENCASCADE_VERSION_TESTS, VERSION_TESTS

ROOT = Path(__file__).resolve().parent.parent.parent
# Seconds of CPU a test binary may take (TESTING.md §4): the slowest took 47.7 to 56.2 s
# (scroll, 2026-11-20), its runs varying by a third.
CPU_LIMIT = 80.0
MEMORY_LIMIT = 2.0
# Seconds of CPU a binary of `OPENCASCADE_VERSION_TESTS` or `VERSION_TESTS` may take at the
# version stage.
VERSION_CPU_LIMIT = 300.0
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
    `VERSION_CPU_LIMIT`. A failure where the version stage finds no DRAWEXE, or a binary
    named that is not built, which must not pass unrun (ADR-0003)."""
    wanted = {key: CPU_LIMIT for key in OPENCASCADE_TESTS}
    if version:
        wanted.update({key: VERSION_CPU_LIMIT for key in OPENCASCADE_VERSION_TESTS})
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


def version_only(built: list, version: bool) -> tuple:
    """The limit each binary of `built` runs under, those of `VERSION_TESTS` under
    `VERSION_CPU_LIMIT` at the version stage and left out at the push stage, and what to
    say. A failure for a binary named that is not built, which must not pass unrun
    (ADR-0003)."""
    keys = {b[3] for b in built}
    missing = sorted(set(VERSION_TESTS) - keys)
    if missing:
        return [], f"FAIL: named in project.py but not built: {missing}"
    named = [b[0] for b in built if b[3] in VERSION_TESTS]
    if version:
        return [(b, VERSION_CPU_LIMIT if b[3] in VERSION_TESTS else CPU_LIMIT) for b in built], \
            f"{len(named)} binaries of the version stage alone run: {', '.join(named)}"
    return [(b, CPU_LIMIT) for b in built if b[3] not in VERSION_TESTS], \
        f"{len(named)} binaries of the version stage alone not run: {', '.join(named)}"


LIST = "test-list.txt"


def doctests(package: Path) -> list:
    """A package's doctests, each by its file, its item and its place among the item's."""
    listed = subprocess.run(["cargo", "test", "-p", package.name, "--doc", "--", "--list",
                             "--format", "terse"], cwd=ROOT, capture_output=True, text=True)
    if listed.returncode != 0:
        raise RuntimeError(f"the doctests of {package.name} were not listed")
    out, seen = [], {}
    for line in listed.stdout.splitlines():
        if not line.endswith(": test"):
            continue
        name = re.sub(r" \(line \d+\)", "", line[: -len(": test")])
        seen[name] = seen.get(name, 0) + 1
        out.append(f"doc {package.name} {name} #{seen[name]}")
    return out


def listed(built: list) -> dict:
    """Each package's tests, by its directory, as its `test-list.txt` lines, sorted."""
    lists = {p.parent: [] for p in ROOT.glob(f"*/*/{LIST}")}
    lists.update({p.parent: [] for p in ROOT.glob(f"*/{LIST}")})
    for label, executable, package, (_, target) in built:
        kind = label.rsplit("(", 1)[-1].rstrip(")")
        run = subprocess.run([executable, "--list", "--format", "terse"], cwd=package,
                             capture_output=True, text=True)
        if run.returncode != 0:
            raise RuntimeError(f"{label} did not list its tests")
        names = [l[: -len(": test")] for l in run.stdout.splitlines() if l.endswith(": test")]
        lists.setdefault(Path(package), []).extend(f"{kind} {target} {n}" for n in names)
    for package in list(lists):
        if (package / "src" / "lib.rs").exists():
            lists[package].extend(doctests(package))
    return {p: sorted(lines) for p, lines in lists.items()}


def compared(actual: dict, recorded: dict) -> list:
    """Where the tests, by package, and the lists recorded differ, either way."""
    out = []
    for package in sorted(set(actual) | set(recorded)):
        found, kept = set(actual.get(package, [])), set(recorded.get(package, []))
        out += [f"{package}/{LIST}: not listed: {l}" for l in sorted(found - kept)]
        out += [f"{package}/{LIST}: listed, not found: {l}" for l in sorted(kept - found)]
    return out


def main() -> int:
    version = sys.argv[1:] == ["--version"]
    if sys.argv[1:] not in ([], ["--version"], ["--update"]):
        print("usage: tests.py [--version | --update]")
        return 2
    try:
        built = binaries()
        lists = listed(built)
    except (RuntimeError, OSError, ValueError) as error:
        print(f"  FAIL: the tests were not built or listed: {error}")
        return 2
    if sys.argv[1:] == ["--update"]:
        for package, lines in lists.items():
            (package / LIST).write_text("".join(f"{l}\n" for l in lines))
        return 0
    recorded = {p: (p / LIST).read_text().splitlines() if (p / LIST).exists() else []
                for p in lists}
    differ = compared({p.relative_to(ROOT): l for p, l in lists.items()},
                      {p.relative_to(ROOT): l for p, l in recorded.items()})
    if differ:
        print("\n".join(f"  FAIL: {d}" for d in differ[:40]))
        print("  run 'python3 scripts/audit/tests.py --update'; a test removed needs an ADR (T2)")
        return 1
    print(f"  {sum(len(l) for l in lists.values())} tests listed, as in each {LIST}")
    once, said_once = version_only(built, version)
    print(f"  {said_once}")
    again, said = opencascade(built, version, shutil.which(DRAWEXE) is not None)
    print(f"  {said}")
    if said_once.startswith("FAIL") or said.startswith("FAIL"):
        return 2
    start = os.getloadavg()
    runs = []
    for (label, executable, package, _), limit in once:
        env = {**os.environ, "CARGO_MANIFEST_DIR": package}
        run = measured(label, [executable, "--quiet"], package, env)
        run.limit = limit
        runs.append(run)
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
