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
"""

import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import project  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent.parent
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


def main() -> int:
    found = problems(ROOT, project.REPORTS_WITHOUT_OUTPUT)
    for p in found:
        print(f"  FAIL: {p}")
    if not found:
        print("  PASS")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
