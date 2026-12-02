#!/usr/bin/env python3
"""The input boundary's probe (TESTING.md T10, ADR-0024), run by the gate's version stage.

    boundary.py                      every case of `SUITE`
    boundary.py CASE SIZE [h] ...    the cases given, each three words or two

Each case is `xtask boundary CASE SIZE [h]`, built first, unmeasured, in the dev profile
the tests use. It waits for a quiet machine by `timed.py`'s wait and runs through
`timed.py`, which gives its time and largest resident memory and the loads at its start
and end (TESTING.md T13); it is stopped past `MOST_SECONDS` or `MOST_BYTES`, as the
reviews stopped theirs. Its line is printed; what the times mean is the review's to judge,
and no time fails the probe. A case fails it when it does not run: the machine never
quiet, `xtask` failing, or its output naming no result.

    boundary.py --one BINARY CASE SIZE [h]   one case under the limits, as `timed.py` runs it
"""

import contextlib
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from common import ROOT
import timed

MOST_SECONDS = 60
MOST_BYTES = 4 * 10**9
# The cases run at a version, sizes from M4's, M4a's, M4b's and M9's reviews (ADR-0024,
# ADR-0043); `w1` at 64 points, its 256 near `MOST_SECONDS` until its search is narrowed.
SUITE = [
    ("b1", "5"), ("b2", "1000"), ("b2", "1000", "h"), ("b3", "30"),
    ("s1", "2"), ("s1", "2", "h"), ("s2", "16"), ("s2", "16", "h"), ("s3", "10000"),
    ("r1", "10000"), ("t1", "256"), ("t2", "256"),
    ("n1", "100000"), ("n2", "1000"), ("n3", "10000"),
    ("c1", "500"), ("c2", "8"), ("c2", "1000"),
    ("w1", "64"), ("w2", "100000"), ("l1", "100000"), ("l2", "100000"),
]
REAL = re.compile(r"([\d.]+) real")
RESIDENT = re.compile(r"(\d+)\s+maximum resident set size")
STOPPED = "STOPPED"


def stopped(seconds: float, resident: int):
    """Why a case `seconds` in, holding `resident` bytes, is stopped, or None."""
    if seconds > MOST_SECONDS:
        return f"past {MOST_SECONDS} s"
    if resident > MOST_BYTES:
        return f"past {MOST_BYTES / 1e9:.0f} GB"
    return None


def one(argv: list) -> int:
    """Runs one case, polling its resident memory, stopped past the limits."""
    start = time.monotonic()
    process = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    why = None
    while process.poll() is None:
        ps = subprocess.run(["ps", "-o", "rss=", "-p", str(process.pid)], capture_output=True, text=True)
        why = stopped(time.monotonic() - start, int(ps.stdout.strip() or 0) * 1024)
        if why:
            process.kill()
            break
        time.sleep(0.1)
    output = process.communicate()[0]
    print(f"{STOPPED} {why}" if why else output.strip())
    return 0 if why else process.returncode


def judged(label: str, status: int, output: str, report: str) -> tuple:
    """The problems of one case, and its line: `timed.py`'s exit status, the case's output,
    and `/usr/bin/time`'s report with the loads."""
    result = next((l for l in output.splitlines() if l.startswith(("RESULT", STOPPED))), None)
    real, resident = REAL.search(report), RESIDENT.search(report)
    loads = next((l for l in report.splitlines() if l.startswith("timed: load")), "")
    problems = []
    if status != 0:
        problems.append(f"{label}: exited {status}: {output.strip()[-200:] or report.strip()[-200:]}")
    elif result is None:
        problems.append(f"{label}: its output names no result: {output.strip()[-200:]}")
    held = f"{int(resident.group(1)) / 1e9:.2f} GB" if resident else "memory not read"
    line = (f"{label}: {result or 'no result'}; {real.group(1) + ' s' if real else 'time not read'}, "
            f"{held}; {loads.removeprefix('timed: ')}")
    return problems, line


def main() -> int:
    if sys.argv[1:2] == ["--one"]:
        return one(sys.argv[2:])
    words = sys.argv[1:]
    cases = SUITE if not words else [tuple(c.split()) for c in " ".join(words).split(",")]
    build = subprocess.run(["cargo", "build", "--quiet", "-p", "xtask"], cwd=ROOT,
                           capture_output=True, text=True)
    binary = ROOT / "target" / "debug" / "xtask"
    if build.returncode != 0 or not binary.is_file():
        print(f"  FAIL: xtask was not built: {build.stderr[-500:]}")
        return 1
    problems = []
    for case in cases:
        label = " ".join(case)
        if not timed.wait():
            problems.append(f"{label}: the machine was never quiet, so it did not run")
            continue
        status, output, text = timing(binary, case)
        found, line = judged(label, status, output, text)
        print(f"  {line}", flush=True)
        problems += found
    if problems:
        print("\n".join(f"  FAIL: {p}" for p in problems))
        return 1
    print(f"  PASS ({len(cases)} cases, none failing to run)")
    return 0


def timing(binary: Path, case: tuple) -> tuple:
    """`timed.py`'s run of one case: its status, the case's output, and `/usr/bin/time`'s
    report followed by `timed.py`'s line of loads."""
    with tempfile.TemporaryFile("w+") as out, tempfile.TemporaryFile("w+") as report:
        sys.stdout.flush()
        saved = os.dup(1)
        os.dup2(out.fileno(), 1)
        try:
            with contextlib.redirect_stderr(report):
                status = timed.run([sys.executable, __file__, "--one", str(binary), "boundary",
                                    *case], report=report)
        finally:
            os.dup2(saved, 1)
            os.close(saved)
        out.seek(0)
        report.seek(0)
        return status, out.read(), report.read()


if __name__ == "__main__":
    sys.exit(main())
