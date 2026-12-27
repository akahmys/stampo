#!/usr/bin/env python3
"""The runs that failed and so were run again, kept until the unit that says so ends
(PLANNING.md §1, ADR-0040).

    redone.py WHAT    a line added to `out/redone`: the time and WHAT failed

`verify_compliance.sh` adds one when it fails, and `break_once.py` when a break is not as
expected. A run in a copy under `out/<name>/`, where a plan's prototype is made, is kept in
the repository's own record, the outermost's, since the copy goes before the commit does.
`commit_msg_check.py` refuses `Redone: none` while the record holds a line later than the
last commit that changed ROADMAP.md §1's count of units. Three units in a row had said it
wrongly (the retrospective of 2026-12-27). A step redone that neither ran, nothing keeps.
"""

import subprocess
import sys
import time
from pathlib import Path

from common import ROOT

RECORD = Path("out") / "redone"
COUNT = "Units since the last retrospective"


def outermost(root: Path) -> Path:
    """The repository `root` is a copy in, under its `out/`, or `root`."""
    while root.parent.name == "out" and (root.parent.parent / "AGENTS.md").is_file():
        root = root.parent.parent
    return root


def add(root: Path, what: str) -> None:
    """One line of the record: the seconds since 1970, and `what` failed under `root`."""
    record = outermost(root) / RECORD
    record.parent.mkdir(parents=True, exist_ok=True)
    with open(record, "a", encoding="utf-8") as handle:
        handle.write(f"{int(time.time())}\t{root.name}: {what}\n")


def since(root: Path) -> list:
    """What the record holds since the last commit that changed the count of units."""
    record = root / RECORD
    if not record.exists():
        return []
    last = subprocess.run(["git", "log", "-1", "--format=%ct", f"-G{COUNT}", "--", "ROADMAP.md"],
                          cwd=root, capture_output=True, text=True, check=True).stdout.strip()
    lines = [l.split("\t", 1) for l in record.read_text(encoding="utf-8").splitlines()]
    return [what for at, what in lines if int(at) >= int(last or 0)]


if __name__ == "__main__":
    if len(sys.argv) != 2:
        print("usage: redone.py WHAT")
        sys.exit(2)
    add(ROOT, sys.argv[1])
