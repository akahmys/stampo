#!/usr/bin/env python3
"""Every source file has its row in PROVENANCE.md (AGENTS.md S3).

1. Every `.rs` file under `crates/*/src/` and `xtask/src/` has a row in the table under
   `## Files`, and every row names a file that exists.
2. Every row says what the file drew on and what for; `none` is an answer, a blank is not.

Whether a row is true, nothing checks.
"""

import re
import sys
from pathlib import Path

from common import ROOT
from project import TOOLS

ROW = re.compile(r"^\|\s*`([^`]+)`\s*\|([^|]*)\|([^|]*)\|\s*$")


def sources(root: Path = ROOT) -> set[str]:
    paths = list(root.glob("crates/*/src/**/*.rs"))
    for tool in TOOLS:
        paths += root.glob(f"{tool}/src/**/*.rs")
    return {p.relative_to(root).as_posix() for p in paths}


def rows(root: Path = ROOT) -> tuple[dict, list[str]]:
    text = (root / "PROVENANCE.md").read_text()
    section = text.split("\n## Files", 1)
    if len(section) < 2:
        return {}, ["  PROVENANCE.md has no `## Files` section (S3)"]
    found, out = {}, []
    for line in section[1].split("\n## ", 1)[0].split("\n"):
        match = ROW.match(line)
        if not match:
            continue
        name, drew_on, purpose = (g.strip() for g in match.groups())
        if name in found:
            out.append(f"  PROVENANCE.md: {name} has two rows (S3)")
        if not drew_on or not purpose:
            out.append(f"  PROVENANCE.md: {name} leaves a cell blank; write `none` if it drew on nothing (S3)")
        found[name] = drew_on
    return found, out


def problems(root: Path = ROOT) -> list[str]:
    found, out = rows(root)
    on_disk = sources(root)
    out += [f"  {n} has no row in PROVENANCE.md (S3)" for n in sorted(on_disk - found.keys())]
    out += [f"  PROVENANCE.md names {n}, which does not exist (S3)" for n in sorted(found.keys() - on_disk)]
    return out


def main() -> int:
    failures = problems()
    on_disk = sources()
    if failures:
        print("\n".join(failures))
        return 1
    print(f"  PASS ({len(on_disk)} files)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
