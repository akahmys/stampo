#!/usr/bin/env python3
"""Times a command on a quiet machine (TESTING.md T13, ADR-0004).

    timed.py COMMAND [ARG ...]
    timed.py --wait COMMAND [ARG ...]

The machine is quiet when its load averaged over 1 minute is under 2.5 and over 5 minutes
under 4.0. A command started on a machine that is not is refused unrun; with `--wait`, it
waits for the machine to be quiet, 30 s at a time for an hour at most, then runs or is
refused (the twenty-third retrospective: a shell loop waiting so once ran a spike above the
load, its test failing silently). One that runs does
so under `/usr/bin/time -l`, which reports its time and its largest resident memory; then
the loads at its start and its end are printed, to be quoted with the time, and the
command, each path by its last name, so that each figure names the run it came from (a
spike's report had quoted one part's memory as another's, the retrospective of
2026-12-18, ADR-0040). The load at its end counts the command's own work, and is not
checked.

The gate does not use it: it judges its tests on their CPU time, which the load leaves
alone (`tests.py`, ADR-0039 D3).

The command's whole output, standard output then standard error, and the load line are
also kept in `out/timed.log`, overwritten by each run, so that output cut short where it
was shown, by `tail`, still holds its time (the retrospective of 2026-11-21: a time cut
off so was measured again). The command's output is shown once it ends.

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
WAIT_STEP = 30
WAIT_MOST = 120
COMPILING = re.compile(r"^\s*Compiling ", re.MULTILINE)
COMPILED = 3
LOG = Path(__file__).resolve().parent.parent.parent / "out" / "timed.log"


def problem(loads: tuple):
    """Why a machine with these 1-, 5- and 15-minute loads is not quiet, or None."""
    one, five = loads[0], loads[1]
    if one >= LIMITS[0] or five >= LIMITS[1]:
        return (f"the load is {one:.2f} over 1 minute and {five:.2f} over 5, not under "
                f"{LIMITS[0]} and {LIMITS[1]}: not a quiet machine, nothing was run")
    return None


def shown(loads: tuple) -> str:
    return " ".join(f"{x:.2f}" for x in loads)


def named(command: list) -> str:
    """`command` as the load line names it: a leading `--` left out and each path by its
    last name, so that no path outside the project is printed."""
    words = command[1:] if command[:1] == ["--"] else command
    return " ".join(Path(w).name if "/" in w else w for w in words)


def wait(loads=os.getloadavg, sleep=time.sleep, most=WAIT_MOST, why=problem) -> bool:
    """Waits, `WAIT_STEP` seconds at a time and `most` times at most, until `why` finds
    nothing in the loads, a quiet machine by default: whether it found nothing."""
    for _ in range(most):
        if why(loads()) is None:
            return True
        sleep(WAIT_STEP)
    return why(loads()) is None


def run(command: list, loads=os.getloadavg, report=None, log: Path = LOG) -> int:
    """Runs `command` timed if the machine is quiet: its exit status, or 2 if refused.
    Its output goes to standard output, and its standard error and `/usr/bin/time`'s
    report to `report`, standard error by default, neither shown if `report` is
    `subprocess.DEVNULL`; all of it, and the load line, to `log` too."""
    before = loads()
    refused = problem(before)
    if refused:
        print(f"timed: {refused}", file=sys.stderr)
        return 2
    timed = ["/usr/bin/time", "-l", *command]
    done = subprocess.run(timed, capture_output=True, text=True, errors="replace")
    status = done.returncode
    said = []
    # cargo says it compiles on standard error, which `time` shares.
    if Path(command[0]).name == "cargo" and COMPILING.search(done.stderr):
        said.append("timed: cargo compiled during the run, so the time holds rustc's: build "
                    "first (`cargo test --no-run`), then time it")
        status = COMPILED
    said.append(f"timed: load at the start {shown(before)}, at the end {shown(loads())}, "
                f"of {named(command)}")
    tail = "".join(f"{line}\n" for line in said)
    log.parent.mkdir(parents=True, exist_ok=True)
    log.write_text(done.stdout + done.stderr + tail)
    if report != subprocess.DEVNULL:
        sys.stdout.write(done.stdout)
        sys.stdout.flush()
        (report or sys.stderr).write(done.stderr)
    sys.stderr.write(tail)
    return status


def main() -> int:
    command = sys.argv[1:]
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
