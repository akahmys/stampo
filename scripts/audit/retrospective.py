#!/usr/bin/env python3
"""When a retrospective is due (PLANNING.md §7, ADR-0004).

ROADMAP.md §1 keeps two entries between retrospectives:

- `**Since the last retrospective**`: a sub-list, one line for each claim a measurement
  corrected, each check found passing without checking, and each procedure redone.
- `**Units since the last retrospective**: <n>`.

A retrospective is due past `MAX_LINES` lines or `MAX_UNITS` units; the audit fails then,
so that the next unit of work is the retrospective. Whether a unit adds its lines and
raises the count is held by review.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
MAX_LINES = 5
MAX_UNITS = 5

STATUS = re.compile(r"^## 1\. Status\n(.*?)^## ", re.MULTILINE | re.DOTALL)
LIST = re.compile(r"^- \*\*Since the last retrospective\*\*[^\n]*\n((?:  - [^\n]*\n(?:    [^\n]*\n)*)*)",
                  re.MULTILINE)
UNITS = re.compile(r"^- \*\*Units since the last retrospective\*\*: (\d+)\b", re.MULTILINE)


def main() -> int:
    status = STATUS.search((ROOT / "ROADMAP.md").read_text())
    if not status:
        print("  FAIL: ROADMAP.md has no §1 Status")
        return 1
    lines, units = LIST.search(status.group(1)), UNITS.search(status.group(1))
    if not lines or not units:
        print("  FAIL: ROADMAP.md §1 lacks 'Since the last retrospective' or "
              "'Units since the last retrospective'")
        return 1
    count = len(re.findall(r"^  - ", lines.group(1), re.MULTILINE))
    n = int(units.group(1))
    failures = []
    if count > MAX_LINES:
        failures.append(f"{count} lines since the last retrospective, past {MAX_LINES}")
    if n > MAX_UNITS:
        failures.append(f"{n} units since the last retrospective, past {MAX_UNITS}")
    if failures:
        print("\n".join(f"  FAIL: a retrospective is due: {f} (PLANNING.md §7)" for f in failures))
        return 1
    print(f"  PASS ({count} lines, {n} units)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
