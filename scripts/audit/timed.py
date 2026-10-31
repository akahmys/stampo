#!/usr/bin/env python3
"""Times a command on a quiet machine (TESTING.md T13, ADR-0004).

    timed.py COMMAND [ARG ...]

The machine is quiet when its load averaged over 1 minute is under 2.5 and over 5 minutes
under 4.0. A command started on a machine that is not is refused unrun. One that runs does
so under `/usr/bin/time -l`, which reports its time and its largest resident memory; then
the loads at its start and its end are printed, to be quoted with the time. The load at
its end counts the command's own work, and is not checked.
"""

import os
import subprocess
import sys

LIMITS = (2.5, 4.0)


def problem(loads: tuple):
    """Why a machine with these 1-, 5- and 15-minute loads is not quiet, or None."""
    one, five = loads[0], loads[1]
    if one >= LIMITS[0] or five >= LIMITS[1]:
        return (f"the load is {one:.2f} over 1 minute and {five:.2f} over 5, not under "
                f"{LIMITS[0]} and {LIMITS[1]}: not a quiet machine, nothing was run")
    return None


def shown(loads: tuple) -> str:
    return " ".join(f"{x:.2f}" for x in loads)


def run(command: list, loads=os.getloadavg, report=None) -> int:
    """Runs `command` timed if the machine is quiet: its exit status, or 2 if refused.
    `/usr/bin/time`'s report goes to `report`, standard error by default."""
    before = loads()
    refused = problem(before)
    if refused:
        print(f"timed: {refused}", file=sys.stderr)
        return 2
    status = subprocess.run(["/usr/bin/time", "-l", *command], stderr=report).returncode
    print(f"timed: load at the start {shown(before)}, at the end {shown(loads())}",
          file=sys.stderr)
    return status


def main() -> int:
    if len(sys.argv) < 2:
        print("usage: timed.py COMMAND [ARG ...]", file=sys.stderr)
        return 2
    return run(sys.argv[1:])


if __name__ == "__main__":
    sys.exit(main())
