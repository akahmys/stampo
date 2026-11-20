#!/usr/bin/env python3
"""A spike's report quotes only figures its program printed (PLANNING.md §6, ADR-0023).

Each `spikes/<name>/REPORT.md` is checked against `spikes/<name>/OUTPUT.txt`, its program's
output as run for the report: every decimal number the report writes must be one the output
prints. A number is digits, a point and digits, standing alone: not part of a version
(`0.7.0`) or a section (`§5.1`). Signs are left out, so −0.5 in a report is 0.5 printed.

What it catches: a figure typed wrongly, converted by hand (840.33 µs written 0.84 ms) or
tallied by hand into a new number. What it does not: a printed number chosen wrongly, the
largest of a column misread, which only the program printing its own totals avoids.

The spikes in `project.py`'s `REPORTS_WITHOUT_OUTPUT`, written before the rule, kept no
output, and are not checked.

A time the report quotes, a decimal followed by `s`, `ms` or `µs`, is measured by
`timed.py` (TESTING.md T13, ADR-0039 D6): where the output first prints it, a line
`timed: load at the start …` follows, and that start is quiet by `timed.py`'s `LIMITS`.
The spikes in `REPORTS_BEFORE_TIMED`, whose programs timed themselves, are not checked so.
"""

import re
import sys
from pathlib import Path

import project
from common import ROOT
from timed import LIMITS
NUMBER = re.compile(r"(?<![\w.§])\d+\.\d+(?![\w.])")
# In the output a unit may follow a number with no space (`26.88ms`).
PRINTED = re.compile(r"(?<![\d.])\d+\.\d+(?![\d.])")


def numbers(text: str, pattern=NUMBER) -> set:
    return set(pattern.findall(text))


def problems(root: Path, exempt: list) -> list:
    out = []
    spikes = root / "spikes"
    for report in sorted(spikes.glob("*/REPORT.md")):
        name = report.parent.name
        if name in exempt:
            continue
        output = report.parent / "OUTPUT.txt"
        if not output.is_file():
            out.append(f"spikes/{name}: REPORT.md without OUTPUT.txt, its program's output")
            continue
        missing = sorted(numbers(report.read_text()) - numbers(output.read_text(), PRINTED), key=float)
        if missing:
            out.append(f"spikes/{name}/REPORT.md: not printed in OUTPUT.txt: {', '.join(missing)}")
    for name in exempt:
        if not (spikes / name / "REPORT.md").is_file():
            out.append(f"project.py REPORTS_WITHOUT_OUTPUT names {name}, which has no report")
    return out


TIME = re.compile(r"(?<![\w.§])(\d+\.\d+) ?(?:s|ms|µs)\b")
LOAD = re.compile(r"^timed: load at the start ([\d.]+) ([\d.]+)", re.MULTILINE)


def untimed(report: str, output: str) -> list[str]:
    """Each time in `report` not printed in `output` before a quiet `timed.py` load line."""
    loads = [(m.start(), float(m.group(1)), float(m.group(2))) for m in LOAD.finditer(output)]
    out = []
    for time in sorted({m.group(1) for m in TIME.finditer(report)}, key=float):
        printed = re.search(r"(?<![\d.])" + re.escape(time) + r"(?![\d.])", output)
        after = [l for l in loads if printed and l[0] > printed.start()]
        if not after:
            out.append(f"{time} (no timed.py load line after it)")
        elif after[0][1] >= LIMITS[0] or after[0][2] >= LIMITS[1]:
            out.append(f"{time} (started at load {after[0][1]} {after[0][2]})")
    return out


def times(root: Path, exempt: list) -> list:
    out = []
    for report in sorted((root / "spikes").glob("*/REPORT.md")):
        output = report.parent / "OUTPUT.txt"
        if report.parent.name in exempt or not output.is_file():
            continue
        found = untimed(report.read_text(), output.read_text())
        if found:
            out.append(f"spikes/{report.parent.name}/REPORT.md: times not timed: {', '.join(found)}")
    return out


def main() -> int:
    found = problems(ROOT, project.REPORTS_WITHOUT_OUTPUT) \
        + times(ROOT, project.REPORTS_WITHOUT_OUTPUT + project.REPORTS_BEFORE_TIMED)
    for p in found:
        print(f"  FAIL: {p}")
    if not found:
        print("  PASS")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
