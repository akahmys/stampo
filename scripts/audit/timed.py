#!/usr/bin/env python3
"""Times a command on a quiet machine (TESTING.md T13, ADR-0004).

    timed.py COMMAND [ARG ...]
    timed.py --wait COMMAND [ARG ...]
    timed.py --settle

The machine is quiet when its load averaged over 1 minute is under 2.5 and over 5 minutes
under 4.0. A command started on a machine that is not is refused unrun; with `--wait`, it
waits for the machine to be quiet, 30 s at a time for an hour at most, then runs or is
refused (the twenty-third retrospective: a shell loop waiting so once ran a spike above the
load, its test failing silently). One that runs does
so under `/usr/bin/time -l`, which reports its time and its largest resident memory; then
the loads at its start and its end are printed, to be quoted with the time. The load at
its end counts the command's own work, and is not checked.

`--settle` runs nothing: it waits, as `--wait` does, for the 1-minute load to fall under
6, and gives 0, or 2 after an hour; the gate runs it before its tests, whose times it
judges against 10 s (TESTING.md §4), so that a busy machine delays the judgement rather than
failing it.

A `cargo` command whose output shows it compiling (`Compiling ...`) fails, status 3: its
time holds rustc's, not the run's. Build first (`cargo test --no-run`), then time
(ADR-0004, the twentieth retrospective).
"""

import os
import re
import subprocess
import sys
import time
from pathlib import Path

LIMITS = (2.5, 4.0)
# The 1-minute load under which the gate judges its tests' times (TESTING.md §4).
SETTLED = 6.0
WAIT_STEP = 30
WAIT_MOST = 120
COMPILING = re.compile(r"^\s*Compiling ", re.MULTILINE)
COMPILED = 3


def problem(loads: tuple):
    """Why a machine with these 1-, 5- and 15-minute loads is not quiet, or None."""
    one, five = loads[0], loads[1]
    if one >= LIMITS[0] or five >= LIMITS[1]:
        return (f"the load is {one:.2f} over 1 minute and {five:.2f} over 5, not under "
                f"{LIMITS[0]} and {LIMITS[1]}: not a quiet machine, nothing was run")
    return None


def shown(loads: tuple) -> str:
    return " ".join(f"{x:.2f}" for x in loads)


def busy(loads: tuple):
    """Why a machine with these loads is too busy for the gate to judge its tests' times,
    or None: its 1-minute load at `SETTLED` or past."""
    if loads[0] >= SETTLED:
        return (f"the load is {loads[0]:.2f} over 1 minute, not under {SETTLED}: the tests' "
                f"times are not judged")
    return None


def wait(loads=os.getloadavg, sleep=time.sleep, most=WAIT_MOST, why=problem) -> bool:
    """Waits, `WAIT_STEP` seconds at a time and `most` times at most, until `why` finds
    nothing in the loads, a quiet machine by default: whether it found nothing."""
    for _ in range(most):
        if why(loads()) is None:
            return True
        sleep(WAIT_STEP)
    return why(loads()) is None


def run(command: list, loads=os.getloadavg, report=None) -> int:
    """Runs `command` timed if the machine is quiet: its exit status, or 2 if refused.
    `/usr/bin/time`'s report goes to `report`, standard error by default."""
    before = loads()
    refused = problem(before)
    if refused:
        print(f"timed: {refused}", file=sys.stderr)
        return 2
    timed = ["/usr/bin/time", "-l", *command]
    if Path(command[0]).name != "cargo":
        status = subprocess.run(timed, stderr=report).returncode
    else:
        # cargo says it compiles on standard error, which `time` shares: read it, then pass
        # it on.
        done = subprocess.run(timed, stderr=subprocess.PIPE, text=True)
        if report != subprocess.DEVNULL:
            (report or sys.stderr).write(done.stderr)
        status = done.returncode
        if COMPILING.search(done.stderr):
            print("timed: cargo compiled during the run, so the time holds rustc's: build "
                  "first (`cargo test --no-run`), then time it", file=sys.stderr)
            status = COMPILED
    print(f"timed: load at the start {shown(before)}, at the end {shown(loads())}",
          file=sys.stderr)
    return status


def main() -> int:
    command = sys.argv[1:]
    if command == ["--settle"]:
        start = time.monotonic()
        if not wait(why=busy):
            print(f"timed: {busy(os.getloadavg())}, after waiting an hour", file=sys.stderr)
            return 2
        print(f"timed: load {shown(os.getloadavg())}, under {SETTLED}, after "
              f"{time.monotonic() - start:.0f} s", file=sys.stderr)
        return 0
    waiting = command[:1] == ["--wait"]
    if waiting:
        command = command[1:]
    if not command:
        print("usage: timed.py [--wait] COMMAND [ARG ...]", file=sys.stderr)
        return 2
    if waiting and not wait():
        print(f"timed: {problem(os.getloadavg())}, after waiting", file=sys.stderr)
        return 2
    return run(command)


if __name__ == "__main__":
    sys.exit(main())
