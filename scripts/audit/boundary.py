#!/usr/bin/env python3
"""The input boundary's probe (TESTING.md T10, ADR-0024), run by the gate's version stage.

    boundary.py                      every case of `SUITE`
    boundary.py CASE SIZE [h] ...    the cases given, each three words or two

Each case is `xtask boundary CASE SIZE [h]`, built first, unmeasured, in the dev profile
the tests use. It waits for a quiet machine by `timed.py`'s wait and runs through
`timed.py`, which gives its time and largest resident memory and the loads at its start
and end (TESTING.md T13); it is stopped past `MOST_SECONDS` or `MOST_BYTES`, as the
reviews stopped theirs. Its line is printed. A case fails it when it does not run: the
machine never quiet, `xtask` failing, or its output naming no result; and when it passes
its accepted figure in `FIGURES` twice over, by more than `SLACK_SECONDS` or `SLACK_BYTES`,
is stopped, or has no figure (ADR-0043): no figure is of a run stopped, whose memory is only
what it held by then. A figure is the last a review accepted: a case past it is a review's to judge, then fixed or its figure
raised in a commit naming ADR-0043. Nested shells' time grew from 1.23 s to past 60 s,
and a row of 10 000 cubes hollowed from 9.66 s and 1.81 GB to 29.21 s and 3.50 GB, unseen
between reviews that set no time against the last (the retrospective of 2026-12-03).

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
# The cases run at a version, sizes from M4's, M4a's, M4b's, M9's, M8's, M5's and M6's reviews
# (ADR-0024, ADR-0043); `w1` at 256 points, M9's review's size, since its search is narrowed (ADR-0050);
# `d2` at 3770, the most the reader's 16 MiB holds.
SUITE = [
    ("b1", "5"), ("b2", "1000"), ("b2", "1000", "h"), ("b3", "30"),
    ("s1", "2"), ("s1", "2", "h"), ("s2", "16"), ("s2", "16", "h"), ("s3", "10000"),
    ("r1", "10000"), ("r2", "49000"), ("p1", "100000"), ("t1", "256"), ("t2", "256"),
    ("o1", "256"), ("n1", "100000"), ("n2", "1000"), ("n3", "10000"),
    ("c1", "500"), ("c2", "8"), ("c2", "1000"),
    ("w1", "256"), ("w2", "100000"), ("l1", "100000"), ("l2", "100000"),
    ("d1", "99990"), ("d2", "3770"), ("d3", "10000"), ("d4", "256"),
    ("m1", "100"), ("m2", "10000"), ("m3", "1000"), ("m4", "10000"), ("m5", "10000"),
    ("m6", "400"), ("m7", "50"), ("m7", "100"),
    ("g1", "4000"), ("g1", "4000", "h"), ("g2", "1000"), ("g3", "90000"), ("g4", "380"),
    ("g5", "1000"), ("g6", "4000"),
]
# Each case's accepted time in seconds and its memory in GB, of a run to its end: M9's review's run (2026-12-02, ADR-0043), but `s2`'s and `s3`'s, set as shells
# went to pentola, the first run to its end in place of a stop (2026-12-26, ADR-0060), and
# `w1`'s, at 256 since its search was narrowed (2026-12-04); the `d` cases M8's review's run
# (2026-12-08); the `m` cases M5's review's (2026-12-20), `m1` at 100 since a thickness field's
# time grows past the voxels' (Q46); the `g` cases M6's review's (2026-12-23), and `n3`'s
# lowered to what it takes since a point's name needs no grid; `r2`'s and `p1`'s those of the
# defects they hold mended (2026-12-29), and `o1`'s so (2026-12-30).
FIGURES = {
    "b1 5": (0.46, 0.02), "b2 1000": (0.15, 0.02), "b2 1000 h": (0.14, 0.02),
    "b3 30": (0.14, 0.02), "s1 2": (0.73, 0.05), "s1 2 h": (2.63, 0.06),
    "s2 16": (13.08, 0.38), "s2 16 h": (14.04, 0.38), "s3 10000": (12.85, 3.00),
    "r1 10000": (0.16, 0.02), "r2 49000": (0.13, 0.02), "p1 100000": (0.12, 0.02), "t1 256": (0.14, 0.02), "t2 256": (0.14, 0.02), "o1 256": (2.28, 0.01),
    "n1 100000": (0.13, 0.02), "n2 1000": (0.57, 0.14), "n3 10000": (0.14, 0.03),
    "c1 500": (0.16, 0.02), "c2 8": (0.14, 0.02), "c2 1000": (0.14, 0.02),
    "w1 256": (2.13, 0.01), "w2 100000": (2.35, 0.02), "l1 100000": (0.34, 0.10),
    "l2 100000": (3.76, 0.11),
    "d1 99990": (0.23, 0.10), "d2 3770": (1.93, 0.25), "d3 10000": (0.24, 0.03),
    "d4 256": (0.13, 0.02),
    "m1 100": (4.04, 0.08), "m2 10000": (0.13, 0.01), "m3 1000": (8.56, 0.06),
    "m4 10000": (7.44, 1.74), "m5 10000": (7.49, 1.73), "m6 400": (7.60, 0.74),
    "m7 50": (0.13, 0.01), "m7 100": (0.13, 0.01),
    "g1 4000": (5.56, 2.02), "g1 4000 h": (0.16, 0.01), "g2 1000": (1.92, 0.01),
    "g3 90000": (0.25, 0.08), "g4 380": (2.50, 1.31), "g5 1000": (0.50, 0.13),
    "g6 4000": (0.15, 0.01),
}
SLACK_SECONDS = 1.0
SLACK_BYTES = 0.1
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
    elif real and resident:
        problems += past(label, result, float(real.group(1)), int(resident.group(1)) / 1e9)
    held = f"{int(resident.group(1)) / 1e9:.2f} GB" if resident else "memory not read"
    line = (f"{label}: {result or 'no result'}; {real.group(1) + ' s' if real else 'time not read'}, "
            f"{held}; {loads.removeprefix('timed: ')}")
    return problems, line


def past(label: str, result: str, seconds: float, gigabytes: float) -> list:
    """How a case that ran, its line beginning `result`, passes its figure (`FIGURES`)."""
    if label not in FIGURES:
        return [f"{label}: no accepted figure in FIGURES"]
    time_was, memory_was = FIGURES[label]
    problems = []
    if result.startswith(STOPPED):
        problems.append(f"{label}: stopped, its accepted time {time_was} s")
    elif seconds > 2 * time_was and seconds > time_was + SLACK_SECONDS:
        problems.append(f"{label}: {seconds} s, past twice its accepted {time_was} s")
    if gigabytes > 2 * memory_was and gigabytes > memory_was + SLACK_BYTES:
        problems.append(f"{label}: {gigabytes:.2f} GB, past twice its accepted {memory_was} GB")
    return problems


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
