#!/usr/bin/env python3
"""When a retrospective is due (PLANNING.md §7, ADR-0004).

ROADMAP.md §1 keeps two entries between retrospectives:

- `**Since the last retrospective**`: a sub-list, one line for each claim a measurement
  corrected, each check found passing without checking, and each procedure redone.
- `**Units since the last retrospective**: <n>`.

A retrospective is due past `MAX_LINES` lines or `MAX_UNITS` units; the audit fails then,
so that the next unit of work is the retrospective. Whether a unit adds its lines and
raises the count is held by review.

§1 is a snapshot (PLANNING.md §1): its `**Done**` entry is the last unit's alone, so one
chaining an earlier unit (`Before it,`) or longer than `MAX_DONE` lines fails (ADR-0004).

A milestone of §2 with a box unticked lists every item of `STANDING`, which each milestone
closes by: M5's and M6's checklists had lacked all three until their ends (ADR-0040).
"""

import re
import sys

from common import ROOT
MAX_LINES = 5
MAX_UNITS = 5
MAX_DONE = 20
STANDING = ("Retrospective and refactoring (PLANNING.md §7)",
            "The input boundary reviewed (TESTING.md T10",
            "Every fuzz target 900 s with no finding (TESTING.md T6)")

STATUS = re.compile(r"^## 1\. Status\n(.*?)^## ", re.MULTILINE | re.DOTALL)
LIST = re.compile(r"^- \*\*Since the last retrospective\*\*[^\n]*\n((?:  - [^\n]*\n(?:    [^\n]*\n)*)*)",
                  re.MULTILINE)
UNITS = re.compile(r"^- \*\*Units since the last retrospective\*\*: (\d+)\b", re.MULTILINE)
MILESTONE = re.compile(r"^### (M\w+)[^\n]*\n(.*?)(?=^##|\Z)", re.MULTILINE | re.DOTALL)
DONE = re.compile(r"^- \*\*Done\*\*:[^\n]*\n(?:  [^\n]*\n)*", re.MULTILINE)


def problems(roadmap: str) -> tuple[list[str], str]:
    """What ROADMAP.md's text fails, and what it passes with."""
    status = STATUS.search(roadmap)
    if not status:
        return ["ROADMAP.md has no §1 Status"], ""
    lines, units = LIST.search(status.group(1)), UNITS.search(status.group(1))
    done = DONE.search(status.group(1))
    if not lines or not units or not done:
        return ["ROADMAP.md §1 lacks 'Done', 'Since the last retrospective' or "
                "'Units since the last retrospective'"], ""
    count = len(re.findall(r"^  - ", lines.group(1), re.MULTILINE))
    n = int(units.group(1))
    failures = []
    if count > MAX_LINES:
        failures.append(f"a retrospective is due: {count} lines since the last retrospective, "
                        f"past {MAX_LINES} (PLANNING.md §7)")
    if n > MAX_UNITS:
        failures.append(f"a retrospective is due: {n} units since the last retrospective, "
                        f"past {MAX_UNITS} (PLANNING.md §7)")
    held = done.group(0).count("\n")
    if "Before it," in done.group(0):
        failures.append("§1's Done entry chains an earlier unit ('Before it,'): it holds the "
                        "last unit alone (PLANNING.md §1)")
    if held > MAX_DONE:
        failures.append(f"§1's Done entry is {held} lines, past {MAX_DONE} (PLANNING.md §1)")
    for name, body in MILESTONE.findall(roadmap):
        lacking = [item for item in STANDING if item not in body]
        if "- [ ]" in body and lacking:
            failures.append(f"{name}'s checklist lacks: {'; '.join(lacking)} (PLANNING.md §7)")
    return failures, f"{count} lines, {n} units, Done {held} lines"


def main() -> int:
    failures, passed = problems((ROOT / "ROADMAP.md").read_text())
    if failures:
        print("\n".join(f"  FAIL: {f}" for f in failures))
        return 1
    print(f"  PASS ({passed})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
